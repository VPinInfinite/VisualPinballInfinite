//! A drop's files copied into place, as the user ticked them in the drop window: each written under a passing name beside its place and renamed into it once whole, so
//! a failure halfway leaves nothing half-written; a file already there replaced (the old one to the
//! Recycle Bin, to be brought back), kept beside the new one, or left, as the user chooses
//! (Replace, the old one to the Recycle Bin, Keep both, or — for a table's packs, coloring, POV,
//! settings and physics — Add as another version, the one there kept aside, `versions`), row by row
//! (asked each time, with Append as well) — a pack's folder there replaced
//! whole (its old files the new one hasn't to the Recycle Bin too), its new files appended to it,
//! or left; a ROM set dropped in another kind of archive made a zip, the only kind PinMAME reads.
//! Ours.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archive::{Format, Source};
use crate::drop::Download;
use crate::frontends::Plays;
use crate::plan::{There, there_at};

/// What's done with a file already where a new one goes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Already {
    /// The new one in its place, the old one to the Recycle Bin.
    Replace,
    /// The new one beside it, its name numbered.
    KeepBoth,
    /// The old one left, the new one not copied: for a pack's folder there, none of its files.
    Skip,
    /// A pack's files added to its folder there, a file of the same name replaced (the old one to
    /// the Recycle Bin), the folder's others left.
    Append,
    /// The one there kept as another version (`versions`), the new one playing from now: for a
    /// table's PinUP pack, AltSound pack, coloring, POV, settings and physics.
    Version,
}

/// What was done.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub copied: usize,
    pub replaced: usize,
    pub kept_both: usize,
    /// There already, the same size: left as they were.
    pub same: usize,
    /// Not copied, as chosen.
    pub skipped: usize,
    /// A replaced pack's old files the new one hasn't, sent to the Recycle Bin.
    pub removed: usize,
    /// The ones there kept as other versions, the new ones playing.
    pub versions_kept: usize,
    /// Versions the same as another, file for file, kept once.
    pub kept_once: usize,
    pub bytes: u64,
    /// The tables put in place: VPX's and Future Pinball's.
    pub tables: Vec<PathBuf>,
    /// Every file put in place, with its kind (`drop::kind_key`'s names), for the table's page.
    #[serde(skip)]
    pub placed: Vec<(PathBuf, &'static str)>,
    /// What couldn't be done, file by file.
    pub problems: Vec<String>,
}

/// One file to copy: the drop's entry, the passing file it's written to, its place, whether it
/// replaces what's there, its size and kind; `png`, a picture the front ends can't show, written as a
/// PNG.
struct Job {
    from: String,
    temp: PathBuf,
    to: PathBuf,
    replace: bool,
    size: u64,
    kind: crate::analysis::Kind,
    png: bool,
}

/// A free name beside `path`: `name (2).ext`, `name (3).ext`, …; in one of PinUP Popper's media
/// folders, `name01.ext`, `name02.ext` …, as Popper numbers a table's media.
fn numbered(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    if path.parent().is_some_and(is_media_folder) {
        return (1..).map(|n| path.with_file_name(format!("{stem}{n:02}{ext}"))).find(|p| !p.exists()).expect("a free name");
    }
    (2..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("a free name")
}

/// Whether a folder is one of PinUP Popper's media folders (`POPMedia\<system>\<screen>`).
fn is_media_folder(folder: &Path) -> bool {
    folder.parent().and_then(Path::parent).and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("POPMedia"))
}

/// Where a row's versions are kept from (`versions`): its kind, and the pack's folder or the file
/// that plays — none for a row of a kind kept in no versions, or one going into a kept folder itself.
/// Whether a place climbs out of the folder it's under: a `..`, or a part Windows takes its trailing
/// dots and spaces off to nothing (`...`, which names the folder above).
fn climbs(place: &Path) -> bool {
    place.components().any(|c| match c {
        std::path::Component::ParentDir => true,
        std::path::Component::Normal(n) => n.to_string_lossy().trim_end_matches(['.', ' ']).is_empty(),
        _ => false,
    })
}

fn version_place(d: &Download, row: &crate::drop::Row) -> Option<(crate::versions::Of, PathBuf)> {
    use crate::versions::Of;
    let of = Of::of_row(&row.kind)?;
    let first = d.steps.get(*row.steps.first()?)?.to.clone()?;
    if crate::versions::place_of_kept(&first).is_some() {
        return None;
    }
    // a pack's own folder, the one in the folder packs of its kind go in, whatever its files' common
    // folder; none elsewhere: only a pack's own folder is ever kept aside, never whatever folder a
    // name might lead to
    let pack_in = |holders: &[&str]| first.ancestors().find(|a| a.parent().and_then(Path::file_name).is_some_and(|n| holders.iter().any(|h| n.eq_ignore_ascii_case(h)))).map(Path::to_path_buf);
    let place = match of {
        Of::PupPack => pack_in(&["PUPVideos"])?,
        Of::AltSound => pack_in(&["altsound"])?,
        Of::Colour => first.parent().filter(|p| p.parent().and_then(Path::file_name).is_some_and(|n| ["altcolor", "serum", "vni"].iter().any(|h| n.eq_ignore_ascii_case(h))))?.to_path_buf(),
        _ => first,
    };
    Some((of, place))
}

/// Versions kept aside before an add that failed, put back as they were: the empty folders the add
/// left in their places taken away first.
fn put_aside_back(aside: &[(PathBuf, crate::versions::Of, u32)]) {
    fn empty_dirs_away(dir: &Path) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                empty_dirs_away(&e.path());
            }
        }
        let _ = std::fs::remove_dir(dir);
    }
    for (place, of, id) in aside.iter().rev() {
        if place.is_dir() {
            empty_dirs_away(place);
        }
        if let Err(e) = crate::versions::put_back(place, *of, *id) {
            eprintln!("{}: the version kept aside couldn't be put back: {e}", place.display());
        }
    }
}

/// A picture copied in (`file`, whatever its name ends with) written again as a PNG, beside it first,
/// so a failed write leaves nothing half done.
fn as_png(file: &Path) -> Result<(), String> {
    let read = || image::ImageReader::open(file).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string());
    let picture = read().map_err(|e| format!("it couldn't be read as a picture ({e})"))?;
    let made = file.with_extension("vpi-png");
    picture.save_with_format(&made, image::ImageFormat::Png).and_then(|()| std::fs::rename(&made, file).map_err(image::ImageError::IoError)).map_err(|e| {
        let _ = std::fs::remove_file(&made);
        format!("it couldn't be written as a PNG ({e})")
    })
}

/// Whether a folder is one that files of every table share, never one table's own: where a pack's
/// files are in it (a script's songs asked for straight from `music`), Replace is for the files of
/// the same names alone.
fn shared_by_tables(folder: &Path) -> bool {
    const SHARED: [&str; 8] = ["tables", "music", "pupvideos", "altsound", "altcolor", "serum", "vni", "roms"];
    folder.file_name().is_none_or(|n| SHARED.iter().any(|s| n.eq_ignore_ascii_case(s)))
}

fn passing(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".vpi-part");
    dest.with_file_name(name)
}

/// Copies a download's ticked rows (`include`, one per row) into place, rows nothing placed into
/// the folder the user chose for them (`put`, by row: their paths below the row's folder kept).
/// `recycle` sends a replaced file away (the Recycle Bin: `to_recycle_bin`); `progress` hears the
/// bytes done of the total as each file starts.
pub fn install(d: &Download, include: &[bool], put: &HashMap<usize, PathBuf>, already: Already, recycle: &dyn Fn(&Path) -> Result<(), String>, progress: &mut dyn FnMut(u64, u64)) -> Result<Added, String> {
    install_rows(d, include, put, already, &HashMap::new(), recycle, progress)
}

