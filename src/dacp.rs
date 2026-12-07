use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::command::Transport;
use crate::speaker::{self, DesktopOperation, Report, Snapshot};

const TIMEOUT: Duration = Duration::from_secs(8);
const LIMIT: usize = 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub struct Credential {
    pub host: String,
    pub pairing_guid: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_port() -> u16 {
    3689
}

pub fn valid_host(host: &str) -> bool {
    let name = host.strip_suffix('.').unwrap_or(host);
    name.len() <= 253
        && name.parse::<std::net::IpAddr>().is_err()
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

impl Credential {
    fn validate(&self) -> Result<(), String> {
        if !valid_host(&self.host)
            || self.port == 0
            || self.pairing_guid.len() != 16
            || !self
                .pairing_guid
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Invalid DACP hostname, port or pairing credential.".into());
        }
        Ok(())
    }

    pub fn import(path: &Path) -> Result<(), String> {
        let input = File::open(path).map_err(|_| "Cannot open the pairing import file.")?;
        let credential: Self = serde_json::from_reader(input.take(4096))
            .map_err(|_| "Invalid pairing import file.")?;
        credential.validate()?;
        let directory = profile()?;
        let _lock = lock(&directory)?;
        credential.save(&directory, false)
    }

    pub fn save(&self, directory: &Path, fresh_pairing: bool) -> Result<(), String> {
        self.validate()?;
        let path = directory.join("pairing.json");
        if configured() {
            return Err("This profile already has a DACP pairing.".into());
        }
        let mut client = Client::connect(self, fresh_pairing)?;
        let speakers = client.speakers();
        client.close();
        speakers?;
        let pending = directory.join("pairing.pending");
        // The profile lock is held, so an old pending file cannot belong to a live writer.
        match fs::remove_file(&pending) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("Cannot remove incomplete pairing file.".into()),
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&pending)
            .map_err(|_| "Cannot create private pairing file.")?;
        let result = (|| {
            let bytes = serde_json::to_vec(self).map_err(|_| "Cannot serialise pairing.")?;
            #[cfg(windows)]
            let bytes = protect(&bytes, true).map_err(|_| "Cannot encrypt pairing.")?;
            file.write_all(&bytes)
                .map_err(|_| "Cannot write pairing.")?;
            file.flush()
                .and_then(|()| file.sync_all())
                .map_err(|_| "Cannot write pairing.")?;
            drop(file);
            fs::rename(&pending, path).map_err(|_| "Cannot publish pairing.")
        })();
        if result.is_err() {
            let _ = fs::remove_file(pending);
        }
        result.map_err(str::to_owned)
    }

    fn load(directory: &Path) -> Result<Self, String> {
        let path = directory.join("pairing.json");
        let metadata =
            fs::symlink_metadata(&path).map_err(|_| "DACP pairing is missing. See --help.")?;
        if !metadata.is_file() {
            return Err("Pairing must be a regular local file.".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err("DACP pairing file must be private to its owner.".into());
            }
        }
        let file = File::open(path).map_err(|_| "Cannot open DACP pairing file.")?;
        let mut bytes = Vec::new();
        file.take(16385)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read DACP pairing.")?;
        if bytes.len() > 16384 {
            return Err("Oversized DACP pairing file.".into());
        }
        #[cfg(windows)]
        let bytes = protect(&bytes, false)?;
        let credential: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid DACP pairing file.")?;
        credential.validate()?;
        Ok(credential)
    }
}

#[cfg(windows)]
fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;

    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads input while bytes are live. Windows owns the returned
    // allocation until LocalFree, after which only a Rust-owned copy remains.
    unsafe {
        let result = if encrypt {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        result.map_err(|_| "Windows user-scoped DPAPI could not process the DACP pairing.")?;
        let copied = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData.cast()));
        Ok(copied)
    }
}

fn profile_path() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    let base = base
        .filter(|path| path.is_absolute())
        .ok_or("No absolute user profile directory.")?;
    Ok(base.join("iTunesHA-DACP"))
}

pub fn configured() -> bool {
    profile_path().is_ok_and(|dir| match fs::symlink_metadata(dir.join("pairing.json")) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    })
}

