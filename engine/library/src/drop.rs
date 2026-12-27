//! A drop as the app shows it: each download in it — a file, an archive or a
//! folder, or a folder of many downloads sorted into them — with the table it brings, matched to
//! VPS, or the library's table its files are for; each file's place, a pack's many files one row,
//! and what's there already. Nothing is copied here: `install.rs` copies, as the user chooses.
//! Ours.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::analysis::{Contents, Kind, analyse};
use crate::archive::{self, Listing, Source};
use crate::frontends::Plays;
use crate::matcher::{self, Clues};
use crate::plan::{Layout, Step, There, common_folder, plan, there};
use crate::vps::Database;

/// A table in the library (or brought by another download of the same drop), as a drop's files are
/// tied to one.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// Its file's stem: what its backglass, views and settings are named for.
    pub stem: String,
    /// The game name its script gives (its ROM).
    pub game_name: Option<String>,
    /// The names its script may hand PinUP for its pack, the likeliest first.
    pub pup_names: Vec<String>,
    /// Its VPS game.
    pub vps_game: Option<String>,
    /// The script files its script loads.
    pub helpers: Vec<String>,
    /// The music its script plays, as it names it (`BLIZZARD/01 - I Don_t Wanna Stop.mp3`).
    pub music: Vec<String>,
    /// Its table file, where it's on disk (not one inside an archive).
    pub file: Option<PathBuf>,
    /// A Future Pinball table: its files go where Future Pinball's own find them
    /// (`beside_future_pinball_table`).
    pub future_pinball: bool,
    /// A page made for its game on VPS, its table file not here yet (`file` the one it will be): a
    /// table file of its game joins it as it's added.
    pub waiting: bool,
    /// One of Pinball FX's tables, by its number there: played through Steam from no file here, it
    /// takes pictures, videos and sounds alone (`for_pinball_fx`). Files are tied to one only where
    /// they're dropped on it or it's chosen for them, never by what they are.
    pub fx: Option<u32>,
}

impl Known {
    /// The program that plays it.
    fn plays(&self) -> Plays {
        match (self.fx, self.future_pinball) {
            (Some(number), _) => Plays::PinballFx(number),
            (None, true) => Plays::FuturePinball,
            (None, false) => Plays::Vpx,
        }
    }
}

/// A page to be made for a download's game: VPS knows the game its files are for, and the library
/// has no table of it yet. Its files go in named for the game, as VPS names it, and a table file
/// of the game joins it later.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPage {
    /// Its VPS game.
    pub game: String,
    /// VPS's name for it, `Name (Maker Year)`: the stem its files are named for.
    pub stem: String,
}

/// Where a drop's downloads that bring no table of their own go (files dropped onto the window
/// after the first had gone with no table, only the first file added being tied to it, and the
/// table being added wasn't one to tie them to).
#[derive(Clone, Copy, Debug)]
pub enum Tie<'a> {
    /// Dropped on a table, its tile or its page: all of them for it.
    On(&'a Known),
    /// Dropped onto the drop window opened for a table: tied to a table being added by what they
    /// are, else to that table, as the first ones.
    Joining(&'a Known),
    /// Tied by what they are to a table being added or one in the library; else, with only one
    /// table being added and nothing saying otherwise, to that one.
    Found,
}

/// A table a download brings, matched to VPS.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableFound {
    /// Its file's name.
    pub file: String,
    pub stem: String,
    pub game_id: Option<String>,
    pub game: Option<String>,
    pub maker: Option<String>,
    pub year: Option<i32>,
    pub file_id: Option<String>,
    pub version: Option<String>,
    pub authors: Vec<String>,
    /// Found surely; else a guess the user confirms.
    pub sure: bool,
    /// How it was found, in words.
    pub how: String,
    /// The game name its script gives (its ROM), and whether its script drives PinMAME.
    pub game_name: Option<String>,
    pub pinmame: bool,
    /// The names its script may hand PinUP for its pack.
    pub pup_names: Vec<String>,
    /// The script files its script loads.
    pub helpers: Vec<String>,
    /// What its own file says of it — its table info's name, authors and version — for naming it
    /// where VPS's match is only a guess.
    pub own_name: Option<String>,
    pub own_authors: Option<String>,
    pub own_version: Option<String>,
    /// The music its script plays, as it names it.
    #[serde(skip)]
    pub music: Vec<String>,
    /// Its file, where it's on disk.
    #[serde(skip)]
    pub on_disk: Option<PathBuf>,
}

impl From<&TableFound> for Known {
    fn from(t: &TableFound) -> Known {
        Known {
            stem: t.stem.clone(),
            game_name: t.game_name.clone(),
            pup_names: t.pup_names.clone(),
            vps_game: t.game_id.clone(),
            helpers: t.helpers.clone(),
            music: t.music.clone(),
            file: t.on_disk.clone(),
            future_pinball: crate::future_pinball::is_table(Path::new(&t.file)),
            waiting: false,
            fx: None,
        }
    }
}

/// The page made for `game` on VPS, for a download's files where the library has no table of it:
/// named as VPS names the game, its machine the ROM the download names, if any.
fn page_for(db: &Database, game: &str, contents: &Contents) -> Option<Known> {
    let g = db.game(game)?;
    let stem = crate::rename::vps_name(&g.name, Some(&g.manufacturer), g.year);
    (!stem.is_empty()).then(|| Known { stem, game_name: contents.rom_hints().into_iter().next(), vps_game: Some(g.id.clone()), waiting: true, ..Known::default() })
}

/// One row of a download: a file, or a pack's many files.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// What it is, for the screens (`table`, `backglass`, `rom`, `pupPack`, …).
    pub kind: String,
    /// The same in words.
    pub label: String,
    /// The file's name, or the pack's.
    pub name: String,
    pub files: usize,
    pub size: u64,
    /// Where it goes: the file, or the pack's folder.
    pub to: Option<PathBuf>,
    /// The folder's kind, as the settings name them (`Tables`, `ROMs`, …).
    pub folder: Option<String>,
    pub note: Option<String>,
    /// `new`, `same` (there already, the same size), `some` (some of a pack's files there
    /// already), `replace` (a different file there), or `skip` (not copied: `note` says why).
    pub state: String,
    /// Ticked to begin with.
    pub include: bool,
    /// Its files, by their index in the download's steps.
    #[serde(skip)]
    pub steps: Vec<usize>,
    /// For files nothing placed, grouped by the folder they're in: that folder in the download, the
    /// files' paths kept below it wherever the user puts them.
    #[serde(skip)]
    pub under: Option<String>,
    /// What checking its files found (a ROM set's against what PinMAME expects).
    pub check: Option<RowCheck>,
    /// For a table's own settings file: the windows it sets for the table, in words (VPX would use
    /// them over the user's screens); none where it sets none.
    pub windows: Option<Vec<String>>,
    /// A picture, video or sound nothing placed, a row of its own (`media_rows`).
    pub media: Option<MediaRow>,
}

/// A picture, video or sound nothing placed, as its card in the drop window shows it: what it is,
/// the app's guess of where it goes and why, and its size.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaRow {
    /// `picture`, `video` or `sound`.
    pub kind: &'static str,
    /// The place the app guesses for it, by the places' keys; none: the table's own media.
    pub guess: Option<&'static str>,
    /// Why: `name` (its name says it), `shape` (its shape alone: to check).
    pub why: Option<&'static str>,
    /// What the guess is (`wheel`, `playfield`, `screenshot`…), placed or not.
    pub what: Option<&'static str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Its step in the download, for its picture (`pic.localhost/d/<download>/<step>`).
    pub step: usize,
}

/// The pictures of a download's media rows, read for their cards, by step.
#[derive(Clone, Default)]
pub struct Previews(pub std::sync::Arc<std::collections::HashMap<usize, Vec<u8>>>);

impl std::fmt::Debug for Previews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} pictures", self.0.len())
    }
}

/// The names of a folder of a download's pictures and videos, unplaced, opened into its files.
const MEDIA_FOLDER_WORDS: [&str; 12] = ["media", "medias", "images", "image", "pictures", "pics", "artwork", "art", "graphics", "popmedia", "screenshots", "screens"];

/// A file read into memory, for `media_rows`.
struct Collect(std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, Vec<u8>>>>, usize);

impl std::io::Write for Collect {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().entry(self.1).or_default().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Each picture, video and sound nothing placed made a row of its own, the rest of a folder
/// nothing placed staying its row: a picture read from the download (up to 16 MB, kept for its
/// card) for its shape, and what it is guessed from its name and shape (`media_guess`), the place
/// that goes among `places` (by key) its own place to begin with; ticked where its table is known.
/// The pictures read, by step.
fn media_rows(rows: &mut Vec<Row>, steps: &[Step], listing: &Listing, places: &[&'static str], table_known: bool) -> std::collections::HashMap<usize, Vec<u8>> {
    use crate::media_guess::{self, MediaType, media_type};
    let mut media: Vec<usize> = Vec::new();
    for row in rows.iter_mut().filter(|r| r.state == "unsorted") {
        // a folder keeps its shape (a pack's part, placed whole) unless its files are in it, or in
        // one folder below it named for media (`media`, `images`, `artwork`…)
        let top = row.under.clone().unwrap_or_default();
        let below = |i: usize| steps[i].from.strip_prefix(top.as_str()).unwrap_or(&steps[i].from).trim_start_matches('/').to_string();
        let parents: std::collections::BTreeSet<String> = row.steps.iter().map(|&i| below(i).rsplit_once('/').map(|(p, _)| p.to_lowercase()).unwrap_or_default()).collect();
        let plain = match parents.iter().collect::<Vec<_>>().as_slice() {
            [one] => one.is_empty() || MEDIA_FOLDER_WORDS.contains(&one.rsplit('/').next().unwrap_or(one)),
            _ => false,
        };
        if !plain {
            continue;
        }
        let (found, rest): (Vec<usize>, Vec<usize>) = row.steps.iter().partition(|&&i| media_type(&steps[i].from).is_some());
        if found.is_empty() {
            continue;
        }
        row.size = rest.iter().map(|&i| steps[i].size).sum();
        row.files = rest.len();
        row.steps = rest;
        media.extend(found);
    }
    rows.retain(|r| !(r.state == "unsorted" && r.steps.is_empty()));
    let wanted: std::collections::HashMap<&str, usize> =
        media.iter().filter(|&&i| media_type(&steps[i].from) == Some(MediaType::Picture) && steps[i].size <= 16 << 20).map(|&i| (steps[i].from.as_str(), i)).collect();
    let read = std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    if !wanted.is_empty() {
        let into = read.clone();
        let _ = listing.extract(&mut |entry| Ok(wanted.get(entry).map(|&i| Box::new(Collect(into.clone(), i)) as Box<dyn std::io::Write>)));
    }
    let read = read.borrow().clone();
    for i in media {
        let s = &steps[i];
        let Some(kind) = media_type(&s.from) else { continue };
        let shape = read.get(&i).and_then(|b| media_guess::shape(b));
        let guessed = media_guess::guess(&s.from, shape);
        let guess = guessed.and_then(|(what, _)| media_guess::place_for(what, kind, places));
        rows.push(Row {
            kind: "mediaFile".into(),
            label: capitalised(kind.key()),
            name: file_name(&s.from).to_string(),
            files: 1,
            size: s.size,
            to: None,
            folder: None,
            note: None,
            state: "media".into(),
            include: table_known,
            steps: vec![i],
            under: None,
            check: None,
            windows: None,
            media: Some(MediaRow {
                kind: kind.key(),
                guess,
                why: guess.and(guessed.map(|g| g.1)),
                what: guessed.map(|g| g.0),
                width: shape.map(|s| s.width),
                height: shape.map(|s| s.height),
                step: i,
            }),
        });
    }
    read
}

/// What checking a row's files found: how it looks — `good`, `warn` or `bad` — and in words.
#[derive(Clone, Debug, Serialize)]
pub struct RowCheck {
    pub look: &'static str,
    pub text: String,
}

/// One download of a drop.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// The dropped item it came from.
    pub source: PathBuf,
    pub name: String,
    /// What it is, in words: "a zip archive, 5 files".
    pub what: String,
    /// The table it brings; the first, when it brings several.
    pub table: Option<TableFound>,
    /// The library's table its files are for, when it brings none of its own, by its file's stem.
    pub for_table: Option<String>,
    /// The page made for its game, where the library has no table of it (`for_table` its stem).
    pub new_page: Option<NewPage>,
    /// The library's page waiting for the table it brings, by its stem: made for the game before
    /// its table came, joined by it as it's added.
    pub joins: Option<String>,
    /// How that table was found, or why none was.
    pub for_note: Option<String>,
    /// The machine (ROM) it's for.
    pub rom: Option<String>,
    /// The name its table's PinUP pack goes under.
    pub pup: Option<String>,
    /// The table's file stem its own files are named for.
    #[serde(skip)]
    pub stem: Option<String>,
    /// The name its media go under in PinballX's or PinballY's folders, where a drop's media go in
    /// one of those (`frontends::media_target`).
    #[serde(skip)]
    pub media_name: Option<String>,
    /// What else to know about it.
    pub notes: Vec<String>,
    pub rows: Vec<Row>,
    /// Its read-me's first lines.
    pub readme: Option<String>,
    /// Why it couldn't be read.
    pub error: Option<String>,
    /// It's locked with a password none at hand opens: one to be typed for it.
    pub locked: bool,
    #[serde(skip)]
    pub listing: Option<Listing>,
    #[serde(skip)]
    pub steps: Vec<Step>,
    /// The folder its table is in, or goes in: where the table's own media go.
    #[serde(skip)]
    pub table_dir: Option<PathBuf>,
    /// The program that plays its table: whose folders its media go in.
    #[serde(skip)]
    pub plays: Plays,
    /// Its media rows' pictures, read for their cards.
    #[serde(skip)]
    pub previews: Previews,
}

/// The kinds of file that are a table's own, named for it.
const COMPANIONS: [Kind; 7] = [Kind::Backglass, Kind::Pov, Kind::Physics, Kind::TableSettings, Kind::Script, Kind::BackglassPlaces, Kind::DisplayLayout];

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem(path: &str) -> &str {
    let n = file_name(path);
    n.rsplit_once('.').map_or(n, |(s, _)| s)
}

/// A RAR archive's later part (`name.part2.rar`, `name.r00`), which its first part brings.
fn later_part(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if let Some(rest) = name.strip_suffix(".rar")
        && let Some(at) = rest.rfind(".part")
    {
        return rest[at + 5..].parse::<u32>().is_ok_and(|n| n > 1);
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    ext.len() == 3 && ext.starts_with('r') && ext[1..].chars().all(|c| c.is_ascii_digit())
}

fn tables_under(dir: &Path, depth: usize) -> usize {
    let Ok(items) = std::fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for item in items.flatten() {
        let p = item.path();
        if p.is_dir() {
            if depth < 6 {
                n += tables_under(&p, depth + 1);
            }
        } else if is_table_file(&p.to_string_lossy()) {
            n += 1;
        }
    }
    n
}

/// The downloads a dropped path holds, each named, with its listing: the path itself, unless it's
/// a folder of downloads — archives at its top (a ROM set's zip beside its one table aside), or
/// tables in more than one place — when each archive is one, each folder one (sorted out the same
/// way, a PinUP pack's own folder always one), and its loose files one per table with the files
/// named for it, the rest each one of its own.
pub fn downloads_in(path: &Path) -> Vec<(String, PathBuf, Result<Listing, String>)> {
    let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
    if !path.is_dir() {
        // a part of an archive of many tables, by the place `archive_parts` gives it: that part alone
        if !path.exists()
            && let Some(file) = path.ancestors().skip(1).find(|a| a.is_file() && archive::format_of(a).is_some())
        {
            let part = archive::list(file).ok().and_then(|l| archive_parts(file, &l)).and_then(|parts| parts.into_iter().find(|(_, p, _)| p.as_os_str().eq_ignore_ascii_case(path.as_os_str())));
            return vec![part.unwrap_or_else(|| (named(path), path.to_path_buf(), Err("It isn't in its archive any more.".into())))];
        }
        let listing = archive::list(path);
        // an archive of many tables (a table maker's collection): split as a folder of them is
        if let Ok(l) = &listing
            && let Some(parts) = archive_parts(path, l)
        {
            return parts;
        }
        return vec![(named(path), path.to_path_buf(), listing)];
    }
    let mut children: Vec<PathBuf> = std::fs::read_dir(path).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    children.sort();
    // a PinUP pack's own folder is one download: the zips in it are its layouts
    if children.iter().any(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("screens.pup"))) {
        return vec![(named(path), path.to_path_buf(), archive::list(path))];
    }
    let archives: Vec<&PathBuf> = children.iter().filter(|p| p.is_file() && archive::format_of(p).is_some() && !later_part(p)).collect();
    let folders: Vec<&PathBuf> = children.iter().filter(|p| p.is_dir()).collect();
    let loose: Vec<&PathBuf> = children.iter().filter(|p| p.is_file() && archive::format_of(p).is_none()).collect();
    let loose_tables = loose.iter().filter(|p| is_table_file(&p.to_string_lossy())).count();
    let tables_in_folders: Vec<usize> = folders.iter().map(|f| tables_under(f, 0)).collect();
    let places_with_tables = loose_tables.min(1) + tables_in_folders.iter().filter(|n| **n > 0).count();
    // a zip named as PinMAME names a ROM set, beside a table, is that table's ROM
    let rom_like = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && crate::analysis::looks_like_rom_set(&named(p));
    let other_archives = archives.iter().filter(|p| !rom_like(p)).count();
    let tables_here = loose_tables + tables_in_folders.iter().sum::<usize>();
    let many = other_archives > 0 || places_with_tables > 1 || loose_tables > 1 || tables_in_folders.iter().any(|n| *n > 1) || (!archives.is_empty() && tables_here == 0);
    if !many {
        return vec![(named(path), path.to_path_buf(), archive::list(path))];
    }
    let mut out = Vec::new();
    for a in archives {
        out.push((named(a), a.clone(), archive::list(a)));
    }
    for f in folders {
        out.extend(downloads_in(f));
    }
    // loose files: each table with what's named for it; the rest each by itself
    let mut taken = vec![false; loose.len()];
    let stems: Vec<String> = loose.iter().map(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()).collect();
    for (i, p) in loose.iter().enumerate() {
        if !is_table_file(&p.to_string_lossy()) {
            continue;
        }
        let mut entries = Vec::new();
        for (j, q) in loose.iter().enumerate() {
            if !taken[j] && (j == i || stems[j] == stems[i]) {
                taken[j] = true;
                let meta = std::fs::metadata(q).ok();
                let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                entries.push(archive::Entry { path: named(q), size: meta.map_or(0, |m| m.len()), modified });
            }
        }
        out.push((named(p), (*p).clone(), Ok(Listing { source: Source::Folder(path.to_path_buf()), entries })));
    }
    for (j, q) in loose.iter().enumerate() {
        if !taken[j] {
            out.push((named(q), (*q).clone(), archive::list(q)));
        }
    }
    out
}

/// Where an archive inside a download is copied out to be read as a download of its own, while the
/// drop window shows it (`inner_downloads`): a folder for each, named for the process and a count.
pub fn passing_folder() -> PathBuf {
    std::env::temp_dir().join("vpi-drop-inner")
}

/// The passing copies among `sources`, downloads' files, taken away (the drop window closed, or
/// showing another drop): each copy's own folder in `passing_folder`.
pub fn let_go<'a>(sources: impl IntoIterator<Item = &'a Path>) {
    let folder = passing_folder();
    for source in sources {
        if let Some(own) = source.parent().filter(|p| p.parent() == Some(folder.as_path())) {
            let _ = std::fs::remove_dir_all(own);
        }
    }
}

