// Its rules follow VPin Studio's UploaderAnalysis (https://github.com/syd711/vpin-studio, its main
// branch): which files make a PinUP pack, an AltSound pack, a colouring, a DMD
// folder, music, a ROM, and the rest. Copyright (c) 2022 syd711. MIT licence
// (LICENSE-VPinStudio.txt beside this crate's Cargo.toml); this work is offered under the same terms.

//! What each file in a drop is, as VPin Studio tells them apart: a PinUP pack
//! by its marker files or its many folders of videos, an AltSound pack by its
//! table of sounds, a colouring by its file's kind, a DMD folder by its name,
//! music by its sound files outside those, and the rest by their kind of file.
//! Then the ROM the drop is for, from what names it. Where ours differs from
//! VPin Studio's it says so.

use crate::archive::{Entry, Listing};

/// What one file of a drop is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A VPX table.
    Table,
    /// A Visual Pinball 9 table (`.vpt`), which ours doesn't play.
    OldTable,
    /// A Future Pinball table or library (`.fpt`, `.fpl`), played in Future Pinball itself.
    FuturePinball,
    Backglass,
    /// B2S Server's window places for the table (`.res`).
    BackglassPlaces,
    /// The layout of the table's score display (`.nix`, ours): what VPX's score display draws and
    /// where in it — a VPMU table's Stern LCD among it. VPX reads it beside the table, named for it.
    DisplayLayout,
    /// The table's views (`.pov`).
    Pov,
    /// The table's physics, as VPX's editor exports them (`.vpp`; ours, VPin Studio leaves them out).
    Physics,
    /// The table's own settings (`.ini`).
    TableSettings,
    /// A script in place of the table's own (`.vbs`).
    Script,
    /// A script file the table's script loads (`KISSCore.vbs`), found so by the drop's plan.
    HelperScript,
    /// A VPU patch (`.dif`).
    Patch,
    /// A ROM set (a zip inside the drop, or the drop itself).
    Rom,
    PupPack,
    AltSound,
    Colouring(Colouring),
    /// An UltraDMD or FlexDMD folder of the table's own pictures.
    DmdFolder,
    Music,
    /// The machine's memory (`.nv`).
    Nvram,
    /// PinMAME's settings for the game (`.cfg`).
    PinmameSettings,
    /// BAM's settings for a Future Pinball table (`.cfg`, in a download holding the table): its
    /// camera, lighting and BAM's own options, as its author set them (ours).
    BamSettings,
    /// Front-end media: wheel, backglass and playfield pictures and videos.
    Media,
    /// A picture named as one of its table's own (`backdrop2.png` for its picture `backdrop2`), which
    /// the player reads in the table's own's place, the table file left as it is: found so by the
    /// drop, which knows the table (ours).
    TablePicture,
    /// A manual or rule sheet to read (`.pdf`), kept beside its table, named for it (ours).
    Manual,
    /// A read-me: a text file outside the packs, or a picture of the instructions beside the music
    /// (ours: a media pack's note to put its music folder in place, written on a picture).
    Readme,
    /// An archive inside the drop, not a ROM: to be opened by itself.
    InnerArchive,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colouring {
    /// Serum (`.cRZ`, `.cROMc`).
    Serum,
    /// PIN2DMD's older files (`.pal`, `.vni`).
    Pin2dmd,
    /// PIN2DMD's encrypted files (`.pac`).
    Pin2dmdPac,
}

impl Kind {
    pub fn describe(self) -> &'static str {
        match self {
            Kind::Table => "table",
            Kind::OldTable => "Visual Pinball 9 table (not played)",
            Kind::FuturePinball => "Future Pinball table or library",
            Kind::Backglass => "backglass",
            Kind::BackglassPlaces => "backglass window places",
            Kind::DisplayLayout => "score display layout",
            Kind::Pov => "table views (POV)",
            Kind::Physics => "table physics (VPP)",
            Kind::TableSettings => "table settings",
            Kind::Script => "script replacing the table's",
            Kind::HelperScript => "script its table loads",
            Kind::Patch => "VPU patch",
            Kind::Rom => "ROM",
            Kind::PupPack => "PinUP pack",
            Kind::AltSound => "AltSound pack",
            Kind::Colouring(Colouring::Serum) => "Serum coloring",
            Kind::Colouring(Colouring::Pin2dmd) => "PIN2DMD coloring",
            Kind::Colouring(Colouring::Pin2dmdPac) => "PIN2DMD coloring (.pac)",
            Kind::DmdFolder => "UltraDMD or FlexDMD folder",
            Kind::Music => "music",
            Kind::Nvram => "machine memory (NVRAM)",
            Kind::PinmameSettings => "PinMAME settings",
            Kind::BamSettings => "BAM settings for the table",
            Kind::Media => "front-end media",
            Kind::TablePicture => "picture for the table",
            Kind::Manual => "manual",
            Kind::Readme => "read-me",
            Kind::InnerArchive => "archive inside (open it by itself)",
            Kind::Other => "other",
        }
    }
}

/// A drop's files sorted out.
#[derive(Clone, Debug)]
pub struct Contents {
    pub files: Vec<(Entry, Kind)>,
    /// The PinUP pack's top folder (with its `/`), and its name: the ROM or game it's for. Empty
    /// where the drop is the pack itself, its files at the archive's or folder's top (`pup_name`).
    pub pup_root: Option<String>,
    /// The name of a PinUP pack that's the drop itself: the archive's, or the folder's (ours).
    pub pup_name: Option<String>,
    /// The AltSound pack's folder: the one libaltsound plays first, where the drop holds several.
    pub altsound_folder: Option<String>,
    /// Other AltSound packs' folders, each kept as another version of it (`versions`).
    pub altsound_more: Vec<String>,
    /// The UltraDMD or FlexDMD folder of the table's own pictures, with the path in the drop.
    /// Empty where the drop is the folder itself (`dmd_name`).
    pub dmd_folder: Option<String>,
    /// The name of an UltraDMD or FlexDMD folder that's the drop itself: the folder's, or the
    /// archive's (ours).
    pub dmd_name: Option<String>,
    pub music_folder: Option<String>,
    /// The read-me's text, the first one found.
    pub readme: Option<String>,
    /// The drop is itself a ROM set, a zip named for it (ours).
    pub rom_set: Option<String>,
}