/// As `install`, with what's done with a file already there chosen row by row (`rows`), `already`
/// for a row with no choice.
pub fn install_rows(
    d: &Download,
    include: &[bool],
    put: &HashMap<usize, PathBuf>,
    already: Already,
    rows: &HashMap<usize, Already>,
    recycle: &dyn Fn(&Path) -> Result<(), String>,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Added, String> {
    let listing = d.listing.as_ref().ok_or("This download couldn't be read, so there's nothing to add from it.")?;
    let mut added = Added::default();
    let mut jobs: Vec<Job> = Vec::new();
    // packs' folders replaced whole: each folder once, whatever rows bring its files, and the files
    // the new pack puts in it; with those it leaves as they are, the same there already
    let mut whole: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    let mut the_same: Vec<PathBuf> = Vec::new();
    // the media put in each of PinUP Popper's folders, by kind of file, to number them
    let mut media_named: HashMap<(PathBuf, String), u32> = HashMap::new();
    // another version added: what plays there now kept aside first, before anything's written (the
    // new one's passing files go in its place), put back if the add fails
    let mut aside: Vec<(PathBuf, crate::versions::Of, u32)> = Vec::new();
    let mut fresh: Vec<(PathBuf, crate::versions::Of)> = Vec::new();
    for (r, (row, on)) in d.rows.iter().zip(include.iter().chain(std::iter::repeat(&false))).enumerate() {
        if !*on || rows.get(&r).copied().unwrap_or(already) != Already::Version || row.state == "same" || put.contains_key(&r) {
            continue;
        }
        let Some((of, place)) = version_place(d, row) else { continue };
        match crate::versions::keep_playing(&place, of) {
            Ok(Some(id)) => aside.push((place.clone(), of, id)),
            Ok(None) => {}
            Err(e) => {
                put_aside_back(&aside);
                return Err(e);
            }
        }
        fresh.push((place, of));
    }
    for (r, (row, on)) in d.rows.iter().zip(include.iter().chain(std::iter::repeat(&false))).enumerate() {
        let already = rows.get(&r).copied().unwrap_or(already);
        // a pack's folder there already: its choice covers the pack, new files and all; a coloring's
        // the folder it's in, where another coloring may be under another name. A pack that was new
        // when the drop was sorted stays new, though its folder be made meanwhile — by a download
        // added before it, its files put in that folder — never left out or replaced as one there
        let folder = if row.kind == "coloring" { row.to.as_deref().and_then(Path::parent).map(Path::to_path_buf) } else { row.to.clone() }.filter(|t| row.state != "new" && t.is_dir() && put.get(&r).is_none());
        if *on
            && let Some(f) = &folder
            && already == Already::Replace
            && !shared_by_tables(f)
            && !whole.iter().any(|(w, _)| w == f)
        {
            whole.push((f.clone(), Vec::new()));
        }
        for &i in &row.steps {
            let step = &d.steps[i];
            // media placed by hand: the first of its names (`name` by number, from `n` on) that's free
            // or holds the same file, so it's added beside one there already rather than left out for
            // it; which of them shows is chosen on the table's page
            let beside = |folder: &Path, n: &mut u32, name: &dyn Fn(u32) -> String| {
                let free = |k: &u32| already == Already::Replace || matches!(there_at(&folder.join(name(*k)), &step.from, step.size), There::Nothing | There::SameSize);
                let k = (*n..100).find(free).unwrap_or(*n);
                *n = k + 1;
                folder.join(name(k))
            };
            // in a front end's folder, a picture it can't show goes in as a PNG
            let (mut ext, mut png) = (step.from.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default(), false);
            if put.get(&r).is_some_and(|f| is_media_folder(f) || crate::frontends::is_media_folder(f) || matches!(d.plays, Plays::PinballFx(_))) && crate::popper::shown_as_png(&ext) {
                (ext, png) = ("png".into(), true);
            }
            // one of Pinball FX's tables shows only the videos the app plays
            if *on && matches!(d.plays, Plays::PinballFx(_)) && crate::media_guess::media_type(&step.from) == Some(crate::media_guess::MediaType::Video) && !crate::installed::video_shown(&ext) {
                added.problems.push(format!("{}: a kind of video the app can't show, so it wasn't added (MP4, M4V, WebM and MOV play)", step.from));
                continue;
            }
            let dest = match put.get(&r) {
                // one of PinUP Popper's media folders: named for its table, as Popper numbers them
                Some(folder) if (is_media_folder(folder) || matches!(d.plays, Plays::PinballFx(_))) && d.stem.is_some() => {
                    // as Popper names them: for its own name for the game, where it has one
                    let own = d.stem.as_deref().unwrap_or_default();
                    let stem = match d.plays {
                        Plays::Vpx => crate::popper::media_name_in(folder, &format!("{own}.vpx"), own),
                        Plays::FuturePinball => crate::popper::media_name_in(folder, &format!("{own}.fpt"), own),
                        Plays::PinballFx(_) => d.media_name.clone().unwrap_or_else(|| own.to_string()),
                    };
                    let n = media_named.entry((folder.clone(), ext.to_lowercase())).or_insert(0);
                    // one left out takes no number
                    let mut next = *n;
                    let to = beside(folder, &mut next, &|k| if k == 0 { format!("{stem}.{ext}") } else { format!("{stem}{k:02}.{ext}") });
                    if *on {
                        *n = next;
                    }
                    Some(to)
                }
                // one of PinballX's or PinballY's: named for the table as its game list names it,
                // the one it shows first, the rest numbered beside it
                Some(folder) if crate::frontends::is_media_folder(folder) && d.media_name.is_some() => {
                    let name = d.media_name.as_deref().unwrap_or_default();
                    let n = media_named.entry((folder.clone(), String::new())).or_insert(0);
                    let mut next = *n;
                    let to = beside(folder, &mut next, &|k| if k == 0 { format!("{name}.{ext}") } else { format!("{name} {k}.{ext}") });
                    if *on {
                        *n = next;
                    }
                    Some(to)
                }
                Some(folder) => {
                    let below = match &row.under {
                        Some(top) => step.from.strip_prefix(top.as_str()).map(|p| p.trim_start_matches('/')).unwrap_or(&step.from),
                        None => step.from.rsplit('/').next().unwrap_or(&step.from),
                    };
                    // never out of the folder, whatever the archive named it (its listing leaves
                    // such a name out already)
                    crate::archive::stays_inside(below).then(|| folder.join(below))
                }
                None => step.to.clone(),
            };
            let Some(dest) = dest else { continue };
            let png = png && dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
            // a place that climbs out of its folder (`..`, or a name Windows takes to nothing, `...`)
            // is never written, however it was named
            if climbs(&dest) {
                added.problems.push(format!("{}: its place climbs out of the folder it's for, so it wasn't added", step.from));
                continue;
            }
            if !*on {
                // left out: there already, or as the user chose
                if there_at(&dest, &step.from, step.size) == There::SameSize {
                    added.same += 1;
                    the_same.push(dest);
                } else {
                    added.skipped += 1;
                }
                continue;
            }
            if let Some((_, kept)) = whole.iter_mut().find(|(f, _)| folder.as_ref() == Some(f)) {
                kept.push(dest.clone());
            }
            let (to, replace) = match there_at(&dest, &step.from, step.size) {
                // a pack left as it is takes none of the new one's files
                There::Nothing if folder.is_some() && already == Already::Skip => {
                    added.skipped += 1;
                    continue;
                }
                There::Nothing => (dest, false),
                There::SameSize => {
                    added.same += 1;
                    continue;
                }
                There::Different | There::Named => match already {
                    Already::Replace | Already::Append | Already::Version => (dest, true),
                    Already::KeepBoth => {
                        added.kept_both += 1;
                        (numbered(&dest), false)
                    }
                    Already::Skip => {
                        added.skipped += 1;
                        continue;
                    }
                },
            };
            jobs.push(Job { from: step.from.clone(), temp: passing(&to), to, replace, size: step.size, kind: step.kind, png });
        }
    }
    for (_, kept) in &mut whole {
        kept.extend(the_same.iter().cloned());
    }
    if jobs.is_empty() {
        replace_whole(&whole, recycle, &mut added);
        versions_after(d, &aside, &fresh, recycle, &mut added);
        return Ok(added);
    }
    let total: u64 = jobs.iter().map(|j| j.size).sum();
    // a ROM set dropped whole (the plan's one step names the archive, not a file in it): the archive
    // itself, or its files made a zip
    let whole_set = d.steps.len() == 1 && d.steps[0].kind == crate::analysis::Kind::Rom && !listing.entries.iter().any(|e| e.path == d.steps[0].from);
    let result = if whole_set {
        progress(0, jobs[0].size);
        match &listing.source {
            Source::Archive(a) => whole_rom_set(listing, Some(a.format), Some(a.path()), &jobs[0].temp),
            // ROM files dropped loose: made a zip
            _ => whole_rom_set(listing, None, None, &jobs[0].temp),
        }
    } else {
        let wanted: HashMap<&str, (&Path, u64)> = jobs.iter().map(|j| (j.from.as_str(), (j.temp.as_path(), j.size))).collect();
        let mut done = 0u64;
        listing.extract(&mut |entry| {
            let Some((temp, size)) = wanted.get(entry) else { return Ok(None) };
            progress(done, total);
            done += size;
            if let Some(dir) = temp.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let f = std::fs::File::create(temp).map_err(|e| format!("{}: {e}", temp.display()))?;
            Ok(Some(Box::new(std::io::BufWriter::new(f))))
        })
    };
    if let Err(e) = result {
        for j in &jobs {
            let _ = std::fs::remove_file(&j.temp);
        }
        put_aside_back(&aside);
        return Err(e);
    }
    progress(total, total);
    for Job { from, temp, to, replace, size, kind, png } in jobs {
        if !temp.exists() {
            added.problems.push(format!("{from}: not found in the download"));
            continue;
        }
        if png && let Err(e) = as_png(&temp) {
            let _ = std::fs::remove_file(&temp);
            added.problems.push(format!("{from}: {e}, so it wasn't added"));
            continue;
        }
        if kind == crate::analysis::Kind::Patch {
            patched(d, &from, &temp, &to, replace, recycle, &mut added);
            continue;
        }
        if replace {
            if let Err(e) = recycle(&to) {
                let _ = std::fs::remove_file(&temp);
                added.problems.push(format!("{}: the file there couldn't be moved to the Recycle Bin ({e}), so it was left", to.display()));
                continue;
            }
            added.replaced += 1;
        }
        match std::fs::rename(&temp, &to) {
            Ok(()) => {
                added.copied += 1;
                added.bytes += size;
                if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("vpx")) || crate::future_pinball::is_table(&to) {
                    added.tables.push(to.clone());
                }
                added.placed.push((to, crate::drop::kind_key(kind)));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&temp);
                added.problems.push(format!("{}: {e}", to.display()));
            }
        }
    }
    replace_whole(&whole, recycle, &mut added);
    versions_after(d, &aside, &fresh, recycle, &mut added);
    Ok(added)
}