/// The passing copies a process no longer running left behind (one that ended while its drop window
/// showed some): their folders, named for the process.
pub fn clear_passing() {
    let running: Vec<u32> = crate::processes::running_with_ids().into_iter().map(|(id, _)| id).collect();
    for entry in std::fs::read_dir(passing_folder()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let by = name.split('-').next().and_then(|id| id.parse::<u32>().ok());
        if by.is_none_or(|id| !running.contains(&id)) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether a download's files are a ROM set's: its ROM files, beside what's to read.
fn is_rom_set(contents: &Contents) -> bool {
    contents.files.iter().any(|(_, k)| *k == Kind::Rom) && contents.files.iter().all(|(_, k)| matches!(k, Kind::Rom | Kind::Readme))
}

/// The archives inside the downloads `items` whose files aren't a ROM set — a PinUP pack zipped
/// inside a download of a table's packs, named for its ROM as packs are — each a download of its own
/// after the one holding it, which leaves it out: read where it's on disk, else copied out to a
/// passing file first (`passing_folder`, taken away by `let_go`). A ROM set's zip stays its
/// download's, as do the zips inside a PinUP pack (its layouts), and an archive that can't be read.
pub fn inner_downloads(items: Vec<(String, PathBuf, Result<Listing, String>)>) -> Vec<(String, PathBuf, Result<Listing, String>)> {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let mut out = Vec::new();
    for (name, source, listing) in items {
        let Ok(mut listing) = listing else {
            out.push((name, source, listing));
            continue;
        };
        let inner: Vec<archive::Entry> = crate::analysis::analyse(&listing)
            .files
            .into_iter()
            .filter(|(e, kind)| matches!(kind, Kind::InnerArchive | Kind::Rom) && archive::format_of(Path::new(&e.path)).is_some())
            .map(|(e, _)| e)
            .collect();
        let mut opened = Vec::new();
        for e in inner {
            let (path, passing) = match on_disk(&listing, &e) {
                Some(p) => (p, None),
                // one too big for the room the temp folder's drive has left stays in its download
                None if !archive::room_in_temp(e.size) => continue,
                None => {
                    let own = passing_folder().join(format!("{}-{}", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
                    let to = own.join(file_name(&e.path));
                    let copied = std::fs::create_dir_all(&own)
                        .map_err(|x| x.to_string())
                        .and_then(|_| std::fs::File::create(&to).map_err(|x| x.to_string()))
                        .and_then(|mut f| listing.copy_out(&e.path, &mut f, archive::copy_limit(e.size)));
                    if copied.is_err() {
                        let _ = std::fs::remove_dir_all(&own);
                        continue;
                    }
                    (to, Some(own))
                }
            };
            match archive::list(&path) {
                Ok(l) if !is_rom_set(&crate::analysis::analyse(&l)) => {
                    listing.entries.retain(|x| x.path != e.path);
                    opened.push((format!("{} (inside {name})", file_name(&e.path)), path, Ok(l)));
                }
                _ => {
                    if let Some(own) = passing {
                        let _ = std::fs::remove_dir_all(own);
                    }
                }
            }
        }
        out.push((name, source, Ok(listing)));
        out.extend(opened);
    }
    out
}

/// A download's own file on disk, where it's a part of an archive (`archive_parts`): the archive.
pub fn dropped_file(source: &Path) -> &Path {
    source.ancestors().find(|a| a.exists()).unwrap_or(source)
}

/// One part of an archive: its name, the entry it's known by inside the archive, its entries.
type Part = (String, String, Vec<usize>);

/// The downloads an archive holds, where it holds more than one table: split as a folder of them is
/// (`downloads_in`) — each table with the files beside it named for it; a folder holding one table
/// that table's download, all of it; a folder of several split the same way; a folder holding no
/// table with the table beside it whose name it begins, a word of its own (`Diablo.UltraDMD` with
/// `Diablo Pinball (Original 2017).vpx`), else by itself; the rest each by itself. Each part named
/// for its table, folder or file, its place the archive's path with that entry's inside it, which
/// `downloads_in` takes back to that part alone. None where the archive holds one table or none.
fn archive_parts(path: &Path, listing: &Listing) -> Option<Vec<(String, PathBuf, Result<Listing, String>)>> {
    let entries: Vec<String> = listing.entries.iter().map(|e| e.path.replace('\\', "/")).collect();
    if entries.iter().filter(|p| is_table_file(p)).count() < 2 {
        return None;
    }
    let mut parts: Vec<Part> = Vec::new();
    split_folder("", &entries, &mut parts, 0);
    let place = |inside: &str| inside.split('/').filter(|s| !s.is_empty()).fold(path.to_path_buf(), |p, s| p.join(s));
    Some(
        parts
            .into_iter()
            .map(|(name, inside, of)| {
                let entries = of.iter().map(|&i| listing.entries[i].clone()).collect();
                (name, place(&inside), Ok(Listing { source: listing.source.clone(), entries }))
            })
            .collect(),
    )
}

/// Whether a file is a table: VPX's, or Future Pinball's.
fn is_table_file(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, x)| x.eq_ignore_ascii_case("vpx") || x.eq_ignore_ascii_case("fpt"))
}

/// The parts of an archive's folder `dir` (`""`, its top, or a folder's path with its `/`), as
/// `archive_parts` makes them, each by its entries' places in `entries`; `depth` folders down, a
/// folder below `SPLIT_DEPTH` one part, however many tables it holds (an archive's folders can nest
/// thousands deep).
fn split_folder(dir: &str, entries: &[String], out: &mut Vec<Part>, depth: usize) {
    let under: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].len() > dir.len() && entries[i].starts_with(dir) && !entries[i].ends_with('/')).collect();
    let rest = |i: usize| &entries[i][dir.len()..];
    let loose: Vec<usize> = under.iter().copied().filter(|&i| !rest(i).contains('/')).collect();
    let mut folders: Vec<&str> = Vec::new();
    for &i in &under {
        if let Some((f, _)) = rest(i).split_once('/')
            && !folders.contains(&f)
        {
            folders.push(f);
        }
    }
    let stem_of = |i: usize| {
        let n = rest(i);
        n.rsplit_once('.').map_or(n, |(s, _)| s).to_lowercase()
    };
    // the tables here, each with the files beside it named for it
    let mut taken = vec![false; entries.len()];
    let mut tables: Vec<Part> = Vec::new();
    for &i in loose.iter().filter(|&&i| is_table_file(&entries[i])) {
        let stem = stem_of(i);
        let mut of = Vec::new();
        for &j in &loose {
            if !taken[j] && (j == i || stem_of(j) == stem) {
                taken[j] = true;
                of.push(j);
            }
        }
        tables.push((rest(i).to_string(), entries[i].clone(), of));
    }
    let mut alone: Vec<Part> = Vec::new();
    for f in folders {
        let inside = format!("{dir}{f}/");
        let all: Vec<usize> = under.iter().copied().filter(|&i| entries[i].starts_with(&inside)).collect();
        let held: Vec<usize> = all.iter().copied().filter(|&i| is_table_file(&entries[i])).collect();
        match held.len() {
            0 => {
                // with the table here whose name it begins, else by itself
                let base = f.split('.').next().unwrap_or(f).trim().to_lowercase();
                let named: Vec<usize> = (0..tables.len()).filter(|&k| begins_with_word(&tables[k].0.to_lowercase(), &base)).collect();
                if base.chars().count() >= 3 && named.len() == 1 {
                    tables[named[0]].2.extend(all);
                } else {
                    alone.push((f.to_string(), inside.trim_end_matches('/').to_string(), all));
                }
            }
            1 => {
                let name = entries[held[0]].rsplit('/').next().unwrap_or(&entries[held[0]]).to_string();
                out.push((name, entries[held[0]].clone(), all));
            }
            _ if depth < SPLIT_DEPTH => split_folder(&inside, entries, out, depth + 1),
            _ => out.push((f.to_string(), inside.trim_end_matches('/').to_string(), all)),
        }
    }
    out.extend(tables);
    out.extend(alone);
    for &j in &loose {
        if !taken[j] {
            out.push((rest(j).to_string(), entries[j].clone(), vec![j]));
        }
    }
}

/// How many folders down an archive's folders are split into a part each.
const SPLIT_DEPTH: usize = 8;

/// Whether `name` begins with `word`, as a word of its own: what follows it isn't a letter or digit.
fn begins_with_word(name: &str, word: &str) -> bool {
    !word.is_empty() && name.starts_with(word) && !name[word.len()..].chars().next().is_some_and(char::is_alphanumeric)
}

/// The screens' name for a kind of file.
pub fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Table => "table",
        Kind::OldTable => "oldTable",
        Kind::FuturePinball => "futurePinball",
        Kind::Backglass => "backglass",
        Kind::BackglassPlaces => "backglassPlaces",
        Kind::DisplayLayout => "displayLayout",
        Kind::Pov => "pov",
        Kind::Physics => "physics",
        Kind::TableSettings => "tableSettings",
        Kind::Script => "script",
        Kind::HelperScript => "helperScript",
        Kind::Patch => "patch",
        Kind::Rom => "rom",
        Kind::PupPack => "pupPack",
        Kind::AltSound => "altSound",
        Kind::Colouring(_) => "coloring",
        Kind::DmdFolder => "dmdFolder",
        Kind::Music => "music",
        Kind::Nvram => "nvram",
        Kind::PinmameSettings => "pinmameSettings",
        Kind::BamSettings => "bamSettings",
        Kind::Media => "media",
        Kind::TablePicture => "tablePicture",
        Kind::Manual => "manual",
        Kind::Readme => "readme",
        Kind::InnerArchive => "innerArchive",
        Kind::Other => "other",
    }
}

/// The folder a kind of file goes into, as the settings' Folders page names them.
fn folder_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Rom => "ROMs",
        Kind::PupPack => "PinUP packs",
        Kind::AltSound => "AltSound packs",
        Kind::Colouring(_) => "Color files",
        Kind::Nvram | Kind::PinmameSettings => "Machines' memory",
        Kind::HelperScript => "Scripts",
        Kind::Music => "Music",
        Kind::Media => "PinUP Popper's media",
        Kind::FuturePinball | Kind::BamSettings => "Future Pinball",
        _ => "Tables",
    }
}

fn capitalised(text: &str) -> String {
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The playfield window's size as the main settings have it, for where a window inside it sits;
/// 1920 × 1080 where they say nothing.
fn playfield_size() -> (i32, i32) {
    let entries = vpi_settings::read_all();
    let size = |k: &str, default: i32| vpi_settings::get(&entries, "Player", k).and_then(vpi_settings::vpx_float).map_or(default, |v| v as i32);
    (size("PlayfieldWidth", 1920), size("PlayfieldHeight", 1080))
}

/// The windows a table's own settings file sets, each in words (`Backglass: inside the playfield, at
/// its top`), a window inside the playfield placed within one of `playfield`'s size; none where it
/// sets none.
pub fn windows_in_words(text: &str, playfield: (i32, i32)) -> Option<Vec<String>> {
    let entries = vpi_settings::parse_ini(text);
    let said: Vec<String> = vpi_settings::window_settings(&entries)
        .into_iter()
        .map(|(section, prefix, _)| {
            let window = match section {
                "Player" => "Playfield",
                "ScoreView" => "Score display",
                other => other,
            };
            let words = vpi_settings::window_in_words(&entries, section, prefix, playfield);
            let mut w = words.chars();
            let words = w.next().map(|f| f.to_lowercase().collect::<String>() + w.as_str()).unwrap_or_default();
            format!("{window}: {words}")
        })
        .collect();
    (!said.is_empty()).then_some(said)
}

/// A program, or a file Windows runs as one (`.exe`, `.dll`, a batch file, a shortcut…): nothing
/// placed such a file is never put in place from a download, wherever the user would put it, as one
/// planted beside the tables would run with VPX or the app's next look for it.
fn is_program(path: &str) -> bool {
    const RUN: [&str; 17] = ["exe", "dll", "com", "scr", "msi", "msp", "bat", "cmd", "ps1", "lnk", "cpl", "sys", "hta", "pif", "vbe", "wsf", "jar"];
    file_name(path).rsplit_once('.').is_some_and(|(_, e)| RUN.iter().any(|r| e.eq_ignore_ascii_case(r)))
}

/// A download's rows: each file its own, a pack's files one; a program nothing placed none.
fn rows_of(steps: &[Step]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let pack = |k: Kind| matches!(k, Kind::PupPack | Kind::AltSound | Kind::DmdFolder | Kind::Music);
    for (i, s) in steps.iter().enumerate() {
        if s.to.is_none() && s.kind == Kind::Other && is_program(&s.from) {
            continue;
        }
        // what nothing placed at the download's top, a picture or video say: one row each, for the
        // user to place (PinUP Popper's media folders among the places)
        if s.to.is_none() && matches!(s.kind, Kind::Other | Kind::Media) && !s.from.contains('/') {
            rows.push(Row {
                kind: "folder".into(),
                label: "Not sorted".into(),
                name: s.from.clone(),
                files: 1,
                size: s.size,
                to: None,
                folder: None,
                note: Some("where it goes is for you to choose".into()),
                state: String::new(),
                include: false,
                steps: vec![i],
                under: Some(String::new()),
                check: None,
                windows: None,
                media: None,
            });
            continue;
        }
        // what nothing placed, in a folder of the download: one row a folder
        if s.to.is_none()
            && matches!(s.kind, Kind::Other | Kind::Media)
            && let Some((top, _)) = s.from.split_once('/')
        {
            if let Some(row) = rows.iter_mut().find(|r| r.under.as_deref() == Some(top)) {
                row.files += 1;
                row.size += s.size;
                row.steps.push(i);
            } else {
                rows.push(Row {
                    kind: "folder".into(),
                    label: "Not sorted".into(),
                    name: top.to_string(),
                    files: 1,
                    size: s.size,
                    to: None,
                    folder: None,
                    note: Some("where these go is for you to choose".into()),
                    state: String::new(),
                    include: false,
                    steps: vec![i],
                    under: Some(top.to_string()),
                    check: None,
                    windows: None,
                    media: None,
                });
            }
            continue;
        }
        // a pack going into a kept folder, another version of one the download brings, a row of its own
        let kept_of = |st: &Step| st.to.as_deref().and_then(crate::versions::place_of_kept).map(|(_, id)| id);
        if pack(s.kind)
            && let Some(row) = rows.iter_mut().find(|r| r.kind == kind_key(s.kind) && r.under.is_none() && kept_of(&steps[r.steps[0]]) == kept_of(s))
        {
            row.files += 1;
            row.size += s.size;
            row.steps.push(i);
            continue;
        }
        rows.push(Row {
            kind: kind_key(s.kind).into(),
            label: capitalised(s.kind.describe()),
            name: file_name(&s.from).to_string(),
            files: 1,
            size: s.size,
            to: s.to.clone(),
            folder: s.to.as_ref().map(|_| folder_name(s.kind).to_string()),
            note: s.note.clone(),
            state: String::new(),
            include: false,
            steps: vec![i],
            under: None,
            check: None,
            windows: None,
            media: None,
        });
    }
    for row in &mut rows {
        let of: Vec<&Step> = row.steps.iter().map(|&i| &steps[i]).collect();
        if row.under.is_none() && (row.files > 1 || pack(of[0].kind)) {
            row.to = common_folder(of.iter().filter_map(|s| s.to.as_deref()));
            row.name = row.to.as_ref().and_then(|t| t.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| row.name.clone());
        }
        let theres: Vec<There> = of.iter().filter(|s| s.to.is_some()).map(|s| there(s)).collect();
        if row.under.is_some() {
            row.state = "unsorted".into();
            continue;
        }
        // another version kept: named for what it's a version of
        if let Some((place, _)) = of[0].to.as_deref().and_then(crate::versions::place_of_kept) {
            row.label = format!("{}, another version", capitalised(of[0].kind.describe()));
            row.name = place.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| row.name.clone());
        }
        row.state = if theres.is_empty() {
            "skip"
        } else if theres.iter().any(|t| matches!(t, There::Different | There::Named)) {
            "replace"
        } else if theres.iter().all(|t| *t == There::SameSize) {
            "same"
        } else if theres.contains(&There::SameSize) {
            "some"
        } else {
            "new"
        }
        .into();
        // a coloring where another one is there under another name: there already, a different one
        if row.state == "new"
            && matches!(of[0].kind, Kind::Colouring(_))
            && let Some(dir) = of[0].to.as_deref().and_then(Path::parent)
            && std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| is_colour_file(&e.path()))
        {
            row.state = "replace".into();
            let said = "another coloring is there for this ROM".to_string();
            row.note = Some(match row.note.take() {
                Some(n) => format!("{n}; {said}"),
                None => said,
            });
        }
        // a picture for the table changes how it looks: offered, not ticked
        row.include = matches!(row.state.as_str(), "new" | "some" | "replace") && of[0].kind != Kind::TablePicture;
    }
    rows
}