const ROM_SUFFIXES: [&str; 10] = ["bin", "rom", "cpu", "snd", "dat", "s2", "l1", "ic1", "ic2", "ic3"];
/// What's for reading, beside a ROM set's files: never one of them.
pub(crate) const READ_SUFFIXES: [&str; 6] = ["txt", "pdf", "nfo", "md", "htm", "html"];
/// VPin Studio's, and PinballX's older videos (`.f4v`, ours).
const MEDIA_SUFFIXES: [&str; 6] = ["mp3", "png", "apng", "jpg", "mp4", "f4v"];
const MUSIC_SUFFIXES: [&str; 3] = ["mp3", "ogg", "wav"];
const VIDEO_SUFFIXES: [&str; 2] = ["mp4", "mkv"];
pub(crate) const PICTURE_SUFFIXES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
/// Words in a front-end media file's path naming the screen it's for: VPin Studio's screens, and
/// ours on top — what media packs name the files for PinUP Popper's game info and game help
/// screens (a `Flyer` folder, a `Credits` one, an `Instructions` one), and a table's logos, its
/// wheel's pictures, which `plan::media_folder` places there; and PinballX's and PinballY's names
/// for a playfield's (`Table Videos`, `Table Images`).
const MEDIA_SCREENS: [&str; 21] = [
    "wheel", "backglass", "playfield", "topper", "dmd", "fulldmd", "apron", "loading", "audio", "gameinfo", "gamehelp", "menu", "game info", "game help", "flyer", "credits", "instruction", "rules", "logo", "table video", "table image",
];
/// A PinUP pack's root has at least this many folders, with this many videos under them, when
/// it has none of a pack's own files (VPin Studio's fallback).
const PUP_MIN_FOLDERS: usize = 10;
const PUP_MIN_VIDEOS: usize = 10;

/// A zip named as PinMAME names a ROM set: up to 16 letters, digits and underscores (`afm_113b.zip`).
pub(crate) fn looks_like_rom_set(name: &str) -> bool {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    (2..=16).contains(&stem.len()) && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// An ending a kind of file other than a ROM's has: a table's, its companions', a pack's, an
/// archive's, a document's, a picture's, a sound's or a video's (none of PinMAME's ROM files ends so).
fn another_kind(ext: &str) -> bool {
    const OTHERS: [&str; 24] = [
        "vpx", "vpt", "fpt", "fpl", "directb2s", "b2spro", "res", "nix", "pov", "vpp", "ini", "vbs", "dif", "nv", "cfg", "crz", "cromc", "pal", "vni", "pac", "zip", "7z", "rar", "csv",
    ];
    let lists: [&[&str]; 5] = [&READ_SUFFIXES, &MEDIA_SUFFIXES, &MUSIC_SUFFIXES, &VIDEO_SUFFIXES, &PICTURE_SUFFIXES];
    OTHERS.contains(&ext) || lists.iter().any(|l| l.contains(&ext))
}

fn ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(d, _)| d)
}

/// `path` lies under `folder` (given with or without its `/`).
fn below(folder: &str, path: &str) -> bool {
    let f = folder.trim_end_matches('/');
    !f.is_empty() && path.len() > f.len() && path.starts_with(f) && path.as_bytes()[f.len()] == b'/'
}

/// `path` is one of the PinUP pack's files: under its top folder, or anywhere where the drop is the
/// pack itself (its top folder empty).
fn in_pack(root: &str, path: &str) -> bool {
    root.is_empty() || below(root, path)
}

/// One of a PinUP pack's own files, which tell a pack (VPin Studio's): its screens, one of its
/// layouts' batch files or its editor's, a script-only pack's note.
fn pup_marker(n: &str) -> bool {
    let lower = n.to_lowercase();
    n.contains("screens.pup")
        || (lower.contains("option") && lower.ends_with(".bat"))
        || n.contains("EditThisPuPPack.bat")
        || (lower.contains("screen") && lower.ends_with(".bat"))
        || n.contains("scriptonly.txt")
}

/// PinSound's folders, which an AltSound pack in its older layout keeps its sounds in — libaltsound's
/// "Legacy (PinSound)" format, which it plays where a pack has no list of its sounds — each sound in
/// a folder of its own (`sfx/0007255553-label/7255553__LEGACY__.wav`).
pub(crate) const PINSOUND_FOLDERS: [&str; 5] = ["jingle", "music", "sfx", "voice", "single"];

/// The AltSound packs in a drop, by their folders, as libaltsound tells them: each folder holding a
/// list of its sounds (`altsound.csv`, `g-sound.csv`), then each in PinSound's layout outside those —
/// holding PinSound's `config.pinsound`, or sounds in two or more of PinSound's folders, each in a
/// folder of its own named for its number (ours: a download carrying one pack in both layouts had
/// the second left unsorted). The first is the one that plays.
fn altsound_folders(names: &[&str]) -> (Option<String>, Vec<String>) {
    let mut found: Vec<String> = Vec::new();
    let add = |found: &mut Vec<String>, f: &str| {
        if !f.is_empty() && !found.iter().any(|x| x.eq_ignore_ascii_case(f)) {
            found.push(f.to_string());
        }
    };
    for n in names {
        let lower = n.to_lowercase();
        if (lower.ends_with("/altsound.csv") || lower.ends_with("/g-sound.csv")) && let Some(f) = folder(n) {
            add(&mut found, f);
        }
    }
    let lists = found.len();
    // PinSound's layout: its folders seen below each folder
    let mut seen: Vec<(String, Vec<String>)> = Vec::new();
    for n in names {
        let lower = n.to_lowercase();
        if lower.ends_with("/config.pinsound") {
            if let Some(f) = folder(n) {
                seen.push((f.to_string(), PINSOUND_FOLDERS.iter().map(|s| s.to_string()).collect()));
            }
            continue;
        }
        if !MUSIC_SUFFIXES.contains(&ext(n).as_str()) {
            continue;
        }
        // `<pack>/<kind>/<its sound's number>-<name>/<file>`, as libaltsound reads them
        let parts: Vec<&str> = n.split('/').collect();
        for i in 1..parts.len().saturating_sub(2) {
            let name = parts[i].to_lowercase();
            if PINSOUND_FOLDERS.contains(&name.as_str()) && parts[i + 1].starts_with(|c: char| c.is_ascii_hexdigit()) {
                let top = parts[..i].join("/");
                match seen.iter_mut().find(|(f, _)| f.eq_ignore_ascii_case(&top)) {
                    Some((_, of)) if !of.contains(&name) => of.push(name),
                    Some(_) => {}
                    None => seen.push((top, vec![name])),
                }
                break;
            }
        }
    }
    for (f, of) in seen {
        // a listed pack's own folders aren't a pack of their own
        let in_listed = found[..lists].iter().any(|l| l.eq_ignore_ascii_case(&f) || below(l, &f));
        if of.len() >= 2 && !in_listed {
            add(&mut found, &f);
        }
    }
    let mut packs = found.into_iter();
    (packs.next(), packs.collect())
}

