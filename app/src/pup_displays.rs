//! The score display placed over a PinUP pack's backglass by hand (a table page's PinUP pack row,
//! Score display…), for VPX's own PinUP add-on, which draws the table's DMD where the pack's
//! displays file says (`library::pup_displays`, from build 6269), in the backglass window's
//! pixels: the pack's backglass drawn by our player at that window's size, as VPX's add-on lays a
//! pack out in its window; the place found as the pack names it (its screen for the DMD,
//! `pup_pack::score_box`), else where VPX's "Detect position" finds one in that picture; saved
//! into the file, everything else in it kept, the file as it came kept first in the data folder's
//! `PinUP displays as they came`. A table with a backglass file too shows whichever VPX draws on
//! its backglass window, each with its own place (the backglass file's, `backglass_dmd`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ::library::backglass_dmd::{self as dmd, Place, Target};
use ::library::pup_displays as displays;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::library::Shared;

/// What the placing window shows of a table's PinUP pack: its displays file's name, the address of
/// its backglass as drawn and the backglass window's size, the place over it now (none: none yet),
/// the DMD's shape (its width over its height); no speaker panel.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ByHand {
    file: String,
    pack: String,
    picture: String,
    width: u32,
    height: u32,
    place: Option<Place>,
    shape: f32,
    grill: i32,
}

/// A table's file, its ROM and its PinUP pack's folder.
fn table_of(app: &AppHandle, id: &str) -> Result<(PathBuf, Option<String>, PathBuf), String> {
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
    let pack = t.holds.pup_pack.clone().ok_or("It has no PinUP pack.")?;
    Ok((t.path.clone(), t.holds.rom_set.clone(), pack))
}

/// A file of the pack's top by its name, whatever its letters' case.
fn in_pack(pack: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(pack).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
}

fn screens_text(pack: &Path) -> String {
    in_pack(pack, "screens.pup").and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// The backglass window's size in pixels as VPX lays the table's content out in it: the table's
/// screens (the main settings, its preset, its own), turned a quarter where its own setting turns
/// it (`[Backglass]` `BackglassRotation`). Said in words where the window shows nothing.
fn window_size(table: &Path) -> Result<(i32, i32), String> {
    let view = crate::screens::load_for_table(table)?;
    let bg = view.settings.windows.iter().find(|w| w.id == "backglass").ok_or("The backglass window isn't set up (Settings › Screens).")?;
    if bg.output == "off" || bg.width <= 0 || bg.height <= 0 {
        return Err("The backglass window is off (Settings › Screens), so VPX shows the pack on no backglass.".into());
    }
    let mut entries = vpi_settings::read_all();
    entries.extend(vpi_settings::parse_ini(&std::fs::read(table.with_extension("ini")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()));
    // VPX's choices 0, 90, 180 and 270 degrees, kept as their place in that list
    let turned = matches!(vpi_settings::int(&entries, "Backglass", "BackglassRotation", 0, 3), Some(1 | 3));
    Ok(if turned { (bg.height, bg.width) } else { (bg.width, bg.height) })
}

/// Where the pack's backglass is kept as drawn at a size.
fn drawn_file(id: &str, width: i32, height: i32) -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("PinUP backglasses").join(format!("{id} {width}x{height}.png")))
}

/// The picture the pictures protocol serves for `p<width>x<height>`: the pack's backglass as drawn.
pub fn served(id: &str, size: &str) -> Option<PathBuf> {
    let (w, h) = size.strip_prefix('p')?.split_once('x')?;
    let file = drawn_file(id, w.parse().ok()?, h.parse().ok()?)?;
    file.is_file().then_some(file)
}

