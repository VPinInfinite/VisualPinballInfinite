//! A ROM set checked file by file before it's installed: the files PinMAME expects for the set —
//! asked of the PinMAME VPX plays with, its own add-on's beside the VPX that plays, else our build
//! (`vpi-pinmame --rom-files`, `PinmameGetGameRoms`; `ask_pinmame_of`) — against the files the
//! drop holds, each found by its CRC whatever its name, as PinMAME finds a ROM in a zip, else by
//! its name. A clone's files its parent set holds may come from the parent's zip, as PinMAME looks
//! there next. Ours.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// One file a set needs, as PinMAME's audit expects it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Expected {
    pub name: String,
    pub size: u64,
    /// Its CRC-32, in hex.
    pub crc: String,
    pub optional: bool,
    pub no_dump: bool,
    pub bad_dump: bool,
    /// Its parent set holds it too.
    pub in_parent: bool,
}

/// A set as PinMAME knows it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Set {
    pub set: String,
    pub known: bool,
    pub clone_of: Option<String>,
    pub description: Option<String>,
    pub files: Vec<Expected>,
}

impl Set {
    pub fn parent(&self) -> Option<&str> {
        self.clone_of.as_deref().filter(|p| !p.is_empty())
    }
}

/// One file the drop holds: its name (without a folder), size and CRC-32.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub size: u64,
    pub crc: u32,
}

/// What a set's check found.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub set: String,
    pub known: bool,
    pub description: Option<String>,
    /// The files it needs: all but the optional and those never dumped.
    pub needed: usize,
    /// Those found, matching.
    pub good: usize,
    /// Needed and not there.
    pub missing: Vec<String>,
    /// There by name, but not the file PinMAME expects (another version, or damaged).
    pub wrong: Vec<String>,
    /// Needed, not there, and held by the parent set: PinMAME takes them from its zip.
    pub from_parent: Vec<String>,
    pub parent: Option<String>,
}

impl Check {
    /// Everything the set needs is there, the parent's files aside.
    pub fn complete(&self) -> bool {
        self.known && self.missing.is_empty() && self.wrong.is_empty()
    }
}

/// `found` against what `set` expects.
pub fn check(set: &Set, found: &[Found]) -> Check {
    let mut c = Check { set: set.set.clone(), known: set.known, description: set.description.clone(), parent: set.parent().map(str::to_string), ..Default::default() };
    for e in &set.files {
        if e.no_dump {
            continue;
        }
        let crc = u32::from_str_radix(&e.crc, 16).ok().filter(|c| *c != 0);
        let by_crc = crc.is_some_and(|crc| found.iter().any(|f| f.crc == crc && f.size == e.size));
        let by_name = found.iter().find(|f| f.name.eq_ignore_ascii_case(&e.name));
        if !e.optional {
            c.needed += 1;
        }
        if by_crc || (crc.is_none() && by_name.is_some_and(|f| f.size == e.size)) {
            c.good += usize::from(!e.optional);
        } else if by_name.is_some() {
            c.wrong.push(e.name.clone());
        } else if e.optional {
        } else if e.in_parent && c.parent.is_some() {
            c.from_parent.push(e.name.clone());
        } else {
            c.missing.push(e.name.clone());
        }
    }
    c
}

/// The files of a zip, from its central directory — names, sizes and CRCs, nothing unpacked.
pub fn zip_files(reader: impl Read + Seek) -> Result<Vec<Found>, String> {
    let mut zip = zip::ZipArchive::new(reader).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let name = crate::archive::zip_name(&f).rsplit('/').next().unwrap_or_default().to_string();
        out.push(Found { name, size: f.size(), crc: f.crc32() });
    }
    Ok(out)
}

/// The files of a zip held in memory.
pub fn zip_files_in(bytes: Vec<u8>) -> Result<Vec<Found>, String> {
    zip_files(Cursor::new(bytes))
}

/// A file's CRC-32, from its bytes.
pub fn found(name: &str, bytes: &[u8]) -> Found {
    Found { name: name.rsplit(['/', '\\']).next().unwrap_or(name).to_string(), size: bytes.len() as u64, crc: crc32fast::hash(bytes) }
}