/// The folder a pack keeps its layouts in, each a folder of its `.pup` files the layout's batch
/// file copies into the pack (`PuP-Pack_Options/<layout>/screens.pup`).
const PUP_OPTIONS: &str = "pup-pack_options/";

/// Sorts out a drop's files (VPin Studio's `UploaderAnalysis`).
/// Sound files loose in a drop for a table already in the library — dropped on it, or found its by
/// their names — are its music, as beside a table file (ours: found adding Tom and Jerry's songs
/// to it on its own).
pub fn loose_music_for_a_table(contents: &mut Contents) {
    if contents.altsound_folder.is_some() {
        return;
    }
    for (e, kind) in &mut contents.files {
        if *kind == Kind::Other && !e.path.contains('/') && MUSIC_SUFFIXES.contains(&ext(&e.path).as_str()) {
            *kind = Kind::Music;
        }
    }
}

pub fn analyse(listing: &Listing) -> Contents {
    // macOS's leftovers and Scorbit's files are passed over, as VPin Studio does
    let entries: Vec<Entry> = listing.entries.iter().filter(|e| !e.path.contains("_MACOSX") && !e.path.to_lowercase().contains("scorbit")).cloned().collect();
    let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    let folders: Vec<&str> = {
        let mut f: Vec<&str> = names.iter().filter_map(|n| folder(n)).collect();
        f.sort();
        f.dedup();
        f
    };
    let pup_root = pup_root(&names, &folders);
    // a pack that's the drop itself goes by the drop's name, the folder it was zipped from
    let pup_name = match (&listing.source, pup_root.as_deref()) {
        (crate::archive::Source::Archive(a), Some("")) => Some(a.name()),
        (crate::archive::Source::Folder(d), Some("")) => d.file_name().map(|n| n.to_string_lossy().into_owned()),
        _ => None,
    };
    let (altsound_folder, altsound_more) = altsound_folders(&names);
    let dmd_folder = dmd_folder(&folders, pup_root.as_deref());
    // an UltraDMD or FlexDMD folder that's the drop itself, dropped by its own name as its table's
    // script names it (`curDir & "\" & cGameName & ".UltraDMD"`), its files at the drop's top: never
    // a drop holding a table, nor one another kind of folder claims (ours)
    let dropped_name = match &listing.source {
        crate::archive::Source::Archive(a) => Some(a.name()),
        crate::archive::Source::Folder(d) => d.file_name().map(|n| n.to_string_lossy().into_owned()),
        crate::archive::Source::File(_) => None,
    };
    let dmd_name = dropped_name.filter(|n| dmd_folder.is_none() && pup_root.is_none() && is_dmd_name(n) && !names.iter().any(|p| matches!(ext(p).as_str(), "vpx" | "fpt")));
    let dmd_folder = if dmd_name.is_some() { Some(String::new()) } else { dmd_folder };
    let music_folder = if altsound_folder.is_some() { None } else { music_folder(&names, pup_root.as_deref(), dmd_folder.as_deref()) };
    // sound files loose beside a table are its music, which VPX and the player play from the
    // `music` folder beside the table (ours: VPin Studio's music needs a folder of its own)
    let loose_music = altsound_folder.is_none() && names.iter().any(|n| ext(n) == "vpx");
    // a drop of ROM files alone, with no folders, is a ROM set (VPin Studio's `isRom`); ours: a
    // read-me beside them, anywhere, aside — Stern's code updates keep theirs in folders of their own
    // (`projects/images/fg/12.00/FGreadme.txt` beside `fg_1200af.bin`) — and a file PinMAME names in
    // its sets whatever its ending (`sw0211.u17`, `ic20.lgc`, none at all: a fifth of PinMAME's
    // sets hold one the endings miss), asked only for an ending no other kind of file has
    let rom_file = |n: &str| {
        let e = ext(n);
        ROM_SUFFIXES.contains(&e.as_str())
            || (e.len() == 2 && e.as_bytes()[1].is_ascii_digit())
            || e.parse::<u32>().is_ok()
            || (!another_kind(&e) && crate::roms::known_file_name(file_name(n)))
    };
    // ours too: a merged set, MAME's way of keeping a game's every version in one zip — the parent's
    // files at its top, each clone's own in a folder named for the clone (`sfightii.zip`, MAME's name
    // for PinMAME's `sfight2`, holding `sfightiia/gprom1.bin`)
    let in_clone_folder = |n: &str| folder(n).is_some_and(|f| !f.contains('/') && looks_like_rom_set(f));
    let rom_set = !names.iter().any(|n| matches!(ext(n).as_str(), "vpx" | "vpt" | "fpt" | "directb2s" | "b2spro"))
        && names.iter().filter(|n| !READ_SUFFIXES.contains(&ext(n).as_str())).all(|n| (!n.contains('/') || in_clone_folder(n)) && rom_file(n))
        && names.iter().any(|n| !n.contains('/') && rom_file(n));

    // a download holding a Future Pinball table: its `.cfg` is BAM's settings for it, not PinMAME's
    // (ours)
    let future_pinball = names.iter().any(|n| ext(n) == "fpt");

    let mut readme = None;
    let mut files = Vec::new();
    for e in &entries {
        let p = e.path.as_str();
        let x = ext(p);
        let lower = p.to_lowercase();
        let kind = if pup_root.as_deref().is_some_and(|r| in_pack(r, p)) {
            Kind::PupPack
        } else if altsound_folder.iter().chain(&altsound_more).any(|f| below(f, p)) {
            Kind::AltSound
        } else if dmd_folder.as_deref().is_some_and(|f| f.is_empty() || below(f, p)) {
            Kind::DmdFolder
        } else if rom_set && !READ_SUFFIXES.contains(&x.as_str()) {
            Kind::Rom
        } else {
            match x.as_str() {
                "vpx" => Kind::Table,
                "vpt" => Kind::OldTable,
                "fpt" | "fpl" => Kind::FuturePinball,
                "directb2s" | "b2spro" => Kind::Backglass,
                "res" => Kind::BackglassPlaces,
                "nix" => Kind::DisplayLayout,
                "pov" => Kind::Pov,
                "vpp" => Kind::Physics,
                "ini" if !lower.ends_with("altsound.ini") && !lower.contains("pinup") => Kind::TableSettings,
                "vbs" => Kind::Script,
                "dif" => Kind::Patch,
                "nv" => Kind::Nvram,
                "cfg" if future_pinball => Kind::BamSettings,
                "cfg" => Kind::PinmameSettings,
                "crz" | "cromc" => Kind::Colouring(Colouring::Serum),
                "pal" | "vni" => Kind::Colouring(Colouring::Pin2dmd),
                "pac" => Kind::Colouring(Colouring::Pin2dmdPac),
                // a ROM's zip: under a `roms` folder, or named as PinMAME names its sets (ours: VPin
                // Studio takes the first zip it meets)
                "zip" if lower.contains("rom") || looks_like_rom_set(file_name(p)) => Kind::Rom,
                "zip" | "7z" | "rar" => Kind::InnerArchive,
                // every text file outside the packs is something to read (ours: VPin Studio's read-me
                // is one named so; a media pack's `INSTALLATION INSTRUCTIONS.txt` went unsorted), a web
                // page too (a ROM set's `readme.html` left unsorted had its set placed file by file)
                "txt" | "nfo" | "md" | "htm" | "html" => Kind::Readme,
                "pdf" => Kind::Manual,
                _ if music_folder.as_deref().is_some_and(|f| below(f, p)) && MUSIC_SUFFIXES.contains(&x.as_str()) => Kind::Music,
                _ if loose_music && !p.contains('/') && MUSIC_SUFFIXES.contains(&x.as_str()) => Kind::Music,
                // a picture beside the music, in its folder or the one holding it, that names no screen:
                // the pack's own note on where its music goes, not a picture to install
                _ if PICTURE_SUFFIXES.contains(&x.as_str())
                    && music_folder.as_deref().is_some_and(|f| folder(p) == Some(f) || folder(f).is_some_and(|holding| folder(p) == Some(holding)))
                    && !MEDIA_SCREENS.iter().any(|s| lower.contains(s)) =>
                {
                    Kind::Readme
                }
                _ if MEDIA_SUFFIXES.contains(&x.as_str()) && !lower.contains("screenshot") && MEDIA_SCREENS.iter().any(|s| lower.contains(s)) => Kind::Media,
                _ => Kind::Other,
            }
        };
        if kind == Kind::Readme && readme.is_none() && x == "txt" {
            readme = listing.read_text(p, 64 * 1024);
        }
        files.push((e.clone(), kind));
    }
    // the set's name: the archive's, or a folder's or a file's dropped loose where it reads as one
    let rom_set = match &listing.source {
        crate::archive::Source::Archive(a) if rom_set => Some(a.name()),
        crate::archive::Source::Folder(d) if rom_set => d.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| looks_like_rom_set(n)),
        crate::archive::Source::File(f) if rom_set => f.file_stem().map(|n| n.to_string_lossy().into_owned()).filter(|n| looks_like_rom_set(n)),
        _ => None,
    };
    Contents { files, pup_root, pup_name, altsound_folder, altsound_more, dmd_folder, dmd_name, music_folder, readme, rom_set }
}