/// Each new version recorded as the one that plays, and as one kept where it went straight into a
/// kept folder; a version the same as another, byte for byte, kept once.
fn versions_after(d: &Download, aside: &[(PathBuf, crate::versions::Of, u32)], fresh: &[(PathBuf, crate::versions::Of)], recycle: &dyn Fn(&Path) -> Result<(), String>, added: &mut Added) {
    use crate::versions::{Of, facts_from, keep_once, now_playing, place_of_kept, record_kept};
    // a version's facts: a pack's from its download; a file's named as the file itself came, so a
    // download's POVs for the desktop and the cabinet are told apart
    let facts_for = |to: &Path, of: Of| {
        let mut facts = facts_from(&d.name);
        if !of.is_folder()
            && let Some(step) = d.steps.iter().find(|s| s.to.as_deref() == Some(to))
            && let Some(stem) = Path::new(&step.from).file_stem()
        {
            facts.label = stem.to_string_lossy().into_owned();
        }
        facts
    };
    added.versions_kept += aside.len();
    for (place, of) in fresh {
        if let Err(e) = now_playing(place, facts_for(place, *of)) {
            added.problems.push(format!("{}: {e}", place.display()));
        }
        match keep_once(place, *of, recycle) {
            Ok(n) => added.kept_once += n,
            Err(e) => added.problems.push(format!("{}: {e}", place.display())),
        }
    }
    // a pack or file put straight into a kept folder: another version, not the one that plays
    let mut kept: Vec<(PathBuf, u32, Of, PathBuf)> = Vec::new();
    for (to, kind) in &added.placed {
        if let (Some((place, id)), Some(of)) = (place_of_kept(to), Of::of_row(kind))
            && !kept.iter().any(|(p, i, _, _)| p == &place && *i == id)
        {
            kept.push((place, id, of, to.clone()));
        }
    }
    for (place, id, of, to) in &kept {
        if let Err(e) = record_kept(place, *id, facts_for(to, *of)) {
            added.problems.push(format!("{}: {e}", place.display()));
        }
    }
    // the one that plays put in by the same add (none was there): its facts too, else its page
    // would call it the one there before
    let mut playing: Vec<&PathBuf> = Vec::new();
    for (place, _, of, _) in &kept {
        if playing.contains(&place) || fresh.iter().any(|(p, _)| p == place) {
            continue;
        }
        playing.push(place);
        let placed_now = added.placed.iter().any(|(t, _)| if of.is_folder() { t.starts_with(place) } else { t == place });
        if placed_now && let Err(e) = now_playing(place, facts_for(place, *of)) {
            added.problems.push(format!("{}: {e}", place.display()));
        }
    }
    for (place, of) in kept.iter().map(|(p, _, of, _)| (p, *of)).collect::<std::collections::BTreeMap<_, _>>() {
        match keep_once(place, of, recycle) {
            Ok(n) => added.kept_once += n,
            Err(e) => added.problems.push(format!("{}: {e}", place.display())),
        }
    }
}

/// Packs' folders replaced whole, once the new packs' files are in: each folder's files the new pack
/// hasn't sent to the Recycle Bin, so the folder holds the new pack alone.
fn replace_whole(whole: &[(PathBuf, Vec<PathBuf>)], recycle: &dyn Fn(&Path) -> Result<(), String>, added: &mut Added) {
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    // a place as one spelling: the drop's paths keep its own slashes
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    for (folder, kept) in whole {
        let keep: std::collections::HashSet<String> = kept.iter().map(|p| norm(p)).collect();
        let mut there = Vec::new();
        files(folder, &mut there);
        for old in there.into_iter().filter(|p| !keep.contains(&norm(p))) {
            match recycle(&old) {
                Ok(()) => added.removed += 1,
                Err(e) => added.problems.push(format!("{}: couldn't be moved to the Recycle Bin ({e})", old.display())),
            }
        }
    }
}

/// A VPU patch (`temp`, written out of the drop) applied: the modded table made from its
/// original — the table the download is for, which stays as it is — and read as a table before it
/// goes in at `to` (one there replaced when `replace`, to the Recycle Bin); the original's
/// backglass, settings and POV copied for it, named for it, where it has none.
fn patched(d: &Download, from: &str, temp: &Path, to: &Path, replace: bool, recycle: &dyn Fn(&Path) -> Result<(), String>, added: &mut Added) {
    let original = d.stem.as_deref().map(|stem| to.with_file_name(format!("{stem}.vpx")));
    let made = (|| -> Result<PathBuf, String> {
        let original = original.as_deref().ok_or("which table it patches isn't known")?;
        let patch = std::fs::read(temp).map_err(|e| format!("{}: {e}", temp.display()))?;
        let mut name = to.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        name.push(".vpi-made");
        let made = to.with_file_name(name);
        crate::patch::make(original, &patch, &made)?;
        Ok(made)
    })();
    let _ = std::fs::remove_file(temp);
    let made = match made {
        Ok(m) => m,
        Err(e) => {
            added.problems.push(format!("{from}: {e}"));
            return;
        }
    };
    if replace {
        if let Err(e) = recycle(to) {
            let _ = std::fs::remove_file(&made);
            added.problems.push(format!("{}: the file there couldn't be moved to the Recycle Bin ({e}), so it was left", to.display()));
            return;
        }
        added.replaced += 1;
    }
    if let Err(e) = std::fs::rename(&made, to) {
        let _ = std::fs::remove_file(&made);
        added.problems.push(format!("{}: {e}", to.display()));
        return;
    }
    added.copied += 1;
    added.bytes += std::fs::metadata(to).map_or(0, |m| m.len());
    added.tables.push(to.to_path_buf());
    added.placed.push((to.to_path_buf(), "table"));
    let Some(original) = original else { return };
    for (ext, kind) in [("directb2s", "backglass"), ("B2SPro", "backglass"), ("ini", "tableSettings"), ("pov", "pov"), ("vpp", "physics")] {
        let (from, copy) = (original.with_extension(ext), to.with_extension(ext));
        if from.is_file() && !copy.exists() {
            match std::fs::copy(&from, &copy) {
                Ok(n) => {
                    added.copied += 1;
                    added.bytes += n;
                    added.placed.push((copy, kind));
                }
                Err(e) => added.problems.push(format!("{}: {e}", copy.display())),
            }
        }
    }
}

