//! Several versions of a table's packs and files, the one that plays chosen: its PinUP pack, its
//! AltSound pack, its coloring, its POV, its settings and its physics each kept in as many versions
//! as are added, the one that plays where what plays it looks (the folder its script asks PinUP for,
//! the ROM's AltSound and coloring folders, the file named as the table), the others in a
//! `Kept versions` folder beside the folder holding it — on the same drive, so a switch is a rename,
//! and outside `PUPVideos`, so PinUP Popper lists none of them as a pack of its own. Each version's
//! facts — its name, the download it came from, when it was added, its files and size — in
//! `versions.json` there. A version the same as one kept, file for file and byte for byte, is
//! kept once. Ours.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The folder kept versions go in, beside the folder holding the one that plays.
pub const KEPT: &str = "Kept versions";
const RECORD: &str = "versions.json";

/// The kinds kept in versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    PupPack,
    AltSound,
    Colour,
    Pov,
    Settings,
    Physics,
}

impl Of {
    pub const ALL: [Of; 6] = [Of::PupPack, Of::AltSound, Of::Colour, Of::Pov, Of::Settings, Of::Physics];

    /// The screens' name for it.
    pub fn key(self) -> &'static str {
        match self {
            Of::PupPack => "pupPack",
            Of::AltSound => "altSound",
            Of::Colour => "colour",
            Of::Pov => "pov",
            Of::Settings => "settings",
            Of::Physics => "physics",
        }
    }

    pub fn from_key(key: &str) -> Option<Of> {
        Of::ALL.into_iter().find(|o| o.key() == key)
    }

    /// A pack's folder of files, else one file.
    pub fn is_folder(self) -> bool {
        matches!(self, Of::PupPack | Of::AltSound | Of::Colour)
    }

    /// The kind a drop's row is, by its screens' name (`drop::kind_key`), where it's kept in versions.
    pub fn of_row(kind: &str) -> Option<Of> {
        match kind {
            "pupPack" => Some(Of::PupPack),
            "altSound" => Some(Of::AltSound),
            "coloring" => Some(Of::Colour),
            "pov" => Some(Of::Pov),
            "tableSettings" => Some(Of::Settings),
            "physics" => Some(Of::Physics),
            _ => None,
        }
    }
}

/// A version's facts.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    /// The version its download names (`v2.0`, `7.4.26`); empty where it names none.
    #[serde(default)]
    pub label: String,
    /// The download it came from, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// When it was added (for one there before versions were kept: when it was last changed), in
    /// milliseconds since 1970.
    #[serde(default)]
    pub added: i64,
    /// Not added through the drop window: the one there before any other was kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub had: bool,
    #[serde(default)]
    pub files: u64,
    #[serde(default)]
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Record {
    /// The one that plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    playing: Option<Facts>,
    /// The others, by their folder's number.
    #[serde(default)]
    kept: BTreeMap<u32, Facts>,
}

/// One version, as a table's page lists it.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// Its number in the kept folder; none for the one that plays.
    pub id: Option<u32>,
    pub playing: bool,
    #[serde(flatten)]
    pub facts: Facts,
}

/// The kept folder for what plays at `place` (a pack's folder, or a file):
/// `<folder above>\Kept versions\<its folder's name>\<its name>` — `PinUPSystem\Kept versions\
/// PUPVideos\<pack>` for a PinUP pack, `VPinMAME\Kept versions\altsound\<rom>` for an AltSound pack.
pub fn kept_folder(place: &Path) -> Option<PathBuf> {
    let holder = place.parent()?;
    let above = holder.parent()?;
    Some(above.join(KEPT).join(holder.file_name()?).join(place.file_name()?))
}