/// A folder named as tables' scripts name their UltraDMD or FlexDMD pictures' folder: the game's or
/// table's name and `.UltraDMD` or `.FlexDMD`.
fn is_dmd_name(name: &str) -> bool {
    let low = name.to_lowercase();
    [".ultradmd", ".flexdmd"].iter().any(|x| low.len() > x.len() && low.ends_with(x))
}

/// A PinUP pack's top folder (VPin Studio's `getPupPackRootDirectory`): the shortest folder
/// holding one of a pack's own files, unless its name has a space; else, VPin Studio's fallback, a
/// folder of many folders full of videos. Ours on top: a layout kept among the pack's options
/// tells the folder holding them (`PuP-Pack_Options`), and a pack's own files at the drop's top,
/// with no table or backglass there, tell a pack zipped from inside its folder — the drop itself
/// the pack, its top folder empty.
fn pup_root(names: &[&str], folders: &[&str]) -> Option<String> {
    let whole_drop_may_be = !names.iter().any(|n| matches!(ext(n).as_str(), "vpx" | "vpt" | "fpt" | "directb2s" | "b2spro"));
    let mut best: Option<String> = None;
    for n in names {
        if !pup_marker(n) {
            continue;
        }
        let lower = n.to_lowercase();
        let options = lower.match_indices(PUP_OPTIONS).map(|(at, _)| at).find(|&at| at == 0 || lower.as_bytes()[at - 1] == b'/');
        let path = match (options, folder(n)) {
            (Some(at), _) => n[..at].to_string(),
            (None, Some(d)) => format!("{d}/"),
            (None, None) => String::new(),
        };
        if path.is_empty() && !whole_drop_may_be {
            continue;
        }
        if best.as_ref().is_none_or(|b| b.len() > path.len()) {
            best = Some(path);
        }
    }
    if let Some(b) = &best {
        let name = b.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if name.contains(' ') {
            best = None;
        }
    }
    best.or_else(|| {
        let mut by_parent: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> = Default::default();
        for f in folders {
            if let Some((parent, sub)) = f.rsplit_once('/') {
                by_parent.entry(parent).or_default().insert(sub);
            }
        }
        let mut found: Option<(String, usize)> = None;
        for (parent, subs) in by_parent {
            if subs.len() < PUP_MIN_FOLDERS || found.as_ref().is_some_and(|(_, n)| subs.len() <= *n) {
                continue;
            }
            let videos = names.iter().filter(|n| below(parent, n) && VIDEO_SUFFIXES.contains(&ext(n).as_str())).count();
            if videos >= PUP_MIN_VIDEOS {
                found = Some((format!("{parent}/"), subs.len()));
            }
        }
        found.map(|(p, _)| p)
    })
}

/// An UltraDMD or FlexDMD folder (VPin Studio's `getDMDPath`).
fn dmd_folder(folders: &[&str], pup_root: Option<&str>) -> Option<String> {
    for f in folders {
        if pup_root.is_some_and(|r| in_pack(r, f)) {
            continue;
        }
        for segment in f.split('/') {
            if segment.contains("UltraDMD") || segment.contains("FlexDMD") {
                let end = f.find(segment).map_or(f.len(), |p| p + segment.len());
                return Some(f[..end].to_string());
            }
            if (segment.ends_with("DMD") || segment.to_lowercase().ends_with(".flex"))
                && !segment.eq_ignore_ascii_case("DMD")
                && !segment.eq_ignore_ascii_case("FullDMD")
                && !segment.contains(' ')
            {
                return Some(f.to_string());
            }
        }
    }
    None
}