/// Where `vpi-pinmame` is: beside this program, else the repository's build (developing).
fn host() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let beside = dir.join("vpi-pinmame.exe");
    if beside.exists() {
        return Some(beside);
    }
    dir.ancestors().take(4).map(|up| up.join(r"target\release\vpi-pinmame.exe")).find(|p| p.exists())
}

/// The PinMAME the checks ask, and what it was told apart by (`asked_of`).
static LIBRARY: Mutex<(Option<PathBuf>, String)> = Mutex::new((None, String::new()));

/// The PinMAME the checks ask from now on: the one VPX plays a machine with — its own PinMAME
/// add-on's library beside the VPX in `vpx_folder` (`plugins\pinmame\pinmame64.dll`, VPX 10.8.1's
/// builds and newer) — else ours beside `vpi-pinmame` (VPX 10.8.0's folder, which has none).
/// Their games differ — VPX 10.9's knows Stern's SPIKE 1 machines, ours (VPX 5436's PinMAME)
/// doesn't — so what was asked of another is forgotten, a newer build of the same one's too.
pub fn ask_pinmame_of(vpx_folder: Option<&Path>) {
    let library = vpx_folder.map(|f| f.join("plugins").join("pinmame").join("pinmame64.dll")).filter(|p| p.is_file());
    let stamp = stamp_of(library.clone().or_else(host).as_deref());
    {
        let mut now = LIBRARY.lock().unwrap();
        if now.0 == library && now.1 == stamp {
            return;
        }
        *now = (library, stamp);
    }
    *SETS.lock().unwrap() = None;
    *ALL_FILES.lock().unwrap() = None;
    *FILE_NAMES.lock().unwrap() = None;
    *ALL_SETS.lock().unwrap() = None;
}

/// The folder `ask_pinmame_of` takes for a library: the VPX that plays's (`vpx::to_play`), else any
/// VPX found for it, the first whose folder holds its PinMAME add-on's library. VPX's folder is the
/// one above the tables unless the settings name another, so `Layout::vpx_folder` alone is often
/// none.
pub fn vpx_with_pinmame(layout: &crate::plan::Layout) -> Option<PathBuf> {
    let programs = crate::vpx::to_play(layout).into_iter().chain(crate::vpx::all_for(layout)).map(|v| v.program);
    programs.filter_map(|p| p.parent().map(Path::to_path_buf)).find(|f| f.join("plugins").join("pinmame").join("pinmame64.dll").is_file())
}

/// The PinMAME the checks ask, as a verdict kept is told apart by: its library's place, size and
/// date — VPX's add-on's, or our host's where it's ours.
pub fn asked_of() -> String {
    let now = LIBRARY.lock().unwrap();
    if now.1.is_empty() { stamp_of(now.0.clone().or_else(host).as_deref()) } else { now.1.clone() }
}

fn stamp_of(file: Option<&Path>) -> String {
    let Some(file) = file else { return String::new() };
    let meta = std::fs::metadata(file).ok();
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    format!("{} {} {modified}", file.display(), meta.map_or(0, |m| m.len()))
}

/// `vpi-pinmame` asked `args` of the PinMAME the checks ask, with no console window, below the
/// user's own programs (the library checks every table's set in the background).
fn host_command(args: &[&str], why: &str) -> Result<std::process::Command, String> {
    let host = host().ok_or(format!("vpi-pinmame isn't beside the program, so {why}"))?;
    let mut cmd = std::process::Command::new(&host);
    cmd.args(args);
    if let Some(library) = LIBRARY.lock().unwrap().0.clone() {
        cmd.arg("--library").arg(library);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    Ok(cmd)
}

static SETS: Mutex<Option<HashMap<String, Set>>> = Mutex::new(None);

/// The set as PinMAME knows it, asked of `vpi-pinmame` once per set.
pub fn set(name: &str) -> Result<Set, String> {
    let key = name.to_lowercase();
    if let Some(s) = SETS.lock().unwrap().as_ref().and_then(|m| m.get(&key)) {
        return Ok(s.clone());
    }
    let mut cmd = host_command(&["--rom-files", name], "ROMs can't be checked")?;
    let out = cmd.output().map_err(|e| format!("{}: {e}", cmd.get_program().to_string_lossy()))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let s: Set = serde_json::from_slice(&out.stdout).map_err(|e| format!("vpi-pinmame's list of {name}: {e}"))?;
    SETS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, s.clone());
    Ok(s)
}

