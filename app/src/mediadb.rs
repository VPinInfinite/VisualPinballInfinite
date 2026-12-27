//! VPinMediaDB, a collection of front-end media made for the games VPS lists, kept on GitHub:
//! wheels, backglasses, playfield pictures and videos, score displays and their videos, flyers and
//! music, listed in one index, `vpinmdb.json`, by VPS's game IDs, each file with its MD5. The index
//! is fetched into the data folder's `VPinMediaDB` once a day (`refresh`); a game's files are
//! fetched there, a folder each, as the user asks (`get`), each checked by its MD5 before it's
//! kept. Nothing of it ships with the app (it states no licence, as VPS's list doesn't): it's
//! fetched on the user's PC for their own front end.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use md5::{Digest, Md5};

const INDEX_URL: &str = "https://raw.githubusercontent.com/superhac/vpinmediadb/main/vpinmdb.json";

/// The media it holds that the app shows: the app's kind (as the library's media kinds and the
/// table's music, `audio`, name them), its key in the index — under the `1k` pictures where
/// `in_1k` — and the file it's kept as.
pub const KINDS: [(&str, &str, bool, &str); 8] = [
    ("wheel", "wheel", false, "wheel.png"),
    ("backglass", "bg", true, "bg.png"),
    ("playfield", "table", true, "table.png"),
    ("playfield-video", "table_video", true, "table.mp4"),
    ("dmd", "dmd", true, "dmd.png"),
    ("dmd-video", "dmd_video", true, "dmd.mp4"),
    ("gameinfo", "flyer", false, "flyer.png"),
    ("audio", "audio", false, "audio.mp3"),
];

/// One file of a game's: where it's fetched from, and its MD5 where the index gives one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub url: String,
    pub md5: Option<String>,
}

/// The index read: each game's files, by the app's kind.
#[derive(Debug, Default)]
pub struct Index {
    games: HashMap<String, HashMap<&'static str, Entry>>,
}

impl Index {
    pub fn from_json(text: &str) -> Result<Index, String> {
        let all: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).map_err(|e| format!("VPinMediaDB's list doesn't read: {e}"))?;
        let mut games = HashMap::new();
        for (game, files) in all {
            let mut kinds = HashMap::new();
            for (kind, key, in_1k, _) in KINDS {
                let block = if in_1k { files.get("1k") } else { Some(&files) };
                let Some(url) = block.and_then(|b| b.get(key)).and_then(|u| u.as_str()) else { continue };
                // only its own repository's files on GitHub, fetched over https
                if !own_address(url) {
                    continue;
                }
                // and only those it gives an MD5 of, which each is checked by
                let Some(md5) = block.and_then(|b| b.get(format!("{key}_md5"))).and_then(|m| m.as_str()).map(|m| m.trim().to_ascii_lowercase()).filter(|m| m.len() == 32 && m.chars().all(|c| c.is_ascii_hexdigit())) else {
                    continue;
                };
                kinds.insert(kind, Entry { url: url.to_string(), md5: Some(md5) });
            }
            if !kinds.is_empty() {
                games.insert(game, kinds);
            }
        }
        Ok(Index { games })
    }

    /// The kinds it has for a game, in `KINDS`' order.
    pub fn kinds_of(&self, game: &str) -> Vec<&'static str> {
        let Some(kinds) = self.games.get(game) else { return Vec::new() };
        KINDS.iter().map(|(k, ..)| *k).filter(|k| kinds.contains_key(k)).collect()
    }

    pub fn entry(&self, game: &str, kind: &str) -> Option<&Entry> {
        self.games.get(game)?.get(kind)
    }
}

/// Whether an address is one of VPinMediaDB's own files on GitHub: under its repository, and plain —
/// letters, digits and `-_./` alone, no `.` or `..` part (which a fetch would follow out of it), no
/// escapes or query.
fn own_address(url: &str) -> bool {
    let Some(rest) = ["https://github.com/superhac/vpinmediadb/", "https://raw.githubusercontent.com/superhac/vpinmediadb/"].iter().find_map(|base| url.strip_prefix(base)) else {
        return false;
    };
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)) && rest.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// curl's options for VPinMediaDB's files: https alone, redirects too.
const OVER_HTTPS: [&str; 4] = ["--proto", "=https", "--proto-redir", "=https"];

static INDEX: Mutex<Option<Arc<Index>>> = Mutex::new(None);
/// One fetch at a time, of the list or of a game's files: two writing one file would spoil it.
static FETCHING: Mutex<()> = Mutex::new(());