/// The folder music is in (VPin Studio's `getMusicFolder`): the first sound file in a folder,
/// outside a PinUP pack and a DMD folder, unless videos lie there too.
fn music_folder(names: &[&str], pup_root: Option<&str>, dmd: Option<&str>) -> Option<String> {
    let found = names.iter().find(|n| {
        MUSIC_SUFFIXES.contains(&ext(n).as_str()) && !pup_root.is_some_and(|r| in_pack(r, n)) && !dmd.is_some_and(|d| n.contains(d)) && n.contains('/')
    })?;
    let path = folder(found)?.to_string();
    let videos = names.iter().any(|n| VIDEO_SUFFIXES.contains(&ext(n).as_str()) && below(&path, n));
    (!videos).then_some(path)
}

impl Contents {
    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Entry> {
        self.files.iter().filter(move |(_, k)| *k == kind).map(|(e, _)| e)
    }

    /// The AltSound pack `path` is in: the one that plays (0), or another kept as a version (1 on),
    /// with its folder; the deepest holding it, where one pack's folder holds another's.
    pub fn altsound_pack_of(&self, path: &str) -> Option<(usize, &str)> {
        self.altsound_folder.iter().chain(&self.altsound_more).enumerate().filter(|(_, f)| below(f, path)).max_by_key(|(_, f)| f.len()).map(|(i, f)| (i, f.as_str()))
    }

    /// The tables in the drop.
    pub fn tables(&self) -> Vec<&Entry> {
        self.of(Kind::Table).collect()
    }

    /// The ROM names the drop gives: its own, a ROM set's; its ROM zips', its PinUP pack's folder,
    /// its AltSound pack's, its colouring's and machine memory's names; each once, in that order.
    pub fn rom_hints(&self) -> Vec<String> {
        let stem = |p: &str| file_name(p).rsplit_once('.').map_or(file_name(p), |(s, _)| s).to_string();
        let mut out: Vec<String> = Vec::new();
        // each a machine's name for its folders: plain, none climbing out of VPinMAME's
        let mut add = |s: String| {
            if crate::installed::plain_name(&s) && !out.iter().any(|o| o.eq_ignore_ascii_case(&s)) {
                out.push(s);
            }
        };
        if let Some(r) = &self.rom_set {
            add(r.clone());
        }
        for e in self.of(Kind::Rom) {
            if ext(&e.path) == "zip" {
                add(stem(&e.path));
            }
        }
        if let Some(r) = &self.pup_root {
            add(r.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string());
        }
        if let Some(n) = &self.pup_name {
            add(n.clone());
        }
        if let Some(a) = &self.altsound_folder {
            add(a.rsplit('/').next().unwrap_or("").to_string());
        }
        for (e, k) in &self.files {
            if matches!(k, Kind::Colouring(_) | Kind::Nvram) {
                add(stem(&e.path));
            }
        }
        out
    }

    /// A count of each kind of file, for a summary.
    pub fn summary(&self) -> Vec<(Kind, usize)> {
        let mut out: Vec<(Kind, usize)> = Vec::new();
        for (_, k) in &self.files {
            match out.iter_mut().find(|(o, _)| o == k) {
                Some((_, n)) => *n += 1,
                None => out.push((*k, 1)),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{Entry, Listing, Source};

    fn listing(paths: &[&str]) -> Listing {
        Listing { source: Source::Folder("x".into()), entries: paths.iter().map(|p| Entry { path: p.to_string(), size: 1, modified: None }).collect() }
    }

    #[test]
    fn an_altsound_pack_in_pinsounds_layout_and_two_in_one_download() {
        // a pack in both layouts: the listed one plays, PinSound's is kept beside it
        let c = analyse(&listing(&[
            "Nascar (Stern 2005) v1.17.vpx",
            "NASCAR ALT SOUND/nascar/altsound.csv",
            "NASCAR ALT SOUND/nascar/0xfc02-get back to racin_whoop.ogg",
            "NASCAR PINSOUND/config.pinsound",
            "NASCAR PINSOUND/jingle/0192616482-unlabeled_ahooz/192616482__LEGACY__.wav",
            "NASCAR PINSOUND/music/0067080580-unlabeled_ywees/67080580__LEGACY__.wav",
            "NASCAR PINSOUND/sfx/0007255553-unlabeled_oocit/7255553__LEGACY__.wav",
        ]));
        assert_eq!(c.altsound_folder.as_deref(), Some("NASCAR ALT SOUND/nascar"));
        assert_eq!(c.altsound_more, ["NASCAR PINSOUND"]);
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("NASCAR PINSOUND/music/0067080580-unlabeled_ywees/67080580__LEGACY__.wav"), Some(Kind::AltSound));
        assert_eq!(c.altsound_pack_of("NASCAR PINSOUND/sfx/0007255553-unlabeled_oocit/7255553__LEGACY__.wav"), Some((1, "NASCAR PINSOUND")));
        assert_eq!(c.altsound_pack_of("NASCAR ALT SOUND/nascar/altsound.csv"), Some((0, "NASCAR ALT SOUND/nascar")));
        // PinSound's layout alone, told by its folders of numbered sounds, no config.pinsound
        let c = analyse(&listing(&["tz_94h/jingle/0x0014-intro/a.wav", "tz_94h/voice/0x0101-power/b.wav"]));
        assert_eq!((c.altsound_folder.as_deref(), c.altsound_more.len()), (Some("tz_94h"), 0));
        // a listed pack's own folders are no pack of their own
        let c = analyse(&listing(&["altsound/afm_113b/altsound.csv", "altsound/afm_113b/jingle/0001-a/a.ogg", "altsound/afm_113b/sfx/0002-b/b.ogg"]));
        assert_eq!((c.altsound_folder.as_deref(), c.altsound_more.len()), (Some("altsound/afm_113b"), 0));
        // a table's music and sound folders, not numbered: no pack
        let c = analyse(&listing(&["Blizzard.vpx", "Blizzard/music/song.mp3", "Blizzard/sfx/hit.wav"]));
        assert_eq!(c.altsound_folder, None);
    }

    #[test]
    fn b2s_pros_backglass_a_backglass() {
        let c = analyse(&listing(&["Twister (Sega 1996).vpx", "Twister (Sega 1996).B2SPro", "Twister (Sega 1996).directb2s"]));
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("Twister (Sega 1996).B2SPro"), Some(Kind::Backglass));
        assert_eq!(kind("Twister (Sega 1996).directb2s"), Some(Kind::Backglass));
    }

    #[test]
    fn a_table_download_sorted_out() {
        let c = analyse(&listing(&[
            "Attack from Mars (Bally 1995) 6.0.vpx",
            "Attack from Mars (Bally 1995) 6.0.directb2s",
            "Attack from Mars (Bally 1995) 6.0.ini",
            "roms/afm_113b.zip",
            "afm_113b/screens.pup",
            "afm_113b/Backglass/intro.mp4",
            "altsound/afm_113b/altsound.csv",
            "altsound/afm_113b/jingle/a.ogg",
            "altcolor/afm_113b/afm_113b.cRZ",
            "Read Me.txt",
            "__MACOSX/._x",
        ]));
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("Attack from Mars (Bally 1995) 6.0.vpx"), Some(Kind::Table));
        assert_eq!(kind("Attack from Mars (Bally 1995) 6.0.directb2s"), Some(Kind::Backglass));
        assert_eq!(kind("roms/afm_113b.zip"), Some(Kind::Rom));
        assert_eq!(kind("afm_113b/Backglass/intro.mp4"), Some(Kind::PupPack));
        assert_eq!(kind("altsound/afm_113b/jingle/a.ogg"), Some(Kind::AltSound));
        assert_eq!(kind("altcolor/afm_113b/afm_113b.cRZ"), Some(Kind::Colouring(Colouring::Serum)));
        assert_eq!(kind("Read Me.txt"), Some(Kind::Readme));
        assert_eq!(kind("__MACOSX/._x"), None);
        assert_eq!(c.pup_root.as_deref(), Some("afm_113b/"));
        assert_eq!(c.rom_hints(), ["afm_113b"]);
    }

