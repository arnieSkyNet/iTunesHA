use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

thread_local! {
    static TIMING: RefCell<Option<(Instant, Trace)>> = const { RefCell::new(None) };
}

#[derive(Serialize, Deserialize)]
pub struct Trace {
    pub started_unix_us: u64,
    pub total_us: u64,
    spans: Vec<Event>,
    #[serde(skip_serializing_if = "Option::is_none")]
    worker: Option<Box<Trace>>,
}

#[derive(Serialize, Deserialize)]
struct Event {
    stage: String,
    start_us: u64,
    duration_us: u64,
}

pub fn requested() -> bool {
    std::env::var_os("ITUNESHA_TIMING").is_some_and(|value| value == "1")
}

pub fn start(enabled: bool, entered: Instant) {
    if enabled {
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        TIMING.with_borrow_mut(|trace| {
            *trace = Some((
                entered,
                Trace {
                    started_unix_us: (wall.saturating_sub(entered.elapsed())).as_micros() as u64,
                    total_us: 0,
                    spans: Vec::new(),
                    worker: None,
                },
            ))
        });
    }
}

pub struct Span {
    stage: &'static str,
    entered: Option<Instant>,
}

pub fn span(stage: &'static str) -> Span {
    Span {
        stage,
        entered: TIMING.with_borrow(|trace| trace.as_ref().map(|_| Instant::now())),
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(entered) = self.entered {
            TIMING.with_borrow_mut(|state| {
                if let Some((start, trace)) = state {
                    trace.spans.push(Event {
                        stage: self.stage.into(),
                        start_us: entered.duration_since(*start).as_micros() as u64,
                        duration_us: entered.elapsed().as_micros() as u64,
                    });
                }
            });
        }
    }
}

#[cfg(any(windows, test))]
pub fn set_worker(worker: Option<Trace>) {
    TIMING.with_borrow_mut(|state| {
        if let Some((_, trace)) = state {
            trace.worker = worker.map(Box::new);
        }
    });
}

#[cfg(any(windows, test))]
pub fn record_startup(stage: &'static str, entered: Instant) {
    TIMING.with_borrow_mut(|state| {
        if let Some((_, trace)) = state {
            trace.spans.push(Event {
                stage: stage.into(),
                start_us: 0,
                duration_us: entered.elapsed().as_micros() as u64,
            });
        }
    });
}

pub fn finish() -> Option<Trace> {
    TIMING.with_borrow_mut(|state| {
        state.take().map(|(start, mut trace)| {
            trace.total_us = start.elapsed().as_micros() as u64;
            trace.spans.sort_by_key(|event| event.start_us);
            trace
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_trace_contains_ordered_parent_and_worker_events() {
        start(false, Instant::now());
        drop(span("disabled"));
        assert!(finish().is_none());

        start(true, Instant::now());
        {
            let _parent = span("dispatch");
            drop(span("register"));
        }
        let parent = finish().unwrap();

        start(true, Instant::now());
        record_startup("worker_startup", Instant::now());
        let worker = finish();
        start(true, Instant::now());
        drop(span("request"));
        set_worker(worker);
        let combined = serde_json::to_value(finish().unwrap()).unwrap();
        assert!(parent.spans.iter().any(|event| event.stage == "dispatch"));
        assert!(parent.spans.iter().any(|event| event.stage == "register"));
        assert!(parent.spans.is_sorted_by_key(|event| event.start_us));
        assert_eq!(combined["spans"][0]["stage"], "request");
        assert_eq!(combined["worker"]["spans"][0]["stage"], "worker_startup");
    }
}