fn modified(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// The pack's backglass drawn by our player, unseen, at the window's size, as VPX's add-on lays
/// the pack out in it (the table played four seconds, its pack before its backglass file); kept,
/// drawn again once the table or the pack's screens change.
fn drawn(id: &str, table: &Path, pack: &Path, width: i32, height: i32) -> Result<PathBuf, String> {
    let file = drawn_file(id, width, height).ok_or("The app's data folder isn't there.")?;
    let newest = [Some(table.to_path_buf()), in_pack(pack, "screens.pup")].into_iter().flatten().filter_map(|p| modified(&p)).max();
    if let (Some(at), Some(newest)) = (modified(&file), newest)
        && at > newest
    {
        return Ok(file);
    }
    let folder = file.parent().ok_or("The app's data folder isn't there.")?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let shot = folder.join(format!("{id} drawing.png"));
    let picture = folder.join(format!("{id} drawing-backglass.png"));
    let _ = std::fs::remove_file(&picture);
    let mut command = Command::new(crate::screens::player()?);
    command
        .arg(table)
        .arg("--shot")
        .arg(&shot)
        .args(["--at", "4000", "--size", "160x90", "--no-readout", "--prefer-pup", "--backglass-window"])
        .arg(format!("0,0,{width},{height}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = crate::own_pictures::quiet(&mut command).spawn().map_err(|e| format!("The program that draws it couldn't be started: {e}"))?;
    // a machine started here the first time plays a quiet start first
    let until = Instant::now() + Duration::from_secs(90);
    let finished = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            _ => break None,
        }
    };
    if finished.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = std::fs::remove_file(&shot);
    if !picture.is_file() {
        return Err("Its backglass couldn't be drawn: the table didn't start in the program that draws it.".into());
    }
    std::fs::rename(&picture, &file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(file)
}

/// Why the pack's place can't be set here, in words, before anything's drawn: VPX's own PinUP
/// add-on off for the table (the classic PinUP Player reads no such place), or nothing of the pack
/// on the backglass window.
fn refused(table: &Path, pack: &Path) -> Option<String> {
    if !crate::table_settings::pup_of(table).0 {
        return Some("VPX’s own PinUP add-on is off for this table — the pack’s switch on this page, or the classic PinUP Player chosen in Settings › Library › Its add-ons — and only VPX’s draws the score display where this places it.".into());
    }
    if !::library::pup_pack::shows_of(&screens_text(pack)).backglass {
        return Some("Its PinUP pack shows nothing on the backglass window as it’s laid out now (its Layout… on this page).".into());
    }
    None
}

/// The table's PinUP pack's backglass as the placing window shows it.
pub fn by_hand(app: &AppHandle, id: &str) -> Result<ByHand, String> {
    let (table, rom, pack) = table_of(app, id)?;
    if let Some(why) = refused(&table, &pack) {
        return Err(why);
    }
    let (width, height) = window_size(&table)?;
    let file = drawn(id, &table, &pack, width, height)?;
    let place = std::fs::read(displays::file_in(&pack)).ok().and_then(|t| displays::backglass_place(&t)).map(|[x, y, w, h]| Place { target: Target::Backglass, x, y, w, h });
    Ok(ByHand {
        file: displays::FILE_NAME.into(),
        pack: pack.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        // addressed as drawn, so a picture drawn again shows
        picture: format!("{}k/{id}/p{width}x{height}?v={}", crate::pictures::base(), crate::media_facts::address_stamp(&file)),
        width: width as u32,
        height: height as u32,
        place,
        shape: dmd::dmd_shape(rom.as_deref()),
        grill: 0,
    })
}

/// A box cut to the DMD's shape about its middle, as VPX's "Detect position" cuts what it finds.
fn to_shape([x, y, w, h]: [i32; 4], shape: f32) -> [i32; 4] {
    if h <= 0 || shape <= 0.0 {
        return [x, y, w, h];
    }
    if w as f32 / h as f32 > shape {
        let cut = (h as f32 * shape) as i32;
        [x + (w - cut) / 2, y, cut, h]
    } else {
        let cut = (w as f32 / shape) as i32;
        [x, y + (h - cut) / 2, w, cut]
    }
}

/// Where the score display fits the pack's backglass: in the box the pack names for it, else where
/// VPX's "Detect position" finds a place in its backglass as drawn; None where neither finds one.
pub fn find_for(app: &AppHandle, id: &str) -> Result<Option<Place>, String> {
    let (table, rom, pack) = table_of(app, id)?;
    let (width, height) = window_size(&table)?;
    let shape = dmd::dmd_shape(rom.as_deref());
    let at = |[x, y, w, h]: [i32; 4]| Place { target: Target::Backglass, x, y, w, h };
    if let Some(b) = ::library::pup_pack::score_box(&screens_text(&pack), width, height) {
        return Ok(Some(at(to_shape(b, shape))));
    }
    let picture = drawn(id, &table, &pack, width, height)?;
    let bytes = std::fs::read(&picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let Some((rgb, pw, ph)) = dmd::pixels(&bytes) else { return Ok(None) };
    // found in the picture's pixels, kept in the window's
    let (sx, sy) = (width as f32 / pw.max(1) as f32, height as f32 / ph.max(1) as f32);
    Ok(dmd::find(&rgb, pw, ph, shape).map(|[x, y, w, h]| at([(x as f32 * sx) as i32, (y as f32 * sy) as i32, (w as f32 * sx) as i32, (h as f32 * sy) as i32])))
}

/// Where the pack's displays file is kept as it came, before the app first changed it.
fn kept_file(pack: &Path) -> Option<PathBuf> {
    let name = pack.file_name()?.to_string_lossy().into_owned();
    Some(crate::library::data_folder()?.join("PinUP displays as they came").join(name).join(displays::FILE_NAME))
}

/// The pack's displays file written: `place` set (None: taken out), the file as it came kept first;
/// a file holding nothing else once it's taken out taken away.
fn write(pack: &Path, place: Option<[i32; 4]>) -> Result<(), String> {
    write_keeping(pack, place, kept_file(pack))
}

/// `write`, the file as it came kept at `keep` where it isn't yet.
fn write_keeping(pack: &Path, place: Option<[i32; 4]>, keep: Option<PathBuf>) -> Result<(), String> {
    let file = displays::file_in(pack);
    let before = std::fs::read(&file).ok();
    if let (Some(b), Some(keep)) = (&before, keep)
        && !keep.exists()
    {
        if let Some(folder) = keep.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        std::fs::write(&keep, b).map_err(|e| format!("{}: {e}", keep.display()))?;
    }
    let after = displays::with_backglass_place(before.as_deref(), place).ok_or_else(|| format!("{} isn't a displays file VPX reads, so it's left as it is.", file.display()))?;
    if place.is_none() && !displays::holds_others(&after) {
        return match std::fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        };
    }
    let part = file.with_extension("pup.new");
    std::fs::write(&part, &after).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))
}