pub(crate) fn profile() -> Result<PathBuf, String> {
    let path = profile_path()?;
    if !path.exists() {
        #[cfg(windows)]
        fs::create_dir_all(&path).map_err(|_| "Cannot create DACP profile.")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&path)
                .map_err(|_| "Cannot create private DACP profile.")?;
        }
    }
    let metadata = fs::symlink_metadata(&path).map_err(|_| "Cannot read DACP profile.")?;
    if !metadata.is_dir() {
        return Err("DACP profile must be a local directory.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("DACP profile directory must be private to its owner.".into());
        }
    }
    Ok(path)
}

pub(crate) fn lock(directory: &Path) -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("command.lock"))
        .map_err(|_| "Cannot open DACP command lock.")?;
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err("DACP profile is busy or cannot be locked.".into()),
        }
    }
}

type Fields<'a> = Vec<(&'a [u8], &'a [u8])>;

fn fields(mut bytes: &[u8]) -> Result<Fields<'_>, String> {
    let mut items = Vec::new();
    while !bytes.is_empty() {
        let (header, body) = bytes.split_at_checked(8).ok_or("Truncated DMAP header.")?;
        let length = u32::from_be_bytes(header[4..].try_into().unwrap()) as usize;
        let (value, remaining) = body
            .split_at_checked(length)
            .ok_or("Truncated DMAP value.")?;
        items.push((&header[..4], value));
        bytes = remaining;
    }
    Ok(items)
}

fn field<'a>(items: &Fields<'a>, key: &[u8]) -> Result<Option<&'a [u8]>, String> {
    let mut matches = items
        .iter()
        .filter(|(tag, _)| *tag == key)
        .map(|(_, value)| *value);
    let value = matches.next();
    if matches.next().is_some() {
        return Err("Duplicate DMAP field.".into());
    }
    Ok(value)
}

fn required<'a>(items: &Fields<'a>, key: &[u8]) -> Result<&'a [u8], String> {
    field(items, key)?.ok_or_else(|| "Missing required DMAP field.".into())
}

fn number(bytes: &[u8]) -> Result<u64, String> {
    if !matches!(bytes.len(), 1 | 2 | 4 | 8) {
        return Err("Unexpected DMAP integer length.".into());
    }
    Ok(bytes
        .iter()
        .fold(0, |value, byte| (value << 8) | u64::from(*byte)))
}

fn container<'a>(bytes: &'a [u8], tag: &[u8]) -> Result<Fields<'a>, String> {
    let items = fields(required(&fields(bytes)?, tag)?)?;
    if let Some(status) = field(&items, b"mstt")?
        && number(status)? != 200
    {
        return Err("iTunes returned a DMAP status error.".into());
    }
    Ok(items)
}

pub struct Client<'a> {
    credential: &'a Credential,
    session: u64,
}

struct SpeakerListing {
    speakers: Snapshot,
    ids: BTreeMap<String, u64>,
    volumes: BTreeMap<String, Option<u64>>,
}

#[derive(Serialize)]
struct Playlist {
    name: String,
    smart: bool,
    item_count: Option<u64>,
    base_playlist: bool,
    special_playlist: Option<u64>,
    database_id: u64,
    container_id: u64,
    database_persistent_id: Option<String>,
    container_persistent_id: Option<String>,
}

fn optional_number(row: &Fields<'_>, tag: &[u8]) -> Result<Option<u64>, String> {
    field(row, tag)?.map(number).transpose()
}

fn persistent_id(row: &Fields<'_>) -> Result<Option<String>, String> {
    Ok(optional_number(row, b"mper")?.map(|id| format!("0x{id:016X}")))
}

#[derive(Serialize)]
struct PlaylistItem {
    track_id: u64,
    container_item_id: u64,
}

impl<'a> Client<'a> {
    fn login(credential: &'a Credential) -> Result<Self, String> {
        Self::connect(credential, false)
    }

    fn connect(credential: &'a Credential, fresh_pairing: bool) -> Result<Self, String> {
        let mut client = Self {
            credential,
            session: 0,
        };
        client.login_controller(fresh_pairing)?;
        Ok(client)
    }

    fn renew(&mut self) -> Result<(), String> {
        self.login_controller(false)
    }

    fn login_controller(&mut self, fresh_pairing: bool) -> Result<(), String> {
        // An accepted callback can precede the server making the new pairing
        // available to /login. Only retry that login, never a control request.
        let delays = [250, 500, 1000, 2000];
        let retries = if fresh_pairing {
            delays.as_slice()
        } else {
            &[]
        };
        self.login_with_retries("&hasFP=1", retries)
    }