/// One of a coloring's own files: Serum's, PIN2DMD's.
fn is_colour_file(path: &Path) -> bool {
    path.is_file() && path.extension().is_some_and(|e| ["crz", "crom", "cromc", "pal", "vni", "pac"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// What a source is, in words.
fn described(listing: &Listing, files: usize) -> String {
    let n = |k: usize| if k == 1 { "1 file".to_string() } else { format!("{k} files") };
    match &listing.source {
        Source::Folder(_) if listing.entries.len() < 6 && listing.entries.iter().all(|e| !e.path.contains('/')) => n(files),
        Source::Folder(_) => format!("a folder, {}", n(files)),
        Source::Archive(a) if a.parts.len() > 1 => format!("a {} in {} parts, {}", a.format.describe(), a.parts.len(), n(files)),
        Source::Archive(a) => format!("a {}, {}", a.format.describe(), n(files)),
        Source::File(_) => "a file".into(),
    }
}

/// Why no table was found for a download's files.
enum Untied {
    /// They're for a game VPS knows that the library has no table of: the game, and why, in words.
    NotHere { game: String, why: String },
    /// Nothing says which.
    Unknown,
}

impl Untied {
    fn said(self) -> String {
        match self {
            Untied::NotHere { why, .. } => why,
            Untied::Unknown => "which table it's for: to choose".into(),
        }
    }
}

/// The library's table a download's files are for, when it brings none: the one its backglass or
/// settings are named for, the one whose script gives the ROM it names, the one whose script asks
/// PinUP for its pack, the one of the game VPS finds by its name — with how it was found.
fn table_for<'a>(contents: &Contents, known: &'a [Known], db: &Database) -> Result<(&'a Known, String), Untied> {
    let companion = contents.files.iter().find(|(_, k)| COMPANIONS.contains(k)).map(|(e, _)| stem(&e.path).to_string());
    if let Some(s) = &companion
        && let Some(k) = known.iter().find(|k| k.stem.eq_ignore_ascii_case(s))
    {
        return Ok((k, "named for it".into()));
    }
    // a script a table's script loads (KISS's own `KISSCore.vbs`)
    for (e, k) in &contents.files {
        if *k == Kind::Script
            && let Some(k) = known.iter().find(|k| k.helpers.iter().any(|h| h.eq_ignore_ascii_case(file_name(&e.path))))
        {
            return Ok((k, format!("by a script its table loads, {}", file_name(&e.path))));
        }
    }
    let hints = contents.rom_hints();
    for h in &hints {
        let by_rom: Vec<&Known> = known.iter().filter(|k| k.game_name.as_deref().is_some_and(|g| g.eq_ignore_ascii_case(h))).collect();
        if let [first, rest @ ..] = by_rom.as_slice() {
            let also = if rest.is_empty() { String::new() } else { format!(" (or {} more tables of it)", rest.len()) };
            return Ok((first, format!("by its ROM, {h}{also}")));
        }
        if let Some(k) = known.iter().find(|k| k.pup_names.iter().any(|p| p.eq_ignore_ascii_case(h))) {
            return Ok((k, format!("by the name its script asks PinUP for, {h}")));
        }
    }
    if let Some(s) = &companion
        && let Some((game, d)) = matcher::game_by_file_name(db, s)
        && d <= matcher::CONFIRMING
    {
        if let Some(k) = known.iter().find(|k| k.vps_game.as_deref() == Some(game.id.as_str())) {
            return Ok((k, format!("by its game on VPS, {}", game.name)));
        }
        return Err(Untied::NotHere { game: game.id.clone(), why: format!("for {} on VPS, which isn't in your library", game.name) });
    }
    // a name holding a table's whole game name as VPS has it, letters only, a release's words
    // beside it ("Diablo Pinball v4 16.9 With Full DMD", Diablo Pinball's): the longest such name
    if let Some(s) = &companion {
        let name = letters(s);
        let holds = known
            .iter()
            .filter_map(|k| {
                let g = db.game(k.vps_game.as_deref()?)?;
                let n = letters(&g.name);
                (n.len() >= 6 && name.contains(&n)).then_some((k, g, n.len()))
            })
            .max_by_key(|(_, _, len)| *len);
        if let Some((k, g, _)) = holds {
            return Ok((k, format!("by its name, {}'s", g.name)));
        }
    }
    Err(Untied::Unknown)
}

/// A name's letters, lower case.
fn letters(text: &str) -> String {
    text.chars().filter(char::is_ascii_alphabetic).collect::<String>().to_lowercase()
}

/// A lone file whose name speaks of another game than `table`'s, the table being added with it: the
/// game nearest its name on VPS shares no word of its own with the table's game.
fn names_another(contents: &Contents, table: &Known, db: &Database) -> bool {
    let Some(name) = contents.files.iter().find(|(_, k)| COMPANIONS.contains(k)).map(|(e, _)| stem(&e.path).to_string()) else { return false };
    let Some(own) = table.vps_game.as_deref().and_then(|g| db.game(g)) else { return false };
    let Some((nearest, d)) = matcher::game_by_file_name(db, &name) else { return false };
    let words = |t: &str| -> Vec<String> {
        t.to_lowercase().split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() >= 3 && !["the", "and", "pinball", "edition", "original", "remix", "limited"].contains(w)).map(str::to_string).collect()
    };
    let theirs = words(&own.name);
    d < 10.0 && nearest.id != own.id && !words(&nearest.name).iter().any(|w| theirs.contains(w))
}

/// A backglass in a download whose name VPS knows for another machine than `game`'s, the table it
/// goes with (one ROM can serve two machines: AC/DC's Premium and its LUCI share theirs): a note
/// to check it before it's added.
fn backglass_of_another(contents: &Contents, game: Option<&str>, db: &Database) -> Option<String> {
    let game = db.game(game?)?;
    let backglass = contents.files.iter().find(|(_, k)| *k == Kind::Backglass).map(|(e, _)| stem(&e.path))?;
    let (other, d) = matcher::game_by_file_name(db, backglass)?;
    let named = |g: &crate::vps::Game| match g.year {
        Some(y) => format!("{} ({} {y})", g.name, g.manufacturer),
        None => g.name.clone(),
    };
    (d <= matcher::CONFIRMING && other.id != game.id).then(|| format!("Its backglass looks like it's for {}, but the table is {}: check it's the one you want", named(other), named(game)))
}

/// The places a file nothing placed can be put, by the screens' name for each, for a download:
/// the table's folder, its music folder, VPX's scripts, its PinUP pack's folder, its machine's
/// AltSound, colour and ROM folders — those the download's table and machine allow. For one of
/// Pinball FX's tables, its pictures', videos' and sounds' alone.
pub fn places(d: &Download, layout: &Layout) -> Vec<(&'static str, String, PathBuf)> {
    // a kind of media in words, as the table's own: `Its wheel`
    let its = |label: &str| format!("Its {}", label.trim_start_matches("PinUP Popper: "));
    if matches!(d.plays, Plays::PinballFx(_)) {
        let Some(home) = crate::pinball_fx::MediaHome::of(layout) else { return Vec::new() };
        return crate::plan::MEDIA_FOLDERS.iter().map(|&(k, label, folder)| (k, its(label), home.folder.join(folder))).collect();
    }
    // the folder its table is in: Future Pinball's own tables folder, a game's, or the tables' own
    let dir = d.table_dir.clone().unwrap_or_else(|| layout.tables.clone());
    let mut out = vec![("tables", "Beside the table".to_string(), dir.clone())];
    // VPX's alone: the music its table's script plays, the scripts its tables share
    if d.plays == Plays::Vpx {
        out.push(("music", "The table's music folder".into(), dir.join("music")));
        out.push(("scripts", "VPX's scripts".into(), layout.scripts.clone()));
    }
    // names from the table's script or the download, each one plain name: none climbs out of the
    // folder it's for
    let plain = |n: &&str| crate::installed::plain_name(n);
    if let Some(p) = d.pup.as_deref().or(d.rom.as_deref()).filter(plain) {
        out.push(("pupPack", "Its PinUP pack".into(), layout.pup_videos.join(p)));
        // its attract videos, where the pack plays some at random (`Attract Randomizer`)
        if let Some(attract) = std::fs::read_dir(layout.pup_videos.join(p)).into_iter().flatten().flatten().map(|e| e.path()).find(|f| f.is_dir() && f.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Attract Randomizer"))) {
            out.push(("pupAttract", "Its PinUP pack's attract videos".into(), attract));
        }
    }
    if let Some(r) = d.rom.as_deref().filter(plain) {
        out.push(("altSound", "Its machine's AltSound".into(), layout.vpinmame.join("altsound").join(r)));
        out.push(("colour", "Its machine's color files".into(), layout.vpinmame.join("altcolor").join(r)));
        out.push(("roms", "ROMs".into(), layout.vpinmame.join("roms")));
    }
    // the table's own media, beside it, shown on its page; and its screenshots
    if let Some(stem) = d.stem.as_deref().filter(plain) {
        out.push(("tableMedia", "The table's media".into(), dir.join(format!("{stem} media"))));
        if let Some(data) = std::env::var_os("APPDATA") {
            out.push(("screenshots", "The table's screenshots".into(), PathBuf::from(data).join("Visual Pinball Infinite").join("Screenshots").join(stem)));
        }
    }
    // the media folders of the front end a drop's media go in, for media nothing could tell the
    // screen of: its files named for the table as they go in
    if d.stem.is_some() {
        match crate::frontends::media_target_for(layout, d.plays) {
            // the library's own, where there's no PinUP Popper (`frontends::own_media`): the
            // table's own wheel, playfield and the rest
            Some(crate::frontends::Target::Popper(root)) if crate::frontends::own_media(layout) => {
                out.extend(crate::plan::MEDIA_FOLDERS.iter().map(|&(k, label, folder)| (k, its(label), root.join(folder))))
            }
            Some(crate::frontends::Target::Popper(root)) => out.extend(crate::plan::MEDIA_FOLDERS.iter().map(|&(k, label, folder)| (k, label.to_string(), root.join(folder)))),
            Some(crate::frontends::Target::Other(fe)) => {
                out.extend(crate::frontends::PLACES.iter().filter_map(|&(k, words, kind, video)| Some((k, format!("{}: {words}", fe.front.name()), fe.place(kind, video)?))));
            }
            None => {}
        }
    }
    out
}

/// A table file read and matched to VPS.
fn found(listing: &Listing, entry: &archive::Entry, db: &Database) -> (TableFound, Option<String>) {
    let read = crate::table::read_in(listing, entry);
    let mut note = None;
    let facts = match read {
        Ok(f) => f,
        Err(e) => {
            note = Some(format!("its table file couldn't be read ({e}): matched by its name alone"));
            crate::table::TableFacts { clues: Clues { file_name: stem(&entry.path).to_string(), ..Default::default() }, ..Default::default() }
        }
    };
    let m = matcher::match_table(db, &facts.clues);
    let t = TableFound {
        file: file_name(&entry.path).to_string(),
        stem: stem(&entry.path).to_string(),
        game_id: m.game.map(|g| g.id.clone()),
        game: m.game.map(|g| g.name.clone()),
        maker: m.game.map(|g| g.manufacturer.clone()).filter(|s| !s.is_empty()),
        year: m.game.and_then(|g| g.year),
        file_id: m.table_file.map(|f| f.id.clone()),
        version: m.table_file.and_then(|f| f.version.clone()),
        authors: m.table_file.map(|f| f.authors.clone()).unwrap_or_default(),
        sure: m.game.is_some() && m.found.sure(),
        how: if m.game.is_some() { m.found.describe().to_string() } else { "not found on VPS".to_string() },
        game_name: facts.game_name.clone(),
        pinmame: facts.pinmame,
        pup_names: facts.pup_names.clone(),
        helpers: facts.helpers.clone(),
        own_name: facts.clues.info_name.clone().filter(|n| !n.trim().is_empty() && !["table1", "visual pinball demo table"].contains(&n.trim().to_lowercase().as_str())),
        own_authors: facts.clues.info_authors.clone().filter(|a| !a.trim().is_empty()),
        own_version: facts.clues.info_version.clone().filter(|v| !v.trim().is_empty()),
        music: facts.music.clone(),
        on_disk: on_disk(listing, entry),
    };
    (t, note)
}

/// The table a download brings: its VPX table (the first, where it brings several), else its
/// Future Pinball table (`found_future_pinball`).
fn table_brought(listing: &Listing, contents: &Contents, db: &Database) -> Option<(TableFound, Option<String>)> {
    if let Some(e) = contents.tables().first() {
        return Some(found(listing, e, db));
    }
    let fpt = contents.files.iter().find(|(e, k)| *k == Kind::FuturePinball && crate::future_pinball::is_table(Path::new(&e.path)))?;
    Some(found_future_pinball(listing, &fpt.0, db))
}

/// A Future Pinball table a drop brings, as `found` gives a VPX table: matched to VPS by its file's
/// name among the games VPS lists a Future Pinball table file for, as the library matches its
/// tables (`future_pinball::match_of`); its file isn't read (nothing of it is a VPX table's).
fn found_future_pinball(listing: &Listing, entry: &archive::Entry, db: &Database) -> (TableFound, Option<String>) {
    let m = crate::future_pinball::match_of(db, stem(&entry.path));
    let near = m.distance <= matcher::NOT_FOUND;
    let game = m.game.filter(|_| near);
    let file = m.table_file.filter(|_| near);
    let t = TableFound {
        file: file_name(&entry.path).to_string(),
        stem: stem(&entry.path).to_string(),
        game_id: game.map(|g| g.id.clone()),
        game: game.map(|g| g.name.clone()),
        maker: game.map(|g| g.manufacturer.clone()).filter(|s| !s.is_empty()),
        year: game.and_then(|g| g.year),
        file_id: file.map(|f| f.id.clone()),
        version: file.and_then(|f| f.version.clone()),
        authors: file.map(|f| f.authors.clone()).unwrap_or_default(),
        sure: game.is_some() && m.found.sure(),
        how: if game.is_some() { m.found.describe().to_string() } else { "not found on VPS".to_string() },
        game_name: None,
        pinmame: false,
        pup_names: Vec::new(),
        helpers: Vec::new(),
        own_name: None,
        own_authors: None,
        own_version: None,
        music: Vec::new(),
        on_disk: on_disk(listing, entry),
    };
    (t, None)
}

/// A Future Pinball table's files put where Future Pinball's own find them, the plan having put
/// them beside VPX's tables: its B2S backglass, and B2S's screen file for it, beside it in Future
/// Pinball's tables folder under the names they came with (B2S looks for the name the table's
/// script gives it, in the folder the table plays from); its manual beside it, as the plan named it;
/// what only a VPX table has — its views, physics, settings, script, pictures — left out.
fn beside_future_pinball_table(steps: &mut [Step], layout: &Layout, stem: &str) {
    media_for_future_pinball(steps, layout);
    let tables = layout.future_pinball.as_ref().map(|fp| fp.join("Tables"));
    let missing = format!("for {stem}, a Future Pinball table: Future Pinball isn't found on this PC");
    for s in steps.iter_mut() {
        match s.kind {
            Kind::Backglass | Kind::BackglassPlaces => {
                s.to = tables.as_ref().map(|t| t.join(file_name(&s.from)));
                s.note = Some(if tables.is_some() { "beside its Future Pinball table, under the name it came with: B2S looks for the one the table's script gives it".into() } else { missing.clone() });
            }
            Kind::Manual => {
                s.to = tables.as_ref().zip(s.to.as_deref().and_then(Path::file_name)).map(|(t, n)| t.join(n));
                s.note = Some(if tables.is_some() { "to read, kept beside its Future Pinball table".into() } else { missing.clone() });
            }
            Kind::Pov | Kind::Physics | Kind::TableSettings | Kind::Script | Kind::DisplayLayout | Kind::TablePicture => {
                s.to = None;
                s.note = Some("a VPX table's file: this table plays in Future Pinball".into());
            }
            _ => {}
        }
    }
}

/// A download's files for one of Pinball FX's tables, which plays from no file here: its media, told
/// by the words in their names, in the library's folders for Pinball FX's tables, named for the
/// table (`name`) and numbered as PinUP Popper numbers them; every other file a table would have
/// left out, saying why; a read-me, and what nothing told, as they were.
fn for_pinball_fx(steps: &mut [Step], layout: &Layout, name: &str) {
    let home = crate::pinball_fx::MediaHome::of(layout);
    let mut named: std::collections::HashMap<(&'static str, String), usize> = std::collections::HashMap::new();
    for s in steps.iter_mut() {
        match (s.kind, crate::plan::media_folder(&s.from), &home) {
            (Kind::Media, Some(folder), Some(home)) => {
                let ext = s.from.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
                let n = named.entry((folder, ext.to_lowercase())).or_insert(0);
                let file = if *n == 0 { format!("{name}.{ext}") } else { format!("{name}{:02}.{ext}", *n) };
                *n += 1;
                s.to = Some(home.folder.join(folder).join(file));
                s.note = Some(format!("the table's own {} media, named for its table", crate::plan::media_label(folder)));
            }
            (Kind::Media, ..) => {
                s.to = None;
                s.note = Some("which of its pictures or videos it is, to choose".into());
            }
            (Kind::Other | Kind::Readme, ..) => {}
            _ => {
                s.to = None;
                s.note = Some("not for one of Pinball FX's tables, which takes pictures, videos and sounds alone: its game's files are Pinball FX's own".into());
            }
        }
    }
}

/// A Future Pinball table's front-end media where the front ends keep its program's, the plan
/// having put them in their VPX ones: PinUP Popper's Future Pinball emulator's folders (its
/// `DirMedia`, `POPMedia\Future Pinball` as Popper sets it up), PinballX's and PinballY's Future
/// Pinball systems'; the folders they share between systems as they are; none in a front end with
/// no Future Pinball system playing Future Pinball's tables.
fn media_for_future_pinball(steps: &mut [Step], layout: &Layout) {
    let Some(fp_tables) = layout.future_pinball.as_ref().map(|f| f.join("Tables")) else { return };
    let popper_vpx = crate::installed::pop_media(layout);
    let popper_fp = crate::frontends::popper_folder(layout, Plays::FuturePinball);
    let vpx_fronts = crate::frontends::find(layout);
    let fp_fronts = crate::frontends::find_future_pinball(layout, &fp_tables);
    for s in steps.iter_mut().filter(|s| s.kind == Kind::Media) {
        let Some(to) = s.to.clone() else { continue };
        if let Some(rest) = popper_vpx.as_deref().and_then(|vpx| to.strip_prefix(vpx).ok()) {
            match &popper_fp {
                Some(fp) => s.to = Some(fp.join(rest)),
                None => {
                    s.to = None;
                    s.note = Some("front-end media for a Future Pinball table: PinUP Popper has no Future Pinball media folder".into());
                }
            }
            continue;
        }
        let Some(fe) = vpx_fronts.iter().find(|f| to.starts_with(&f.media)) else { continue };
        match fp_fronts.iter().find(|f| f.front == fe.front) {
            Some(fp) => s.to = to.strip_prefix(&fe.media).ok().map(|rest| fp.media.join(rest)),
            None => {
                s.to = None;
                s.note = Some(format!("front-end media for a Future Pinball table: {} has no Future Pinball system playing its tables", fe.front.name()));
            }
        }
    }
}

/// A drop's file on disk: dropped as it is, or in a dropped folder; None inside an archive.
fn on_disk(listing: &Listing, entry: &archive::Entry) -> Option<PathBuf> {
    let p = match &listing.source {
        Source::File(f) => f.clone(),
        Source::Folder(dir) => dir.join(&entry.path),
        Source::Archive(_) => return None,
    };
    p.is_file().then_some(p)
}

/// Music going into the `music` folder put where its table's script plays it from (`names`, as the
/// script names them: `BLIZZARD/01 - I Don_t Wanna Stop.mp3`): a file the script names, at that
/// name; one below a folder the script plays from, from that folder on (ours: a media pack's
/// `Music Files/BLIZZARD/…` would have gone where Blizzard of Ozz's script doesn't look).
fn music_as_its_script_plays(steps: &mut [Step], names: &[String], layout: &Layout) {
    let names: Vec<String> = names
        .iter()
        .map(|n| {
            let n = n.replace('\\', "/");
            let n = n.trim_start_matches("./");
            n.strip_prefix("music/").or_else(|| n.strip_prefix("Music/")).unwrap_or(n).to_string()
        })
        .collect();
    let folders: Vec<&str> = names.iter().filter_map(|n| n.rsplit_once('/').map(|(f, _)| f)).filter(|f| !f.is_empty() && !f.contains('*')).collect();
    for s in steps.iter_mut().filter(|s| s.kind == Kind::Music) {
        let parts: Vec<&str> = s.from.split('/').collect();
        let file = parts.last().copied().unwrap_or_default();
        let named = names.iter().find(|n| !n.contains('*') && file_name(n).eq_ignore_ascii_case(file)).cloned();
        let below_its_folder = || {
            folders.iter().find_map(|f| {
                let first = f.split('/').next()?;
                let at = parts.iter().position(|p| p.eq_ignore_ascii_case(first))?;
                (at + 1 < parts.len()).then(|| parts[at..].join("/"))
            })
        };
        if let Some(rel) = named.or_else(below_its_folder) {
            s.to = Some(layout.tables.join("music").join(rel));
        }
    }
}

/// Colour files and an AltSound pack made for another set than the one their table plays (`rom`),
/// put where they work, or said why they won't — `family`, the sets of the table's game PinMAME
/// knows; `known`, whether PinMAME knows a set at all:
/// - a colour file named for another version of the game kept as that version's, as a colouring
///   fits its own version's pictures: Change the ROM to that version shows it;
/// - an AltSound pack for another version put in as the table's set's, as packs play across a
///   game's versions;
/// - a colour file named for nothing PinMAME knows (`Batman_ColorDMD_v1.02.vni`) put in under the
///   name the player looks for, `<rom>.cRZ` or `pin2dmd.pal`, `.vni` and `.pac`;
/// - another machine's left out, saying so.
///
/// The steps left out, by index.
fn fitted_to_its_rom(steps: &mut [Step], contents: &Contents, rom: &str, family: &[String], known: &dyn Fn(&str) -> bool, layout: &Layout) -> Vec<usize> {
    let mut left_out = Vec::new();
    let altcolor = layout.vpinmame.join("altcolor");
    let installed = |set: &str| crate::roms::installed(&layout.vpinmame.join("roms"), set);
    let of_the_game = |set: &str| family.iter().any(|f| f.eq_ignore_ascii_case(set));
    for (i, s) in steps.iter_mut().enumerate() {
        let Kind::Colouring(colouring) = s.kind else { continue };
        let name = file_name(&s.from).to_string();
        let (own, ext) = name.rsplit_once('.').map_or((name.as_str(), ""), |(stem, ext)| (stem, ext));
        let pin2dmd = !matches!(colouring, crate::analysis::Colouring::Serum);
        if own.eq_ignore_ascii_case(rom) || (pin2dmd && own.eq_ignore_ascii_case("pin2dmd")) {
            continue;
        }
        if known(own) {
            if of_the_game(own) {
                s.to = Some(altcolor.join(own).join(&name));
                let get = if installed(own) { "" } else { " (its ROM isn't among yours yet)" };
                s.note = Some(format!("made for {own}, another version of its game: kept as {own}'s, as a coloring fits its own version's pictures — Change the ROM on its page to {own} to see it{get}"));
            } else {
                s.note = Some(format!("a color file for {own}, another machine: left out"));
                left_out.push(i);
            }
            continue;
        }
        // named for nothing PinMAME knows: as the player looks for the table's colouring
        let named = if pin2dmd { format!("pin2dmd.{ext}") } else { format!("{rom}.{ext}") };
        s.to = Some(altcolor.join(rom).join(&named));
        s.note = Some(format!("named {named}, as the player looks for its table's coloring"));
    }
    // an AltSound pack, by its folder's name
    if let Some(own) = contents.altsound_folder.as_deref().map(|f| f.rsplit('/').next().unwrap_or(f)).filter(|own| !own.eq_ignore_ascii_case(rom)) {
        let (note, out) = if !known(own) {
            (format!("the pack's folder `{own}` put in as {rom}'s, the ROM its table plays"), false)
        } else if of_the_game(own) {
            (format!("made for {own}, another version of its game: put in as {rom}'s, as AltSound packs play across a game's versions"), false)
        } else {
            (format!("an AltSound pack for {own}, another machine: left out"), true)
        };
        // a pack kept as another version keeps its own note
        for (i, s) in steps.iter_mut().enumerate().filter(|(_, s)| s.kind == Kind::AltSound && !s.to.as_deref().is_some_and(|t| crate::versions::place_of_kept(t).is_some())) {
            s.note = Some(note.clone());
            if out {
                left_out.push(i);
            }
        }
    }
    left_out
}

/// Pictures nothing placed that are named as one of the table's own pictures (`table`, its file on
/// disk: `backdrop2.png` for its picture `backdrop2`) are pictures for the table: kept in `<table>
/// pictures` beside it, the table file left as it is, for swapping into the table in VPX's editor
/// (Terrifier's media pack brings its alternative desktop backdrop so); VPX plays the table's own.
fn pictures_for_the_table(steps: &mut [Step], table: Option<&Path>, table_stem: &str, layout: &Layout) {
    let picture = |p: &str| p.rsplit_once('.').is_some_and(|(_, e)| crate::analysis::PICTURE_SUFFIXES.contains(&e.to_lowercase().as_str()));
    let wanted: Vec<usize> = steps.iter().enumerate().filter(|(_, s)| s.to.is_none() && matches!(s.kind, Kind::Other | Kind::Media) && picture(&s.from)).map(|(i, _)| i).collect();
    if wanted.is_empty() {
        return;
    }
    let Some(names) = table.and_then(|t| crate::table::picture_names(t).ok()) else { return };
    for i in wanted {
        let s = &mut steps[i];
        if let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(stem(&s.from))) {
            s.kind = Kind::TablePicture;
            s.to = Some(layout.tables.join(format!("{table_stem} pictures")).join(file_name(&s.from)));
            s.note = Some(format!("an alternative to the table's own picture “{name}”, kept beside it once ticked for swapping in through VPX's editor; VPX plays the table's own"));
        }
    }
}

/// A download listed and its table read, before it's sorted out: its name, where it came from, its
/// listing and contents (or why they couldn't be read), and the table it brings, with a note.
type Listed = (String, PathBuf, Result<(Listing, Contents), String>, Option<(TableFound, Option<String>)>);

/// How many of a drop's downloads are read at once: a table inside an archive is copied out to be
/// read, and a collection of many reads for minutes one at a time.
const READING_AT_ONCE: usize = 4;

/// Each download's files told apart and the table it brings read and matched to VPS, in the
/// downloads' order: several at once where there are many (`READING_AT_ONCE`).
fn read_all(items: Vec<(String, PathBuf, Result<Listing, String>)>, db: &Database) -> Vec<Listed> {
    let one = |(name, source, listing): (String, PathBuf, Result<Listing, String>)| -> Listed {
        match listing {
            Ok(l) => {
                let contents = analyse(&l);
                let table = table_brought(&l, &contents, db);
                (name, source, Ok((l, contents)), table)
            }
            Err(e) => (name, source, Err(e), None),
        }
    };
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(READING_AT_ONCE).min(items.len());
    if workers <= 1 {
        return items.into_iter().map(one).collect();
    }
    let total = items.len();
    let queue = std::sync::Mutex::new(items.into_iter().enumerate());
    let done = std::sync::Mutex::new(Vec::with_capacity(total));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let next = queue.lock().unwrap_or_else(std::sync::PoisonError::into_inner).next();
                    let Some((i, item)) = next else { break };
                    let listed = one(item);
                    done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((i, listed));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, listed)| listed).collect()
}