/// The data folder's `VPinMediaDB`, where its list and each game's files are kept.
fn home() -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("VPinMediaDB"))
}

/// A game's folder of fetched files (its VPS ID kept to letters, digits, `-` and `_`).
fn folder(game: &str) -> Option<PathBuf> {
    (!game.is_empty() && game.len() <= 64 && game.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then(|| home().map(|h| h.join(game))).flatten()
}

/// The index as read last, read from the data folder the first time it's asked for.
pub fn index() -> Option<Arc<Index>> {
    let mut held = INDEX.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_none() {
        let text = std::fs::read_to_string(home()?.join("vpinmdb.json")).ok()?;
        *held = Index::from_json(&text).ok().map(Arc::new);
    }
    held.clone()
}

/// The index fetched afresh where it's missing or a day old (a copy beside it first, kept only
/// once it reads); whether a new one was read.
pub fn refresh() -> bool {
    let _one = FETCHING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(dir) = home() else { return false };
    let path = dir.join("vpinmdb.json");
    if path.is_file() && !::library::vps::is_stale(&path) {
        return false;
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let part = dir.join("vpinmdb.json.part");
    let fetched = ::library::vps::curl()
        .args(OVER_HTTPS)
        .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "120", "--output"])
        .arg(&part)
        .arg(INDEX_URL)
        .status()
        .is_ok_and(|s| s.success());
    let read = fetched.then(|| std::fs::read_to_string(&part).ok()).flatten().and_then(|t| Index::from_json(&t).ok());
    match read {
        Some(index) if std::fs::rename(&part, &path).is_ok() => {
            *INDEX.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(index));
            true
        }
        _ => {
            let _ = std::fs::remove_file(&part);
            if !fetched {
                eprintln!("VPinMediaDB's list couldn't be fetched");
            }
            false
        }
    }
}

/// The kinds VPinMediaDB has for a game.
pub fn kinds_for(game: &str) -> Vec<&'static str> {
    index().map(|i| i.kinds_of(game)).unwrap_or_default()
}

/// A game's file of this name fetched here, where it's one of `KINDS`' files and there.
pub fn file(game: &str, name: &str) -> Option<PathBuf> {
    KINDS.iter().find(|(.., file)| *file == name)?;
    let path = folder(game)?.join(name);
    path.is_file().then_some(path)
}

/// A game's file of a kind fetched here, where it is.
pub fn fetched(game: &str, kind: &str) -> Option<PathBuf> {
    let (.., name) = KINDS.iter().find(|(k, ..)| *k == kind)?;
    file(game, name)
}

/// What names a kind's file fetched here for the user's choice of its kind (`MediaView::pick`); none
/// for the table's music, which is no picture or video.
pub fn pick_of(kind: &str) -> Option<String> {
    KINDS.iter().find(|(k, ..)| *k == kind && *k != "audio").map(|(.., name)| format!("mdb:{name}"))
}

/// A kind in words, lower case: the table's music, else as the library names its media.
fn said(kind: &str) -> String {
    if kind == "audio" { "music".into() } else { crate::library::kind_label(kind).to_lowercase() }
}