static ALL_FILES: Mutex<Option<Vec<Set>>> = Mutex::new(None);

/// Every set PinMAME knows with its files, asked of `vpi-pinmame` once (`--all-rom-files`): for
/// telling which set a zip holds by its files.
pub fn all_rom_files() -> Result<Vec<Set>, String> {
    if let Some(all) = ALL_FILES.lock().unwrap().as_ref() {
        return Ok(all.clone());
    }
    let mut cmd = host_command(&["--all-rom-files"], "ROMs can't be checked")?;
    let out = cmd.output().map_err(|e| format!("{}: {e}", cmd.get_program().to_string_lossy()))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let all: Vec<Set> = serde_json::from_slice(&out.stdout).map_err(|e| format!("vpi-pinmame's list of every set's files: {e}"))?;
    *ALL_FILES.lock().unwrap() = Some(all.clone());
    Ok(all)
}

static FILE_NAMES: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

/// A file PinMAME names in one of its sets, by its name whatever its ending (`sw0211.u17`,
/// `swsedspa.400`, `hc_pgm`): for telling a drop of a set's files from other files. False where
/// PinMAME can't be asked.
pub fn known_file_name(name: &str) -> bool {
    let mut names = FILE_NAMES.lock().unwrap();
    if names.is_none() {
        match all_rom_files() {
            Ok(all) => *names = Some(all.iter().flat_map(|s| s.files.iter().map(|f| f.name.to_lowercase())).collect()),
            Err(_) => return false,
        }
    }
    names.as_ref().is_some_and(|n| n.contains(&name.to_lowercase()))
}

/// One of the games PinMAME knows, as `vpi-pinmame --sets` lists them.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownSet {
    pub set: String,
    pub clone_of: Option<String>,
    pub description: Option<String>,
}

static ALL_SETS: Mutex<Option<Vec<KnownSet>>> = Mutex::new(None);

/// Every game PinMAME knows, asked of `vpi-pinmame` once.
pub fn all_sets() -> Result<Vec<KnownSet>, String> {
    if let Some(all) = ALL_SETS.lock().unwrap().as_ref() {
        return Ok(all.clone());
    }
    let mut cmd = host_command(&["--sets"], "PinMAME's games can't be listed")?;
    let out = cmd.output().map_err(|e| format!("{}: {e}", cmd.get_program().to_string_lossy()))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let all: Vec<KnownSet> = serde_json::from_slice(&out.stdout).map_err(|e| format!("vpi-pinmame's list of games: {e}"))?;
    *ALL_SETS.lock().unwrap() = Some(all.clone());
    Ok(all)
}

/// PinMAME's sets that are no game: a system's own files, which its games are clones of to share
/// them, never played by themselves (PinMAME's `NOT_A_DRIVER` sets). Gottlieb's System 1 games are
/// clones of `gts1` or `gts1s`, so their parent says nothing of their game.
pub const BASE_SETS: [&str; 10] = ["allied", "gp_110", "gts1", "gts1s", "gts80", "gts80a", "gts80as", "gts80s", "pinheck", "recel"];

/// Whether a set is one of PinMAME's sets that are no game (`BASE_SETS`).
pub fn is_base_set(set: &str) -> bool {
    BASE_SETS.iter().any(|b| b.eq_ignore_ascii_case(set))
}

/// The sets of `set`'s game PinMAME knows: its parent and the parent's clones, or its own clones —
/// never a set that's no game, whose clones are other games (`BASE_SETS`), as PinMAME's own lists
/// take a game whose parent is one as a parent itself.
pub fn same_game(set: &str) -> Vec<KnownSet> {
    if is_base_set(set) {
        return Vec::new();
    }
    let Ok(all) = all_sets() else { return Vec::new() };
    same_game_in(all, set)
}

/// `same_game` among `all`.
fn same_game_in(all: Vec<KnownSet>, set: &str) -> Vec<KnownSet> {
    let low = set.to_lowercase();
    if is_base_set(&low) {
        return Vec::new();
    }
    let root = all.iter().find(|k| k.set.eq_ignore_ascii_case(&low)).and_then(|k| k.clone_of.clone()).filter(|p| !p.is_empty() && !is_base_set(p)).unwrap_or(low).to_lowercase();
    all.into_iter().filter(|k| !is_base_set(&k.set) && (k.set.eq_ignore_ascii_case(&root) || k.clone_of.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&root)))).collect()
}