    fn login_session(&mut self, options: &str) -> Result<(), String> {
        self.login_with_retries(options, &[])
    }

    fn login_with_retries(&mut self, options: &str, delays: &[u64]) -> Result<(), String> {
        let query = format!("pairing-guid=0x{}{options}", self.credential.pairing_guid);
        let mut response = self.http("/login", &query, "login")?;
        for &delay in delays {
            if response.0 != 503 {
                break;
            }
            std::thread::sleep(Duration::from_millis(delay));
            response = self.http("/login", &query, "login")?;
        }
        let (status, body) = response;
        if status != 200 {
            return Err(format!("DACP paired login returned HTTP {status}."));
        }
        let session = number(required(&container(&body, b"mlog")?, b"mlid")?)?;
        if session == 0 {
            return Err("iTunes returned an invalid session.".into());
        }
        self.session = session;
        Ok(())
    }

    fn library_read(&self, path: &str, options: &str) -> Result<Vec<u8>, String> {
        let query = format!("session-id={}{options}", self.session);
        let (status, body) = self.http(path, &query, "library read")?;
        if status != 200 {
            return Err(format!("DACP library read returned HTTP {status}."));
        }
        Ok(body)
    }

    fn playlists(&self) -> Result<Vec<Playlist>, String> {
        let databases = self.library_read("/databases", "")?;
        let databases = container(&databases, b"avdb")?;
        let mut playlists = Vec::new();
        for (tag, row) in fields(required(&databases, b"mlcl")?)? {
            if tag != b"mlit" {
                continue;
            }
            let database = fields(row)?;
            let database_id = number(required(&database, b"miid")?)?;
            let database_persistent_id = persistent_id(&database)?;
            let path = format!("/databases/{database_id}/containers");
            let response = self.library_read(
                &path,
                concat!(
                    "&type=music&meta=dmap.itemid,dmap.itemname,dmap.persistentid,dmap.itemcount,",
                    "daap.baseplaylist,com.apple.itunes.smart-playlist,com.apple.itunes.special-playlist",
                ),
            )?;
            let listing = container(&response, b"aply")?;
            for (tag, row) in fields(required(&listing, b"mlcl")?)? {
                if tag != b"mlit" {
                    continue;
                }
                let row = fields(row)?;
                let name = std::str::from_utf8(required(&row, b"minm")?)
                    .map_err(|_| "Invalid DACP playlist name.")?
                    .to_owned();
                playlists.push(Playlist {
                    name,
                    smart: optional_number(&row, b"aeSP")?.unwrap_or(0) != 0,
                    item_count: optional_number(&row, b"mimc")?,
                    base_playlist: optional_number(&row, b"abpl")?.unwrap_or(0) != 0,
                    special_playlist: optional_number(&row, b"aePS")?.filter(|id| *id != 0),
                    database_id,
                    container_id: number(required(&row, b"miid")?)?,
                    database_persistent_id: database_persistent_id.clone(),
                    container_persistent_id: persistent_id(&row)?,
                });
            }
        }
        Ok(playlists)
    }

    fn resolve_playlist(&self, name: &str) -> Result<Playlist, String> {
        let mut matches = self
            .playlists()?
            .into_iter()
            .filter(|playlist| playlist.name == name);
        let playlist = matches.next().ok_or("No matching DACP playlist.")?;
        if matches.next().is_some() {
            return Err("The DACP playlist name is ambiguous.".into());
        }
        Ok(playlist)
    }

    fn first_playlist_item(&self, playlist: &Playlist) -> Result<Option<PlaylistItem>, String> {
        let path = format!(
            "/databases/{}/containers/{}/items",
            playlist.database_id, playlist.container_id
        );
        let response = self.library_read(
            &path,
            "&type=music&index=0-0&meta=dmap.itemid,dmap.containeritemid",
        )?;
        let listing = container(&response, b"apso")?;
        fields(required(&listing, b"mlcl")?)?
            .into_iter()
            .find(|(tag, _)| *tag == b"mlit")
            .map(|(_, item)| {
                let item = fields(item)?;
                Ok(PlaylistItem {
                    track_id: number(required(&item, b"miid")?)?,
                    container_item_id: number(required(&item, b"mcti")?)?,
                })
            })
            .transpose()
    }

