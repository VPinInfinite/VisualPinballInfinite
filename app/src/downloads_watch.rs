//! The player's own Downloads folder watched for what tables need, got in their own browser — a
//! table, a backglass, a PinUP pack, an AltSound pack, a coloring, a VPU patch, or a ROM set VPS
//! lists — offered under "to import" beside what the app's own browser downloaded. Only what came
//! since the watch began (two days before its first look), each file looked into once and the
//! verdict kept (`Library\downloads-seen.json`); one imported or put aside isn't offered again, and
//! the file itself stays where it is. Off where the player says (`prefs.watchDownloads`).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ::library::analysis::Kind;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::library::Shared;
use crate::web_view::Waiting;

/// How often the folder is looked at while the app runs, in seconds.
const EVERY: u64 = 15;
/// How long after the app starts it's first looked at, in seconds: the library read first.
const FIRST_LOOK: u64 = 5;
/// How far back the first look goes, in ms.
const FIRST_LOOK_BACK: i64 = 2 * 24 * 3600 * 1000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Seen {
    /// Files older than this, in ms since 1970, are never offered.
    since: i64,
    /// Each file looked into, by name.
    files: BTreeMap<String, Look>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Look {
    size: u64,
    at: i64,
    /// For a table.
    pinball: bool,
    /// Imported or put aside: not offered again.
    #[serde(default)]
    done: bool,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn seen_file() -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("Library").join("downloads-seen.json"))
}

/// What's kept, read once.
fn with_seen<R>(f: impl FnOnce(&mut Seen) -> R) -> R {
    let mut guard = SEEN.lock().unwrap();
    let seen = guard.get_or_insert_with(|| seen_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    let before = seen.clone();
    let out = f(seen);
    if *seen != before
        && let Some(path) = seen_file()
    {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(text) = serde_json::to_vec_pretty(&*seen) {
            let _ = std::fs::write(path, text);
        }
    }
    out
}

/// The folder watched: the player's own Downloads; another where `VPI_DOWNLOADS` names one, and
/// none in the test mode's runs given a waiting folder of their own (`VPI_INBOX`).
fn folder(app: &AppHandle) -> Option<PathBuf> {
    if let Some(f) = std::env::var_os("VPI_DOWNLOADS") {
        return Some(PathBuf::from(f));
    }
    if std::env::var_os("VPI_INBOX").is_some() {
        return None;
    }
    app.path().download_dir().ok()
}

/// Whether the player has it on (on unless they turned it off).
fn on(app: &AppHandle) -> bool {
    app.state::<Shared>().0.lock().unwrap().user.prefs.get("watchDownloads").and_then(serde_json::Value::as_bool).unwrap_or(true)
}

/// The ROM sets VPS lists, by name in lower case: a zip of one is a ROM set a table needs.
fn rom_names(app: &AppHandle) -> HashSet<String> {
    let db = app.state::<Shared>().0.lock().unwrap().db.clone();
    db.map(|db| db.games.iter().flat_map(|g| g.rom_files.iter().filter_map(|a| a.version.as_deref().map(str::to_lowercase))).collect()).unwrap_or_default()
}

/// A browser's own file for a download under way, or a file it's still writing beside one.
fn under_way(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if [".crdownload", ".part", ".partial", ".tmp", ".download"].iter().any(|x| name.ends_with(x)) || name == "desktop.ini" {
        return true;
    }
    // Firefox's empty file of the name, beside the `.part` it writes into
    [".part", ".crdownload"].iter().any(|x| path.with_file_name(format!("{}{x}", path.file_name().unwrap_or_default().to_string_lossy())).exists())
}

/// Whether a file got is for a table: one of its own kinds, or an archive holding one (or a ROM
/// set VPS lists, `roms`).
fn for_a_table(path: &Path, roms: &HashSet<String>) -> bool {
    let ext = path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "vpx" | "fpt" | "directb2s" | "crz" | "cromc" | "pac" | "vni" => true,
        "zip" | "rar" | "7z" => {
            let Ok(listing) = ::library::archive::list(path) else { return false };
            let contents = ::library::analysis::analyse(&listing);
            let own = contents.files.iter().any(|(_, k)| matches!(k, Kind::Table | Kind::FuturePinball | Kind::Backglass | Kind::PupPack | Kind::AltSound | Kind::Colouring(_) | Kind::Patch));
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
            own || (ext == "zip" && roms.contains(&stem) && (contents.rom_set.is_some() || contents.files.iter().any(|(_, k)| *k == Kind::Rom)))
        }
        _ => false,
    }
}