/// A drop's downloads, sorted out: the tables they bring matched to VPS, the rest tied to tables in
/// the library or brought by the drop itself — or by the downloads the window shows already,
/// `before` — as `tie` says, every file's place in `layout`.
pub fn inspect(paths: &[PathBuf], db: &Database, known: &[Known], layout: &Layout, tie: Tie, before: &[Known]) -> Vec<Download> {
    let items = inner_downloads(paths.iter().flat_map(|p| downloads_in(p)).collect());
    let mut out: Vec<Download> = Vec::new();
    // the tables first, so the rest can be tied to the ones the drop brings
    let read = read_all(items, db);
    let mut brought: Vec<Known> = read.iter().filter_map(|(_, _, _, table)| table.as_ref().map(|(t, _)| Known::from(t))).collect();
    // the tables being added: this drop's and those the window shows already, each once
    for b in before {
        if !brought.iter().any(|x| x.stem.eq_ignore_ascii_case(&b.stem)) {
            brought.push(b.clone());
        }
    }
    let all_known = known_with(&brought, known);
    for (name, source, listing, table) in read {
        match listing {
            Ok((listing, contents)) => out.push(sorted(name, source, listing, contents, table, &all_known, &brought, db, layout, tie)),
            Err(e) => out.push(Download {
                source,
                name,
                what: String::new(),
                table: None,
                for_table: None,
                new_page: None,
                joins: None,
                for_note: None,
                rom: None,
                pup: None,
                stem: None,
                media_name: None,
                notes: Vec::new(),
                rows: Vec::new(),
                readme: None,
                locked: crate::archive::is_locked(&e),
                error: Some(e),
                listing: None,
                steps: Vec::new(),
                table_dir: None,
                plays: Plays::default(),
                previews: Previews::default(),
            }),
        }
    }
    note_missing_roms(&mut out, layout);
    out
}

/// A table the drop brings whose machine's ROM is neither in the drop nor among the ROMs: said, as
/// the table won't start without it. Said afresh whenever the downloads change — the drop window's
/// all counting, so a ROM dropped onto it after its table takes the note away.
pub fn note_missing_roms(downloads: &mut [Download], layout: &Layout) {
    let brought: Vec<String> = downloads
        .iter()
        .flat_map(|d| d.steps.iter().filter(|s| s.kind == Kind::Rom).filter_map(|s| Some(s.to.as_ref()?.file_stem()?.to_string_lossy().to_lowercase())))
        .collect();
    let roms = layout.vpinmame.join("roms");
    for d in downloads.iter_mut() {
        let Some(rom) = d.table.as_ref().filter(|t| t.pinmame).and_then(|t| t.game_name.clone()) else { continue };
        let (note, other) = (missing_rom_note(&rom), other_rom_note(&rom));
        d.notes.retain(|n| *n != note && !n.starts_with(&other));
        if !brought.contains(&rom.to_lowercase()) && !crate::roms::installed(&roms, &rom) {
            // another set of its game in the drop or here: the one it'll be set to play
            let sets: Vec<String> = crate::roms::same_game(&rom).into_iter().map(|k| k.set.to_lowercase()).filter(|s| !s.eq_ignore_ascii_case(&rom)).collect();
            let found = brought.iter().find(|b| sets.contains(b)).map(|b| (b.clone(), "the drop brings")).or_else(|| sets.iter().find(|s| crate::roms::installed(&roms, s)).map(|s| (s.clone(), "you have")));
            d.notes.push(match found {
                Some((set, how)) => format!("{other}, which isn't here; {how} {set}, another version of its machine, which it'll be set to play once it's added (its ROM row changes it)"),
                None => note,
            });
        }
    }
}

fn missing_rom_note(rom: &str) -> String {
    format!("Its ROM, {rom}, isn't in this drop or among your ROMs: the table won't start until it's added (VPS lists its ROMs)")
}

fn other_rom_note(rom: &str) -> String {
    format!("Its script asks for its ROM as {rom}")
}

/// The tables files are tied to by what they are: those being added, then the library's — a table
/// being added counts once, before the library's own of the same name. None of Pinball FX's: named
/// as VPS names their games, one would take the files of a VPX table of the same machine.
pub fn known_with(brought: &[Known], known: &[Known]) -> Vec<Known> {
    brought.iter().cloned().chain(known.iter().filter(|k| k.fx.is_none() && !brought.iter().any(|b| b.stem.eq_ignore_ascii_case(&k.stem))).cloned()).collect()
}

/// A download sorted out again for the table the user chose for it.
pub fn with_table(d: &Download, db: &Database, layout: &Layout, table: &Known) -> Download {
    let Some(listing) = d.listing.clone() else { return d.clone() };
    let contents = analyse(&listing);
    let mut out = sorted(d.name.clone(), d.source.clone(), listing, contents, None, &[], &[], db, layout, Tie::On(table));
    out.for_note = Some("as you chose".into());
    out
}

/// A download sorted out again for a page made for `game` on VPS, the user's choice where nothing
/// said which game its files are for: none where VPS doesn't list the game.
pub fn with_new_page(d: &Download, db: &Database, layout: &Layout, game: &str) -> Option<Download> {
    let listing = d.listing.clone()?;
    let contents = analyse(&listing);
    let page = page_for(db, game, &contents)?;
    let mut out = sorted(d.name.clone(), d.source.clone(), listing, contents, None, &[], &[], db, layout, Tie::On(&page));
    out.for_note = Some("not in your library yet: a page is made for it from VPS, as you chose".into());
    out.new_page = Some(NewPage { game: game.to_string(), stem: page.stem.clone() });
    Some(out)
}

/// A download that brings no table and was tied to none sorted out again, a table having joined
/// the window since, as files belonging to the table being added: `all_known` and `brought` as
/// `inspect` makes them.
pub fn again(d: &Download, db: &Database, all_known: &[Known], brought: &[Known], layout: &Layout) -> Download {
    let Some(listing) = d.listing.clone() else { return d.clone() };
    let contents = analyse(&listing);
    sorted(d.name.clone(), d.source.clone(), listing, contents, None, all_known, brought, db, layout, Tie::Found)
}