    #[test]
    fn a_tables_score_display_layout_is_its_own() {
        // a VPMU table's, laying out its Stern LCD in VPX's score display
        let c = analyse(&listing(&["Godzilla Colour and B&W Mod (VPMU) v.1.44.vpx", "Godzilla Colour and B&W Mod (VPMU) v.1.44.nix"]));
        assert_eq!(c.files.iter().find(|(e, _)| e.path.ends_with(".nix")).map(|(_, k)| *k), Some(Kind::DisplayLayout));
    }

    #[test]
    fn a_pack_zipped_from_inside_its_folder_is_the_drop_itself() {
        // its files at the zip's top, its layouts only among its options, none chosen
        let pack = [
            "EditThisPuPPack.bat",
            "Option 2 - DMD on BG.bat",
            "Option2.jpg",
            "PuP-Pack_Options/Option 2 - DMD on BG/screens.pup",
            "PuP-Pack_Options/Option 2 - DMD on BG/triggers.pup",
            "BackGlass/Backglass.mp4",
            "BallLaunch/BallLaunch.mp4",
            "PuPCapture/ExactColorMatch.txt",
        ];
        let zipped = Listing {
            source: Source::Archive(crate::archive::Archive { format: crate::archive::Format::Zip, parts: vec!["C:/Downloads/Hook_500.zip".into()], passwords: Vec::new() }),
            entries: pack.iter().map(|p| Entry { path: p.to_string(), size: 1, modified: None }).collect(),
        };
        let c = analyse(&zipped);
        assert_eq!(c.pup_root.as_deref(), Some(""));
        assert_eq!(c.pup_name.as_deref(), Some("Hook_500"));
        assert!(c.files.iter().all(|(_, k)| *k == Kind::PupPack), "{:?}", c.files);
        assert_eq!(c.rom_hints(), ["Hook_500"]);
        // in a folder, the folder holding its options is the pack
        let in_folder: Vec<String> = pack.iter().map(|p| format!("hook_500/{p}")).collect();
        let refs: Vec<&str> = in_folder.iter().map(String::as_str).collect();
        assert_eq!(analyse(&listing(&refs)).pup_root.as_deref(), Some("hook_500/"));
        // a table's download with a layout's batch file beside it isn't a pack
        let c = analyse(&listing(&["Hook.vpx", "Option 2 - DMD on BG.bat", "Hook.directb2s"]));
        assert_eq!(c.pup_root, None);
        assert_eq!(c.files.iter().find(|(e, _)| e.path == "Hook.vpx").map(|(_, k)| *k), Some(Kind::Table));
    }