/// Whether a set's zip is in the ROM folder.
pub fn installed(roms: &Path, set: &str) -> bool {
    roms.join(format!("{set}.zip")).is_file()
}

/// An installed set checked file by file against what PinMAME expects, for a table's health
/// check: its zip in `roms`, with its parent set's beside it for the files a clone takes from
/// there, as PinMAME looks for them; the verdict in words, and how it looks.
pub fn check_installed(roms: &Path, set_name: &str) -> Result<(&'static str, String), String> {
    installed_check(roms, set_name).map(|c| (c.look, c.text))
}

/// What an installed set's check found.
pub struct Installed {
    pub look: &'static str,
    pub text: String,
    /// The set a clone takes files from: its zip, there or not, counts in the verdict too.
    pub parent: Option<String>,
}

/// `check_installed`, with the parent set the verdict also depends on.
pub fn installed_check(roms: &Path, set_name: &str) -> Result<Installed, String> {
    let zip = |name: &str| -> Result<Vec<Found>, String> {
        let path = roms.join(format!("{name}.zip"));
        zip_files(std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?)
    };
    let s = set(set_name)?;
    let mut found = zip(set_name)?;
    let parent_there = s.parent().is_some_and(|p| installed(roms, p));
    if let Some(parent) = s.parent().filter(|_| parent_there) {
        found.extend(zip(parent)?);
    }
    let (look, text) = verdict(&check(&s, &found), parent_there, Of::Table);
    Ok(Installed { look, text, parent: s.parent().map(str::to_lowercase) })
}

/// Whose ROM a check's words speak of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    /// A table's, installed.
    Table,
    /// A set in a drop, not added yet.
    Drop,
}