/// One download sorted out: its table or the table it's for — `all_known`, the tables being added
/// (`brought`) and the library's, as `tie` says — its files' places, its rows.
#[allow(clippy::too_many_arguments)]
fn sorted(name: String, source: PathBuf, listing: Listing, mut contents: Contents, table: Option<(TableFound, Option<String>)>, all_known: &[Known], brought: &[Known], db: &Database, layout: &Layout, tie: Tie) -> Download {
    // a ROM set's zip under a name PinMAME doesn't know (`sopranos-usa.zip`): the set its files are,
    // its name from here on, for its table and its place
    if let Some(set) = contents.rom_set.clone()
        && crate::roms::set(&set).is_ok_and(|s| !s.known)
        && let Source::Archive(a) = &listing.source
        && let Ok(found) = std::fs::File::open(a.path()).map_err(|e| e.to_string()).and_then(crate::roms::zip_files)
        && let Ok(all) = crate::roms::all_rom_files()
        && let Some(nearest) = nearest_set(&found, &all)
    {
        contents.rom_set = Some(nearest);
    }
    {
        let mut notes = Vec::new();
        let tables = contents.tables().len();
        if tables > 1 {
            notes.push(format!("{tables} tables in it: the first is added; drop the others by themselves"));
        }
        // files for a game VPS knows that the library has no table of: a page made for it, its files
        // named for the game, which a table file of the game joins later
        let new_page: Option<Known> = match (&table, tie) {
            (None, Tie::Found) => match table_for(&contents, all_known, db) {
                Err(Untied::NotHere { game, .. }) => page_for(db, &game, &contents),
                _ => None,
            },
            _ => None,
        };
        // the VPX table it brings joining the library's page waiting for it: dropped on the page, or
        // found surely for the page's game on VPS
        let joins: Option<String> = table.as_ref().filter(|(t, _)| !crate::future_pinball::is_table(Path::new(&t.file))).and_then(|(t, _)| match tie {
            Tie::On(k) if k.waiting => Some(k.stem.clone()),
            _ => t.game_id.as_deref().filter(|_| t.sure).and_then(|g| all_known.iter().find(|k| k.waiting && k.vps_game.as_deref() == Some(g))).map(|k| k.stem.clone()),
        });
        if let Some(page) = &joins {
            notes.push(format!("it joins its page in your library, {page}, made for the game before its table: the files there take the table's name"));
        }
        let (table, for_table_stem, for_note, rom, pup, helpers, music, table_file, home, plays) = match table {
            Some((t, note)) => {
                notes.extend(note);
                notes.extend(backglass_of_another(&contents, t.game_id.as_deref(), db));
                let rom = t.game_name.clone().or_else(|| contents.rom_hints().into_iter().next());
                let pup = t.pup_names.first().cloned();
                let stem = t.stem.clone();
                let helpers = t.helpers.clone();
                let (music, file) = (t.music.clone(), t.on_disk.clone());
                // a Future Pinball table goes in Future Pinball's own tables folder, never a game's
                let fp = crate::future_pinball::is_table(Path::new(&t.file));
                let home = if fp { None } else { game_folder(layout, db, t.game_id.as_deref(), &stem) };
                (Some(t), Some(stem), None, rom, pup, helpers, music, file, home, if fp { Plays::FuturePinball } else { Plays::Vpx })
            }
            None => {
                let (k, how) = match tie {
                    Tie::On(k) => (Some(k), Some("dropped on it".to_string())),
                    // a table being added with it by what it is, else the window's own
                    Tie::Joining(k) => match table_for(&contents, brought, db) {
                        Ok((b, how)) => (Some(b), Some(how)),
                        Err(_) => (Some(k), Some("dropped on it".to_string())),
                    },
                    Tie::Found => match table_for(&contents, all_known, db) {
                        Ok((k, how)) => (Some(k), Some(how)),
                        // nothing saying which, and one table being added: that one, unless its name
                        // speaks of another game
                        Err(Untied::Unknown) if brought.len() == 1 && !names_another(&contents, &brought[0], db) => (Some(&brought[0]), Some("being added with it".to_string())),
                        Err(Untied::NotHere { .. }) if new_page.is_some() => (new_page.as_ref(), Some("not in your library yet: a page is made for it from VPS".to_string())),
                        Err(why) => (None, Some(why.said())),
                    },
                };
                // one of Pinball FX's tables plays no music from here: a sound is its own media
                if k.is_some_and(|k| k.fx.is_none()) {
                    crate::analysis::loose_music_for_a_table(&mut contents);
                }
                notes.extend(backglass_of_another(&contents, k.and_then(|k| k.vps_game.as_deref()), db));
                let plays = k.map(Known::plays).unwrap_or_default();
                // one of Pinball FX's tables has no ROM, whatever the files speak of
                let hints = if matches!(plays, Plays::PinballFx(_)) { Vec::new() } else { contents.rom_hints() };
                let rom = k.and_then(|k| k.game_name.clone()).or_else(|| hints.into_iter().next());
                let pup = k.and_then(|k| k.pup_names.first().cloned());
                let helpers = k.map(|k| k.helpers.clone()).unwrap_or_default();
                let music = k.map(|k| k.music.clone()).unwrap_or_default();
                // its file: as the table being added knows it, else the library's, named for it
                let file = k.filter(|k| k.fx.is_none()).and_then(|k| k.file.clone().or_else(|| Some(layout.tables.join(format!("{}.vpx", k.stem))).filter(|p| p.is_file())));
                // a table being added (not in the library yet): its game's folder, where it'll go
                let home = k.filter(|k| k.plays() == Plays::Vpx && !file.as_ref().is_some_and(|f| f.starts_with(&layout.tables))).and_then(|k| game_folder(layout, db, k.vps_game.as_deref(), &k.stem));
                (None, k.map(|k| k.stem.clone()), how, rom, pup, helpers, music, file, home, plays)
            }
        };
        let mut steps = plan(&contents, &listing.source, for_table_stem.as_deref(), rom.as_deref(), pup.as_deref(), &helpers, layout);
        // the name its media go under, where it isn't its file's: the front end's own for the table
        let media_name = for_table_stem.as_deref().and_then(|stem| crate::frontends::media_name_for(layout, stem, plays));
        match (plays, for_table_stem.as_deref()) {
            (Plays::FuturePinball, Some(stem)) => beside_future_pinball_table(&mut steps, layout, stem),
            (Plays::PinballFx(_), Some(stem)) => for_pinball_fx(&mut steps, layout, media_name.as_deref().unwrap_or(stem)),
            _ => {}
        }
        let mut left_out = Vec::new();
        // what a VPX table's script and folder decide: none of it another program's table's
        if let Some(stem) = for_table_stem.as_deref().filter(|_| plays == Plays::Vpx) {
            script_by_its_name(&mut steps, &listing, &contents, stem, &helpers, layout);
            music_as_its_script_plays(&mut steps, &music, layout);
            pictures_for_the_table(&mut steps, table_file.as_deref(), stem, layout);
            if let Some(dir) = home.clone().or_else(|| table_file.as_deref().and_then(Path::parent).map(Path::to_path_buf)) {
                // a table being added goes into its game's folder, and a folder made for it gets
                // the folders its ROM and packs go in
                if home.is_some() {
                    for s in steps.iter_mut().filter(|s| s.kind == Kind::Table) {
                        s.to = s.to.as_deref().and_then(Path::file_name).map(|n| dir.join(n));
                    }
                }
                into_its_own_folder(&mut steps, layout, &dir, home.is_some() && !dir.exists());
            }
            if let Some(rom) = rom.as_deref()
                && contents.files.iter().any(|(_, k)| matches!(k, Kind::Colouring(_) | Kind::AltSound))
            {
                let family: Vec<String> = crate::roms::same_game(rom).into_iter().map(|k| k.set).collect();
                let all = crate::roms::all_sets().unwrap_or_default();
                let known = |set: &str| all.iter().any(|k| k.set.eq_ignore_ascii_case(set));
                left_out = fitted_to_its_rom(&mut steps, &contents, rom, &family, &known, layout);
            }
        }
        let checks = check_roms(&mut steps, &listing, rom.as_deref(), layout);
        let mut rows = rows_of(&steps);
        let programs = steps.iter().filter(|s| s.to.is_none() && s.kind == Kind::Other && is_program(&s.from)).count();
        if programs > 0 {
            notes.push(format!("{programs} {} in it left out: the app puts no program in place", if programs == 1 { "program" } else { "programs" }));
        }
        // media placed: in the front end's folders they go in, by its name
        if rows.iter().any(|r| r.kind == "media" && r.folder.is_some())
        {
            let own = matches!(plays, Plays::PinballFx(_)) || crate::frontends::own_media(layout);
            let whose = if own { Some("Its own media".to_string()) } else { crate::frontends::media_target(layout).map(|t| format!("{}'s media", t.front().name())) };
            if let Some(whose) = whose {
                for row in rows.iter_mut().filter(|r| r.kind == "media" && r.folder.is_some()) {
                    row.folder = Some(whose.clone());
                }
            }
        }
        // another machine's colour file or pack: not ticked
        for row in rows.iter_mut().filter(|r| r.steps.iter().any(|i| left_out.contains(i))) {
            row.include = false;
        }
        for (i, (look, text)) in checks {
            if let Some(row) = rows.iter_mut().find(|r| r.steps.contains(&i)) {
                // a set that isn't the files PinMAME expects isn't put over what's there unasked
                if look == "bad" {
                    row.include = false;
                }
                row.check = Some(RowCheck { look, text });
            }
        }
        // which table it's for unknown, nothing is ticked until the user says (its files would land
        // named for no table)
        if for_table_stem.is_none() {
            rows.iter_mut().for_each(|r| r.include = false);
        }
        // a table's own settings file: the windows it sets for the table, which VPX would use over
        // the user's screens
        for row in rows.iter_mut().filter(|r| r.kind == kind_key(Kind::TableSettings)) {
            if let Some(text) = row.steps.first().and_then(|&i| listing.read_text(&steps[i].from, 256 * 1024)) {
                row.windows = windows_in_words(&text, playfield_size());
            }
        }
        let readme = contents.readme.as_ref().map(|r| r.lines().filter(|l| !l.trim().is_empty()).take(6).collect::<Vec<_>>().join("\n"));
        // the folder its table is in, or goes in: the table's own media go beside it — a table the
        // download brings, where it goes (not the folder the drop holds it in); another, where it is
        let goes_to = steps
            .iter()
            .find(|s| s.kind == Kind::Table || (s.kind == Kind::FuturePinball && crate::future_pinball::is_table(Path::new(&s.from))))
            .and_then(|s| s.to.as_deref()?.parent().map(Path::to_path_buf));
        // a table being added in the same drop has its file where the drop holds it: it goes in the
        // tables folder (Future Pinball's for one of its)
        let in_library = |d: &Path| d.starts_with(&layout.tables) || layout.future_pinball.as_ref().is_some_and(|fp| d.starts_with(fp.join("Tables")));
        let table_dir = home
            .clone()
            .or_else(|| goes_to.clone().filter(|_| table.is_some()))
            .or_else(|| table_file.as_deref().and_then(Path::parent).filter(|d| in_library(d)).map(Path::to_path_buf))
            .or(goes_to)
            .or_else(|| layout.future_pinball.as_ref().filter(|_| plays == Plays::FuturePinball).map(|fp| fp.join("Tables")));
        let mut d = Download {
            source,
            name,
            what: described(&listing, contents.files.len()),
            for_table: if table.is_some() { None } else { for_table_stem.clone() },
            new_page: new_page.as_ref().filter(|_| table.is_none()).map(|k| NewPage { game: k.vps_game.clone().unwrap_or_default(), stem: k.stem.clone() }),
            joins,
            table,
            for_note,
            rom,
            pup,
            media_name,
            stem: for_table_stem.clone(),
            notes,
            rows,
            readme,
            error: None,
            locked: false,
            listing: None,
            steps,
            table_dir,
            plays,
            previews: Previews::default(),
        };
        // each picture, video and sound nothing placed a row of its own, guessed where it goes
        let keys: Vec<&'static str> = places(&d, layout).into_iter().map(|(k, _, _)| k).collect();
        let read = media_rows(&mut d.rows, &d.steps, &listing, &keys, for_table_stem.is_some());
        d.previews = Previews(std::sync::Arc::new(read));
        d.listing = Some(listing);
        d
    }
}

/// The folder a table being added goes in, in a library kept in a folder for each game: its
/// game's, named as VPS names the game (`Attack from Mars (Bally 1995)`), else for its file.
fn game_folder(layout: &Layout, db: &Database, vps_game: Option<&str>, stem: &str) -> Option<PathBuf> {
    if !layout.per_game {
        return None;
    }
    let name = vps_game.and_then(|g| db.game(g)).map(|g| crate::rename::vps_name(&g.name, Some(&g.manufacturer), g.year)).unwrap_or_else(|| stem.to_string());
    let name = crate::layout_switch::folder_name(&name);
    (!name.is_empty()).then(|| layout.tables.join(name))
}

/// A table kept in a folder of its own (`Tables\<folder>\<table>.vpx`, VPX 10.8.1's layout): its
/// files go in that folder — what goes beside a table, its music, its pictures — and its ROM, AltSound
/// pack, colouring and PinUP pack in the folders it keeps them in there (`pinmame`, `pupvideos`),
/// where it has them, or all of them in a folder made for it (`new_folder`), as the switch to a
/// folder for each game lays one out; VPinMAME's and PinUP's shared folders otherwise. A table
/// beside the others changes nothing.
fn into_its_own_folder(steps: &mut [Step], layout: &Layout, dir: &Path, new_folder: bool) {
    let same = |a: &Path, b: &Path| a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
    if same(dir, &layout.tables) || !dir.starts_with(&layout.tables) {
        return;
    }
    // each shared folder and the table's own in its place, where the table has that one, the first
    // there as VPX's plugins look: its ROMs only where it has `pinmame\roms` (PinMAME then plays
    // from its `pinmame` folder alone), a Serum colouring in `serum` or a PIN2DMD one in `vni`
    // before `pinmame\altcolor`
    let own = |parts: &[&str]| -> Option<PathBuf> {
        let p = parts.iter().fold(dir.to_path_buf(), |p, part| p.join(part));
        (new_folder || p.is_dir()).then_some(p)
    };
    let shared_colour = layout.vpinmame.join("altcolor");
    let colour_for = |kind: Kind| match kind {
        Kind::Colouring(crate::analysis::Colouring::Serum) => own(&["serum"]).or_else(|| own(&["pinmame", "altcolor"])),
        Kind::Colouring(_) => own(&["vni"]).or_else(|| own(&["pinmame", "altcolor"])),
        _ => None,
    };
    let moves: Vec<(PathBuf, PathBuf)> = [
        (layout.vpinmame.join("roms"), own(&["pinmame", "roms"])),
        (layout.vpinmame.join("altsound"), own(&["altsound"]).or_else(|| own(&["pinmame", "altsound"]))),
        (layout.pup_videos.clone(), own(&["pupvideos"])),
    ]
    .into_iter()
    .filter_map(|(shared, own)| Some((shared, own?)))
    .collect();
    for s in steps.iter_mut() {
        let Some(to) = s.to.clone() else { continue };
        // a new table, or a mod made beside its original, stays where the plan put it
        if matches!(s.kind, Kind::Table | Kind::Patch) {
            continue;
        }
        let colour = colour_for(s.kind).and_then(|own| to.strip_prefix(&shared_colour).ok().map(|rest| own.join(rest)));
        let moved = colour.or_else(|| moves.iter().find_map(|(shared, own)| to.strip_prefix(shared).ok().map(|rest| own.join(rest))));
        let beside = || to.strip_prefix(&layout.tables).ok().map(|rest| dir.join(rest));
        if let Some(new) = moved.or_else(beside) {
            s.to = Some(new);
        }
    }
}