    #[test]
    fn a_media_packs_flyer_and_instruction_card_are_front_end_media() {
        let c = analyse(&listing(&["Flyer/flyer1.png", "Instructions/full instructionscard.png", "Credits/Credits.png", "Animated Topper/topper.mp4"]));
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("Flyer/flyer1.png"), Some(Kind::Media));
        assert_eq!(kind("Instructions/full instructionscard.png"), Some(Kind::Media));
        assert_eq!(kind("Animated Topper/topper.mp4"), Some(Kind::Media));
        assert_eq!(kind("Credits/Credits.png"), Some(Kind::Media));
        assert_eq!(crate::plan::media_folder("Credits/Credits.png"), Some("GameInfo"));
        assert_eq!(crate::plan::media_folder("Flyer/flyer1.png"), Some("GameInfo"));
        assert_eq!(crate::plan::media_folder("Instructions/full instructionscard.png"), Some("GameHelp"));
    }

    #[test]
    fn a_media_packs_logos_manual_instructions_and_note_on_its_music() {
        // as Blizzard of Ozz's media pack lays them out
        let c = analyse(&listing(&[
            "Media Pack/Addable Assets/Logos/Logo.png",
            "Media Pack/INSTALLATION INSTRUCTIONS.txt",
            "Media Pack/Instruction Manual/Manual.pdf",
            "Media Pack/Music Files/BLIZZARD/01 - Song.mp3",
            "Media Pack/Music Files/MUSIC.png",
        ]));
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("Media Pack/Addable Assets/Logos/Logo.png"), Some(Kind::Media));
        assert_eq!(crate::plan::media_folder("Media Pack/Addable Assets/Logos/Logo.png"), Some("Wheel"));
        assert_eq!(kind("Media Pack/INSTALLATION INSTRUCTIONS.txt"), Some(Kind::Readme));
        assert_eq!(kind("Media Pack/Instruction Manual/Manual.pdf"), Some(Kind::Manual));
        assert_eq!(kind("Media Pack/Music Files/BLIZZARD/01 - Song.mp3"), Some(Kind::Music));
        assert_eq!(kind("Media Pack/Music Files/MUSIC.png"), Some(Kind::Readme));
        // its music below a folder named as its own, its manual named for the table
        let layout = crate::plan::Layout::under(std::path::Path::new("V"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), Some("Blizzard"), None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        assert_eq!(to("Media Pack/Music Files/BLIZZARD/01 - Song.mp3"), Some(layout.tables.join("music").join("BLIZZARD/01 - Song.mp3")));
        assert_eq!(to("Media Pack/Instruction Manual/Manual.pdf"), Some(layout.tables.join("Blizzard.pdf")));
        assert_eq!(to("Media Pack/Music Files/MUSIC.png"), None);
    }

    #[test]
    fn a_dmd_folder_dropped_by_itself_goes_beside_the_tables_by_its_own_name() {
        let entries = |paths: &[&str]| paths.iter().map(|p| Entry { path: p.to_string(), size: 1, modified: None }).collect::<Vec<_>>();
        let layout = crate::plan::Layout::under(std::path::Path::new("V-no-such-folder"));
        // the folder dragged in from a download already unpacked: its files at the drop's top
        let dropped = Listing { source: Source::Folder(r"C:\Downloads\Iron Maiden\lwar_a83.UltraDMD".into()), entries: entries(&["IMLOGO.jpg", "black.jpg", "IM03.gif", "fonts/f14by26.fnt"]) };
        let c = analyse(&dropped);
        assert_eq!((c.dmd_folder.as_deref(), c.dmd_name.as_deref()), (Some(""), Some("lwar_a83.UltraDMD")));
        assert!(c.files.iter().all(|(_, k)| *k == Kind::DmdFolder), "{:?}", c.files);
        let steps = crate::plan::plan(&c, &dropped.source, Some("Iron Maiden Virtual Time"), None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        assert_eq!(to("IMLOGO.jpg"), Some(layout.tables.join("lwar_a83.UltraDMD").join("IMLOGO.jpg")));
        assert_eq!(to("fonts/f14by26.fnt"), Some(layout.tables.join("lwar_a83.UltraDMD").join("fonts").join("f14by26.fnt")));
        // zipped from inside it: the archive's name
        let zipped = Listing {
            source: Source::Archive(crate::archive::Archive { format: crate::archive::Format::Zip, parts: vec!["C:/Downloads/KISS.FlexDMD.zip".into()], passwords: Vec::new() }),
            entries: entries(&["logo.png", "intro.gif"]),
        };
        assert_eq!(analyse(&zipped).dmd_name.as_deref(), Some("KISS.FlexDMD"));
        // within a download, the folder as it's named there
        let c = analyse(&listing(&["Iron Maiden.vpx", "lwar_a83.UltraDMD/IMLOGO.jpg"]));
        assert_eq!((c.dmd_folder.as_deref(), c.dmd_name.as_deref()), (Some("lwar_a83.UltraDMD"), None));
        // a folder of another name isn't one, nor one holding a table, whatever its name
        let other = Listing { source: Source::Folder(r"C:\Downloads\Iron Maiden extras".into()), entries: entries(&["IMLOGO.jpg"]) };
        assert_eq!(analyse(&other).dmd_name, None);
        let table = Listing { source: Source::Folder(r"C:\Downloads\Iron Maiden.UltraDMD".into()), entries: entries(&["Iron Maiden.vpx", "IMLOGO.jpg"]) };
        let c = analyse(&table);
        assert_eq!((c.dmd_folder, c.dmd_name), (None, None));
        assert!(c.files.iter().any(|(e, k)| e.path == "Iron Maiden.vpx" && *k == Kind::Table));
    }

    #[test]
    fn a_tables_two_backglasses_both_kept_the_alternative_numbered() {
        let c = analyse(&listing(&["B2s/AlternateBLIZZARDOFOZZ.directb2s", "B2s/BlizzardofOZZ.directb2s"]));
        let layout = crate::plan::Layout::under(std::path::Path::new("V-no-such-folder"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), Some("Blizzard"), None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        assert_eq!(to("B2s/BlizzardofOZZ.directb2s"), Some(layout.tables.join("Blizzard.directb2s")));
        assert_eq!(to("B2s/AlternateBLIZZARDOFOZZ.directb2s"), Some(layout.tables.join("Blizzard (1).directb2s")));
    }

    #[test]
    fn future_pinballs_tables_and_libraries_put_in_its_folders() {
        let c = analyse(&listing(&["RetroFlair (Original 2012) 2.2.fpt", "Libraries/RetroFlair.fpl"]));
        let mut layout = crate::plan::Layout::under(std::path::Path::new("V-no-such-folder"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), None, None, None, &[], &layout);
        assert!(steps.iter().all(|s| s.to.is_none()), "nowhere to put them without Future Pinball");
        layout.future_pinball = Some(std::path::PathBuf::from(r"V-no-such-folder\FuturePinball"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), None, None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        let fp = layout.future_pinball.clone().unwrap();
        assert_eq!(to("RetroFlair (Original 2012) 2.2.fpt"), Some(fp.join("Tables").join("RetroFlair (Original 2012) 2.2.fpt")));
        assert_eq!(to("Libraries/RetroFlair.fpl"), Some(fp.join("Libraries").join("RetroFlair.fpl")));
    }

    #[test]
    fn a_future_pinball_tables_bam_settings_named_for_it_in_bams_folder() {
        let c = analyse(&listing(&["RetroFlair (Original 2012) 2.2.fpt", "RetroFlair.cfg"]));
        assert!(c.files.iter().any(|(e, k)| e.path == "RetroFlair.cfg" && *k == Kind::BamSettings));
        let mut layout = crate::plan::Layout::under(std::path::Path::new("V-no-such-folder"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), None, None, None, &[], &layout);
        assert!(steps.iter().all(|s| s.to.is_none()), "nowhere to put them without Future Pinball");
        layout.future_pinball = Some(std::path::PathBuf::from(r"V-no-such-folder\FuturePinball"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), None, None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        let fp = layout.future_pinball.clone().unwrap();
        // the download's one table's: named for its table file, which BAM finds it by
        assert_eq!(to("RetroFlair.cfg"), Some(fp.join("BAM").join("cfg").join("RetroFlair (Original 2012) 2.2.cfg")));
        // two, one named as the table: that one the table's, the other as it came
        let c = analyse(&listing(&["Tron.fpt", "Tron.cfg", "Tron cabinet.cfg"]));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), None, None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        assert_eq!(to("Tron.cfg"), Some(fp.join("BAM").join("cfg").join("Tron.cfg")));
        assert_eq!(to("Tron cabinet.cfg"), Some(fp.join("BAM").join("cfg").join("Tron cabinet.cfg")));
        // a VPX table's download: its .cfg is PinMAME's
        let c = analyse(&listing(&["Attack from Mars.vpx", "afm_113b.cfg"]));
        assert!(c.files.iter().any(|(e, k)| e.path == "afm_113b.cfg" && *k == Kind::PinmameSettings));
    }

    #[test]
    fn b2s_pros_backglass_named_for_the_table_beside_b2ss_versions_numbered_together() {
        let c = analyse(&listing(&["Twister.directb2s", "Twister Alt.directb2s", "Twister.B2SPro", "Twister Alt.B2SPro"]));
        let layout = crate::plan::Layout::under(std::path::Path::new("V-no-such-folder"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), Some("Twister"), None, None, &[], &layout);
        let to = |p: &str| steps.iter().find(|s| s.from == p).and_then(|s| s.to.clone());
        // one of each kind plays, named for the table; the alternatives numbered across both kinds
        assert_eq!(to("Twister.directb2s"), Some(layout.tables.join("Twister.directb2s")));
        assert_eq!(to("Twister.B2SPro"), Some(layout.tables.join("Twister.B2SPro")));
        assert_eq!(to("Twister Alt.directb2s"), Some(layout.tables.join("Twister (1).directb2s")));
        assert_eq!(to("Twister Alt.B2SPro"), Some(layout.tables.join("Twister (2).B2SPro")));
    }

    #[test]
    fn a_physics_file_goes_beside_its_table_named_for_it() {
        let c = analyse(&listing(&["nFozzy physics.vpp"]));
        assert_eq!(c.files[0].1, Kind::Physics);
        let layout = crate::plan::Layout::under(std::path::Path::new("V"));
        let steps = crate::plan::plan(&c, &Source::Folder("x".into()), Some("Attack from Mars"), None, None, &[], &layout);
        assert_eq!(steps[0].to, Some(layout.tables.join("Attack from Mars.vpp")));
    }

    #[test]
    fn sound_files_beside_a_table_are_its_music() {
        let c = analyse(&listing(&["Tom and Jerry.vpx", "bgout_T&Jmultiballmadness.mp3", "roms/tomjerry.zip"]));
        let kind = |p: &str| c.files.iter().find(|(e, _)| e.path == p).map(|(_, k)| *k);
        assert_eq!(kind("bgout_T&Jmultiballmadness.mp3"), Some(Kind::Music));
        // alone, with no table, they're not
        let mut c = analyse(&listing(&["a.mp3", "a.txt"]));
        assert_eq!(c.files[0].1, Kind::Other);
        // until they're for a table in the library
        loose_music_for_a_table(&mut c);
        assert_eq!((c.files[0].1, c.files[1].1), (Kind::Music, Kind::Readme));
    }

    #[test]
    fn a_rom_set_alone() {
        let c = analyse(&listing(&["afm_113b.bin", "afm_s2.l1", "afm_s3.l1"]));
        assert!(c.files.iter().all(|(_, k)| *k == Kind::Rom));
    }

    #[test]
    fn a_rom_set_whose_endings_say_nothing() {
        // Sega's sound ROMs end `.u17` and `.u21`: known by PinMAME's own names for its sets' files,
        // where PinMAME can be asked (the repository's build, or beside the program)
        let files = ["swsedspa.400", "sw0211.u17", "sw0211.u21", "sw0219.u7", "swcpu.403"];
        if crate::roms::all_rom_files().is_ok() {
            assert!(analyse(&listing(&files)).files.iter().all(|(_, k)| *k == Kind::Rom));
        }
        // a file of another kind beside them is never one
        assert!(!another_kind("u17") && another_kind("png") && another_kind("directb2s"));
        assert!(analyse(&listing(&["sw0211.u17", "wheel.png"])).files.iter().all(|(_, k)| *k != Kind::Rom));
    }

    #[test]
    fn a_rom_sets_web_page_read_me_leaves_the_set_whole() {
        // a Stargate set as it came: its files beside a `readme.html`
        let zipped = Listing {
            source: Source::Archive(crate::archive::Archive { format: crate::archive::Format::Zip, parts: vec!["C:/Downloads/stargatp.zip".into()], passwords: Vec::new() }),
            entries: ["arom1.bin", "drom1.bin", "dsprom.bin", "gprom.bin", "readme.html", "yrom1.bin"].iter().map(|p| Entry { path: p.to_string(), size: 1, modified: None }).collect(),
        };
        let c = analyse(&zipped);
        assert_eq!(c.files.iter().find(|(e, _)| e.path == "readme.html").map(|(_, k)| *k), Some(Kind::Readme));
        // the zip goes in whole, never its files one by one
        let layout = crate::plan::Layout::under(std::path::Path::new("V"));
        let steps = crate::plan::plan(&c, &zipped.source, None, None, None, &[], &layout);
        assert_eq!(steps.len(), 1, "{steps:?}");
        assert_eq!(steps[0].to, Some(layout.vpinmame.join("roms").join("stargatp.zip")));
    }

    #[test]
    fn a_merged_set_with_its_clones_in_folders() {
        // MAME's merged set: the parent's files at its top, each clone's own in a folder of its name
        let merged = ["arom1.bin", "gprom.bin", "sfightiia/dsprom2.bin", "sfightiia/gprom1.bin", "sfightiib/gprom2.bin", "yrom1.bin"];
        let zipped = Listing {
            source: Source::Archive(crate::archive::Archive { format: crate::archive::Format::Zip, parts: vec!["C:/Downloads/sfightii.zip".into()], passwords: Vec::new() }),
            entries: merged.iter().map(|p| Entry { path: p.to_string(), size: 1, modified: None }).collect(),
        };
        let c = analyse(&zipped);
        assert!(c.files.iter().all(|(_, k)| *k == Kind::Rom), "{:?}", c.files);
        assert_eq!(c.rom_set.as_deref(), Some("sfightii"));
        // the clones' folders alone, a folder further down, or one named as no set is: none
        let none = |paths: &[&str]| analyse(&listing(paths)).files.iter().all(|(_, k)| *k != Kind::Rom);
        assert!(none(&["sfightiia/gprom1.bin", "sfightiib/gprom2.bin"]));
        assert!(none(&["gprom.bin", "roms/sfightiia/gprom1.bin"]));
        assert!(none(&["gprom.bin", "Street Fighter II/gprom1.bin"]));
    }

    #[test]
    fn a_pack_without_its_own_files() {
        let mut paths: Vec<String> = (0..10).map(|i| format!("pack/screen{i}/v.mp4")).collect();
        paths.push("pack/screen0/w.mp4".into());
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        assert_eq!(analyse(&listing(&refs)).pup_root.as_deref(), Some("pack/"));
    }
}