/// The place a version kept at `path` plays at, where `path` lies in a version's folder of a kept
/// folder (`…\Kept versions\<folder>\<name>\<n>\…`): the place, and the version's number.
pub fn place_of_kept(path: &Path) -> Option<(PathBuf, u32)> {
    let parts: Vec<_> = path.components().collect();
    let at = parts.iter().rposition(|c| c.as_os_str().eq_ignore_ascii_case(KEPT))?;
    let holder = parts.get(at + 1)?.as_os_str();
    let name = parts.get(at + 2)?.as_os_str();
    let id: u32 = parts.get(at + 3)?.as_os_str().to_str()?.parse().ok()?;
    let above: PathBuf = parts[..at].iter().collect();
    Some((above.join(holder).join(name), id))
}

fn read_record(kept: &Path) -> Record {
    std::fs::read_to_string(kept.join(RECORD)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_record(kept: &Path, record: &Record) -> Result<(), String> {
    std::fs::create_dir_all(kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    let text = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    let path = kept.join(RECORD);
    let part = kept.join(format!("{RECORD}.part"));
    std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The versions kept in `kept`, by number, as their folders are there.
fn kept_ids(kept: &Path) -> Vec<u32> {
    let mut ids: Vec<u32> = std::fs::read_dir(kept)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .collect();
    ids.sort_unstable();
    ids
}

/// Where kept version `id` of `place` is: its folder, or for a file the file inside its folder.
fn kept_path(kept: &Path, id: u32, place: &Path, of: Of) -> PathBuf {
    let dir = kept.join(id.to_string());
    if of.is_folder() { dir } else { dir.join(place.file_name().unwrap_or_default()) }
}

/// How many versions of `place` are kept beside the one that plays.
pub fn kept_count(place: &Path) -> usize {
    kept_folder(place).filter(|k| k.is_dir()).map_or(0, |k| kept_ids(&k).len())
}

/// Every file of a folder (or the one file), by its path below it in lowercase with `/`, and its
/// size; sorted.
pub fn files_of(path: &Path) -> Vec<(String, u64)> {
    fn walk(dir: &Path, below: &str, out: &mut Vec<(String, u64)>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let rel = if below.is_empty() { name } else { format!("{below}/{name}") };
            match e.metadata() {
                Ok(m) if m.is_dir() => walk(&e.path(), &rel, out),
                Ok(m) => out.push((rel, m.len())),
                Err(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    if path.is_dir() {
        walk(path, "", &mut out);
    } else if let Ok(m) = std::fs::metadata(path) {
        out.push((path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(), m.len()));
    }
    out.sort();
    out
}

fn modified(path: &Path) -> i64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Facts with a version's files counted: those kept, else those of one there before versions were.
fn counted(mut facts: Facts, path: &Path) -> Facts {
    let files = files_of(path);
    facts.files = files.len() as u64;
    facts.bytes = files.iter().map(|(_, s)| s).sum();
    facts
}

fn had(path: &Path) -> Facts {
    counted(Facts { added: modified(path), had: true, ..Facts::default() }, path)
}

/// The version its download names: the last of its words written as a version — `v2`, `v2.0`,
/// `1.17`, `7.4.26` — its archive's ending left out (`NASCAR PUP AND ALT SOUND 7.4.26.zip`: `7.4.26`);
/// none where it names none.
pub fn label_from(download: &str) -> String {
    let mut name = download.to_string();
    // its own ending, whatever it is (`.vpx`, `.pov`), then any archive's it names
    if let Some((stem, ext)) = name.rsplit_once('.')
        && (1..=8).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.chars().any(|c| c.is_ascii_alphabetic())
    {
        name = stem.to_string();
    }
    for ext in [".zip", ".rar", ".7z", ".ZIP", ".RAR", ".7Z"] {
        name = name.replace(ext, " ");
    }
    let is_version = |w: &str| {
        let digits = w.strip_prefix(['v', 'V']).unwrap_or(w);
        let parts: Vec<&str> = digits.split('.').collect();
        let numbers = !digits.is_empty() && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        numbers && (parts.len() > 1 || digits.len() < w.len())
    };
    name.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .map(|w| w.trim_matches('.'))
        .filter(|w| is_version(w))
        .last()
        .unwrap_or_default()
        .to_string()
}

/// The facts of a version just added from a download named `from`.
pub fn facts_from(from: &str) -> Facts {
    Facts { label: label_from(from), from: Some(from.to_string()), added: now(), ..Facts::default() }
}

/// Every version of `place`: the one that plays first, where there is one, then those kept, the
/// newest first.
pub fn list(place: &Path, of: Of) -> Vec<Version> {
    let Some(kept) = kept_folder(place) else { return Vec::new() };
    let record = read_record(&kept);
    let mut out = Vec::new();
    if place.exists() {
        let facts = match record.playing.clone() {
            Some(f) => counted(f, place),
            None => had(place),
        };
        out.push(Version { id: None, playing: true, facts });
    }
    let mut ids = kept_ids(&kept);
    ids.sort_by_key(|id| std::cmp::Reverse(record.kept.get(id).map_or(0, |f| f.added)));
    for id in ids {
        let path = kept_path(&kept, id, place, of);
        if !path.exists() {
            continue;
        }
        let facts = match record.kept.get(&id) {
            Some(f) => counted(f.clone(), &path),
            None => had(&path),
        };
        out.push(Version { id: Some(id), playing: false, facts });
    }
    out
}

/// The one that plays at `place` kept as a version, its place left free: its number, or none where
/// nothing plays there.
pub fn keep_playing(place: &Path, of: Of) -> Result<Option<u32>, String> {
    if !place.exists() {
        return Ok(None);
    }
    let kept = kept_folder(place).ok_or_else(|| format!("{}: no folder to keep it beside", place.display()))?;
    let mut record = read_record(&kept);
    let id = kept_ids(&kept).last().copied().unwrap_or(0).max(record.kept.keys().last().copied().unwrap_or(0)) + 1;
    let to = kept_path(&kept, id, place, of);
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::rename(place, &to).map_err(|e| {
        let _ = std::fs::remove_dir(kept.join(id.to_string()));
        format!("{} couldn't be kept aside ({e}); if a game or PinUP Popper is running, close it first", place.display())
    })?;
    let facts = record.playing.take().unwrap_or_else(|| had(&to));
    record.kept.insert(id, facts);
    write_record(&kept, &record)?;
    Ok(Some(id))
}

/// What was just put at `place` recorded as the one that plays, where versions are kept of it (with
/// none kept, nothing's written).
pub fn now_playing(place: &Path, facts: Facts) -> Result<(), String> {
    let Some(kept) = kept_folder(place).filter(|k| k.is_dir()) else { return Ok(()) };
    let mut record = read_record(&kept);
    record.playing = Some(facts);
    write_record(&kept, &record)
}

/// Kept version `id` plays: the one playing now kept in its place.
pub fn play(place: &Path, of: Of, id: u32) -> Result<(), String> {
    let kept = kept_folder(place).ok_or("No versions are kept for it.")?;
    let from = kept_path(&kept, id, place, of);
    if !from.exists() {
        return Err("That version isn't there any more.".into());
    }
    let mut record = read_record(&kept);
    let facts = record.kept.remove(&id).unwrap_or_else(|| had(&from));
    write_record(&kept, &record)?;
    let aside = keep_playing(place, of)?;
    if let Err(e) = std::fs::rename(&from, place) {
        // the one that played put back
        if let Some(back) = aside {
            let _ = std::fs::rename(kept_path(&kept, back, place, of), place);
            let _ = std::fs::remove_dir(kept.join(back.to_string()));
            let mut record = read_record(&kept);
            record.playing = record.kept.remove(&back);
            record.kept.insert(id, facts);
            let _ = write_record(&kept, &record);
        }
        return Err(format!("{} couldn't be put in place ({e}); if a game or PinUP Popper is running, close it first", place.display()));
    }
    if !of.is_folder() {
        let _ = std::fs::remove_dir(kept.join(id.to_string()));
    }
    let mut record = read_record(&kept);
    record.playing = Some(facts);
    write_record(&kept, &record)
}

/// Kept version `id` sent away (`recycle`: to the Recycle Bin).
pub fn remove(place: &Path, id: u32, recycle: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let kept = kept_folder(place).ok_or("No versions are kept for it.")?;
    let dir = kept.join(id.to_string());
    if dir.exists() {
        recycle(&dir)?;
    }
    let mut record = read_record(&kept);
    record.kept.remove(&id);
    tidy(&kept, record)
}

/// The record kept while versions are, else the kept folder taken away, with the folders above it
/// left empty.
fn tidy(kept: &Path, record: Record) -> Result<(), String> {
    if !kept_ids(kept).is_empty() {
        return write_record(kept, &record);
    }
    let _ = std::fs::remove_file(kept.join(RECORD));
    let _ = std::fs::remove_dir(kept);
    if let Some(holder) = kept.parent() {
        let _ = std::fs::remove_dir(holder);
        if let Some(top) = holder.parent() {
            let _ = std::fs::remove_dir(top);
        }
    }
    Ok(())
}

/// Every version kept of `place` sent away, as when its table is removed: how many.
pub fn remove_all(place: &Path, recycle: &dyn Fn(&Path) -> Result<(), String>) -> Result<usize, String> {
    let Some(kept) = kept_folder(place).filter(|k| k.is_dir()) else { return Ok(0) };
    let ids = kept_ids(&kept);
    for id in &ids {
        recycle(&kept.join(id.to_string()))?;
    }
    tidy(&kept, Record::default())?;
    Ok(ids.len())
}

/// The versions kept of `from` follow it to `to`, a table or pack renamed.
pub fn rename(from: &Path, to: &Path) -> Result<(), String> {
    let (Some(a), Some(b)) = (kept_folder(from).filter(|k| k.is_dir()), kept_folder(to)) else { return Ok(()) };
    if b.exists() {
        return Err(format!("{}: versions are kept under that name already", b.display()));
    }
    if let Some(dir) = b.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::rename(&a, &b).map_err(|e| format!("{}: {e}", a.display()))?;
    // a file's own name inside each version's folder
    if let (Some(old), Some(new)) = (from.file_name(), to.file_name())
        && (from.is_file() || to.is_file())
        && old != new
    {
        for id in kept_ids(&b) {
            let dir = b.join(id.to_string());
            if dir.join(old).is_file() {
                let _ = std::fs::rename(dir.join(old), dir.join(new));
            }
        }
    }
    Ok(())
}

/// Two versions the same: the same files, each the same size and the same bytes.
pub fn same(a: &Path, b: &Path) -> bool {
    let (fa, fb) = (files_of(a), files_of(b));
    if fa != fb || fa.is_empty() {
        return false;
    }
    // Windows' names are the same whatever their case, as `files_of` lowers them
    let at = |root: &Path, rel: &str| if root.is_dir() { rel.split('/').fold(root.to_path_buf(), |p, s| p.join(s)) } else { root.to_path_buf() };
    fa.iter().all(|(rel, _)| same_bytes(&at(a, rel), &at(b, rel)))
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(x), Ok(y)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut x, mut y) = (std::io::BufReader::with_capacity(1 << 16, x), std::io::BufReader::with_capacity(1 << 16, y));
    let (mut bx, mut by) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let (Ok(n), Ok(m)) = (read_full(&mut x, &mut bx), read_full(&mut y, &mut by)) else { return false };
        if n != m || bx[..n] != by[..m] {
            return false;
        }
        if n == 0 {
            return true;
        }
    }
}

fn read_full(r: &mut impl std::io::Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Versions kept of `place` the same as the one that plays now sent away, so each is kept once:
/// the facts of the one kept the longest given to the one that plays; how many went.
pub fn keep_once(place: &Path, of: Of, recycle: &dyn Fn(&Path) -> Result<(), String>) -> Result<usize, String> {
    let Some(kept) = kept_folder(place).filter(|k| k.is_dir()) else { return Ok(0) };
    let mut record = read_record(&kept);
    let mut gone = 0;
    for id in kept_ids(&kept) {
        let path = kept_path(&kept, id, place, of);
        if path.exists() && same(place, &path) {
            recycle(&kept.join(id.to_string()))?;
            if let (Some(old), Some(now)) = (record.kept.remove(&id), record.playing.as_mut()) {
                // the same files: kept under the name and date they first came with
                if !old.label.is_empty() && now.label.is_empty() {
                    now.label = old.label;
                }
                now.added = now.added.min(old.added).max(0);
            }
            gone += 1;
        }
    }
    if gone > 0 {
        tidy(&kept, record)?;
    }
    Ok(gone)
}

/// Kept version `id`, kept aside for an add that then failed, put back in its place as the one that
/// plays (its place free again).
pub fn put_back(place: &Path, of: Of, id: u32) -> Result<(), String> {
    let kept = kept_folder(place).ok_or("no kept folder")?;
    let from = kept_path(&kept, id, place, of);
    if place.exists() {
        return Err(format!("{} is there again", place.display()));
    }
    std::fs::rename(&from, place).map_err(|e| format!("{}: {e}", from.display()))?;
    if !of.is_folder() {
        let _ = std::fs::remove_dir(kept.join(id.to_string()));
    }
    let mut record = read_record(&kept);
    record.playing = record.kept.remove(&id);
    // nothing else kept: the one that plays needs no record
    if kept_ids(&kept).is_empty() {
        record.playing = None;
    }
    tidy(&kept, record)
}

/// A version added straight into a kept folder (a download's second pack of the same kind, which
/// doesn't play): its facts recorded.
pub fn record_kept(place: &Path, id: u32, facts: Facts) -> Result<(), String> {
    let kept = kept_folder(place).ok_or("no kept folder")?;
    let mut record = read_record(&kept);
    record.kept.insert(id, facts);
    write_record(&kept, &record)
}

/// The number the next version kept of `place` takes, and `n` more after it.
pub fn next_ids(place: &Path, n: u32) -> Vec<u32> {
    let first = kept_folder(place).map_or(0, |k| kept_ids(&k).last().copied().unwrap_or(0).max(read_record(&k).kept.keys().last().copied().unwrap_or(0))) + 1;
    (first..first + n.max(1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vpi-versions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pack(at: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let p = at.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
    }

    /// Takes a file or folder away for good: the tests' own scratch files.
    fn gone(p: &Path) -> Result<(), String> {
        if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(|e| e.to_string())
    }

    #[test]
    fn kept_beside_the_folder_holding_it() {
        let place = Path::new(r"C:\vPinball\PinUPSystem\PUPVideos\nascar");
        assert_eq!(kept_folder(place).unwrap(), PathBuf::from(r"C:\vPinball\PinUPSystem\Kept versions\PUPVideos\nascar"));
        let inside = Path::new(r"C:\vPinball\PinUPSystem\Kept versions\PUPVideos\nascar\3\screens.pup");
        assert_eq!(place_of_kept(inside), Some((place.to_path_buf(), 3)));
        assert_eq!(place_of_kept(Path::new(r"C:\vPinball\PinUPSystem\PUPVideos\nascar\screens.pup")), None);
    }

    #[test]
    fn a_version_by_its_downloads_name() {
        assert_eq!(label_from("NASCAR PUP AND ALT SOUND 7.4.26.zip"), "7.4.26");
        assert_eq!(label_from("Rocky Legends (Original 2026) v2.0 VR ROOM PuP.zip"), "v2.0");
        assert_eq!(label_from("nascar.zip (inside NASCAR PUP AND ALT SOUND 7.4.26.zip)"), "7.4.26");
        assert_eq!(label_from("RockyLegends PuP-Pack v2.zip"), "v2");
        assert_eq!(label_from("Attack from Mars (Bally 1995).zip"), "");
        assert_eq!(label_from("afm_113b.zip"), "");
    }

    #[test]
    fn a_pack_kept_played_and_removed() {
        let root = scratch("pack");
        let place = root.join("PUPVideos").join("rocky");
        pack(&place, &[("screens.pup", "one"), ("Backglass/intro.mp4", "first")]);
        // the one there before versions were kept
        assert_eq!(keep_playing(&place, Of::PupPack).unwrap(), Some(1));
        assert!(!place.exists());
        assert!(root.join(KEPT).join("PUPVideos").join("rocky").join("1").join("screens.pup").is_file());
        // a new one added and recorded
        pack(&place, &[("screens.pup", "two"), ("Backglass/intro.mp4", "second, longer")]);
        now_playing(&place, facts_from("Rocky v2.0.zip")).unwrap();
        let all = list(&place, Of::PupPack);
        assert_eq!(all.len(), 2);
        assert!(all[0].playing && all[0].facts.label == "v2.0" && all[0].facts.files == 2);
        assert!(!all[1].playing && all[1].facts.had && all[1].id == Some(1));
        assert_eq!(kept_count(&place), 1);
        // the first plays again: the second kept in its place
        play(&place, Of::PupPack, 1).unwrap();
        assert_eq!(std::fs::read_to_string(place.join("screens.pup")).unwrap(), "one");
        let all = list(&place, Of::PupPack);
        assert!(all[0].playing && all[0].facts.had);
        assert_eq!(all[1].facts.label, "v2.0");
        // and the second sent away
        let id = all[1].id.unwrap();
        remove(&place, id, &gone).unwrap();
        assert_eq!(kept_count(&place), 0);
        assert!(!root.join(KEPT).exists(), "nothing left kept: the kept folder taken away");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_kept_and_switched() {
        let root = scratch("file");
        let place = root.join("Tables").join("Rocky.pov");
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(&place, "first").unwrap();
        assert_eq!(keep_playing(&place, Of::Pov).unwrap(), Some(1));
        std::fs::write(&place, "second").unwrap();
        play(&place, Of::Pov, 1).unwrap();
        assert_eq!(std::fs::read_to_string(&place).unwrap(), "first");
        let kept = root.join(KEPT).join("Tables").join("Rocky.pov");
        assert_eq!(std::fs::read_to_string(kept.join("2").join("Rocky.pov")).unwrap(), "second");
        assert!(!kept.join("1").exists(), "the version's empty folder taken away once it plays");
        // the table renamed: its versions follow
        let to = root.join("Tables").join("Rocky (2026).pov");
        std::fs::rename(&place, &to).unwrap();
        rename(&place, &to).unwrap();
        let moved = root.join(KEPT).join("Tables").join("Rocky (2026).pov").join("2").join("Rocky (2026).pov");
        assert_eq!(std::fs::read_to_string(moved).unwrap(), "second");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_same_version_kept_once() {
        let root = scratch("once");
        let place = root.join("altsound").join("nascar");
        pack(&place, &[("altsound.csv", "a"), ("sfx/1.ogg", "bytes")]);
        keep_playing(&place, Of::AltSound).unwrap();
        // the same files again, byte for byte
        pack(&place, &[("altsound.csv", "a"), ("sfx/1.ogg", "bytes")]);
        now_playing(&place, facts_from("nascar 1.1.zip")).unwrap();
        assert_eq!(keep_once(&place, Of::AltSound, &gone).unwrap(), 1);
        assert_eq!(kept_count(&place), 0);
        // the same names and sizes, other bytes: both kept
        keep_playing(&place, Of::AltSound).unwrap();
        pack(&place, &[("altsound.csv", "b"), ("sfx/1.ogg", "BYTES")]);
        now_playing(&place, facts_from("nascar 1.2.zip")).unwrap();
        assert_eq!(keep_once(&place, Of::AltSound, &gone).unwrap(), 0);
        assert_eq!(kept_count(&place), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