/// Each ROM set the drop brings, as a zip, checked against the files PinMAME expects for it
/// (`roms`): under its own name, and when that's not a complete set, against the set its table asks
/// for (`asked`), named for that one when it is it under another name. Each one's verdict, by its
/// step's index; one that isn't sound where the set installed is says so, to be left out unless the
/// user ticks it (found trying it: a clone's own file alone would have replaced Attack from Mars's
/// whole set, its parent's files with it).
fn check_roms(steps: &mut [Step], listing: &Listing, asked: Option<&str>, layout: &Layout) -> Vec<(usize, (&'static str, String))> {
    let shared_roms = layout.vpinmame.join("roms");
    let is_set = |s: &Step| s.kind == Kind::Rom && s.to.as_ref().is_some_and(|t| t.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")));
    // the sets the drop brings, for a clone's parent brought beside it
    let brought: Vec<String> = steps.iter().filter(|s| is_set(s)).filter_map(|s| Some(s.to.as_ref()?.file_stem()?.to_string_lossy().into_owned())).collect();
    // a colouring's files of its own in the drop, beside any zipped under a ROM's name
    let loose_colouring = steps.iter().any(|s| matches!(s.kind, Kind::Colouring(_)));
    let mut out = Vec::new();
    for (i, step) in steps.iter_mut().enumerate() {
        if !is_set(step) {
            continue;
        }
        let found = match rom_files_of(step, listing) {
            Ok(f) => f,
            // a set there already isn't put over by one that can't be checked unasked
            Err(e) if step.to.as_ref().is_some_and(|t| t.is_file()) => {
                out.push((i, ("bad", format!("Its files couldn't be read to check them: {e}. The ROM there now is kept unless you tick this."))));
                continue;
            }
            Err(e) => {
                out.push((i, ("warn", format!("Its files couldn't be read to check them: {e}"))));
                continue;
            }
        };
        let own = step.to.as_ref().and_then(|t| t.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // a colouring zipped under its machine's name (`pin2dmd.pal`, `pin2dmd.vni`): no ROM at all
        if let Some(text) = colouring_zipped_as_rom(&found, &own, step.to.as_ref().is_some_and(|t| t.is_file()), loose_colouring) {
            out.push((i, ("bad", text)));
            continue;
        }
        // the folder it goes in: VPinMAME's, or its table's own `pinmame\roms`
        let rom_dir = step.to.as_ref().and_then(|t| t.parent()).map(Path::to_path_buf).unwrap_or_else(|| shared_roms.clone());
        let mut c = match crate::roms::set(&own) {
            Ok(s) => crate::roms::check(&s, &found),
            Err(e) => {
                out.push((i, ("warn", format!("Not checked: {e}"))));
                continue;
            }
        };
        // the set its table asks for, under another name: named for it
        if let Some(asked) = asked.filter(|a| !a.eq_ignore_ascii_case(&own))
            && !c.complete()
            && let Ok(s) = crate::roms::set(asked)
        {
            let a = crate::roms::check(&s, &found);
            if a.complete() {
                step.note = Some(format!("named {}.zip, the set its table asks for (it came as {own}.zip)", s.set));
                step.to = Some(rom_dir.join(format!("{}.zip", s.set)));
                c = a;
            }
        }
        // a zip that came under another name than its set's, named for it (`sorted`): said
        let came = Path::new(&step.from).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if step.note.is_none() && step.from.to_lowercase().ends_with(".zip") && !came.eq_ignore_ascii_case(&own) && c.known {
            step.note = Some(format!("named {own}.zip, the set its files are (it came as {came}.zip)"));
        }
        // a name PinMAME doesn't know (`sopranos-usa.zip`): the set its files are, by their checksums,
        // named for it — one a file or two short still that set, said so
        if !c.known
            && step.note.is_none()
            && let Ok(all) = crate::roms::all_rom_files()
            && let Some(set) = nearest_set(&found, &all)
            && let Ok(s) = crate::roms::set(&set)
        {
            step.note = Some(format!("named {}.zip, the set its files are (it came as {own}.zip)", s.set));
            step.to = Some(rom_dir.join(format!("{}.zip", s.set)));
            c = crate::roms::check(&s, &found);
        }
        let parent_there = c.parent.as_deref().is_some_and(|p| crate::roms::installed(&rom_dir, p) || brought.iter().any(|b| b.eq_ignore_ascii_case(p)));
        let (mut look, mut text) = crate::roms::verdict(&c, parent_there, crate::roms::Of::Drop);
        // the set there now, when it's sound and this one isn't: kept
        if look != "good"
            && let Some(to) = step.to.as_ref().filter(|t| t.is_file())
            && let Ok(there) = std::fs::File::open(to).map_err(|e| e.to_string()).and_then(crate::roms::zip_files)
            && let Ok(set) = crate::roms::set(&c.set)
            && crate::roms::verdict(&crate::roms::check(&set, &there), parent_there, crate::roms::Of::Table).0 == "good"
        {
            look = "bad";
            text.push_str(" The ROM there now is sound, so it's kept unless you tick this.");
        }
        out.push((i, (look, text)));
    }
    out
}

/// The set a zip's files are nearest, by their checksums: the one with most of its own files there
/// (not its parent's), at least three in four of them and two at the least, a parent set before its
/// clones — a set a file short (Stern's sound board program left out of `sopranos-usa.zip`) still
/// that set, for its check to say what it lacks.
fn nearest_set(found: &[crate::roms::Found], all: &[crate::roms::Set]) -> Option<String> {
    let has = |crc: &str, size: u64| u32::from_str_radix(crc, 16).ok().filter(|c| *c != 0).is_some_and(|crc| found.iter().any(|f| f.crc == crc && f.size == size));
    let mut best: Option<((f32, usize, bool), &str)> = None;
    for s in all {
        let own: Vec<_> = s.files.iter().filter(|e| !e.optional && !e.no_dump && !e.in_parent).collect();
        let there = own.iter().filter(|e| has(&e.crc, e.size)).count();
        if own.is_empty() || there < 2 || there * 4 < own.len() * 3 {
            continue;
        }
        let key = (there as f32 / own.len() as f32, there, s.parent().is_none());
        if best.as_ref().is_none_or(|(b, _)| key > *b) {
            best = Some((key, &s.set));
        }
    }
    best.map(|(_, s)| s.to_lowercase())
}

/// What a backglass's file name says it's made for: `Some(2)` for two screens (the playfield and
/// the backglass, the score display shown on the backglass: `2scr`, `2 screen`), `Some(3)` for
/// three (a screen of the score display's own: `3scr`, `3 screen`).
pub fn screens_of(name: &str) -> Option<u8> {
    let compact: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if ["3scr", "3screen", "threescreen", "3monitor"].iter().any(|w| compact.contains(w)) {
        Some(3)
    } else if ["2scr", "2screen", "twoscreen", "dualscreen", "2monitor"].iter().any(|w| compact.contains(w)) {
        Some(2)
    } else {
        None
    }
}

/// A drop's backglasses for one table settled across its downloads — one going where VPX plays it
/// (`<table>.directb2s`), the others kept beside it numbered as VPin Studio keeps a backglass's
/// versions (`<table> (1).directb2s`), to choose from on the table's page — so two downloads' (a
/// table's 2-screen and 3-screen backglass, dropped together) are both added, neither left out for
/// going to the same place. The one VPX plays: the one made for the player's screens (`three`: a
/// window of the score display's own), else the one there already, else the first.
pub fn backglasses_apart(downloads: &mut [Download], three: bool) {
    use std::collections::BTreeMap;
    // each table's backglasses, by its folder and its file's name: the place it's played from and
    // its versions' places
    let base = |to: &Path| -> Option<(String, String)> {
        let stem = to.file_stem()?.to_string_lossy().into_owned();
        let stem = match stem.rsplit_once(" (") {
            Some((b, n)) if n.trim_end_matches(')').chars().all(|c| c.is_ascii_digit()) && n.ends_with(')') => b.to_string(),
            _ => stem,
        };
        Some((to.parent()?.to_string_lossy().to_lowercase(), stem))
    };
    // each kind apart, B2S's and B2S Pro's, one of each playing; their versions numbered together
    let kind = |to: &Path| to.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mut tables: BTreeMap<(String, String, String), Vec<(usize, usize)>> = BTreeMap::new();
    for (i, d) in downloads.iter().enumerate() {
        for (k, r) in d.rows.iter().enumerate() {
            if r.kind == "backglass"
                && let Some(to) = r.to.as_deref()
                && let Some(key) = base(to)
            {
                tables.entry((key.0, key.1.to_lowercase(), kind(to))).or_default().push((i, k));
            }
        }
    }
    let mut given_for: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
    let want = if three { 3 } else { 2 };
    for rows in tables.into_values() {
        // one backglass for the table: nothing to settle
        if rows.len() < 2 {
            continue;
        }
        let main = |d: &[Download], (i, k): (usize, usize)| d[i].rows[k].to.as_deref().and_then(base).is_some_and(|(_, s)| d[i].rows[k].to.as_deref().and_then(Path::file_stem).is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(&s)));
        let keep = rows
            .iter()
            .position(|&(i, k)| screens_of(&downloads[i].rows[k].name) == Some(want))
            .or_else(|| rows.iter().position(|&r| main(downloads, r)))
            .unwrap_or(0);
        let Some(first_to) = downloads[rows[0].0].rows[rows[0].1].to.clone() else { continue };
        let Some((_, stem)) = base(&first_to) else { continue };
        let Some(dir) = first_to.parent().map(Path::to_path_buf) else { continue };
        let ext = first_to.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "directb2s".into());
        let given = given_for.entry((dir.to_string_lossy().to_lowercase(), stem.to_lowercase())).or_default();
        for (n, &(i, k)) in rows.iter().enumerate() {
            let size = downloads[i].rows[k].size;
            let place = if n == keep { dir.join(format!("{stem}.{ext}")) } else { crate::plan::version_place(&dir, &stem, &ext, size, given) };
            let d = &mut downloads[i];
            for s in d.rows[k].steps.clone() {
                d.steps[s].to = Some(place.clone());
            }
            let from = d.steps[d.rows[k].steps[0]].from.clone();
            let row = &mut d.rows[k];
            row.to = Some(place.clone());
            row.state = match crate::plan::there_at(&place, &from, size) {
                There::Nothing => "new",
                There::SameSize => "same",
                There::Different | There::Named => "replace",
            }
            .into();
            row.include = row.state != "same";
            row.note = Some(if n == keep {
                if screens_of(&row.name) == Some(want) { format!("the one VPX plays: made for {want} screens, as yours are set up") } else { "the one VPX plays".to_string() }
            } else {
                format!("kept beside it as {}, to switch to on the table's page", place.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
            });
        }
    }
}

/// A drop's front-end media going to one place across its downloads (two downloads' wheels for one
/// table, both named for it): the first kept there, the others kept beside it numbered as the
/// front end numbers its others — PinUP Popper's `<table>01.png` and on, PinballX's and PinballY's
/// `<table> 1.png` — so every one is added and the one shown is chosen on the table's page.
pub fn media_apart(downloads: &mut [Download]) {
    use std::collections::{BTreeMap, BTreeSet};
    let mut by_place: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, d) in downloads.iter().enumerate() {
        for (k, r) in d.rows.iter().enumerate() {
            if r.kind == "media"
                && let Some(to) = &r.to
            {
                by_place.entry(to.to_string_lossy().to_lowercase()).or_default().push((i, k));
            }
        }
    }
    // every place the drop's media go now, so a number given isn't another's
    let mut taken: BTreeSet<String> = by_place.keys().cloned().collect();
    for rows in by_place.into_values().filter(|r| r.len() > 1) {
        for &(i, k) in &rows[1..] {
            let d = &mut downloads[i];
            let Some(to) = d.rows[k].to.clone() else { continue };
            let (Some(dir), Some(stem), ext) = (to.parent(), to.file_stem().map(|s| s.to_string_lossy().into_owned()), to.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()) else { continue };
            // PinballX's and PinballY's folders told by their names; the rest laid out as Popper's
            let popper = !crate::frontends::is_media_folder(dir);
            let size = d.rows[k].size;
            let from = d.steps[d.rows[k].steps[0]].from.clone();
            let place = (1..100)
                .map(|n| dir.join(if popper { format!("{stem}{n:02}.{ext}") } else { format!("{stem} {n}.{ext}") }))
                .find(|p| !taken.contains(&p.to_string_lossy().to_lowercase()) && matches!(crate::plan::there_at(p, &from, size), There::Nothing | There::SameSize))
                .unwrap_or_else(|| to.clone());
            taken.insert(place.to_string_lossy().to_lowercase());
            for s in d.rows[k].steps.clone() {
                d.steps[s].to = Some(place.clone());
            }
            let row = &mut d.rows[k];
            row.to = Some(place.clone());
            row.state = match crate::plan::there_at(&place, &from, size) {
                There::Nothing => "new",
                There::SameSize => "same",
                There::Different | There::Named => "replace",
            }
            .into();
            row.include = row.state != "same";
            row.note = Some(format!("kept beside the one it shows as {}: the one shown is chosen on the table's page", place.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()));
        }
    }
}

/// A drop's files of a kind kept in versions that are one file each — a table's POV, its settings,
/// its physics — going to one place, across its downloads and within one (a download's POVs for
/// the desktop and the cabinet, both named for the table as they go in): one plays, the one named
/// as the table already, else the first, and each of the others goes straight in as another version
/// of it, kept beside it (`versions`), so every one is added and the one that plays is chosen on the
/// table's page. Run again as more downloads join, those already made versions keep their numbers.
pub fn versions_apart(downloads: &mut [Download]) {
    use std::collections::BTreeMap;
    let single = |r: &Row| crate::versions::Of::of_row(&r.kind).is_some_and(|of| !of.is_folder()) && r.under.is_none();
    let mut places: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    // the numbers already given in the kept folder of each place, by rows made versions before
    let mut taken: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (i, d) in downloads.iter().enumerate() {
        for (k, r) in d.rows.iter().enumerate() {
            let Some(to) = r.to.as_deref().filter(|_| single(r)) else { continue };
            match crate::versions::place_of_kept(to) {
                Some((place, id)) => taken.entry(place.to_string_lossy().to_lowercase()).or_default().push(id),
                None => places.entry(to.to_string_lossy().to_lowercase()).or_default().push((i, k)),
            }
        }
    }
    const PLAYS: &str = "the one VPX plays; the others go in as other versions, to switch to on the table's page";
    for (key, rows) in places {
        if rows.len() < 2 {
            continue;
        }
        let Some(place) = downloads[rows[0].0].rows[rows[0].1].to.clone() else { continue };
        let (Some(kept), Some(name)) = (crate::versions::kept_folder(&place), place.file_name().map(|n| n.to_string_lossy().into_owned())) else { continue };
        let own = |d: &Download, k: usize| d.rows[k].steps.first().is_some_and(|&s| file_name(&d.steps[s].from).eq_ignore_ascii_case(&name));
        let plays = rows.iter().position(|&(i, k)| own(&downloads[i], k)).unwrap_or(0);
        // the number the one there now takes, kept aside for the new one, left to it
        let aside = u32::from(place.exists());
        let taken = taken.get(&key).cloned().unwrap_or_default();
        let wanted = rows.len() as u32 - 1;
        let mut ids = crate::versions::next_ids(&place, wanted + aside + taken.len() as u32).into_iter().skip(aside as usize).filter(|id| !taken.contains(id));
        for (n, &(i, k)) in rows.iter().enumerate() {
            let d = &mut downloads[i];
            if n == plays {
                let row = &mut d.rows[k];
                if !row.note.as_deref().is_some_and(|x| x.contains(PLAYS)) {
                    row.note = Some(match row.note.take() {
                        Some(x) => format!("{x}; {PLAYS}"),
                        None => PLAYS.to_string(),
                    });
                }
                continue;
            }
            let Some(id) = ids.next() else { break };
            let to = kept.join(id.to_string()).join(&name);
            for s in d.rows[k].steps.clone() {
                d.steps[s].to = Some(to.clone());
            }
            let row = &mut d.rows[k];
            row.to = Some(to);
            row.label = format!("{}, another version", row.label);
            row.state = "new".into();
            row.include = true;
            row.note = Some("another version, kept beside the one that plays: choose which plays on the table's page".into());
        }
    }
}

/// What to say of a zip named for a machine's ROM set (`own`) that holds only a colouring's files —
/// PIN2DMD's `.pal`, `.vni` or `.pac`, Serum's `.cRZ` — not a ROM: none, where it holds anything else.
fn colouring_zipped_as_rom(found: &[crate::roms::Found], own: &str, rom_there: bool, loose: bool) -> Option<String> {
    const COLOUR: [&str; 6] = ["pal", "vni", "pac", "crz", "crom", "cromc"];
    let colour = |name: &str| name.rsplit_once('.').is_some_and(|(_, x)| COLOUR.contains(&x.to_ascii_lowercase().as_str()));
    if found.is_empty() || !found.iter().all(|f| colour(&f.name)) {
        return None;
    }
    let names: Vec<&str> = found.iter().map(|f| f.name.rsplit('/').next().unwrap_or(&f.name)).collect();
    let kept = if rom_there { " Your ROM there now is kept." } else { "" };
    let then = if loose {
        " The same colouring comes in this download as files of its own, which go in place.".to_string()
    } else {
        format!(" To color the display, its files go in VPinMAME's altcolor\\{own} folder: unzip them there.")
    };
    Some(format!("This isn't a ROM: it holds {}, a colouring for {own}'s display, zipped under the ROM's name, so it's left out.{kept}{then}", names.join(" and ")))
}

#[cfg(test)]
#[test]
fn a_colouring_zipped_under_a_roms_name_said_so() {
    let found = |names: &[&str]| names.iter().map(|n| crate::roms::Found { name: n.to_string(), size: 1, crc: 0 }).collect::<Vec<_>>();
    let said = colouring_zipped_as_rom(&found(&["pin2dmd.pal", "pin2dmd.vni"]), "godzilla", true, false).unwrap();
    assert!(said.starts_with("This isn't a ROM: it holds pin2dmd.pal and pin2dmd.vni"), "{said}");
    assert!(said.contains("altcolor\\godzilla") && said.contains("is kept"), "{said}");
    assert!(colouring_zipped_as_rom(&found(&["pin2dmd.pal"]), "godzilla", false, true).unwrap().contains("comes in this download"));
    // a ROM's own files, or a ROM with a colouring beside it, is a ROM
    assert!(colouring_zipped_as_rom(&found(&["gdzcpu.205", "gdzu7.100"]), "godzilla", true, false).is_none());
    assert!(colouring_zipped_as_rom(&found(&["gdzcpu.205", "pin2dmd.pal"]), "godzilla", true, false).is_none());
    assert!(colouring_zipped_as_rom(&[], "godzilla", true, false).is_none());
}

/// The files of a ROM set the drop brings as a zip: from the zip's own index — the drop itself, or
/// a zip inside it — or, a set dropped whole in another kind of archive, each file read for its CRC.
fn rom_files_of(step: &Step, listing: &Listing) -> Result<Vec<crate::roms::Found>, String> {
    // each of the drop's files read for its CRC, a read-me beside them left out
    let each = || -> Result<Vec<crate::roms::Found>, String> {
        listing
            .entries
            .iter()
            .filter(|e| !e.path.rsplit_once('.').is_some_and(|(_, x)| crate::analysis::READ_SUFFIXES.contains(&x.to_ascii_lowercase().as_str())))
            .map(|e| {
                let mut bytes = Vec::new();
                listing.copy_out(&e.path, &mut bytes, 64 << 20)?;
                Ok(crate::roms::found(e.path.rsplit('/').next().unwrap_or(&e.path), &bytes))
            })
            .collect()
    };
    if let Source::Archive(a) = &listing.source
        && step.from == file_name(&a.path().to_string_lossy().replace('\\', "/"))
    {
        if a.format == archive::Format::Zip {
            return crate::roms::zip_files(std::fs::File::open(a.path()).map_err(|e| format!("{}: {e}", a.path().display()))?);
        }
        return each();
    }
    // ROM files dropped loose, made a zip of the set (the step names the zip, no file of the drop)
    if matches!(listing.source, Source::File(_) | Source::Folder(_)) && !listing.entries.iter().any(|e| e.path == step.from) {
        return each();
    }
    let mut bytes = Vec::new();
    listing.copy_out(&step.from, &mut bytes, 64 << 20)?;
    crate::roms::zip_files_in(bytes)
}

/// A script about to be put beside the table under its name, to play in place of the table's own,
/// that isn't a table's script (`table::is_table_script`) is one its table loads under another
/// name: it goes with VPX's scripts under the name the table's script asks for it by — the one
/// script it loads that isn't VPX's own and isn't in the drop under its own name, or of several,
/// the one not there yet — else it's left out, saying why (ours: Beavis and Butt-head's system
/// script came named for its table, which would have played it in the table's own's place).
fn script_by_its_name(steps: &mut [Step], listing: &Listing, contents: &Contents, stem: &str, helpers: &[String], layout: &Layout) {
    let beside = layout.tables.join(format!("{stem}.vbs"));
    let in_drop = |h: &String| contents.files.iter().any(|(e, _)| file_name(&e.path).eq_ignore_ascii_case(h));
    let candidates: Vec<&String> = helpers.iter().filter(|h| !crate::installed::is_vpx_script(h) && !in_drop(h)).collect();
    let there = |h: &String| layout.scripts.join(h).exists() || layout.tables.join(h).exists();
    let missing: Vec<&String> = candidates.iter().copied().filter(|h| !there(h)).collect();
    let pick = match (candidates.as_slice(), missing.as_slice()) {
        ([one], _) | (_, [one]) => Some(*one),
        _ => None,
    };
    for s in steps.iter_mut().filter(|s| s.kind == Kind::Script && s.to.as_deref() == Some(beside.as_path())) {
        let mut text = Vec::new();
        if listing.copy_out(&s.from, &mut text, 4 << 20).is_err() || crate::table::is_table_script(&String::from_utf8_lossy(&text)) {
            continue;
        }
        match pick {
            Some(name) => {
                s.to = Some(layout.scripts.join(name));
                s.kind = Kind::HelperScript;
                s.note = Some(format!("not a table's script but the one its table loads as `{name}`, put with VPX's scripts under that name (named for the table, it would play in place of the table's own)"));
            }
            None => {
                s.to = None;
                s.note = Some("not a table's script, nor one its table asks for by a name we can tell: named for the table, it would play in place of the table's own, so it's left out".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_settings_files_windows_are_said() {
        let text = "[Backglass]\r\nBackglassOutput = 2\r\nBackglassWndX = 600\r\nBackglassWndY = 0\r\nBackglassWidth = 700\r\nBackglassHeight = 300\r\n[ScoreView]\r\nScoreViewOutput = 0\r\n[TableOption]\r\nOutlane_Difficulty = 1\r\n";
        assert_eq!(windows_in_words(text, (1920, 1080)), Some(vec!["Backglass: inside the playfield, at its top".to_string(), "Score display: off".to_string()]));
        assert_eq!(windows_in_words("[TableOption]\nOutlane_Difficulty = 1\n", (1920, 1080)), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vpi-drop-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }

    /// A zip at `path` holding these files, each a byte.
    fn zip_of(path: &Path, names: &[&str]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for n in names {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, b"x").unwrap();
        }
        z.finish().unwrap();
    }

    /// A zip's bytes holding these files.
    fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// A download of a table's packs holding its PinUP pack zipped under its ROM's name, as packs are
    /// named, beside its ROM's zip: the pack read as a download of its own, the ROM left a ROM.
    #[test]
    fn an_archive_inside_a_download_read_as_a_download_of_its_own() {
        let d = scratch("inner");
        let pack = zip_bytes(&[("nascar/screens.pup", b"x"), ("nascar/playlists.pup", b"x"), ("nascar/Backglass/attract.mp4", b"x")]);
        let rom = zip_bytes(&[("nascar_400.bin", b"x"), ("nascar_u7.bin", b"x")]);
        let outer = d.join("NASCAR PUP AND ALT SOUND.zip");
        std::fs::write(&outer, zip_bytes(&[("NASCAR/Nascar Pup Pack/nascar.zip", &pack), ("NASCAR/roms/nascar.zip", &rom), ("NASCAR/Alt Color/nascar/nascar.cROMc", b"x")])).unwrap();
        let items = inner_downloads(downloads_in(&outer));
        let names: Vec<&str> = items.iter().map(|(n, _, _)| n.as_str()).collect();
        assert_eq!(names, ["NASCAR PUP AND ALT SOUND.zip", "nascar.zip (inside NASCAR PUP AND ALT SOUND.zip)"]);
        let outer_files: Vec<&str> = items[0].2.as_ref().unwrap().entries.iter().map(|e| e.path.as_str()).collect();
        assert!(outer_files.contains(&"NASCAR/roms/nascar.zip") && !outer_files.contains(&"NASCAR/Nascar Pup Pack/nascar.zip"), "{outer_files:?}");
        let (_, copy, listing) = &items[1];
        assert!(copy.starts_with(passing_folder()), "{}", copy.display());
        let contents = crate::analysis::analyse(listing.as_ref().unwrap());
        assert!(contents.files.iter().any(|(e, k)| *k == Kind::PupPack && e.path == "nascar/screens.pup"));
        // taken away once the window lets it go
        let_go([copy.as_path()]);
        assert!(!copy.exists() && !copy.parent().unwrap().exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_archive_of_many_tables_is_one_download_each() {
        let d = scratch("collection");
        let zip = d.join("A maker's tables.zip");
        zip_of(
            &zip,
            &[
                "Tables 2026/Ali (Stern 1980) [v7].vpx",
                "Tables 2026/Blast Off (Williams 1967) [v7].vpx",
                "Tables 2026/Blast Off (Williams 1967) [v7].directb2s",
                "Tables 2026/Diablo Pinball (Original 2017) [v7].vpx",
                "Tables 2026/Diablo.UltraDMD/act1.wmv",
                "Tables 2026/Diablo.UltraDMD/az-0.jpg",
                "Tables 2026/Two/Taxi.vpx",
                "Tables 2026/Two/Taxi.directb2s",
                "Tables 2026/read me.txt",
            ],
        );
        let parts = downloads_in(&zip);
        let got: Vec<(String, usize)> = parts.iter().map(|(n, _, l)| (n.clone(), l.as_ref().map(|l| l.entries.len()).unwrap_or(0))).collect();
        // each table with what's named for it; a folder holding one table that table's; a folder of
        // none with the table it names; the rest by itself
        assert_eq!(got.len(), 5, "{got:?}");
        assert!(got.contains(&("Ali (Stern 1980) [v7].vpx".into(), 1)), "{got:?}");
        assert!(got.contains(&("Blast Off (Williams 1967) [v7].vpx".into(), 2)), "{got:?}");
        assert!(got.contains(&("Diablo Pinball (Original 2017) [v7].vpx".into(), 3)), "{got:?}");
        assert!(got.contains(&("Taxi.vpx".into(), 2)), "{got:?}");
        assert!(got.contains(&("read me.txt".into(), 1)), "{got:?}");
        // each part has a place of its own, which brings that part back alone
        for (name, place, listing) in &parts {
            assert!(parts.iter().filter(|(_, p, _)| p == place).count() == 1, "{place:?}");
            let again = downloads_in(place);
            assert_eq!(again.len(), 1, "{place:?}");
            assert_eq!(&again[0].0, name);
            let want: Vec<String> = listing.as_ref().unwrap().entries.iter().map(|e| e.path.clone()).collect();
            let back: Vec<String> = again[0].2.as_ref().unwrap().entries.iter().map(|e| e.path.clone()).collect();
            assert_eq!(back, want);
            assert_eq!(dropped_file(place), zip.as_path());
        }
        // an archive of one table stays one download
        let one = d.join("One table.zip");
        zip_of(&one, &["Taxi/Taxi.vpx", "Taxi/Taxi.directb2s", "Taxi/pinmame/roms/taxi_l4.zip"]);
        let whole = downloads_in(&one);
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].1, one);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_of_downloads_is_sorted_into_them() {
        let d = scratch("many");
        touch(&d.join("Taxi.vpx"));
        touch(&d.join("Taxi.directb2s"));
        touch(&d.join("Medieval Madness/Medieval Madness.vpx"));
        touch(&d.join("Medieval Madness/mm_109c.zip"));
        touch(&d.join("afm_113b.zip"));
        touch(&d.join("Some backglass.directb2s"));
        let got: Vec<(String, usize)> = downloads_in(&d).into_iter().map(|(n, _, l)| (n, l.map(|l| l.entries.len()).unwrap_or(0))).collect();
        assert!(got.contains(&("afm_113b.zip".into(), 0)), "{got:?}");
        assert!(got.contains(&("Medieval Madness".into(), 2)), "{got:?}");
        assert!(got.contains(&("Taxi.vpx".into(), 2)), "{got:?}");
        assert!(got.contains(&("Some backglass.directb2s".into(), 1)), "{got:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_pinup_packs_folder_stays_whole_beside_other_downloads() {
        let d = scratch("pup");
        touch(&d.join("munsters_2screen.zip"));
        touch(&d.join("mmunsters/screens.pup"));
        touch(&d.join("mmunsters/playlists.pup"));
        touch(&d.join("mmunsters/munsters_3screen_fulldmd.zip"));
        touch(&d.join("mmunsters/videoattract/attract.mp4"));
        let got: Vec<(String, usize)> = downloads_in(&d).into_iter().map(|(n, _, l)| (n, l.map(|l| l.entries.len()).unwrap_or(0))).collect();
        assert!(got.contains(&("mmunsters".into(), 4)), "{got:?}");
        assert_eq!(got.len(), 2, "{got:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn one_tables_folder_is_one_download() {
        let d = scratch("one");
        touch(&d.join("Taxi.vpx"));
        touch(&d.join("Taxi.directb2s"));
        touch(&d.join("roms/taxi_l4.zip"));
        let got = downloads_in(&d);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].2.as_ref().unwrap().entries.len(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_system_script_named_for_its_table_goes_by_the_name_the_table_asks() {
        let d = scratch("named");
        let name = "Beavis and Butt-head_Pinballed.vbs";
        std::fs::write(d.join(name), "LoadCore\nPrivate Sub LoadCore\nEnd Sub\nConst swLRFlip = 82\n").unwrap();
        std::fs::write(d.join("Other.vbs"), "Const cGameName = \"beav_butt\"\nSub Table1_KeyDown(ByVal keycode)\nEnd Sub\n").unwrap();
        let listing = archive::list(&d).unwrap();
        let contents = analyse(&listing);
        let layout = Layout::under(&d.join("layout"));
        let stem = "Beavis and Butt-head_Pinballed";
        let step = |from: &str| Step { from: from.into(), kind: Kind::Script, size: 1, to: Some(layout.tables.join(format!("{stem}.vbs"))), note: None };
        let mut steps = vec![step(name), step("Other.vbs")];
        script_by_its_name(&mut steps, &listing, &contents, stem, &["core.vbs".into(), "beav_butt.vbs".into()], &layout);
        // the system script by the name the table's script loads it by; a table's script left as it was
        assert_eq!((steps[0].kind, steps[0].to.clone()), (Kind::HelperScript, Some(layout.scripts.join("beav_butt.vbs"))));
        assert_eq!((steps[1].kind, steps[1].to.clone()), (Kind::Script, Some(layout.tables.join(format!("{stem}.vbs")))));
        // nothing the table asks for: left out
        let mut steps = vec![step(name)];
        script_by_its_name(&mut steps, &listing, &contents, stem, &["core.vbs".into()], &layout);
        assert_eq!(steps[0].to, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_future_pinball_table_dropped_is_a_table_being_added() {
        let d = scratch("future-pinball");
        let fp = d.join("Future Pinball");
        let layout = Layout { future_pinball: Some(fp.clone()), per_game: true, ..Layout::under(&d.join("layout")) };
        for f in ["Some Table.fpt", "SomeTable B2S.directb2s", "Some Table.ini", "read me.txt"] {
            touch(&d.join("drop").join(f));
        }
        let got = inspect(&[d.join("drop")], &Database::default(), &[], &layout, Tie::Found, &[]);
        assert_eq!(got.len(), 1);
        let t = got[0].table.as_ref().expect("the download brings its table");
        assert_eq!((t.stem.as_str(), t.file.as_str(), t.on_disk.as_deref()), ("Some Table", "Some Table.fpt", Some(d.join("drop/Some Table.fpt").as_path())));
        let to = |from: &str| got[0].steps.iter().find(|s| s.from == from).and_then(|s| s.to.clone());
        // in Future Pinball's tables folder, never a game's folder of VPX's; its backglass under the
        // name it came with, which its script gives B2S; a VPX table's settings left out
        assert_eq!(to("Some Table.fpt"), Some(fp.join("Tables/Some Table.fpt")));
        assert_eq!(to("SomeTable B2S.directb2s"), Some(fp.join("Tables/SomeTable B2S.directb2s")));
        assert_eq!(to("Some Table.ini"), None);
        assert_eq!(got[0].table_dir.as_deref(), Some(fp.join("Tables").as_path()));
        // files dropped for it later: beside it too
        let known = Known::from(t);
        assert!(known.future_pinball);
        touch(&d.join("later/Another.directb2s"));
        let later = inspect(&[d.join("later/Another.directb2s")], &Database::default(), &[], &layout, Tie::On(&known), &[]);
        assert_eq!(later[0].steps[0].to, Some(fp.join("Tables/Another.directb2s")));
        // without Future Pinball on the PC: nothing of it placed
        let without = Layout { future_pinball: None, ..layout.clone() };
        let got = inspect(&[d.join("drop")], &Database::default(), &[], &without, Tie::Found, &[]);
        assert!(got[0].table.is_some());
        assert!(got[0].steps.iter().all(|s| s.to.is_none()), "{:?}", got[0].steps);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_picture_nothing_placed_goes_with_the_program_its_table_plays_in() {
        let d = scratch("media-by-program");
        let fp = d.join("Future Pinball");
        std::fs::create_dir_all(fp.join("Tables")).unwrap();
        let layout = Layout { future_pinball: Some(fp.clone()), ..Layout::under(&d.join("layout")) };
        std::fs::create_dir_all(&layout.pup_videos).unwrap();
        crate::frontends::keep_own_media(&layout);
        let media = layout.pup_videos.parent().unwrap().join("POPMedia");
        touch(&d.join("retro.png"));
        let wheel_of = |known: &Known| {
            let got = inspect(&[d.join("retro.png")], &Database::default(), &[], &layout, Tie::On(known), &[]);
            places(&got[0], &layout).into_iter().find(|(k, _, _)| *k == "media:Wheel").map(|(_, label, folder)| (label, folder))
        };
        let vpx = Known { stem: "RetroFlair".into(), file: Some(layout.tables.join("RetroFlair.vpx")), ..Known::default() };
        assert_eq!(wheel_of(&vpx), Some(("Its wheel".into(), media.join("Visual Pinball X").join("Wheel"))));
        // a Future Pinball table's where its page looks for it
        let theirs = Known { stem: "RetroFlair".into(), file: Some(fp.join("Tables").join("RetroFlair.fpt")), future_pinball: true, ..Known::default() };
        assert_eq!(wheel_of(&theirs), Some(("Its wheel".into(), media.join("Future Pinball").join("Wheel"))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_table_brought_from_a_folder_gets_its_media_where_it_goes() {
        let d = scratch("table-dir");
        let layout = Layout::under(&d.join("layout"));
        touch(&d.join("Downloads/Taxi.vpx"));
        let got = inspect(&[d.join("Downloads/Taxi.vpx")], &Database::default(), &[], &layout, Tie::Found, &[]);
        // the table's own media beside where it goes, not in the folder it was dropped from
        assert_eq!(got[0].table_dir.as_deref(), Some(layout.tables.as_path()));
        // a video dropped with it, for it: the same
        touch(&d.join("Downloads/Popper Attract 1.mp4"));
        let got = inspect(&[d.join("Downloads/Taxi.vpx"), d.join("Downloads/Popper Attract 1.mp4")], &Database::default(), &[], &layout, Tie::Found, &[]);
        let video = got.iter().find(|g| g.table.is_none()).expect("the video's download");
        assert_eq!(video.for_table.as_deref(), Some("Taxi"));
        assert_eq!(video.table_dir, None, "not the Downloads folder: places() then has the tables folder");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn files_dropped_after_a_table_are_tied_to_it() {
        let d = scratch("tie");
        let layout = Layout::under(&d.join("layout"));
        std::fs::create_dir_all(d.join("drop")).unwrap();
        // a backglass named for nothing: the one table being added, as the window shows it already
        touch(&d.join("drop/Some backglass.directb2s"));
        let db = Database::default();
        let afm = Known { stem: "Attack from Mars (Bally 1995)".into(), game_name: Some("afm_113b".into()), ..Default::default() };
        let tz = Known { stem: "Twilight Zone (Bally 1993)".into(), game_name: Some("tz_92".into()), ..Default::default() };
        let got = inspect(&[d.join("drop/Some backglass.directb2s")], &db, &[tz.clone()], &layout, Tie::Found, std::slice::from_ref(&afm));
        assert_eq!((got[0].for_table.as_deref(), got[0].for_note.as_deref()), (Some(afm.stem.as_str()), Some("being added with it")));
        assert!(got[0].rows.iter().any(|r| r.include), "its rows ticked once it's tied");
        // two tables being added: nothing says which, so it's to choose
        let mm = Known { stem: "Medieval Madness (Williams 1997)".into(), ..Default::default() };
        let got = inspect(&[d.join("drop/Some backglass.directb2s")], &db, &[], &layout, Tie::Found, &[afm.clone(), mm]);
        assert_eq!(got[0].for_table, None);
        // the window opened for a table: a later file goes with it, as the first ones did
        let got = inspect(&[d.join("drop/Some backglass.directb2s")], &db, &[], &layout, Tie::Joining(&tz), &[]);
        assert_eq!(got[0].for_table.as_deref(), Some(tz.stem.as_str()));
        // but one named for a table being added goes with that one
        touch(&d.join("drop/Attack from Mars (Bally 1995).directb2s"));
        let got = inspect(&[d.join("drop/Attack from Mars (Bally 1995).directb2s")], &db, &[], &layout, Tie::Joining(&tz), std::slice::from_ref(&afm));
        assert_eq!((got[0].for_table.as_deref(), got[0].for_note.as_deref()), (Some(afm.stem.as_str()), Some("named for it")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn music_goes_where_its_tables_script_plays_it() {
        let layout = Layout::under(Path::new("V"));
        let s = |from: &str| Step { from: from.into(), kind: Kind::Music, size: 1, to: Some(layout.tables.join("music").join(from)), note: None };
        let mut steps = vec![s("Media Pack/Music Files/BLIZZARD/01 - I Don_t Wanna Stop.mp3"), s("Media Pack/Music Files/BLIZZARD/02 - Perry Mason.mp3"), s("Other/song.mp3")];
        // one named by the script; another below a folder the script plays from; one it doesn't name
        music_as_its_script_plays(&mut steps, &["BLIZZARD\\01 - I Don_t Wanna Stop.mp3".into(), "BLIZZARD\\*".into(), "Music\\BLIZZARD\\x.mp3".into()], &layout);
        assert_eq!(steps[0].to, Some(layout.tables.join("music").join("BLIZZARD/01 - I Don_t Wanna Stop.mp3")));
        assert_eq!(steps[1].to, Some(layout.tables.join("music").join("BLIZZARD/02 - Perry Mason.mp3")));
        assert_eq!(steps[2].to, Some(layout.tables.join("music").join("Other/song.mp3")));
    }

    #[test]
    fn a_picture_named_as_one_of_the_tables_is_a_picture_for_it() {
        let d = scratch("picture");
        // a table file with one picture, `backdrop2`: its stream's first record, NAME
        let table = d.join("Terrifier.vpx");
        {
            let mut stg = cfb::create(&table).unwrap();
            stg.create_storage("/GameStg").unwrap();
            let mut s = stg.create_stream("/GameStg/Image0").unwrap();
            let name = b"backdrop2";
            use std::io::Write as _;
            s.write_all(&((8 + name.len()) as u32).to_le_bytes()).unwrap();
            s.write_all(b"NAME").unwrap();
            s.write_all(&(name.len() as u32).to_le_bytes()).unwrap();
            s.write_all(name).unwrap();
            s.flush().unwrap();
            drop(s);
            stg.flush().unwrap();
        }
        assert_eq!(crate::table::picture_names(&table).unwrap(), ["backdrop2"]);
        let layout = Layout::under(&d.join("layout"));
        let s = |from: &str| Step { from: from.into(), kind: Kind::Other, size: 1, to: None, note: None };
        let mut steps = vec![s("Alternate Desktop users backdrop/backdrop2.png"), s("Other/backdrop3.png")];
        pictures_for_the_table(&mut steps, Some(&table), "Terrifier", &layout);
        assert_eq!((steps[0].kind, steps[0].to.clone()), (Kind::TablePicture, Some(layout.tables.join("Terrifier pictures").join("backdrop2.png"))));
        assert_eq!((steps[1].kind, steps[1].to.clone()), (Kind::Other, None));
        // offered, not ticked
        let rows = rows_of(&steps);
        assert_eq!((rows[0].kind.as_str(), rows[0].include), ("tablePicture", false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_tables_files_go_in_its_own_folder_where_it_keeps_one() {
        use crate::analysis::Colouring;
        let root = std::env::temp_dir().join(format!("vpi-own-folder-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let layout = Layout::under(&root);
        let dir = layout.tables.join("Attack from Mars (Bally 1995)");
        // its own ROMs and Serum folders; no AltSound or PinUP folder of its own
        std::fs::create_dir_all(dir.join("pinmame").join("roms")).unwrap();
        std::fs::create_dir_all(dir.join("serum")).unwrap();
        let step = |kind: Kind, to: PathBuf| Step { from: "x".into(), kind, size: 1, to: Some(to), note: None };
        let mut steps = vec![
            step(Kind::Backglass, layout.tables.join("afm.directb2s")),
            step(Kind::Rom, layout.vpinmame.join("roms").join("afm_113b.zip")),
            step(Kind::Colouring(Colouring::Serum), layout.vpinmame.join("altcolor").join("afm_113b").join("afm_113b.cRZ")),
            step(Kind::Colouring(Colouring::Pin2dmd), layout.vpinmame.join("altcolor").join("afm_113b").join("pin2dmd.pal")),
            step(Kind::AltSound, layout.vpinmame.join("altsound").join("afm_113b").join("altsound.csv")),
            step(Kind::Music, layout.tables.join("music").join("theme.mp3")),
            step(Kind::PupPack, layout.pup_videos.join("afm_113b").join("screens.pup")),
            step(Kind::Table, layout.tables.join("afm 2.vpx")),
        ];
        into_its_own_folder(&mut steps, &layout, &dir, false);
        let got: Vec<PathBuf> = steps.iter().map(|s| s.to.clone().unwrap()).collect();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            got,
            [
                dir.join("afm.directb2s"),
                dir.join("pinmame").join("roms").join("afm_113b.zip"),
                dir.join("serum").join("afm_113b").join("afm_113b.cRZ"),
                // a PIN2DMD colouring with no folder of its own there: VPinMAME's
                layout.vpinmame.join("altcolor").join("afm_113b").join("pin2dmd.pal"),
                layout.vpinmame.join("altsound").join("afm_113b").join("altsound.csv"),
                dir.join("music").join("theme.mp3"),
                layout.pup_videos.join("afm_113b").join("screens.pup"),
                // a new table stays where the plan put it
                layout.tables.join("afm 2.vpx"),
            ]
        );
    }

    #[test]
    fn a_table_added_to_a_library_kept_per_game_gets_a_folder_of_its_own() {
        use crate::analysis::Colouring;
        let mut layout = Layout::under(Path::new("V-no-such-folder"));
        // kept together: no folder of its own
        assert_eq!(game_folder(&layout, &Database::default(), None, "afm VPW"), None);
        layout.per_game = true;
        // its game's folder, named for its file where VPS doesn't know its game
        let dir = game_folder(&layout, &Database::default(), None, "afm VPW").unwrap();
        assert_eq!(dir, layout.tables.join("afm VPW"));
        // a folder made for it: every kind in the folder VPX 10.8.1 reads it from there
        let step = |kind: Kind, to: PathBuf| Step { from: "x".into(), kind, size: 1, to: Some(to), note: None };
        let mut steps = vec![
            step(Kind::Rom, layout.vpinmame.join("roms").join("afm_113b.zip")),
            step(Kind::Colouring(Colouring::Serum), layout.vpinmame.join("altcolor").join("afm_113b").join("afm_113b.cRZ")),
            step(Kind::Colouring(Colouring::Pin2dmd), layout.vpinmame.join("altcolor").join("afm_113b").join("pin2dmd.pal")),
            step(Kind::AltSound, layout.vpinmame.join("altsound").join("afm_113b").join("altsound.csv")),
            step(Kind::PupPack, layout.pup_videos.join("afm_113b").join("screens.pup")),
            step(Kind::Backglass, layout.tables.join("afm VPW.directb2s")),
        ];
        into_its_own_folder(&mut steps, &layout, &dir, true);
        let got: Vec<PathBuf> = steps.iter().map(|s| s.to.clone().unwrap()).collect();
        assert_eq!(
            got,
            [
                dir.join("pinmame").join("roms").join("afm_113b.zip"),
                dir.join("serum").join("afm_113b").join("afm_113b.cRZ"),
                dir.join("vni").join("afm_113b").join("pin2dmd.pal"),
                dir.join("altsound").join("afm_113b").join("altsound.csv"),
                dir.join("pupvideos").join("afm_113b").join("screens.pup"),
                dir.join("afm VPW.directb2s"),
            ]
        );
    }

    #[test]
    fn colour_files_and_packs_fitted_to_the_rom_the_table_plays() {
        use crate::analysis::Colouring;
        let layout = Layout::under(Path::new("V-no-such-folder"));
        let colour = |from: &str, c| Step { from: from.into(), kind: Kind::Colouring(c), size: 1, to: Some(PathBuf::from("as planned")), note: None };
        let mut steps = vec![
            colour("tz_94h.cRZ", Colouring::Serum),
            colour("Batman_ColorDMD_v1.02.pal", Colouring::Pin2dmd),
            colour("afm_113b.cRZ", Colouring::Serum),
            colour("tz_92.cRZ", Colouring::Serum),
            Step { from: "altsound/tz_94h/altsound.csv".into(), kind: Kind::AltSound, size: 1, to: None, note: None },
        ];
        let contents = Contents { files: Vec::new(), pup_root: None, pup_name: None, altsound_folder: Some("altsound/tz_94h".into()), altsound_more: Vec::new(), dmd_folder: None, dmd_name: None, music_folder: None, readme: None, rom_set: None };
        let family = ["tz_92".to_string(), "tz_94h".to_string()];
        let known = |set: &str| ["tz_92", "tz_94h", "afm_113b"].contains(&set.to_lowercase().as_str());
        let left_out = fitted_to_its_rom(&mut steps, &contents, "tz_92", &family, &known, &layout);
        let altcolor = layout.vpinmame.join("altcolor");
        // another version's colouring kept as its own, Change the ROM said
        assert_eq!(steps[0].to, Some(altcolor.join("tz_94h").join("tz_94h.cRZ")));
        assert!(steps[0].note.as_deref().is_some_and(|n| n.contains("Change the ROM")));
        // a pair named for nothing PinMAME knows, under the name the player looks for
        assert_eq!(steps[1].to, Some(altcolor.join("tz_92").join("pin2dmd.pal")));
        // another machine's left out; the table's own as planned
        assert_eq!(left_out, [2]);
        assert_eq!(steps[3].to, Some(PathBuf::from("as planned")));
        // another version's AltSound pack put in as the table's set's
        assert!(steps[4].note.as_deref().is_some_and(|n| n.contains("another version")));
    }

    #[test]
    fn a_rar_archives_later_parts_come_with_its_first() {
        assert!(later_part(Path::new("x.part2.rar")));
        assert!(!later_part(Path::new("x.part1.rar")));
        assert!(later_part(Path::new("x.r00")));
        assert!(!later_part(Path::new("x.rar")));
    }

    #[test]
    fn a_packs_files_are_one_row() {
        let s = |from: &str, kind, to: &str| Step { from: from.into(), kind, size: 10, to: Some(PathBuf::from(to)), note: None };
        let steps = vec![
            s("Taxi.vpx", Kind::Table, "T/Taxi.vpx"),
            s("pack/screens.pup", Kind::PupPack, "P/taxi/screens.pup"),
            s("pack/Backglass/a.mp4", Kind::PupPack, "P/taxi/Backglass/a.mp4"),
            Step { from: "read me.txt".into(), kind: Kind::Readme, size: 1, to: None, note: Some("shown".into()) },
        ];
        let rows = rows_of(&steps);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[1].kind.as_str(), rows[1].files, rows[1].name.as_str()), ("pupPack", 2, "taxi"));
        assert_eq!((rows[2].state.as_str(), rows[2].include), ("skip", false));
    }

    #[test]
    fn a_backglass_named_for_a_library_table_with_a_release_beside_it() {
        use crate::vps::{Game, TableFile};
        let game = |id: &str, name: &str, year| Game { id: id.into(), name: name.into(), manufacturer: "Original".into(), year: Some(year), table_files: vec![TableFile { table_format: Some("VPX".into()), ..Default::default() }], ..Default::default() };
        let db = Database { games: vec![game("diablo", "Diablo Pinball", 2017), game("aero", "Aerosmith", 2019)] };
        let diablo = Known { stem: "Diablo Pinball v600".into(), game_name: Some("diablo".into()), vps_game: Some("diablo".into()), ..Default::default() };
        let aero = Known { stem: "Aerosmith-(Original 2019) Pup Pack".into(), vps_game: Some("aero".into()), ..Default::default() };
        let contents = analyse(&Listing { source: Source::Folder("x".into()), entries: vec![archive::Entry { path: "Diablo Pinball v4 16.9 With Full DMD.directb2s".into(), size: 1, modified: None }] });
        // its name holds the library's table's game's, a release's words beside it
        let known = [aero.clone(), diablo];
        let Ok((k, how)) = table_for(&contents, &known, &db) else { panic!("not tied to a table") };
        assert_eq!(k.stem, "Diablo Pinball v600", "{how}");
        // and its name speaks of another game than the table being added with it
        assert!(names_another(&contents, &aero, &db));
        assert!(!names_another(&contents, &Known { vps_game: Some("diablo".into()), ..aero }, &db));
    }

    #[test]
    fn folders_nested_thousands_deep_split_no_further_than_a_few() {
        let deep = "a/".repeat(5000);
        let entries = vec![format!("{deep}x.vpx"), format!("{deep}y.vpx"), "z.vpx".to_string()];
        let mut parts = Vec::new();
        split_folder("", &entries, &mut parts, 0);
        // the deep folder one part, below the depth splitting stops at, and the table at the top
        assert_eq!(parts.len(), 2, "{:?}", parts.iter().map(|p| &p.0).collect::<Vec<_>>());
    }

    #[test]
    fn programs_in_a_download_are_never_offered_a_place() {
        let d = scratch("programs");
        let layout = Layout::under(&d);
        let drop = d.join("A table's extras");
        for f in ["extras/VPinballX64.exe", "extras/plugins/pinmame/pinmame64.dll", "extras/notes.dat", "setup.bat"] {
            let p = drop.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"x").unwrap();
        }
        let downloads = inspect(std::slice::from_ref(&drop), &Database { games: Vec::new() }, &[], &layout, Tie::Found, &[]);
        let dl = &downloads[0];
        let offered: Vec<&str> = dl.rows.iter().flat_map(|r| r.steps.iter().map(|&i| dl.steps[i].from.as_str())).collect();
        assert!(offered.iter().all(|f| !f.ends_with(".exe") && !f.ends_with(".dll") && !f.ends_with(".bat")), "{offered:?}");
        assert!(offered.iter().any(|f| f.ends_with("notes.dat")), "{offered:?}");
        assert!(dl.notes.iter().any(|n| n.starts_with("3 programs in it left out")), "{:?}", dl.notes);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn files_for_a_game_not_in_the_library_make_its_page() {
        use crate::vps::{Game, TableFile};
        let d = scratch("new-page");
        let layout = Layout::under(&d);
        let db = Database { games: vec![Game { id: "ft".into(), name: "Fish Tales".into(), manufacturer: "Williams".into(), year: Some(1992), table_files: vec![TableFile { table_format: Some("VPX".into()), ..Default::default() }], ..Default::default() }] };
        let drop = d.join("Fish Tales backglass");
        std::fs::create_dir_all(&drop).unwrap();
        std::fs::write(drop.join("Fish Tales.directb2s"), b"backglass").unwrap();
        // nothing of the game in the library: a page for it, its backglass named as VPS names the game
        let downloads = inspect(std::slice::from_ref(&drop), &db, &[], &layout, Tie::Found, &[]);
        let dl = &downloads[0];
        let page = dl.new_page.as_ref().expect("a page for its game");
        assert_eq!((page.game.as_str(), page.stem.as_str()), ("ft", "Fish Tales (Williams 1992)"));
        assert_eq!(dl.for_table.as_deref(), Some("Fish Tales (Williams 1992)"));
        let row = dl.rows.iter().find(|r| r.kind == "backglass").unwrap();
        assert_eq!(row.to.as_deref(), Some(layout.tables.join("Fish Tales (Williams 1992).directb2s").as_path()));
        assert!(row.include, "ticked: it has a table to be named for");
        // the page in the library: what's dropped for the game later is tied to it, no second page
        let waiting = Known { stem: page.stem.clone(), vps_game: Some("ft".into()), file: Some(layout.tables.join("Fish Tales (Williams 1992).vpx")), waiting: true, ..Default::default() };
        let again = inspect(std::slice::from_ref(&drop), &db, std::slice::from_ref(&waiting), &layout, Tie::Found, &[]);
        assert!(again[0].new_page.is_none());
        assert_eq!(again[0].for_table.as_deref(), Some("Fish Tales (Williams 1992)"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_rom_said_afresh_as_the_window_changes() {
        let d = scratch("missing-rom");
        let layout = Layout::under(&d);
        let download = |name: &str| Download {
            source: d.join(name),
            name: name.into(),
            what: String::new(),
            table: None,
            for_table: None,
            new_page: None,
            joins: None,
            for_note: None,
            rom: None,
            pup: None,
            stem: None,
            media_name: None,
            notes: Vec::new(),
            rows: Vec::new(),
            readme: None,
            error: None,
            locked: false,
            listing: None,
            steps: Vec::new(),
            table_dir: None,
            plays: Plays::default(),
            previews: Previews::default(),
        };
        let mut table = download("Star Wars Trilogy.vpx");
        table.table = Some(TableFound {
            file: "Star Wars Trilogy.vpx".into(),
            stem: "Star Wars Trilogy".into(),
            game_id: None,
            game: None,
            maker: None,
            year: None,
            file_id: None,
            version: None,
            authors: Vec::new(),
            sure: false,
            how: String::new(),
            game_name: Some("swtril43".into()),
            pinmame: true,
            pup_names: Vec::new(),
            helpers: Vec::new(),
            own_name: None,
            own_authors: None,
            own_version: None,
            music: Vec::new(),
            on_disk: None,
        });
        let mut downloads = vec![table];
        // said once, however often the window changes
        note_missing_roms(&mut downloads, &layout);
        note_missing_roms(&mut downloads, &layout);
        assert_eq!(downloads[0].notes.len(), 1);
        // its ROM dropped onto the window after it: the note gone
        let mut rom = download("swtril43.zip");
        rom.steps.push(Step { from: "swtril43.zip".into(), kind: Kind::Rom, size: 1, to: Some(layout.vpinmame.join("roms").join("swtril43.zip")), note: None });
        downloads.push(rom);
        note_missing_roms(&mut downloads, &layout);
        assert!(downloads[0].notes.is_empty(), "{:?}", downloads[0].notes);
        // and back once it's taken out
        downloads.pop();
        note_missing_roms(&mut downloads, &layout);
        assert_eq!(downloads[0].notes.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