/// What a check says, in words, and how it looks: good, warn or bad. `parent_there`: the parent
/// set's zip is installed or in the drop.
pub fn verdict(c: &Check, parent_there: bool, of: Of) -> (&'static str, String) {
    let set = &c.set;
    if !c.known {
        return ("warn", match of {
            Of::Table => format!("PinMAME doesn't know a ROM called {set}. The table's script may name it wrongly: try Change the ROM on the table's page."),
            Of::Drop => format!("PinMAME doesn't know a ROM called {set}, so the player wouldn't find it under that name."),
        });
    }
    if !c.missing.is_empty() {
        // a missing file stops the game; most often the zip holds another version of the game
        let wrong = match c.wrong.len() {
            0 => String::new(),
            1 => ", and 1 more isn't the one PinMAME expects".to_string(),
            n => format!(", and {n} more aren't the ones PinMAME expects"),
        };
        let (m, n) = (c.missing.len(), c.needed);
        // the rest all there and right: a set a file or two short (a board's program left out), said by name
        if c.wrong.is_empty() && c.good > 0 && m <= 3 {
            let names = c.missing.join(", ");
            return ("bad", match of {
                Of::Table => format!("Its ROM ({set}) lacks {names}, which PinMAME needs, so the game won't start. The rest of its files are right: a complete {set} from the table's VPS page has it."),
                Of::Drop => format!("This zip lacks {names}, which {set} needs, so the game won't start. The rest of its files are right: a complete {set} from the table's VPS page has it."),
            });
        }
        return ("bad", match of {
            Of::Table => format!("Its ROM ({set}) is missing {m} of its {n} files{wrong}, so the game won't start. The zip you have is probably a different version: get {set} from the table's VPS page."),
            Of::Drop => format!("This zip is missing {m} of the {n} files {set} needs{wrong}, so the game won't start. It's probably a different version: get {set} from the table's VPS page."),
        });
    }
    if !c.wrong.is_empty() {
        // the PinMAME library plays what it's given, so a file that isn't the one expected still runs
        let (w, are) = match c.wrong.len() {
            1 => ("1 file".to_string(), "isn't the one"),
            n => (format!("{n} files"), "aren't the ones"),
        };
        return ("bad", match of {
            Of::Table => format!("{w} in its ROM ({set}) {are} PinMAME expects. It may still play, but might not look or sound right. A fresh copy of the ROM fixes it."),
            Of::Drop => format!("{w} in this zip {are} PinMAME expects for {set}. It may still play, but might not look or sound right."),
        });
    }
    match (&c.parent, c.from_parent.len()) {
        (Some(parent), n) if n > 0 && parent_there => ("good", format!("Its {} files match {set}, {n} of them from {parent}.zip, the version it's based on", c.needed)),
        // PinMAME takes those files from the parent's zip: without it the game won't start
        (Some(parent), n) if n > 0 => ("bad", match of {
            Of::Table => format!("Its ROM ({set}) also needs {parent}.zip, the version it's based on, which isn't installed. The game won't start without it."),
            Of::Drop => format!("{set} also needs {parent}.zip, the version it's based on, which isn't installed or in this drop. The game won't start without it."),
        }),
        _ if c.needed == 1 => ("good", format!("Its one file matches {set}")),
        _ => ("good", format!("All {} files match {set}", c.needed)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game's sets are its parent's and the parent's clones, never a system's set that's no game,
    /// whose clones are other games: Gottlieb's System 1 games all clones of `gts1` or `gts1s`.
    /// Sets shaped as PinMAME lists them, made up here.
    #[test]
    fn a_systems_own_set_is_no_game_nor_ties_its_games() {
        let set = |s: &str, of: Option<&str>| KnownSet { set: s.into(), clone_of: of.map(Into::into), description: None };
        let all = vec![
            set("gts1", None),
            set("gts1s", Some("gts1")),
            set("pinpool", Some("gts1")),
            set("cleoptra", Some("gts1")),
            set("roldisco", Some("gts1s")),
            set("afm_113", None),
            set("afm_113b", Some("afm_113")),
            set("afm_11", Some("afm_113")),
        ];
        let sets = |s: &str| same_game_in(all.clone(), s).into_iter().map(|k| k.set).collect::<Vec<_>>();
        assert_eq!(sets("pinpool"), ["pinpool"]);
        assert_eq!(sets("roldisco"), ["roldisco"]);
        assert!(sets("gts1s").is_empty() && sets("GTS1").is_empty());
        assert_eq!(sets("afm_113b"), ["afm_113", "afm_113b", "afm_11"]);
        assert!(is_base_set("gts80a") && is_base_set("Recel") && !is_base_set("pinpool"));
    }

    /// `VPI_VPX_FOLDER=<VPX 10.9's folder> cargo test -p library --lib sets_known_to_vpxs_pinmame
    /// -- --ignored --nocapture`: a SPIKE 1 set as VPX's own PinMAME knows it, and as ours doesn't
    /// (asks `target\release\vpi-pinmame.exe`).
    #[test]
    #[ignore]
    fn sets_known_to_vpxs_pinmame() {
        let folder = std::env::var_os("VPI_VPX_FOLDER").map(PathBuf::from).expect("VPI_VPX_FOLDER, VPX's folder");
        ask_pinmame_of(Some(&folder));
        let s = set("gbust_117h").unwrap();
        println!("asked of {}: {} files, {} of all", asked_of(), s.files.len(), all_sets().unwrap().len());
        assert!(s.known && s.files.iter().any(|f| f.name == "image.bin" && f.size > 1 << 30));
        let clone = set("gbust_104").unwrap();
        assert_eq!(clone.parent(), Some("gbust_117h"));
        // the reference install's library finds that VPX's, its folder above the tables
        println!("for the reference install: {:?}", vpx_with_pinmame(&crate::plan::Layout::reference()));
        ask_pinmame_of(None);
        assert!(!set("gbust_117h").unwrap().known, "ours, at VPX 5436's PinMAME, knows no SPIKE 1 set");
        println!("then of {}: {} of all", asked_of(), all_sets().unwrap().len());
    }

    fn afm() -> Set {
        let e = |name: &str, crc: &str, in_parent| Expected { name: name.into(), size: 1 << 20, crc: crc.into(), in_parent, ..Default::default() };
        Set {
            set: "afm_113b".into(),
            known: true,
            clone_of: Some("afm_113".into()),
            description: None,
            files: vec![e("afm_113b.bin", "34fd2d7d", false), e("afm_s2.l1", "6e39d96e", true), e("afm_s3.l1", "1cbce9b1", true), e("afm_s4.l1", "5ff7fbb7", true)],
        }
    }

    #[test]
    fn files_found_by_their_crc_whatever_their_names() {
        let f = |name: &str, crc: u32| Found { name: name.into(), size: 1 << 20, crc };
        // all four, one under another name
        let all = [f("AFM_113B.BIN", 0x34fd2d7d), f("s2.rom", 0x6e39d96e), f("afm_s3.l1", 0x1cbce9b1), f("afm_s4.l1", 0x5ff7fbb7)];
        let c = check(&afm(), &all);
        assert!(c.complete() && c.from_parent.is_empty());
        assert_eq!((c.good, c.needed), (4, 4));
        assert_eq!(verdict(&c, false, Of::Table), ("good", "All 4 files match afm_113b".into()));
        // its own file alone: the sound ROMs from its parent
        let c = check(&afm(), &all[..1]);
        assert!(c.complete());
        assert_eq!(c.from_parent.len(), 3);
        assert_eq!(verdict(&c, false, Of::Table), ("bad", "Its ROM (afm_113b) also needs afm_113.zip, the version it's based on, which isn't installed. The game won't start without it.".into()));
        assert_eq!(verdict(&c, true, Of::Table).0, "good");
        // its own file another version: wrong
        let c = check(&afm(), &[f("afm_113b.bin", 0x12345678)]);
        assert_eq!(c.wrong, ["afm_113b.bin".to_string()]);
        assert_eq!(verdict(&c, true, Of::Table), ("bad", "1 file in its ROM (afm_113b) isn't the one PinMAME expects. It may still play, but might not look or sound right. A fresh copy of the ROM fixes it.".into()));
    }

    #[test]
    fn what_a_check_says_in_words() {
        let f = |name: &str, crc: u32| Found { name: name.into(), size: 1 << 20, crc };
        // a set with no parent: whatever isn't there is missing
        let ss = Set {
            set: "ss_15".into(),
            known: true,
            files: (1..=4).map(|i| Expected { name: format!("ss_{i}.bin"), size: 1 << 20, crc: format!("{i:08x}"), ..Default::default() }).collect(),
            ..Default::default()
        };
        // another version's files: none of the four there
        let c = check(&ss, &[f("ss_g14.bin", 11), f("ss_s2.bin", 12), f("ss_s3.bin", 13), f("ss_s4.bin", 14)]);
        assert_eq!(verdict(&c, false, Of::Table), ("bad", "Its ROM (ss_15) is missing 4 of its 4 files, so the game won't start. The zip you have is probably a different version: get ss_15 from the table's VPS page.".into()));
        assert_eq!(verdict(&c, false, Of::Drop).1, "This zip is missing 4 of the 4 files ss_15 needs, so the game won't start. It's probably a different version: get ss_15 from the table's VPS page.");
        // two wrong, two missing
        let c = check(&ss, &[f("ss_1.bin", 11), f("ss_2.bin", 12)]);
        assert_eq!(verdict(&c, false, Of::Table).1, "Its ROM (ss_15) is missing 2 of its 4 files, and 2 more aren't the ones PinMAME expects, so the game won't start. The zip you have is probably a different version: get ss_15 from the table's VPS page.");
        // two of another version, the rest right
        let c = check(&ss, &[f("ss_1.bin", 1), f("ss_2.bin", 2), f("ss_3.bin", 13), f("ss_4.bin", 14)]);
        assert_eq!(verdict(&c, false, Of::Table).1, "2 files in its ROM (ss_15) aren't the ones PinMAME expects. It may still play, but might not look or sound right. A fresh copy of the ROM fixes it.");
        let all = [f("afm_113b.bin", 0x34fd2d7d)];
        // a set PinMAME doesn't know
        let unknown = Set { set: "afm_999".into(), ..Default::default() };
        assert_eq!(verdict(&check(&unknown, &[]), true, Of::Table), ("warn", "PinMAME doesn't know a ROM called afm_999. The table's script may name it wrongly: try Change the ROM on the table's page.".into()));
        // its parent's files from the parent's zip
        assert_eq!(verdict(&check(&afm(), &all[..1]), true, Of::Table).1, "Its 4 files match afm_113b, 3 of them from afm_113.zip, the version it's based on");
    }

    #[test]
    fn a_zips_files_from_its_index() {
        let mut bytes = Vec::new();
        {
            let mut z = zip::ZipWriter::new(Cursor::new(&mut bytes));
            z.start_file("roms/a.bin", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            std::io::Write::write_all(&mut z, b"hello").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(zip_files_in(bytes).unwrap(), [found("a.bin", b"hello")]);
    }
}