    fn play_playlist(&mut self, name: &str) -> Result<(), String> {
        let playlist = self.resolve_playlist(name)?;
        let database = playlist
            .database_persistent_id
            .as_deref()
            .ok_or("iTunes did not provide a persistent database ID.")?;
        let container_id = playlist
            .container_persistent_id
            .as_deref()
            .ok_or("iTunes did not provide a persistent playlist ID.")?;
        let first = self
            .first_playlist_item(&playlist)?
            .ok_or("The DACP playlist contains no playable music items.")?;
        // Classic iTunes requires literal quotes and colons in these specifiers.
        let parameters = format!(
            "&database-spec='dmap.persistentid:{database}'&container-spec='dmap.persistentid:{container_id}'&container-item-spec='dmap.containeritemid:0x{:X}'",
            first.container_item_id
        );
        self.control("playspec", &parameters, false)?;
        let unverified =
            "Playlist playback is unverified. Read the current player state before retrying.";
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let body = self.playback_status().map_err(|_| unverified)?;
            let status = container(&body, b"cmst").map_err(|_| unverified)?;
            let state = optional_number(&status, b"caps").map_err(|_| unverified)?;
            let identity = field(&status, b"canp").map_err(|_| unverified)?;
            if state == Some(4)
                && let Some(identity) = identity.filter(|identity| identity.len() == 16)
                && number(&identity[..4])? == playlist.database_id
                && matches!(number(&identity[4..8])?, id if id == 0 || id == playlist.container_id)
                && number(&identity[12..])? == first.track_id
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(unverified.into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn http(&self, path: &str, query: &str, label: &'static str) -> Result<(u16, Vec<u8>), String> {
        let _span = crate::speaker_timing::span(label);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        let uri = format!(
            "http://{}:{}{path}?{query}",
            self.credential.host, self.credential.port
        );
        let mut response = agent
            .get(uri)
            .header("User-Agent", "iTunesHA")
            .header("Connection", "close")
            .header("Client-DAAP-Version", "3.0")
            .header("Accept", "application/x-dmap-tagged")
            .header("Viewer-Only-Client", "1")
            .call()
            .map_err(|_| format!("DACP {label} could not complete the HTTP request."))?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        response
            .body_mut()
            .with_config()
            .limit(LIMIT as u64)
            .reader()
            .read_to_end(&mut body)
            .map_err(|_| format!("DACP {label} response was incomplete or oversized."))?;
        Ok((status, body))
    }

    fn close(self) {
        let _ = self.http("/logout", &format!("session-id={}", self.session), "logout");
    }

    fn control(
        &mut self,
        endpoint: &'static str,
        params: &str,
        read_only: bool,
    ) -> Result<Vec<u8>, String> {
        let path = format!("/ctrl-int/1/{endpoint}");
        let request = |client: &Self| {
            client.http(
                &path,
                &format!("session-id={}{}", client.session, params),
                endpoint,
            )
        };
        let result = (|| {
            let (mut status, mut body) = request(self)?;
            if read_only && matches!(status, 401 | 403) {
                self.renew()?;
                (status, body) = request(self)?;
            }
            if status != if read_only { 200 } else { 204 } {
                return Err(format!("DACP {endpoint} returned HTTP {status}."));
            }
            Ok(body)
        })();
        result.map_err(|error| {
            if read_only {
                error
            } else {
                format!(
                    "{error} Command outcome is unverified. Read the current state before retrying."
                )
            }
        })
    }

    fn speakers(&mut self) -> Result<SpeakerListing, String> {
        let body = self.control("getspeakers", "", true)?;
        let mut speakers = Snapshot::new();
        let mut ids = BTreeMap::new();
        let mut volumes = BTreeMap::new();
        let mut unique_ids = BTreeSet::new();
        for (tag, value) in container(&body, b"casp")? {
            if tag != b"mdcl" {
                continue;
            }
            let record = fields(value)?;
            let name = std::str::from_utf8(required(&record, b"minm")?)
                .map_err(|_| "Invalid DACP speaker name.")?;
            let id = number(required(&record, b"msma")?)?;
            if name.is_empty()
                || !unique_ids.insert(id)
                || ids.insert(name.to_owned(), id).is_some()
            {
                return Err("Ambiguous DACP speaker identifiers or names.".into());
            }
            let selected = match field(&record, b"caia")? {
                Some([]) => true,
                Some(value) => number(value)? != 0,
                None => false,
            };
            volumes.insert(
                name.to_owned(),
                field(&record, b"cmvo")?.and_then(|value| number(value).ok()),
            );
            speakers.insert(
                name.to_owned(),
                speaker::Speaker {
                    selected,
                    enabled: true,
                },
            );
        }
        if speakers.is_empty() {
            return Err("iTunes returned no DACP speakers.".into());
        }
        Ok(SpeakerListing {
            speakers,
            ids,
            volumes,
        })
    }

    fn speaker_operation(&mut self, operation: DesktopOperation) -> Result<Report, String> {
        let SpeakerListing {
            mut speakers, ids, ..
        } = self.speakers()?;
        let mut toggles = 0;
        match operation {
            DesktopOperation::List(active_only) => {
                if active_only {
                    speakers.retain(|_, speaker| speaker.selected);
                }
            }
            DesktopOperation::Change(mode, names) => {
                let original = speaker::active(&speakers);
                let target = speaker::selection_target(&speakers, mode, names)?;
                toggles = original.symmetric_difference(&target).count();
                if toggles > 0 {
                    let desired: BTreeSet<_> = target.iter().map(|name| ids[name]).collect();
                    let list = desired
                        .iter()
                        .map(|id| format!("0x{id:X}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    let _verification = crate::speaker_timing::span("selection_through_readback");
                    self.control("setspeakers", &format!("&speaker-id={list}"), false)?;
                    let deadline = Instant::now() + Duration::from_secs(3);
                    loop {
                        let SpeakerListing {
                            speakers: observed,
                            ids: current_ids,
                            ..
                        } = self
                            .speakers()
                            .map_err(|error| format!("Selection outcome is unverified. {error}"))?;
                        let active: BTreeSet<_> = speaker::active(&observed)
                            .iter()
                            .map(|name| current_ids[name])
                            .collect();
                        if active == desired && speaker::active(&observed) == target {
                            speakers = observed;
                            break;
                        }
                        if Instant::now() >= deadline {
                            return Err("Selection outcome is unverified. Read active speakers before retrying.".into());
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        }
        Ok(Report {
            speakers,
            toggles,
            warnings: Vec::new(),
        })
    }

    fn property_number(&mut self, property: &str, tag: &[u8]) -> Result<u64, String> {
        let body = self.control("getproperty", &format!("&properties={property}"), true)?;
        number(required(&container(&body, b"cmgt")?, tag)?)
    }

    fn volume_snapshot(&mut self) -> Result<(), String> {
        let master = self.property_number("dmcp.volume", b"cmvo")?;
        let listing = self.speakers()?;
        println!(
            "{}",
            serde_json::json!({
                "master_reported": master,
                "outputs_reported": listing.volumes,
                "active": speaker::active(&listing.speakers),
            })
        );
        Ok(())
    }

    fn toggle_shuffle(&mut self) -> Result<(), String> {
        let value = self.property_number("dacp.shufflestate", b"cash")?;
        let target = match value {
            0 => 1,
            1 => 0,
            _ => return Err("DACP reported a shuffle mode outside the two-state toggle.".into()),
        };
        self.control(
            "setproperty",
            &format!("&dacp.shufflestate={target}"),
            false,
        )?;
        if self.property_number("dacp.shufflestate", b"cash").ok() != Some(target) {
            return Err("DACP shuffle outcome is unverified. Read shuffle before retrying.".into());
        }
        Ok(())
    }

    fn playback_status(&mut self) -> Result<Vec<u8>, String> {
        self.control("playstatusupdate", "&revision-number=0", true)
    }

    fn player_state(&mut self) -> Result<u64, String> {
        let body = self.playback_status()?;
        number(required(&container(&body, b"cmst")?, b"caps")?)
    }

    fn pause_if_playing(&mut self) -> Result<(), String> {
        match self.player_state()? {
            2 | 3 => return Ok(()),
            4 => self.control("pause", "", false)?,
            _ => return Err("Cannot pause an unknown or transitional playback state.".into()),
        };
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match self.player_state() {
                Ok(2 | 3) => return Ok(()),
                Ok(4) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => {
                    return Err(
                        "DACP pause outcome is unverified. Read playback state before retrying."
                            .into(),
                    );
                }
            }
        }
    }

    fn playback_snapshot(&mut self) -> Result<(), String> {
        let body = self.playback_status()?;
        let items = container(&body, b"cmst")?;
        let optional_number = |tag: &[u8]| field(&items, tag)?.map(number).transpose();
        let track = field(&items, b"cann")?
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| "Invalid DACP track name.")?;
        println!(
            "{}",
            serde_json::json!({
                "player_state": number(required(&items, b"caps")?)?,
                "track": track,
                "shuffle_reported": optional_number(b"cash")?,
                "remaining_ms": optional_number(b"cant")?,
                "duration_ms": optional_number(b"cast")?,
            })
        );
        Ok(())
    }

    fn transport(&mut self, action: Transport) -> Result<(), String> {
        let endpoint = match action {
            Transport::Play => "play",
            Transport::TogglePlayback => match self.player_state()? {
                4 => "pause",
                2 | 3 => "play",
                _ => {
                    return Err("Cannot toggle an unknown or transitional playback state.".into());
                }
            },
            Transport::Next => "nextitem",
            Transport::Previous => "previtem",
            Transport::ToggleShuffle => return self.toggle_shuffle(),
        };
        self.control(endpoint, "", false).map(|_| ())
    }
}

fn with_client<T>(
    directory: &Path,
    operation: impl FnOnce(&mut Client<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let credential = Credential::load(directory)?;
    let mut client = Client::login(&credential)?;
    let result = operation(&mut client);
    client.close();
    result
}

pub fn run_speaker(request: speaker::Request) -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    speaker::run_with(request, &directory, |operation| {
        with_client(&directory, |client| client.speaker_operation(operation))
    })
}

pub fn run_transport(action: Transport) -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    with_client(&directory, |client| client.transport(action))
}

pub fn run_volume_snapshot() -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    with_client(&directory, |client| client.volume_snapshot())
}

pub fn run_playback_snapshot() -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    with_client(&directory, |client| client.playback_snapshot())
}

pub fn run_pause_if_playing() -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    with_client(&directory, |client| client.pause_if_playing())
}

fn with_library_client<T>(
    operation: impl FnOnce(&mut Client<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let directory = profile()?;
    let _lock = lock(&directory)?;
    let credential = Credential::load(&directory)?;
    let mut client = Client {
        credential: &credential,
        session: 0,
    };
    client.login_session("")?;
    let result = operation(&mut client);
    client.close();
    result
}

pub fn run_playlist_listing(name: Option<&str>) -> Result<(), String> {
    with_library_client(|client| {
        let json = match name {
            Some(name) => {
                let playlist = client.resolve_playlist(name)?;
                serde_json::to_string(&client.first_playlist_item(&playlist)?)
            }
            None => serde_json::to_string(&client.playlists()?),
        }
        .map_err(|_| "Cannot serialise DACP playlist information.")?;
        println!("{json}");
        Ok(())
    })
}

pub fn run_playlist(name: &str) -> Result<(), String> {
    with_library_client(|client| client.play_playlist(name))
}

pub fn check_playlist(name: &str) -> Result<(), String> {
    with_library_client(|client| client.resolve_playlist(name))?;
    println!("Playlist found: {name:?}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn fake_itunes(responses: Vec<(u16, &[u8])>, run: impl FnOnce(&Credential)) -> Vec<String> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let responses: Vec<_> = responses
            .into_iter()
            .map(|(status, body)| (status, body.to_vec()))
            .collect();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(5);
            for (status, body) in responses {
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error)
                            if error.kind() == std::io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("mock accept: {error}"),
                    }
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                stream.set_nonblocking(false).unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                requests.push(line);
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                        break;
                    }
                }
                if status != 0 {
                    write!(
                        stream,
                        "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .unwrap();
                    stream.write_all(&body).unwrap();
                }
            }
            requests
        });
        let credential = Credential {
            host: "127.0.0.1".into(),
            port,
            pairing_guid: "0000000000000001".into(),
        };
        run(&credential);
        server.join().unwrap()
    }

    const LOGIN: &[u8] = b"mlog\0\0\0\x0cmlid\0\0\0\x04\0\0\0\x01";

    #[test]
    fn guarded_pause_writes_once_when_playing_and_skips_when_paused() {
        const PLAYING: &[u8] = b"cmst\0\0\0\x09caps\0\0\0\x01\x04";
        const PAUSED: &[u8] = b"cmst\0\0\0\x09caps\0\0\0\x01\x03";
        let requests = fake_itunes(
            vec![
                (200, LOGIN),
                (200, PLAYING),
                (204, b""),
                (200, PAUSED),
                (200, PAUSED),
                (204, b""),
            ],
            |credential| {
                let mut client = Client::login(credential).unwrap();
                client.pause_if_playing().unwrap();
                client.pause_if_playing().unwrap();
                client.close();
            },
        );
        assert_eq!(requests.iter().filter(|r| r.contains("/pause?")).count(), 1);
        assert!(requests[2].starts_with("GET /ctrl-int/1/pause?"));
    }

    #[test]
    fn fresh_pairing_retries_the_same_login_after_http_503() {
        let requests = fake_itunes(vec![(503, b""), (200, LOGIN), (204, b"")], |credential| {
            Client::connect(credential, true).unwrap().close()
        });
        assert_eq!(requests[0], requests[1]);
        assert!(requests[0].starts_with("GET /login?"));
        assert!(requests[2].starts_with("GET /logout?"));

        let requests = fake_itunes(vec![(503, b"")], |credential| {
            assert_eq!(
                Client::login(credential).err().unwrap(),
                "DACP paired login returned HTTP 503."
            );
        });
        assert_eq!(requests.len(), 1);
    }

    #[test]
    fn library_reads_use_guid_only_session_and_distinct_item_ids() {
        const DATABASES: &[u8] =
            b"avdb\0\0\0\x1cmlcl\0\0\0\x14mlit\0\0\0\x0cmiid\0\0\0\x04\0\0\0\x03";
        const PLAYLISTS: &[u8] = b"aply\0\0\0Nmlcl\0\0\0Fmlit\0\0\0>miid\0\0\0\x04\0\0\0\x08minm\0\0\0\x03MixaeSP\0\0\0\x01\x01mimc\0\0\0\x04\0\0\0\x09abpl\0\0\0\x01\0aePS\0\0\0\x01\x02";
        const ITEM: &[u8] = b"apso\0\0\0\x28mlcl\0\0\0\x20mlit\0\0\0\x18miid\0\0\0\x04\0\0\0\x0bmcti\0\0\0\x04\0\0\0\x0d";
        let requests = fake_itunes(
            vec![
                (200, LOGIN),
                (200, DATABASES),
                (200, PLAYLISTS),
                (200, DATABASES),
                (200, PLAYLISTS),
                (200, ITEM),
                (204, b""),
            ],
            |credential| {
                let mut client = Client {
                    credential,
                    session: 0,
                };
                client.login_session("").unwrap();
                let playlists = client.playlists().unwrap();
                let playlist = &playlists[0];
                assert_eq!(playlist.item_count, Some(9));
                assert!(playlist.smart);
                assert!(!playlist.base_playlist);
                assert_eq!(playlist.special_playlist, Some(2));
                let playlist = client.resolve_playlist("Mix").unwrap();
                let item = client.first_playlist_item(&playlist).unwrap().unwrap();
                assert_eq!(item.track_id, 11);
                assert_eq!(item.container_item_id, 13);
                client.close();
            },
        );
        assert!(requests[0].starts_with("GET /login?pairing-guid="));
        assert!(!requests[0].contains("hasFP"));
        assert!(requests[1].starts_with("GET /databases?session-id=1 "));
        assert!(requests[2].starts_with("GET /databases/3/containers?session-id=1&"));
        assert!(requests[2].contains("dmap.itemcount"));
        assert!(requests[5].starts_with("GET /databases/3/containers/8/items?session-id=1&"));
    }

    #[test]
    fn candidate_navigation_and_shuffle_use_expected_requests() {
        const OFF: &[u8] = b"cmgt\0\0\0\x09cash\0\0\0\x01\0";
        const ON: &[u8] = b"cmgt\0\0\0\x09cash\0\0\0\x01\x01";
        let requests = fake_itunes(
            vec![
                (200, LOGIN),
                (204, b""),
                (204, b""),
                (200, OFF),
                (204, b""),
                (200, ON),
                (204, b""),
            ],
            |credential| {
                let mut client = Client::login(credential).unwrap();
                client.transport(Transport::Next).unwrap();
                client.transport(Transport::Previous).unwrap();
                client.transport(Transport::ToggleShuffle).unwrap();
                client.close();
            },
        );
        assert!(requests[1].starts_with("GET /ctrl-int/1/nextitem?"));
        assert!(requests[2].starts_with("GET /ctrl-int/1/previtem?"));
        assert!(requests[3].contains("&properties=dacp.shufflestate "));
        assert!(requests[4].contains("&dacp.shufflestate=1 "));
        assert!(requests[5].contains("&properties=dacp.shufflestate "));
    }

    #[test]
    fn named_playlist_submits_literal_playspec_and_verifies_playing_track() {
        fn tag(key: &[u8; 4], value: &[u8]) -> Vec<u8> {
            [key.as_slice(), &(value.len() as u32).to_be_bytes(), value].concat()
        }
        let listing =
            |root, fields: &[Vec<u8>]| tag(root, &tag(b"mlcl", &tag(b"mlit", &fields.concat())));
        let database = listing(b"avdb", &[tag(b"miid", &[3]), tag(b"mper", &[21])]);
        let playlist = listing(
            b"aply",
            &[
                tag(b"miid", &[8]),
                tag(b"mper", &[22]),
                tag(b"minm", b"Mix"),
            ],
        );
        let item = listing(b"apso", &[tag(b"miid", &[11]), tag(b"mcti", &[13])]);
        let identity = [3_u32, 0, 0, 11].map(u32::to_be_bytes).concat();
        let playing = tag(
            b"cmst",
            &[tag(b"caps", &[4]), tag(b"canp", &identity)].concat(),
        );
        let requests = fake_itunes(
            vec![
                (200, LOGIN),
                (200, &database),
                (200, &playlist),
                (200, &item),
                (204, b""),
                (200, &playing),
                (204, b""),
            ],
            |credential| {
                let mut client = Client {
                    credential,
                    session: 0,
                };
                client.login_session("").unwrap();
                client.play_playlist("Mix").unwrap();
                client.close();
            },
        );
        assert_eq!(
            requests[4].trim_end(),
            "GET /ctrl-int/1/playspec?session-id=1&database-spec='dmap.persistentid:0x0000000000000015'&container-spec='dmap.persistentid:0x0000000000000016'&container-item-spec='dmap.containeritemid:0xD' HTTP/1.1",
        );
        assert!(requests[5].starts_with("GET /ctrl-int/1/playstatusupdate?"));
        assert!(requests[6].starts_with("GET /logout?"));
    }

    #[test]
    fn read_renews_session_once_and_uncertain_write_is_not_replayed() {
        let requests = fake_itunes(
            vec![
                (200, LOGIN),
                (403, b""),
                (200, LOGIN),
                (200, b"read"),
                (0, b""),
                (204, b""),
            ],
            |credential| {
                let mut client = Client::login(credential).unwrap();
                assert_eq!(client.control("getspeakers", "", true).unwrap(), b"read");
                let error = client.transport(Transport::Next).unwrap_err();
                assert!(error.contains("outcome is unverified"));
                client.close();
            },
        );
        for (request, expected) in requests.iter().zip([
            "/login?",
            "/ctrl-int/1/getspeakers?",
            "/login?",
            "/ctrl-int/1/getspeakers?",
            "/ctrl-int/1/nextitem?",
            "/logout?",
        ]) {
            assert!(request.starts_with(&format!("GET {expected}")));
        }
    }

    #[test]
    fn malformed_dmap_is_rejected() {
        assert!(fields(b"a").is_err());
        assert!(fields(b"mlid\0\0\0\x04\0").is_err());
        let duplicate = fields(b"mlid\0\0\0\x01\x01mlid\0\0\0\x01\x02").unwrap();
        assert!(required(&duplicate, b"mlid").is_err());
        assert!(number(&[0; 3]).is_err());
    }

    #[test]
    fn hostname_config_cannot_inject_http_components() {
        for invalid in [
            "",
            "127.0.0.1",
            "music:3689",
            "music/path",
            "user@music",
            "music\n",
        ] {
            assert!(!valid_host(invalid));
        }
        for valid in ["music-pc", "music-pc.local", "music-pc.local."] {
            assert!(valid_host(valid));
        }
    }
}