/// A place set by hand written into the table's PinUP pack's displays file, in the backglass
/// window's pixels.
pub fn save(app: &AppHandle, id: &str, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
    let (table, _, pack) = table_of(app, id)?;
    let (width, height) = window_size(&table)?;
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x + w > width || y + h > height {
        return Err("The score display needs a place inside the backglass window.".into());
    }
    write(&pack, Some([x, y, w, h]))
}

/// Whether VPX's own PinUP add-on draws the table's score display over its pack's backglass: the
/// add-on on for the table, and a place for it in the pack's displays file (set here, or come with
/// the pack). It draws it only from a dot display, which a machine that shows its scores on digits
/// has only through VPX's AlphaDMD add-on (`play::run_changes`).
pub fn places_score(table: &Path, pack: &Path) -> bool {
    crate::table_settings::pup_of(table).0 && std::fs::read(displays::file_in(pack)).ok().and_then(|t| displays::backglass_place(&t)).is_some()
}

/// The score display taken off the pack's backglass.
pub fn remove(app: &AppHandle, id: &str) -> Result<(), String> {
    let (_, _, pack) = table_of(app, id)?;
    write(&pack, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_cut_to_the_dmds_shape_about_its_middle() {
        assert_eq!(to_shape([566, 885, 787, 194], 4.0), [571, 885, 776, 194]);
        assert_eq!(to_shape([0, 0, 400, 400], 4.0), [0, 150, 400, 100]);
    }

    #[test]
    fn a_place_written_kept_and_taken_out() {
        let pack = std::env::temp_dir().join(format!("vpi-pup-displays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pack);
        std::fs::create_dir_all(&pack).unwrap();
        let keep = pack.join("kept").join(displays::FILE_NAME);
        write_keeping(&pack, Some([1, 2, 300, 75]), Some(keep.clone())).unwrap();
        let file = displays::file_in(&pack);
        assert_eq!(displays::backglass_place(&std::fs::read(&file).unwrap()), Some([1, 2, 300, 75]));
        // none was there before: none kept
        assert!(!keep.exists());
        // taken out: the one before kept first, then nothing else in it, the file goes
        write_keeping(&pack, None, Some(keep.clone())).unwrap();
        assert!(!file.exists());
        assert_eq!(displays::backglass_place(&std::fs::read(&keep).unwrap()), Some([1, 2, 300, 75]));
        let _ = std::fs::remove_dir_all(&pack);
    }
}
