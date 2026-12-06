use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;

#[derive(Debug, PartialEq, Eq)]
pub enum Operation {
    List(bool),
    Change(Change, Vec<String>),
    SetAlias(String, String),
    SetGroup(String, Vec<String>),
    RemoveAlias(String),
    RemoveGroup(String),
    Config(ConfigView),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigView {
    Aliases,
    Groups,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Replace,
    Add,
    Remove,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub json: bool,
    pub operation: Operation,
}

pub fn parse(args: &[&str]) -> Option<Result<Request, ()>> {
    let (json, args) = match args {
        ["--json", rest @ ..] => (true, rest),
        [
            "--list-speakers" | "--active-speakers" | "--list-aliases" | "--list-groups"
            | "--show-config",
            "--json",
        ] => (true, &args[..1]),
        _ => (false, args),
    };
    let key = |arg: &str| {
        arg.split_once('=')
            .map_or(arg, |(key, _)| key)
            .trim()
            .eq_ignore_ascii_case("speaker")
    };
    let owned = |values: &[&str]| values.iter().map(|v| (*v).to_owned()).collect();
    let operation = match args {
        ["--list-speakers"] => Operation::List(false),
        ["--active-speakers"] => Operation::List(true),
        ["--set-speakers", names @ ..] if !names.is_empty() => {
            Operation::Change(Change::Replace, owned(names))
        }
        [flag @ ("--add-speaker" | "--remove-speaker"), names @ ..] if !names.is_empty() => {
            let change = if *flag == "--add-speaker" {
                Change::Add
            } else {
                Change::Remove
            };
            Operation::Change(change, owned(names))
        }
        [arg] if key(arg) && arg.contains('=') => {
            let (_, names) = arg.split_once('=').unwrap();
            if names.split(',').any(str::is_empty) {
                return Some(Err(()));
            }
            Operation::Change(
                Change::Replace,
                names.split(',').map(str::to_owned).collect(),
            )
        }
        ["--set-alias", alias, exact] if valid_key(alias) && !exact.is_empty() => {
            Operation::SetAlias((*alias).into(), (*exact).into())
        }
        ["--set-group", group, names @ ..] if valid_key(group) && !names.is_empty() => {
            Operation::SetGroup((*group).into(), owned(names))
        }
        ["--remove-alias", key] if valid_key(key) => Operation::RemoveAlias((*key).into()),
        ["--remove-group", key] if valid_key(key) => Operation::RemoveGroup((*key).into()),
        ["--list-aliases"] => Operation::Config(ConfigView::Aliases),
        ["--list-groups"] => Operation::Config(ConfigView::Groups),
        ["--show-config"] => Operation::Config(ConfigView::All),
        _ if json
            || args.iter().any(|arg| {
                key(arg)
                    || matches!(
                        *arg,
                        "--list-speakers"
                            | "--active-speakers"
                            | "--set-speakers"
                            | "--add-speaker"
                            | "--remove-speaker"
                            | "--set-alias"
                            | "--remove-alias"
                            | "--set-group"
                            | "--remove-group"
                            | "--list-aliases"
                            | "--list-groups"
                            | "--show-config"
                    )
            }) =>
        {
            return Some(Err(()));
        }
        _ => return None,
    };
    Some(Ok(Request { json, operation }))
}

fn valid_key(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    aliases: BTreeMap<String, String>,
    groups: BTreeMap<String, Vec<String>>,
}

impl Config {
    fn exact_members(
        &self,
        selectors: &[String],
        groups: bool,
    ) -> Result<BTreeSet<String>, String> {
        let mut exact = BTreeSet::new();
        for selector in selectors {
            if let Some(name) = selector.strip_prefix("literal:") {
                exact.insert(name.to_owned());
            } else if let Some(key) = selector.strip_prefix("alias:") {
                exact.insert(
                    self.aliases
                        .get(key)
                        .ok_or_else(|| format!("Unknown alias {key:?}"))?
                        .clone(),
                );
            } else if let Some(key) = selector.strip_prefix("group:") {
                if !groups {
                    return Err("Groups cannot contain other groups.".into());
                }
                exact.extend(
                    self.groups
                        .get(key)
                        .ok_or_else(|| format!("Unknown group {key:?}"))?
                        .iter()
                        .cloned(),
                );
            } else if let Some(name) = self.aliases.get(selector) {
                exact.insert(name.clone());
            } else if groups && let Some(names) = self.groups.get(selector) {
                exact.extend(names.iter().cloned());
            } else {
                exact.insert(selector.clone());
            }
        }
        if exact.is_empty() || exact.contains("") {
            return Err("At least one nonempty speaker name is required.".into());
        }
        Ok(exact)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speaker {
    pub selected: bool,
    pub enabled: bool,
}

pub type Snapshot = BTreeMap<String, Speaker>;

#[cfg(any(windows, test))]
pub trait Backend {
    fn read(&mut self) -> Result<Snapshot, String>;
    fn toggle(&mut self, name: &str, before: &Snapshot) -> Result<Snapshot, String>;
}

#[derive(Serialize, Deserialize)]
pub struct Report {
    pub speakers: Snapshot,
    pub toggles: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

pub fn active(state: &Snapshot) -> BTreeSet<String> {
    state
        .iter()
        .filter(|(_, speaker)| speaker.selected)
        .map(|(name, _)| name.clone())
        .collect()
}

#[cfg(any(windows, test))]
fn apply(
    backend: &mut impl Backend,
    mut state: Snapshot,
    target: &BTreeSet<String>,
    attempts: &mut usize,
) -> Result<Snapshot, String> {
    if target.is_empty() {
        return Err("Selecting zero outputs is prohibited.".into());
    }
    if let Some(name) = target.iter().find(|name| !state.contains_key(*name)) {
        return Err(format!("Speaker unavailable: {name:?}"));
    }
    let current = active(&state);
    let additions = target.difference(&current);
    let removals = current.difference(target);
    let potentially_locked = current.len() == 1 && additions.clone().next().is_some();
    for name in additions
        .clone()
        .chain(removals.clone().filter(|_| !potentially_locked))
    {
        if !state[name].enabled {
            return Err(format!("Speaker control is disabled: {name:?}"));
        }
    }
    // iTunes may disable the sole active checkbox until another output is on.
    // Check each removal against the state observed after the additions.
    for name in additions.chain(removals) {
        if !state[name].enabled {
            return Err(format!("Speaker control is disabled: {name:?}"));
        }
        if !target.contains(name) && active(&state).len() < 2 {
            return Err("Cannot verify another active output before disabling a speaker.".into());
        }
        let next_selected = target.contains(name);
        *attempts += 1;
        let observed = backend.toggle(name, &state)?;
        if !observed
            .get(name)
            .is_some_and(|speaker| speaker.selected == next_selected)
            || observed.len() != state.len()
            || state.iter().any(|(other, speaker)| {
                other != name
                    && !observed
                        .get(other)
                        .is_some_and(|value| value.selected == speaker.selected)
            })
        {
            return Err(format!(
                "Unexpected speaker selection after toggling {name:?}."
            ));
        }
        state = observed;
    }
    let verified = backend.read()?;
    if active(&verified) != *target {
        return Err("Final speaker selection differs from the request.".into());
    }
    Ok(verified)
}

pub fn selection_target(
    baseline: &Snapshot,
    mode: Change,
    names: BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    for name in &names {
        if !baseline.contains_key(name) {
            return Err(format!("Speaker unavailable: {name:?}"));
        }
    }
    let original = active(baseline);
    if original.is_empty() {
        return Err("Cannot verify an active output to restore if the request fails.".into());
    }
    let target = match mode {
        Change::Replace => names,
        Change::Add => original.union(&names).cloned().collect(),
        Change::Remove => original.difference(&names).cloned().collect(),
    };
    if target.is_empty() {
        return Err("Selecting zero outputs is prohibited.".into());
    }
    Ok(target)
}

#[cfg(any(windows, test))]
fn change(
    backend: &mut impl Backend,
    mode: Change,
    names: BTreeSet<String>,
) -> Result<Report, String> {
    let baseline = backend.read()?;
    let original = active(&baseline);
    let target = selection_target(&baseline, mode, names)?;
    let mut toggles = 0;
    match apply(backend, baseline, &target, &mut toggles) {
        Ok(speakers) => Ok(Report {
            speakers,
            toggles,
            warnings: Vec::new(),
        }),
        Err(error) if toggles == 0 => Err(error),
        Err(error) => {
            let restoration = backend
                .read()
                .and_then(|state| apply(backend, state, &original, &mut 0));
            let status = match restoration {
                Ok(_) => "original selection restored and verified".into(),
                Err(restore) => format!("restoration failed: {restore}"),
            };
            Err(format!("{error} Recovery: {status}."))
        }
    }
}

fn print_value(value: &impl Serialize, json: bool) -> Result<(), String> {
    let output = if json {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    };
    println!("{}", output.map_err(|error| error.to_string())?);
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub enum DesktopOperation {
    List(bool),
    Change(Change, BTreeSet<String>),
}

#[cfg(windows)]
pub fn execute(operation: DesktopOperation) -> Result<Report, String> {
    crate::speaker_ui::with_backend(|backend| execute_on(backend, operation))
}

#[cfg(windows)]
pub fn execute_on(
    backend: &mut impl Backend,
    operation: DesktopOperation,
) -> Result<Report, String> {
    match operation {
        DesktopOperation::List(active_only) => {
            let mut speakers = backend.read()?;
            if active_only {
                speakers.retain(|_, speaker| speaker.selected);
            }
            Ok(Report {
                speakers,
                toggles: 0,
                warnings: Vec::new(),
            })
        }
        DesktopOperation::Change(mode, names) => change(backend, mode, names),
    }
}

#[cfg(windows)]
pub fn run(request: Request) -> Result<(), String> {
    use crate::speaker_session::{dispatch, lock, profile};
    let _span = crate::speaker_timing::span("speaker_command");
    let preparation = crate::speaker_timing::span("request_prepare");
    let directory = profile()?;
    let _lock = {
        let _span = crate::speaker_timing::span("request_lock");
        lock(
            &directory.join("speakers.lock"),
            std::time::Duration::from_secs(75),
        )?
    };

    drop(preparation);
    run_with(request, &directory, |operation| {
        dispatch(&directory, operation)
    })
}

pub fn run_with(
    request: Request,
    directory: &std::path::Path,
    mut dispatch: impl FnMut(DesktopOperation) -> Result<Report, String>,
) -> Result<(), String> {
    let path = directory.join("speakers.json");
    let mut config: Config = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("Invalid speaker configuration: {error}"))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(error) => return Err(error.to_string()),
    };
    match request.operation {
        Operation::List(active_only) => {
            let report = dispatch(DesktopOperation::List(active_only))?;
            return print_value(&report, request.json);
        }
        Operation::Change(mode, names) => {
            let names = config.exact_members(&names, true)?;
            let report = dispatch(DesktopOperation::Change(mode, names))?;
            return print_value(&report, request.json);
        }

        Operation::Config(view) => {
            return match view {
                ConfigView::Aliases => print_value(&config.aliases, request.json),
                ConfigView::Groups => print_value(&config.groups, request.json),
                ConfigView::All => print_value(&config, request.json),
            };
        }
        Operation::SetAlias(key, value) => {
            if config.groups.contains_key(&key) {
                return Err(format!("A group already uses {key:?}."));
            }
            config.aliases.insert(key, value);
        }
        Operation::SetGroup(key, members) => {
            if config.aliases.contains_key(&key) {
                return Err(format!("An alias already uses {key:?}."));
            }
            let names = config.exact_members(&members, false)?;
            config.groups.insert(key, names.into_iter().collect());
        }
        Operation::RemoveAlias(key) => {
            config.aliases.remove(&key);
        }
        Operation::RemoveGroup(key) => {
            config.groups.remove(&key);
        }
    }
    let pending = directory.join("speakers.pending");
    let bytes = serde_json::to_vec_pretty(&config).map_err(|error| error.to_string())?;
    let mut file = File::create(&pending).map_err(|error| error.to_string())?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| error.to_string())?;
    drop(file);
    fs::rename(pending, path).map_err(|error| error.to_string())?;
    print_value(&config, request.json)
}

#[cfg(not(windows))]
pub fn run(_: Request) -> Result<(), String> {
    Err("Speaker control requires Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        state: Snapshot,
        calls: Vec<String>,
        fail_after: Option<String>,
        protect_last: bool,
    }

    impl Backend for Fake {
        fn read(&mut self) -> Result<Snapshot, String> {
            Ok(self.state.clone())
        }

        fn toggle(&mut self, name: &str, before: &Snapshot) -> Result<Snapshot, String> {
            assert_eq!(&self.state, before);
            let speaker = self.state.get_mut(name).unwrap();
            speaker.selected = !speaker.selected;
            let selected = active(&self.state);
            assert!(!selected.is_empty());
            if self.protect_last {
                for speaker in self.state.values_mut() {
                    speaker.enabled = !speaker.selected || selected.len() > 1;
                }
            }
            self.calls.push(name.to_owned());
            if self.fail_after.as_deref() == Some(name) {
                self.fail_after = None;
                return Err("Simulated lost acknowledgement".into());
            }
            self.read()
        }
    }

    fn names(values: &[&str]) -> BTreeSet<String> {
        values.iter().map(|s| (*s).into()).collect()
    }

    fn fixture() -> Fake {
        Fake {
            state: [
                (
                    "First".into(),
                    Speaker {
                        selected: true,
                        enabled: true,
                    },
                ),
                (
                    "Second".into(),
                    Speaker {
                        selected: false,
                        enabled: true,
                    },
                ),
                (
                    "Third".into(),
                    Speaker {
                        selected: false,
                        enabled: true,
                    },
                ),
            ]
            .into(),
            ..Fake::default()
        }
    }

    #[test]
    fn replacement_selects_first_and_repeated_request_does_not_toggle() {
        let mut backend = fixture();
        let target = names(&["Second", "Third"]);
        assert_eq!(
            change(&mut backend, Change::Replace, target.clone())
                .unwrap()
                .toggles,
            3
        );
        assert_eq!(backend.calls, ["Second", "Third", "First"]);
        assert_eq!(
            change(&mut backend, Change::Replace, target)
                .unwrap()
                .toggles,
            0
        );
        assert_eq!(
            change(&mut backend, Change::Remove, names(&["Second"]))
                .unwrap()
                .toggles,
            1
        );
        assert_eq!(
            change(&mut backend, Change::Add, names(&["First"]))
                .unwrap()
                .toggles,
            1
        );
        assert_eq!(active(&backend.state), names(&["First", "Third"]));
    }

    #[test]
    fn missing_disabled_and_final_output_are_rejected_before_toggle() {
        let mut backend = fixture();
        backend.state.get_mut("Third").unwrap().enabled = false;
        assert!(change(&mut backend, Change::Replace, names(&["Second", "Absent"])).is_err());
        assert!(change(&mut backend, Change::Replace, names(&["Second", "Third"])).is_err());
        assert!(change(&mut backend, Change::Remove, names(&["First"])).is_err());
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn lost_acknowledgement_restores_original_selection() {
        let mut backend = fixture();
        backend.fail_after = Some("First".into());
        let error = change(&mut backend, Change::Replace, names(&["Second"]))
            .err()
            .unwrap();
        assert!(error.contains("restored and verified"));
        assert_eq!(backend.calls, ["Second", "First", "First", "Second"]);
        assert_eq!(active(&backend.state), names(&["First"]));
    }

    #[test]
    fn enabling_another_speaker_unlocks_the_former_last_output() {
        let mut backend = fixture();
        backend.protect_last = true;
        backend.state.get_mut("First").unwrap().enabled = false;
        let report = change(&mut backend, Change::Replace, names(&["Second"])).unwrap();
        assert_eq!(report.toggles, 2);
        assert_eq!(backend.calls, ["Second", "First"]);
        assert_eq!(active(&report.speakers), names(&["Second"]));
    }

    #[test]
    fn exact_arguments_preserve_spaces_unicode_delimiters_and_reserved_prefixes() {
        let Operation::Change(Change::Replace, selectors) =
            parse(&["--set-speakers", "literal:alias: A, B â™« ", "group:all"])
                .unwrap()
                .unwrap()
                .operation
        else {
            panic!("Expected replacement")
        };
        let config = Config {
            aliases: [("first".into(), "First".into())].into(),
            groups: [("all".into(), vec!["First".into(), "Second".into()])].into(),
        };
        assert_eq!(
            config.exact_members(&selectors, true).unwrap(),
            names(&["alias: A, B â™« ", "First", "Second"])
        );
        assert_eq!(
            config.exact_members(&["first".into()], true).unwrap(),
            names(&["First"])
        );
        assert!(
            config
                .exact_members(&["alias:missing".into()], true)
                .is_err()
        );
        assert!(config.exact_members(&["group:all".into()], false).is_err());
    }
}