/// A ROM set dropped whole into `out`: a zip as it is; another kind of archive's files written into
/// a new zip, the only kind PinMAME reads.
fn whole_rom_set(listing: &crate::archive::Listing, format: Option<Format>, archive: Option<&Path>, out: &Path) -> Result<(), String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if let (Some(Format::Zip), Some(archive)) = (format, archive) {
        return std::fs::copy(archive, out).map(|_| ()).map_err(|e| format!("{}: {e}", out.display()));
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let zip = std::rc::Rc::new(std::cell::RefCell::new(zip::ZipWriter::new(std::io::BufWriter::new(file))));
    struct Into(std::rc::Rc<std::cell::RefCell<zip::ZipWriter<std::io::BufWriter<std::fs::File>>>>);
    impl Write for Into {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    listing.extract(&mut |entry| {
        // the set's files at the zip's top, as PinMAME looks for them, and a merged set's clones' own
        // in the folders named for them, as MAME keeps them (a clone's file may share its name with
        // one of its parent's); a read-me beside them left out
        let file = entry.rsplit('/').next().unwrap_or(entry);
        if file.rsplit_once('.').is_some_and(|(_, x)| crate::analysis::READ_SUFFIXES.contains(&x.to_ascii_lowercase().as_str())) {
            return Ok(None);
        }
        let name = if entry.matches('/').count() == 1 { entry } else { file };
        zip.borrow_mut().start_file(name, options).map_err(|e| format!("{name}: {e}"))?;
        Ok(Some(Box::new(Into(zip.clone()))))
    })?;
    let zip = std::rc::Rc::try_unwrap(zip).map_err(|_| "the zip still in use".to_string())?.into_inner();
    zip.finish().map_err(|e| format!("{}: {e}", out.display()))?.flush().map_err(|e| format!("{}: {e}", out.display()))
}

/// A PinUP pack's folder renamed where it lies to `name`, the name its table's script hands PinUP,
/// so the player finds it (a table page's Fix, Needs attention's Rename all).
/// Where it is now.
pub fn rename_pack(from: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || name.trim_matches('.').is_empty() {
        return Err(format!("\"{name}\" can't be a folder's name."));
    }
    let to = from.with_file_name(name);
    // the same folder in another case: Windows renames it in two steps
    let same = to.to_string_lossy().eq_ignore_ascii_case(&from.to_string_lossy());
    if to.exists() && !same {
        return Err(format!("A folder called {name} is there already: {}", to.display()));
    }
    if same {
        let between = from.with_file_name(format!("{name}.renaming"));
        std::fs::rename(from, &between).and_then(|_| std::fs::rename(&between, &to)).map_err(|e| format!("{}: {e}", from.display()))?;
    } else {
        std::fs::rename(from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(to)
}

/// A file or folder to the Recycle Bin, where Explorer can bring it back (Windows' `SHFileOperationW`,
/// its undo kept, nothing asked — but for one too big for the Recycle Bin, which Windows would
/// otherwise delete for good: it asks first, and a no leaves it).
#[cfg(windows)]
pub fn to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[repr(C)]
    struct ShFileOp {
        hwnd: *mut c_void,
        func: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        mappings: *mut c_void,
        title: *const u16,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(op: *mut ShFileOp) -> i32;
    }
    const FO_DELETE: u32 = 3;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;
    const FOF_WANTNUKEWARNING: u16 = 0x4000;
    let full = std::path::absolute(path).map_err(|e| e.to_string())?;
    // a list of names, each ended by a nought, the list by another
    let mut from: Vec<u16> = full.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = ShFileOp {
        hwnd: std::ptr::null_mut(),
        func: FO_DELETE,
        from: from.as_ptr(),
        to: std::ptr::null(),
        flags: FOF_SILENT | FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_NOERRORUI | FOF_WANTNUKEWARNING,
        aborted: 0,
        mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    // SAFETY: a filled-in operation whose list lives until it returns
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.aborted != 0 { Err(format!("Windows said {r:#x}")) } else { Ok(()) }
}

#[cfg(not(windows))]
pub fn to_recycle_bin(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drop::{Known, inspect};
    use crate::plan::Layout;
    use crate::vps::Database;

    #[test]
    fn places_that_climb_out_of_their_folder() {
        assert!(climbs(Path::new(r"C:\vPinball\VisualPinball\VPinMAME\altsound\..\..\Scripts\core.vbs")));
        assert!(climbs(Path::new(r"C:\vPinball\VisualPinball\VPinMAME\altsound\...\core.vbs")));
        assert!(climbs(Path::new(r"C:\vPinball\VisualPinball\Tables\. \x.vpx")));
        assert!(!climbs(Path::new(r"C:\vPinball\VisualPinball\VPinMAME\altsound\afm_113b\altsound.csv")));
        assert!(!climbs(Path::new(r"C:\vPinball\VisualPinball\Tables\Mr. Bill (Original 2020).vpx")));
    }

    #[test]
    fn a_script_naming_a_folder_for_its_machine_moves_nothing_aside() {
        let top = scratch("script-name");
        let l = layout(&top);
        // a folder that isn't a machine's AltSound folder, which a script names as its machine
        let scripts = l.scripts.clone();
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("core.vbs"), b"VPX's own").unwrap();
        let drop = top.join("download");
        std::fs::create_dir_all(drop.join("snd")).unwrap();
        std::fs::write(drop.join("snd/altsound.csv"), b"x").unwrap();
        std::fs::write(drop.join("snd/core.vbs"), b"another").unwrap();
        let named = scripts.to_string_lossy().into_owned();
        let known = [Known { stem: "Taxi".into(), game_name: Some(named), ..Known::default() }];
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(|e| e.to_string());
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        let version: HashMap<usize, Already> = (0..d.rows.len()).map(|i| (i, Already::Version)).collect();
        let _ = install_rows(d, &vec![true; d.rows.len()], &HashMap::new(), Already::Replace, &version, &gone, &mut |_, _| {});
        assert_eq!(std::fs::read(scripts.join("core.vbs")).unwrap(), b"VPX's own", "VPX's scripts left as they were");
        assert!(!top.join("Kept versions").exists());
        let _ = std::fs::remove_dir_all(&top);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vpi-install-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn layout(top: &Path) -> Layout {
        Layout { tables: top.join("Tables"), scripts: top.join("Scripts"), vpinmame: top.join("VPinMAME"), pup_videos: top.join("PUPVideos"), data: top.join("data"), front_ends: Vec::new(), media_front: None, per_game: false, vpx_folder: None, play_with: None, future_pinball: None, classic_roms: Vec::new() }
    }

    #[test]
    fn a_rom_set_dropped_with_a_read_me_or_loose_goes_in_as_its_zip() {
        let top = scratch("romsets");
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let known: [Known; 0] = [];
        // Stern's code update: the set's one file and a read-me in folders of its own
        let stern = top.join("fg_1200af.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&stern).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("projects/images/fg/12.00/FGreadme.txt", o).unwrap();
            z.write_all(b"V 12.0").unwrap();
            z.start_file("fg_1200af.bin", o).unwrap();
            z.write_all(b"the code").unwrap();
            z.finish().unwrap();
        }
        // the same set unpacked: a folder, and its file alone
        let folder = top.join("unpacked").join("fg_1200af");
        std::fs::create_dir_all(folder.join("projects")).unwrap();
        std::fs::write(folder.join("fg_1200af.bin"), b"the code").unwrap();
        std::fs::write(folder.join("projects/FGreadme.txt"), b"V 12.0").unwrap();
        let loose = top.join("loose").join("fg_1200af.bin");
        std::fs::create_dir_all(loose.parent().unwrap()).unwrap();
        std::fs::write(&loose, b"the code").unwrap();
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let roms = l.vpinmame.join("roms");
        for (n, drop) in [stern, folder, loose].into_iter().enumerate() {
            let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::Found, &[])[0];
            let rom: Vec<&crate::drop::Row> = d.rows.iter().filter(|r| r.kind == "rom").collect();
            assert_eq!(rom.len(), 1, "{n}: {:?}", d.rows);
            assert_eq!(rom[0].to.as_deref(), Some(roms.join("fg_1200af.zip").as_path()), "{n}");
            let include: Vec<bool> = d.rows.iter().map(|r| r.kind == "rom").collect();
            let _ = std::fs::remove_file(roms.join("fg_1200af.zip"));
            let a = install(d, &include, &HashMap::new(), Already::Replace, &gone, &mut |_, _| {}).unwrap();
            assert!(a.problems.is_empty(), "{n}: {:?}", a.problems);
            let mut z = zip::ZipArchive::new(std::fs::File::open(roms.join("fg_1200af.zip")).unwrap()).unwrap();
            let mut got = String::new();
            std::io::Read::read_to_string(&mut z.by_name("fg_1200af.bin").unwrap(), &mut got).unwrap();
            assert_eq!(got, "the code", "{n}");
        }
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_merged_set_unpacked_goes_in_with_its_clones_folders() {
        // MAME's merged set unpacked: the parent's files at its top, a clone's own in a folder of its
        // name, one of them named as one of the parent's
        let top = scratch("merged");
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let known: [Known; 0] = [];
        let set = top.join("unpacked").join("sfightii");
        std::fs::create_dir_all(set.join("sfightiia")).unwrap();
        std::fs::write(set.join("gprom.bin"), b"the parent's").unwrap();
        std::fs::write(set.join("sfightiia").join("gprom.bin"), b"the clone's").unwrap();
        let d = &inspect(std::slice::from_ref(&set), &db, &known, &l, crate::drop::Tie::Found, &[])[0];
        let rom: Vec<&crate::drop::Row> = d.rows.iter().filter(|r| r.kind == "rom").collect();
        assert_eq!(rom.len(), 1, "{:?}", d.rows);
        let to = l.vpinmame.join("roms").join("sfightii.zip");
        assert_eq!(rom[0].to.as_deref(), Some(to.as_path()));
        let include: Vec<bool> = d.rows.iter().map(|r| r.kind == "rom").collect();
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let a = install(d, &include, &HashMap::new(), Already::Replace, &gone, &mut |_, _| {}).unwrap();
        assert!(a.problems.is_empty(), "{:?}", a.problems);
        let mut z = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
        let mut read = |name: &str| {
            let mut got = String::new();
            std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut got).unwrap();
            got
        };
        assert_eq!(read("gprom.bin"), "the parent's");
        assert_eq!(read("sfightiia/gprom.bin"), "the clone's");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn two_downloads_wheels_for_one_table_both_kept_numbered_as_popper_numbers() {
        let top = scratch("wheels");
        let (a, b) = (top.join("a"), top.join("b"));
        std::fs::create_dir_all(a.join("Wheel")).unwrap();
        std::fs::create_dir_all(b.join("Wheel")).unwrap();
        std::fs::write(a.join("Wheel/logo.png"), b"wheel").unwrap();
        std::fs::write(b.join("Wheel/AnimatedWheel.png"), b"animated wheel").unwrap();
        let l = layout(&top);
        let media = top.join("POPMedia/Visual Pinball X");
        std::fs::create_dir_all(&media).unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let db = Database { games: Vec::new() };
        let mut d = inspect(&[a.clone(), b.clone()], &db, &known, &l, crate::drop::Tie::On(&known[0]), &[]);
        crate::drop::media_apart(&mut d);
        let placed: Vec<(String, String, bool)> = d.iter().flat_map(|d| d.rows.iter().filter(|r| r.kind == "media").map(|r| (r.name.clone(), r.to.as_ref().and_then(|t| t.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), r.include))).collect();
        let _ = std::fs::remove_dir_all(&top);
        assert_eq!(placed, [("logo.png".to_string(), "Taxi.png".to_string(), true), ("AnimatedWheel.png".to_string(), "Taxi01.png".to_string(), true)]);
    }

    #[test]
    fn a_tables_2_screen_and_3_screen_backglasses_dropped_together_both_kept() {
        let top = scratch("screens");
        let (a, b) = (top.join("a"), top.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("Taxi 2scr.directb2s"), b"two screens").unwrap();
        std::fs::write(b.join("Taxi 3scr.directb2s"), b"three screens!").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let place = |three: bool| {
            let mut d = inspect(&[a.clone(), b.clone()], &db, &known, &l, crate::drop::Tie::On(&known[0]), &[]);
            crate::drop::backglasses_apart(&mut d, three);
            d.iter().flat_map(|d| d.rows.iter().filter(|r| r.kind == "backglass").map(|r| (r.name.clone(), r.to.as_ref().and_then(|t| t.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), r.include))).collect::<Vec<_>>()
        };
        // each kept, the one made for the player's screens where VPX plays it
        assert_eq!(place(false), [("Taxi 2scr.directb2s".to_string(), "Taxi.directb2s".to_string(), true), ("Taxi 3scr.directb2s".to_string(), "Taxi (1).directb2s".to_string(), true)]);
        assert_eq!(place(true), [("Taxi 2scr.directb2s".to_string(), "Taxi (1).directb2s".to_string(), true), ("Taxi 3scr.directb2s".to_string(), "Taxi.directb2s".to_string(), true)]);
        let _ = std::fs::remove_dir_all(&top);
        assert_eq!((crate::drop::screens_of("Taxi (2 Screen).directb2s"), crate::drop::screens_of("Taxi_3-screen.directb2s"), crate::drop::screens_of("Taxi.directb2s")), (Some(2), Some(3), None));
    }

    #[test]
    fn a_drop_goes_into_place_and_a_second_asks_what_to_do() {
        let top = scratch("place");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("pack/Backglass")).unwrap();
        std::fs::write(drop.join("Taxi.directb2s"), b"backglass").unwrap();
        std::fs::write(drop.join("pack/screens.pup"), b"screens").unwrap();
        std::fs::write(drop.join("pack/Backglass/a.mp4"), b"video").unwrap();
        let known = [Known { stem: "Taxi (Williams 1988)".into(), game_name: Some("taxi_l4".into()), pup_names: vec!["taxi".into()], vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        // the backglass isn't named for the library's table: dropped on it, its files are for it
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        assert_eq!(d.for_table.as_deref(), Some("Taxi (Williams 1988)"));
        let include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        let none = HashMap::new();
        let a = install(d, &include, &none, Already::Skip, &gone, &mut |_, _| {}).unwrap();
        assert_eq!((a.copied, a.problems.len()), (3, 0));
        assert_eq!(std::fs::read(l.tables.join("Taxi (Williams 1988).directb2s")).unwrap(), b"backglass");
        // the pack named as its table's script asks PinUP for it
        assert_eq!(std::fs::read(l.pup_videos.join("taxi/Backglass/a.mp4")).unwrap(), b"video");
        // again: the same files are left; a changed one kept beside the old when asked
        std::fs::write(drop.join("Taxi.directb2s"), b"a newer backglass").unwrap();
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        let row = d.rows.iter().find(|r| r.kind == "backglass").unwrap();
        assert_eq!(row.state, "replace");
        let include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        let a = install(d, &include, &none, Already::KeepBoth, &gone, &mut |_, _| {}).unwrap();
        // the pack's files, there already, aren't ticked: counted as there already
        assert_eq!((a.copied, a.kept_both, a.same, a.skipped), (1, 1, 2, 0));
        assert_eq!(std::fs::read(l.tables.join("Taxi (Williams 1988) (2).directb2s")).unwrap(), b"a newer backglass");
        // and replaced when asked, the old one sent away
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        let include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        let a = install(d, &include, &none, Already::Replace, &gone, &mut |_, _| {}).unwrap();
        assert_eq!(a.replaced, 1);
        assert_eq!(std::fs::read(l.tables.join("Taxi (Williams 1988).directb2s")).unwrap(), b"a newer backglass");
        // nothing passing left behind
        let leftovers = std::fs::read_dir(&l.tables).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".vpi-part")).count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_pack_new_when_sorted_goes_in_though_its_folder_is_made_meanwhile() {
        let top = scratch("new pack");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("pack/Backglass")).unwrap();
        std::fs::write(drop.join("pack/screens.pup"), b"screens").unwrap();
        std::fs::write(drop.join("pack/Backglass/a.mp4"), b"video").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: vec!["taxi".into()], vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        let r = d.rows.iter().position(|r| r.kind == "pupPack").unwrap();
        let state = d.rows[r].state.clone();
        // its folder made by a download of the same add before it: pictures the user put in it
        let pack = l.pup_videos.join("taxi");
        std::fs::create_dir_all(pack.join("Pictures")).unwrap();
        std::fs::write(pack.join("Pictures/bg.png"), b"picture").unwrap();
        // nothing chosen for it, as for a pack that's new: the window's default for what's there, left
        let include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        let a = install(d, &include, &HashMap::new(), Already::Skip, &gone, &mut |_, _| {}).unwrap();
        let files = (pack.join("screens.pup").exists(), pack.join("Backglass/a.mp4").exists(), pack.join("Pictures/bg.png").exists());
        let _ = std::fs::remove_dir_all(&top);
        assert_eq!(state, "new");
        assert_eq!((a.copied, a.skipped), (2, 0), "{a:?}");
        assert_eq!(files, (true, true, true));
    }

    #[test]
    fn a_pack_there_replaced_whole_appended_to_or_left() {
        let top = scratch("pack");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("pack/Backglass")).unwrap();
        std::fs::write(drop.join("pack/screens.pup"), b"new screens").unwrap();
        std::fs::write(drop.join("pack/Backglass/b.mp4"), b"new video").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: vec!["taxi".into()], vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let pack = l.pup_videos.join("taxi");
        let old = || {
            let _ = std::fs::remove_dir_all(&pack);
            std::fs::create_dir_all(pack.join("Backglass")).unwrap();
            std::fs::write(pack.join("screens.pup"), b"old").unwrap();
            std::fs::write(pack.join("Backglass/a.mp4"), b"old video").unwrap();
        };
        let run = |choice: Already| {
            old();
            let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
            let r = d.rows.iter().position(|r| r.kind == "pupPack").unwrap();
            install_rows(d, &vec![true; d.rows.len()], &HashMap::new(), Already::Skip, &HashMap::from([(r, choice)]), &gone, &mut |_, _| {}).unwrap()
        };
        // left: nothing of the new pack comes in
        let left = run(Already::Skip);
        let left_new = pack.join("Backglass/b.mp4").exists();
        // appended: its new file in, the same-named one replaced, the old pack's others kept
        let appended = run(Already::Append);
        let appended_files = (std::fs::read(pack.join("screens.pup")).unwrap(), pack.join("Backglass/a.mp4").exists(), pack.join("Backglass/b.mp4").exists());
        // replaced whole: the old pack's file the new one hasn't goes too
        let replaced = run(Already::Replace);
        let replaced_files = (pack.join("Backglass/a.mp4").exists(), std::fs::read(pack.join("Backglass/b.mp4")).unwrap());
        let _ = std::fs::remove_dir_all(&top);
        assert!(!left_new && left.copied == 0, "{left:?}");
        assert_eq!((appended.copied, appended.replaced), (2, 1));
        assert_eq!(appended_files, (b"new screens".to_vec(), true, true));
        assert_eq!((replaced.replaced, replaced.removed), (1, 1));
        assert_eq!(replaced_files, (false, b"new video".to_vec()));
    }

    #[test]
    fn a_colorings_files_replace_the_one_there_together() {
        let top = scratch("coloring-pair");
        let drop = top.join("Taxi color");
        std::fs::create_dir_all(&drop).unwrap();
        std::fs::write(drop.join("pin2dmd.pal"), b"new colors").unwrap();
        std::fs::write(drop.join("pin2dmd.vni"), b"the pictures").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let there = l.vpinmame.join("altcolor").join("taxi_l4");
        let run = |pictures: &[u8]| {
            let _ = std::fs::remove_dir_all(&there);
            std::fs::create_dir_all(&there).unwrap();
            std::fs::write(there.join("pin2dmd.pal"), b"old").unwrap();
            std::fs::write(there.join("pin2dmd.vni"), pictures).unwrap();
            std::fs::write(there.join("taxi_l4.cRZ"), b"another kind's").unwrap();
            let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
            let include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
            let a = install(d, &include, &HashMap::new(), Already::Replace, &gone, &mut |_, _| {}).unwrap();
            let mut left: Vec<(String, Vec<u8>)> = std::fs::read_dir(&there).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect();
            left.sort();
            (a, left)
        };
        let new = || vec![("pin2dmd.pal".to_string(), b"new colors".to_vec()), ("pin2dmd.vni".to_string(), b"the pictures".to_vec())];
        // both new files in, the one there before gone with the other kind's
        let (a, left) = run(b"older pictures");
        assert_eq!(left, new(), "{a:?}");
        // one of them the same as there, left out as that: it's the new coloring's too
        let (a, left) = run(b"the pictures");
        assert_eq!(left, new(), "{a:?}");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_tables_music_replaced_leaves_every_other_tables() {
        let top = scratch("music-shared");
        let drop = top.join("Taxi music");
        std::fs::create_dir_all(drop.join("music")).unwrap();
        std::fs::write(drop.join("music/taxi 1.mp3"), b"new song").unwrap();
        std::fs::write(drop.join("music/taxi 2.mp3"), b"another new song").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: None, pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: vec!["taxi 1.mp3".into(), "taxi 2.mp3".into()], file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        // every table's music in one folder, as scripts ask for it there
        let music = l.tables.join("music");
        std::fs::create_dir_all(music.join("Another game")).unwrap();
        std::fs::write(music.join("taxi 1.mp3"), b"the old song").unwrap();
        std::fs::write(music.join("funhouse.mp3"), b"another table's").unwrap();
        std::fs::write(music.join("Another game/a.mp3"), b"another table's too").unwrap();
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        let include: Vec<bool> = d.rows.iter().map(|r| r.kind == "music").collect();
        assert!(include.contains(&true), "{:?}", d.rows);
        let a = install(d, &include, &HashMap::new(), Already::Replace, &gone, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(music.join("taxi 1.mp3")).unwrap(), b"new song", "{a:?}");
        assert!(music.join("taxi 2.mp3").is_file());
        assert!(music.join("funhouse.mp3").is_file() && music.join("Another game/a.mp3").is_file(), "{a:?}");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_pack_there_kept_as_another_version_and_the_same_kept_once() {
        use crate::versions::{Of, kept_count, list, play};
        let top = scratch("version");
        let drop = top.join("Taxi pack v2.0");
        std::fs::create_dir_all(drop.join("pack/Backglass")).unwrap();
        std::fs::write(drop.join("pack/screens.pup"), b"new screens").unwrap();
        std::fs::write(drop.join("pack/Backglass/b.mp4"), b"new video").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: vec!["taxi".into()], vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(|e| e.to_string());
        let pack = l.pup_videos.join("taxi");
        std::fs::create_dir_all(pack.join("Backglass")).unwrap();
        std::fs::write(pack.join("screens.pup"), b"old").unwrap();
        std::fs::write(pack.join("Backglass/a.mp4"), b"old video").unwrap();
        let add = || {
            let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
            let r = d.rows.iter().position(|r| r.kind == "pupPack").unwrap();
            (d.rows[r].state.clone(), install_rows(d, &vec![true; d.rows.len()], &HashMap::new(), Already::Skip, &HashMap::from([(r, Already::Version)]), &gone, &mut |_, _| {}).unwrap())
        };
        // the one there kept aside, the new one playing in its place, named by its download
        let (state, a) = add();
        assert_eq!(state, "replace");
        assert_eq!((a.versions_kept, a.copied, a.kept_once, a.problems.len()), (1, 2, 0, 0), "{a:?}");
        assert_eq!(std::fs::read(pack.join("screens.pup")).unwrap(), b"new screens");
        assert!(!pack.join("Backglass/a.mp4").exists(), "the new one alone in its place");
        let all = list(&pack, Of::PupPack);
        assert_eq!(all.len(), 2);
        assert!(all[0].playing && all[0].facts.label == "v2.0", "{all:?}");
        assert!(all[1].facts.had);
        // the old one plays again
        play(&pack, Of::PupPack, all[1].id.unwrap()).unwrap();
        assert_eq!(std::fs::read(pack.join("screens.pup")).unwrap(), b"old");
        // the new one dropped again: the same as the one kept, so kept once, and it plays
        let (_, a) = add();
        assert_eq!((a.versions_kept, a.kept_once), (1, 1), "{a:?}");
        assert_eq!(kept_count(&pack), 1);
        assert_eq!(std::fs::read(pack.join("screens.pup")).unwrap(), b"new screens");
        assert_eq!(list(&pack, Of::PupPack)[0].facts.label, "v2.0");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_tables_povs_added_together_each_a_version() {
        use crate::versions::{Of, list};
        let top = scratch("povs");
        let l = layout(&top);
        std::fs::create_dir_all(&l.tables).unwrap();
        std::fs::write(l.tables.join("Taxi.vpx"), b"table").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: None, pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: Some(l.tables.join("Taxi.vpx")), future_pinball: false, waiting: false, fx: None }];
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(|e| e.to_string());
        // one download with the desktop's and the cabinet's, and one more dropped beside it
        let pack = top.join("Taxi POVs");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("Taxi desktop.pov"), b"desktop").unwrap();
        std::fs::write(pack.join("Taxi cabinet.pov"), b"cabinet").unwrap();
        let loose = top.join("Taxi FSS.pov");
        std::fs::write(&loose, b"fss").unwrap();
        let add = |paths: &[PathBuf]| {
            let mut downloads = inspect(paths, &db, &known, &l, crate::drop::Tie::On(&known[0]), &[]);
            crate::drop::versions_apart(&mut downloads);
            // run again, as when more files join the window: nothing moves
            crate::drop::versions_apart(&mut downloads);
            let mut out = Vec::new();
            for d in &downloads {
                let version: HashMap<usize, Already> = d.rows.iter().enumerate().filter(|(_, r)| r.kind == "pov" && r.state == "replace").map(|(i, _)| (i, Already::Version)).collect();
                out.push(install_rows(d, &vec![true; d.rows.len()], &HashMap::new(), Already::Skip, &version, &gone, &mut |_, _| {}).unwrap());
            }
            (downloads, out)
        };
        let place = l.tables.join("Taxi.pov");
        // none there before: one plays, the others kept as versions, each named as its file
        let (downloads, added) = add(&[pack.clone(), loose.clone()]);
        assert!(added.iter().all(|a| a.problems.is_empty()), "{added:?}");
        let rows: Vec<(String, String)> = downloads.iter().flat_map(|d| d.rows.iter().map(|r| (r.label.clone(), r.state.clone()))).collect();
        assert_eq!(rows.iter().filter(|(l, _)| l.ends_with("another version")).count(), 2, "{rows:?}");
        let all = list(&place, Of::Pov);
        let mut labels: Vec<&str> = all.iter().map(|v| v.facts.label.as_str()).collect();
        assert_eq!(labels.len(), 3, "{all:?}");
        assert!(all[0].playing && !all[0].facts.had, "{all:?}");
        labels.sort();
        assert_eq!(labels, ["Taxi FSS", "Taxi cabinet", "Taxi desktop"]);
        let mut texts: Vec<Vec<u8>> = all.iter().map(|v| std::fs::read(if v.playing { place.clone() } else { crate::versions::kept_folder(&place).unwrap().join(v.id.unwrap().to_string()).join("Taxi.pov") }).unwrap()).collect();
        texts.sort();
        assert_eq!(texts, [b"cabinet".to_vec(), b"desktop".to_vec(), b"fss".to_vec()]);
        // two more over the three: the one playing kept aside too, nothing written over
        std::fs::write(pack.join("Taxi desktop.pov"), b"desktop 2").unwrap();
        std::fs::write(pack.join("Taxi cabinet.pov"), b"cabinet 2").unwrap();
        let (_, added) = add(std::slice::from_ref(&pack));
        assert!(added.iter().all(|a| a.problems.is_empty()), "{added:?}");
        assert_eq!(list(&place, Of::Pov).len(), 5);
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn media_into_popper_folders_named_for_the_table() {
        let top = scratch("media");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("Wheel")).unwrap();
        std::fs::create_dir_all(drop.join("Playfield")).unwrap();
        std::fs::write(drop.join("Wheel/logo.png"), b"wheel").unwrap();
        std::fs::write(drop.join("Wheel/logo2.png"), b"wheel two").unwrap();
        std::fs::write(drop.join("Playfield/attract.mp4"), b"video").unwrap();
        std::fs::write(drop.join("Taxi.directb2s"), b"backglass").unwrap();
        std::fs::write(drop.join("side art.png"), b"art").unwrap();
        let l = layout(&top);
        let media = top.join("POPMedia/Visual Pinball X");
        std::fs::create_dir_all(&media).unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let db = Database { games: Vec::new() };
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        // the art nothing could tell the screen of: a card of its own, the table's own media to
        // begin with, the user's to put in one of Popper's folders
        let r = d.rows.iter().position(|r| r.kind == "mediaFile").unwrap();
        assert_eq!(d.rows[r].media.as_ref().map(|m| (m.kind, m.guess)), Some(("picture", None)));
        let topper = crate::drop::places(d, &l).into_iter().find(|p| p.0 == "media:Topper").unwrap().2;
        let mut include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        include[r] = true;
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let a = install(d, &include, &HashMap::from([(r, topper)]), Already::Skip, &gone, &mut |_, _| {}).unwrap();
        let read = |p: &str| std::fs::read(media.join(p)).ok();
        let got = (read("Wheel/Taxi.png"), read("Wheel/Taxi01.png"), read("PlayField/Taxi.mp4"), read("Topper/Taxi.png"));
        let _ = std::fs::remove_dir_all(&top);
        assert!(a.problems.is_empty(), "{:?}", a.problems);
        // two wheels: the first named for the table, the next numbered, as Popper numbers them
        let wheels: std::collections::BTreeSet<Vec<u8>> = [got.0.clone(), got.1.clone()].into_iter().flatten().collect();
        assert_eq!(wheels, [b"wheel".to_vec(), b"wheel two".to_vec()].into());
        assert_eq!((got.2.as_deref(), got.3.as_deref()), (Some(&b"video"[..]), Some(&b"art"[..])));
    }

    #[test]
    fn media_into_pinballxs_folders_named_as_its_game_list_names_the_table() {
        let top = scratch("pinballx");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("Wheel")).unwrap();
        std::fs::create_dir_all(drop.join("Playfield")).unwrap();
        std::fs::write(drop.join("Wheel/logo.png"), b"wheel").unwrap();
        std::fs::write(drop.join("Wheel/logo2.png"), b"wheel two").unwrap();
        std::fs::write(drop.join("Playfield/attract.mp4"), b"video").unwrap();
        std::fs::write(drop.join("Taxi.directb2s"), b"backglass").unwrap();
        std::fs::write(drop.join("side art.png"), b"art").unwrap();
        let mut l = layout(&top);
        // PinballX playing the library's tables, its game list describing the table; no PinUP Popper
        let px = top.join("PinballX");
        std::fs::create_dir_all(px.join("Config")).unwrap();
        let ini = format!("[VisualPinball]\r\nEnabled=True\r\nTablePath={}\r\n", l.tables.display());
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(ini.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        std::fs::write(px.join("Config/PinballX.ini"), utf16).unwrap();
        std::fs::create_dir_all(px.join("Databases/Visual Pinball")).unwrap();
        std::fs::write(px.join("Databases/Visual Pinball/Visual Pinball.xml"), b"<menu><game name=\"Taxi\"><description>Taxi (Williams 1988)</description></game></menu>").unwrap();
        std::fs::create_dir_all(&l.tables).unwrap();
        l.front_ends = vec![px.clone()];
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: Vec::new(), vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let db = Database { games: Vec::new() };
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::On(&known[0]), &[])[0];
        // the art nothing could tell the screen of: a card of its own, the user's to put in
        // PinballX's topper pictures
        let r = d.rows.iter().position(|r| r.kind == "mediaFile").unwrap();
        let places = crate::drop::places(d, &l);
        let topper = places.iter().find(|p| p.0 == "media:Topper").unwrap();
        assert_eq!(topper.1, "PinballX: topper pictures");
        let mut include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        include[r] = true;
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let a = install(d, &include, &HashMap::from([(r, topper.2.clone())]), Already::Skip, &gone, &mut |_, _| {}).unwrap();
        let media = px.join("Media/Visual Pinball");
        let read = |p: &str| std::fs::read(media.join(p)).ok();
        let name = "Taxi (Williams 1988)";
        let got = (read(&format!("Wheel Images/{name}.png")), read(&format!("Wheel Images/{name} 1.png")), read(&format!("Table Videos/{name}.mp4")), read(&format!("Topper Images/{name}.png")));
        let _ = std::fs::remove_dir_all(&top);
        assert!(a.problems.is_empty(), "{:?}", a.problems);
        // two wheels: the first the one PinballX shows, the next numbered beside it
        let wheels: std::collections::BTreeSet<Vec<u8>> = [got.0.clone(), got.1.clone()].into_iter().flatten().collect();
        assert_eq!(wheels, [b"wheel".to_vec(), b"wheel two".to_vec()].into());
        assert_eq!((got.2.as_deref(), got.3.as_deref()), (Some(&b"video"[..]), Some(&b"art"[..])));
    }

    #[test]
    fn a_pinball_fx_tables_pictures_go_in_folders_of_their_own_and_show() {
        let top = scratch("pinball-fx");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("Media")).unwrap();
        for (name, what) in [("art.png", "art"), ("Kong wheel.png", "wheel"), ("Media/Playfield.mp4", "video"), ("Kong.directb2s", "backglass"), ("song.mp3", "sound"), ("read me.txt", "words")] {
            std::fs::write(drop.join(name), what).unwrap();
        }
        // a name Windows wouldn't have as a file's
        let name = "Kong: A Test (Zen Studios 2023)";
        let kong = Known { stem: name.into(), fx: Some(153), ..Known::default() };
        let l = layout(&top);
        let home = l.pup_videos.parent().unwrap().join("POPMedia").join("Pinball FX");
        let db = Database { games: Vec::new() };
        let d = &inspect(std::slice::from_ref(&drop), &db, &[], &l, crate::drop::Tie::On(&kong), &[])[0];
        // its media alone: none of a VPX table's places, nor a folder of its own beside it
        let places = crate::drop::places(d, &l);
        assert_eq!(places.len(), crate::plan::MEDIA_FOLDERS.len());
        assert_eq!(places[0], ("media:Wheel", "Its wheel".to_string(), home.join("Wheel")));
        assert!(places.iter().all(|(key, _, folder)| key.starts_with("media:") && folder.starts_with(&home)), "{places:?}");
        let to = |from: &str| d.steps.iter().find(|s| s.from == from).and_then(|s| s.to.clone());
        // what their names tell placed, named for it; a VPX table's backglass left out, saying why
        assert_eq!(to("Kong wheel.png"), Some(home.join("Wheel").join("Kong A Test (Zen Studios 2023).png")));
        assert_eq!(to("Media/Playfield.mp4"), Some(home.join("PlayField").join("Kong A Test (Zen Studios 2023).mp4")));
        assert_eq!(to("Kong.directb2s"), None);
        assert!(d.steps.iter().any(|s| s.from == "Kong.directb2s" && s.note.as_deref().is_some_and(|n| n.contains("Pinball FX's own"))));
        // the picture and the sound nothing told, a card each to place
        let card = |of: &str| d.rows.iter().position(|r| r.kind == "mediaFile" && r.name == of).unwrap_or_else(|| panic!("no card for {of}: {:?}", d.rows));
        let mut include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        let (art, song) = (card("art.png"), card("song.mp3"));
        include[art] = true;
        include[song] = true;
        let put = HashMap::from([(art, home.join("BackGlass")), (song, home.join("Audio"))]);
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let a = install(d, &include, &put, Already::Skip, &gone, &mut |_, _| {}).unwrap();
        assert!(a.problems.is_empty(), "{:?}", a.problems);
        assert_eq!(std::fs::read(home.join("BackGlass").join("Kong A Test (Zen Studios 2023).png")).ok().as_deref(), Some(&b"art"[..]));
        assert!(home.join("Audio").join("Kong A Test (Zen Studios 2023).mp3").is_file());
        assert!(!l.tables.join("Kong.directb2s").exists());
        // and found for its page, as its table's alone
        let around = crate::installed::AroundPinballFx::read(&l);
        let kinds = |number, name: &str| crate::installed::holds_pinball_fx(&around, number, name).media.into_iter().map(|m| m.kind).collect::<Vec<_>>();
        assert_eq!(kinds(153, name), ["BackGlass", "PlayField", "Wheel"]);
        assert_eq!(crate::installed::holds_pinball_fx(&around, 153, name).audio, Some(home.join("Audio").join("Kong A Test (Zen Studios 2023).mp3")));
        assert!(kinds(31, "Rome (Zen Studios 2010)").is_empty());
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_picture_the_front_ends_cant_show_goes_in_as_a_png() {
        let top = scratch("webp");
        let drop = top.join("drop");
        std::fs::create_dir_all(&drop).unwrap();
        let picture = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(30, 20, image::Rgb([200, 40, 10])));
        picture.save_with_format(drop.join("one.webp"), image::ImageFormat::WebP).unwrap();
        picture.save_with_format(drop.join("two.bmp"), image::ImageFormat::Bmp).unwrap();
        std::fs::write(drop.join("three.webp"), b"no picture at all").unwrap();
        std::fs::write(drop.join("clip.avi"), b"a video").unwrap();
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let add = |table: &Known, home: &Path| {
            let d = &inspect(std::slice::from_ref(&drop), &db, &[], &l, crate::drop::Tie::On(table), &[])[0];
            let card = |of: &str| d.rows.iter().position(|r| r.kind == "mediaFile" && r.name == of).unwrap_or_else(|| panic!("no card for {of}: {:?}", d.rows));
            let put = HashMap::from([(card("one.webp"), home.join("Wheel")), (card("two.bmp"), home.join("Wheel")), (card("three.webp"), home.join("Topper")), (card("clip.avi"), home.join("Topper"))]);
            let include: Vec<bool> = (0..d.rows.len()).map(|r| put.contains_key(&r)).collect();
            install(d, &include, &put, Already::Skip, &gone, &mut |_, _| {}).unwrap()
        };
        let is_png = |p: PathBuf| image::ImageReader::open(&p).unwrap().with_guessed_format().unwrap().format() == Some(image::ImageFormat::Png) && image::open(&p).unwrap().width() == 30;
        // a VPX table's, in PinUP Popper's folders: the pictures as PNGs, numbered as ever; what's no
        // picture said; a video of a kind Popper plays as it is
        let popper = l.pup_videos.parent().unwrap().join("POPMedia").join("Visual Pinball X");
        std::fs::create_dir_all(popper.join("Wheel")).unwrap();
        let a = add(&Known { stem: "Taxi".into(), ..Known::default() }, &popper);
        assert!(is_png(popper.join("Wheel").join("Taxi.png")) && is_png(popper.join("Wheel").join("Taxi01.png")), "{a:?}");
        assert!(popper.join("Topper").join("Taxi.avi").is_file(), "{a:?}");
        assert_eq!(a.problems.len(), 1, "{a:?}");
        assert!(a.problems[0].starts_with("three.webp: it couldn't be read as a picture"), "{a:?}");
        assert_eq!(std::fs::read_dir(popper.join("Topper")).unwrap().count(), 1, "nothing half done left");
        // one card left out takes no number: the one added is the one shown
        let d = &inspect(std::slice::from_ref(&drop), &db, &[], &l, crate::drop::Tie::On(&Known { stem: "Dolly".into(), ..Known::default() }), &[])[0];
        let put: HashMap<usize, PathBuf> = d.rows.iter().enumerate().filter(|(_, r)| r.kind == "mediaFile").map(|(k, _)| (k, popper.join("Wheel"))).collect();
        let include: Vec<bool> = d.rows.iter().map(|r| r.name == "two.bmp").collect();
        install(d, &include, &put, Already::Skip, &gone, &mut |_, _| {}).unwrap();
        assert!(popper.join("Wheel").join("Dolly.png").is_file() && !popper.join("Wheel").join("Dolly01.png").exists());
        // one of Pinball FX's: the app alone shows them, so a video it can't show isn't added
        let fx = l.pup_videos.parent().unwrap().join("POPMedia").join("Pinball FX");
        let a = add(&Known { stem: "Rome".into(), fx: Some(31), ..Known::default() }, &fx);
        assert!(is_png(fx.join("Wheel").join("Rome.png")), "{a:?}");
        assert!(!fx.join("Topper").join("Rome.avi").exists() && a.problems.iter().any(|p| p.starts_with("clip.avi: a kind of video the app can't show")), "{a:?}");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_picture_placed_by_hand_where_one_is_already_is_kept_beside_it() {
        let top = scratch("second-wheel");
        let l = layout(&top);
        let wheels = l.pup_videos.parent().unwrap().join("POPMedia").join("Visual Pinball X").join("Wheel");
        std::fs::create_dir_all(&wheels).unwrap();
        std::fs::write(wheels.join("Taxi.png"), b"the first").unwrap();
        let drop = top.join("retro.png");
        std::fs::write(&drop, b"another one").unwrap();
        let taxi = Known { stem: "Taxi".into(), file: Some(l.tables.join("Taxi.vpx")), ..Known::default() };
        let db = Database { games: Vec::new() };
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let add = |already: Already| {
            let d = &inspect(std::slice::from_ref(&drop), &db, &[], &l, crate::drop::Tie::On(&taxi), &[])[0];
            let r = d.rows.iter().position(|r| r.kind == "mediaFile").unwrap();
            install(d, &vec![true; d.rows.len()], &HashMap::from([(r, wheels.clone())]), already, &gone, &mut |_, _| {}).unwrap()
        };
        // added as another of its kind, numbered, the one there left: which shows is chosen on its page
        let a = add(Already::Skip);
        assert_eq!((a.copied, a.skipped), (1, 0), "{a:?}");
        assert_eq!(std::fs::read(wheels.join("Taxi.png")).unwrap(), b"the first");
        assert_eq!(std::fs::read(wheels.join("Taxi01.png")).unwrap(), b"another one");
        // dropped again, there already the same
        let a = add(Already::Skip);
        assert_eq!((a.copied, a.same), (0, 1), "{a:?}");
        assert!(!wheels.join("Taxi02.png").exists());
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn files_nothing_placed_go_where_the_user_puts_them() {
        let top = scratch("put");
        let drop = top.join("drop");
        std::fs::create_dir_all(drop.join("PUP Alt Audio/Backglass")).unwrap();
        std::fs::write(drop.join("PUP Alt Audio/Backglass/hello.mp4"), b"mp4").unwrap();
        std::fs::write(drop.join("Taxi.directb2s"), b"backglass").unwrap();
        let known = [Known { stem: "Taxi".into(), game_name: Some("taxi_l4".into()), pup_names: vec!["taxi".into()], vps_game: None, helpers: Vec::new(), music: Vec::new(), file: None, future_pinball: false, waiting: false, fx: None }];
        let l = layout(&top);
        let db = Database { games: Vec::new() };
        let d = &inspect(std::slice::from_ref(&drop), &db, &known, &l, crate::drop::Tie::Found, &[])[0];
        // one row for the folder nothing placed, unticked until the user puts it somewhere
        let r = d.rows.iter().position(|r| r.kind == "folder").unwrap();
        assert_eq!((d.rows[r].name.as_str(), d.rows[r].state.as_str(), d.rows[r].include), ("PUP Alt Audio", "unsorted", false));
        let pack = crate::drop::places(d, &l).into_iter().find(|p| p.0 == "pupPack").unwrap().2;
        assert_eq!(pack, l.pup_videos.join("taxi"));
        let mut include: Vec<bool> = d.rows.iter().map(|r| r.include).collect();
        include[r] = true;
        let put = HashMap::from([(r, pack.clone())]);
        let gone = |p: &Path| std::fs::remove_file(p).map_err(|e| e.to_string());
        let a = install(d, &include, &put, Already::Skip, &gone, &mut |_, _| {}).unwrap();
        assert_eq!(a.copied, 2);
        // its folders below the one it was in kept
        assert_eq!(std::fs::read(pack.join("Backglass/hello.mp4")).unwrap(), b"mp4");
        let _ = std::fs::remove_dir_all(&top);
    }
}