/// When a file was last written, in ms since 1970.
fn written(meta: &std::fs::Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The files offered from the player's Downloads folder, each looked into once: by the watch's own
/// thread (`look_into`), as an archive can take a while to read; else only those looked into
/// already, for the screens' own asking, which mustn't wait on it.
pub fn offered(app: &AppHandle, look_into: bool) -> Vec<Waiting> {
    let Some(dir) = folder(app).filter(|_| on(app)) else { return Vec::new() };
    let Ok(read) = std::fs::read_dir(&dir) else { return Vec::new() };
    let since = with_seen(|s| {
        if s.since == 0 {
            s.since = now_ms() - FIRST_LOOK_BACK;
        }
        s.since
    });
    let candidates: Vec<(PathBuf, String, u64, i64)> = read
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let at = written(&meta);
            (at >= since && meta.len() > 0 && !under_way(&e.path())).then(|| (e.path(), e.file_name().to_string_lossy().into_owned(), meta.len(), at))
        })
        .collect();
    let mut roms: Option<HashSet<String>> = None;
    let mut out = Vec::new();
    for (path, name, size, at) in candidates {
        let known = with_seen(|s| s.files.get(&name).filter(|l| l.size == size && l.at == at).cloned());
        let look = match known {
            Some(l) => l,
            None if !look_into => continue,
            None => {
                let roms = roms.get_or_insert_with(|| rom_names(app));
                let l = Look { size, at, pinball: for_a_table(&path, roms), done: false };
                with_seen(|s| s.files.insert(name.clone(), l.clone()));
                l
            }
        };
        if look.pinball && !look.done {
            out.push(Waiting { name, path: path.to_string_lossy().into_owned(), size, at, downloading: false, game: None, theirs: true });
        }
    }
    // those gone from the folder forgotten
    let names: HashSet<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    with_seen(|s| s.files.retain(|n, _| names.contains(n)));
    out
}

/// A file of the player's Downloads folder imported or put aside: not offered again — one not
/// looked into yet too, where `unseen` (a file dragged onto the app before the watch's next look).
/// Whether it was one offered.
fn set_done(app: &AppHandle, path: &Path, unseen: bool) -> bool {
    let Some(dir) = folder(app) else { return false };
    if path.parent() != Some(dir.as_path()) {
        return false;
    }
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false };
    let meta = std::fs::metadata(path).ok();
    with_seen(|s| match s.files.get_mut(&name) {
        Some(l) if !l.done => {
            l.done = true;
            true
        }
        None if unseen => match &meta {
            Some(m) => {
                s.files.insert(name.clone(), Look { size: m.len(), at: written(m), pinball: true, done: true });
                true
            }
            None => false,
        },
        _ => false,
    })
}

/// A download the drop window added that came from the player's Downloads folder: not offered
/// again, the file left where it is, the screens told.
pub fn imported(app: &AppHandle, source: &Path) {
    if set_done(app, source, true) {
        let _ = app.emit("inbox", crate::web_view::list(app).unwrap_or_default());
    }
}

/// One offered file put aside, not offered again; the file stays in the Downloads folder.
#[tauri::command]
pub fn downloads_set_aside(app: AppHandle, path: String) -> Result<Vec<Waiting>, String> {
    if !set_done(&app, Path::new(&path), false) {
        return Err("That file isn't offered from your Downloads folder.".into());
    }
    let now = crate::web_view::list(&app)?;
    let _ = app.emit("inbox", now.clone());
    Ok(now)
}

/// The folder looked at every few seconds while the app runs — new files looked into here, on a
/// thread of its own — the screens told when what's offered changes, from what they were first
/// given (the files looked into before).
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Vec<String> = offered(&app, false).into_iter().map(|w| w.path).collect();
        std::thread::sleep(std::time::Duration::from_secs(FIRST_LOOK));
        loop {
            let now: Vec<String> = offered(&app, true).into_iter().map(|w| w.path).collect();
            if now != last {
                let _ = app.emit("inbox", crate::web_view::list(&app).unwrap_or_default());
            }
            last = now;
            std::thread::sleep(std::time::Duration::from_secs(EVERY));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browsers_file_under_way_left_alone() {
        let dir = std::env::temp_dir().join(format!("vpi-downloads-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["Table.zip.crdownload", "Pack.rar", "Pack.rar.part", "Done.vpx"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert!(under_way(&dir.join("Table.zip.crdownload")));
        // Firefox's file of the name, still being written beside its .part
        assert!(under_way(&dir.join("Pack.rar")));
        assert!(!under_way(&dir.join("Done.vpx")));
        let roms = HashSet::new();
        assert!(for_a_table(&dir.join("Done.vpx"), &roms));
        assert!(!for_a_table(&dir.join("Pack.rar.part"), &roms));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_archive_for_a_table_told_from_others() {
        let dir = std::env::temp_dir().join(format!("vpi-downloads-zips-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zip = |name: &str, files: &[&str]| {
            let path = dir.join(name);
            let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for f in files {
                w.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
                std::io::Write::write_all(&mut w, b"data").unwrap();
            }
            w.finish().unwrap();
            path
        };
        let roms: HashSet<String> = ["afm_113b".to_string()].into();
        assert!(for_a_table(&zip("Attack from Mars.zip", &["Attack from Mars.vpx", "readme.txt"]), &roms));
        assert!(for_a_table(&zip("Backglass.zip", &["Attack from Mars.directb2s"]), &roms));
        assert!(!for_a_table(&zip("photos.zip", &["a.jpg", "b.jpg"]), &roms));
        assert!(for_a_table(&zip("afm_113b.zip", &["afm_113b.bin", "afm_s2.l1", "afm_u2.bin"]), &roms));
        // ROM-like files under a name VPS lists no ROM by: not offered
        assert!(!for_a_table(&zip("firmware.zip", &["boot.bin", "data.bin"]), &roms));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