/// A file's MD5, in lower-case hex.
fn md5_of(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Md5::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// What fetching a game's files came to: the kinds now here, and what went wrong, in words.
#[derive(Debug, Default)]
pub struct Got {
    pub kinds: Vec<&'static str>,
    pub problems: Vec<String>,
}

/// A game's files of these kinds fetched from VPinMediaDB into its folder, each checked by its MD5
/// before it's kept (one there already, as the index has it, kept as it is).
pub fn get(game: &str, kinds: &[String]) -> Got {
    let _one = FETCHING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut got = Got::default();
    let Some(index) = index() else {
        got.problems.push("VPinMediaDB's list isn't here yet: it's fetched as the library is read, with the Internet.".into());
        return got;
    };
    let Some(dir) = folder(game) else { return got };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        got.problems.push(format!("{}: {e}", dir.display()));
        return got;
    }
    for (kind, .., name) in KINDS.iter().filter(|(k, ..)| kinds.iter().any(|w| w == k)) {
        let Some(entry) = index.entry(game, kind) else { continue };
        let path = dir.join(name);
        if path.is_file() && entry.md5.as_deref().is_none_or(|m| md5_of(&path).as_deref() == Some(m)) {
            got.kinds.push(kind);
            continue;
        }
        let part = dir.join(format!("{name}.part"));
        let status = ::library::vps::curl()
            .args(OVER_HTTPS)
            .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "600", "--output"])
            .arg(&part)
            .arg(&entry.url)
            .status();
        if !status.as_ref().is_ok_and(|s| s.success()) {
            let _ = std::fs::remove_file(&part);
            got.problems.push(format!("its {} couldn't be fetched", said(kind)));
            continue;
        }
        if let Some(want) = &entry.md5
            && md5_of(&part).as_deref() != Some(want.as_str())
        {
            let _ = std::fs::remove_file(&part);
            got.problems.push(format!("its {} came different from what VPinMediaDB lists, so it wasn't kept", said(kind)));
            continue;
        }
        let _ = std::fs::remove_file(&path);
        match std::fs::rename(&part, &path) {
            Ok(()) => got.kinds.push(kind),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                got.problems.push(format!("{}: {e}", path.display()));
            }
        }
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_list_read_kind_by_kind() {
        let index = Index::from_json(
            r#"{"0-GeiE03": {"1k": {"bg": "https://github.com/superhac/vpinmediadb/raw/refs/heads/main/0-GeiE03/1k/bg.png", "bg_md5": "79A072394A240C1E65CBB4031743105E",
                   "table_video": "https://github.com/superhac/vpinmediadb/raw/refs/heads/main/0-GeiE03/1k/table.mp4"},
                 "4k": {"table": "https://github.com/superhac/vpinmediadb/raw/refs/heads/main/0-GeiE03/4k/table.png"},
                 "wheel": "https://github.com/superhac/vpinmediadb/raw/refs/heads/main/0-GeiE03/wheel.png", "wheel_md5": "not a checksum",
                 "flyer": "https://example.org/elsewhere.png", "version": "ada009d7"},
                "empty": {"version": "x"}}"#,
        )
        .unwrap();
        assert_eq!(index.kinds_of("0-GeiE03"), ["backglass"]);
        assert_eq!(index.entry("0-GeiE03", "backglass").and_then(|e| e.md5.as_deref()), Some("79a072394a240c1e65cbb4031743105e"));
        // a file with no checksum, or one that isn't, left out, as one anywhere but its GitHub
        assert!(index.entry("0-GeiE03", "wheel").is_none());
        assert!(index.entry("0-GeiE03", "playfield-video").is_none());
        assert!(index.entry("0-GeiE03", "gameinfo").is_none());
        assert!(index.kinds_of("empty").is_empty());
        assert!(index.kinds_of("nowhere").is_empty());
    }

    #[test]
    fn only_its_own_files_fetched() {
        assert!(own_address("https://github.com/superhac/vpinmediadb/raw/refs/heads/main/0-GeiE03/1k/bg.png"));
        assert!(own_address("https://raw.githubusercontent.com/superhac/vpinmediadb/main/vpinmdb.json"));
        // a part climbing out of it, an escape or a query, another repository, plain http
        assert!(!own_address("https://github.com/superhac/vpinmediadb/../../other/repo/raw/main/x.png"));
        assert!(!own_address("https://github.com/superhac/vpinmediadb/raw/main/./x.png"));
        assert!(!own_address("https://github.com/superhac/vpinmediadb/raw/main/%2e%2e/x.png"));
        assert!(!own_address("https://github.com/superhac/vpinmediadb/raw/main/x.png?y=1"));
        assert!(!own_address("https://github.com/superhac/vpinmediadb2/raw/main/x.png"));
        assert!(!own_address("http://github.com/superhac/vpinmediadb/raw/main/x.png"));
        assert!(!own_address("https://github.com/superhac/vpinmediadb/"));
    }

    #[test]
    fn a_files_md5_as_its_list_writes_it() {
        let dir = std::env::temp_dir().join(format!("vpi-mediadb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.txt");
        std::fs::write(&path, b"The quick brown fox jumps over the lazy dog").unwrap();
        let sum = md5_of(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(sum.as_deref(), Some("9e107d9d372bb6826bd81d3542a419d6"));
    }

    #[test]
    fn a_games_folder_named_by_its_id_alone() {
        assert!(folder("0-GeiE03").is_some_and(|f| f.ends_with("0-GeiE03")));
        assert!(folder("..").is_none());
        assert!(folder("a/b").is_none());
        assert!(folder("").is_none());
        assert!(file("0-GeiE03", "../secret.txt").is_none());
    }
}
