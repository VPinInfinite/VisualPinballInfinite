//! VPX's own add-ons and the classic programs they stand in for. VPX 10.8.1 carries its own
//! (`plugins`), each switched on in its settings (`[Plugin.<id>]` `Enable`) — off on Windows until
//! set, when tables use the classic program installed for the part, found by the object it gives
//! scripts (`VPinMAME.Controller`, `B2S.Server`, `PinUpPlayer.PinDisplay`, `FlexDMD.FlexDMD`,
//! `WMPlayer.OCX`) in Windows' registry, as VPX's add-ons stand in for those objects. The first time
//! the app plays tables in VPX, each part not yet set gets VPX's own where no classic program is
//! there for it and keeps the classic one where it is (`decide_first`); the user switches them in
//! Settings › Library. The classic DOF runs inside the classic B2S Server, so VPX's own backglass
//! add-on goes with VPX's own DOF. A ROM table's script hands its machine to the backglass's object
//! (`B2S.Server`), which passes it on: VPX's own backglass add-on to VPX's own PinMAME alone — with
//! the classic VPinMAME it runs no machine, and VPX 10.9 stops — and the classic B2S Server to the
//! classic VPinMAME alone; so the machines' and the backglasses' parts go together (`pair`). A
//! classic program stands for its part only where all it answers is installed: VPX's own FlexDMD
//! add-on answers UltraDMD's object as well as FlexDMD's, which the classic FlexDMD registers only
//! where its installer was asked to (`also`); a part set to a classic program not installed
//! (uninstalled since) is mended to VPX's own before a game.
//! AltSound, colour DMDs and the score views go with VPX's own PinMAME, their source. VPX's
//! standalone build never starts Windows' COM, so no classic program runs in it: there every part
//! is VPX's own, and those set to a classic program are remembered (`VPX\classic parts.json`) and
//! set back once a build that runs them plays again. Ours.

use serde::Serialize;
use tauri::State;

use crate::library::Shared;

/// A part of what plays a table: VPX's add-on for it, by its ID, and the classic program it stands
/// in for, by the object that program gives scripts and its name; the other objects VPX's add-on
/// answers that the classic program's install must have registered too, each by its name.
struct Part {
    id: &'static str,
    name: &'static str,
    classic: Option<(&'static str, &'static str)>,
    also: &'static [(&'static str, &'static str)],
}

const PARTS: [Part; 6] = [
    Part { id: "PinMAME", name: "Machines’ ROMs", classic: Some(("VPinMAME.Controller", "VPinMAME")), also: &[] },
    Part { id: "B2S", name: "Backglasses", classic: Some(("B2S.Server", "B2S Server")), also: &[] },
    Part { id: "PUP", name: "PinUP packs", classic: Some(("PinUpPlayer.PinDisplay", "PinUP Player")), also: &[] },
    Part { id: "FlexDMD", name: "FlexDMD and UltraDMD", classic: Some(("FlexDMD.FlexDMD", "FlexDMD")), also: &[("UltraDMD.DMDObject", "UltraDMD")] },
    Part { id: "WMP", name: "Media Player’s music", classic: Some(("WMPlayer.OCX", "Windows Media Player")), also: &[] },
    Part { id: "DOF", name: "Toys (DOF)", classic: Some(("B2S.Server", "DOF through B2S Server")), also: &[] },
];

/// Whether a part's classic program is installed, its own object registered.
fn classic_installed(p: &Part) -> bool {
    p.classic.is_some_and(|c| registered(c.0))
}

/// Whether a part's classic program stands for it: installed, with all it must answer too.
fn classic_whole(p: &Part) -> bool {
    classic_installed(p) && p.also.iter().all(|a| registered(a.0))
}

fn part(id: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.id == id)
}

/// The part of VPX's own that gives a table's script `object` (`PinUpPlayer.PinDisplay`), in words,
/// where one of its add-ons does.
pub fn part_giving(object: &str) -> Option<&'static str> {
    PARTS.iter().find(|p| p.classic.iter().chain(p.also).any(|(o, _)| o.eq_ignore_ascii_case(object))).map(|p| p.name)
}

/// The parts VPX's own add-ons play whose file is gone from VPX's folder (`library::vpx::Gone`),
/// those set off left out: each in words, with its file's name.
pub fn parts_gone(program: &std::path::Path) -> Vec<(&'static str, String)> {
    let entries = vpi_settings::read_all();
    ::library::vpx::addons_gone(program)
        .into_iter()
        .filter(|g| enabled(&entries, &g.id) != Some(false))
        .filter_map(|g| Some((part(&g.id)?.name, g.file.file_name()?.to_string_lossy().into_owned())))
        .collect()
}

/// VPX's add-ons that go with its own PinMAME: what PinMAME's sound and display feed.
// the score views' add-on is `Nixie` in VPX's later builds, `ScoreView` before
const WITH_PINMAME: [&str; 5] = ["AltSound", "Serum", "VNI", "ScoreView", "Nixie"];

/// Whether Windows has an object registered for scripts by this name (its `CLSID` under
/// `HKEY_CLASSES_ROOT`, the view VPX's 64-bit program reads).
#[cfg(windows)]
pub fn registered(prog_id: &str) -> bool {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(hkey: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    }
    const HKEY_CLASSES_ROOT: isize = 0x8000_0000_u32 as i32 as isize;
    const RRF_RT_ANY: u32 = 0xFFFF;
    let key: Vec<u16> = format!(r"{prog_id}\CLSID").encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-ended key; only whether its value is there is asked
    unsafe { RegGetValueW(HKEY_CLASSES_ROOT, key.as_ptr(), std::ptr::null(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0 }
}

#[cfg(not(windows))]
pub fn registered(_prog_id: &str) -> bool {
    false
}

fn enabled(entries: &[(String, String, String)], id: &str) -> Option<bool> {
    vpi_settings::get(entries, &format!("Plugin.{id}"), "Enable").and_then(vpi_settings::vpx_bool)
}

/// One part as Settings › Library shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartView {
    pub id: &'static str,
    pub name: &'static str,
    /// VPX's own on for it.
    pub own: bool,
    /// The classic program for it, where there's one, and whether it's installed.
    pub classic: Option<&'static str>,
    pub classic_installed: bool,
    /// The classic program its own goes with (the machines' and the backglasses', the classic DOF
    /// inside the classic B2S Server), or the other object it must answer (FlexDMD's UltraDMD),
    /// where that one isn't installed: its classic program can't be chosen.
    pub needs: Option<&'static str>,
    /// VPX's standalone build plays the tables: no classic program can be chosen.
    pub standalone: bool,
}

/// Whether the VPX that plays the library's tables is VPX's standalone build, where the classic
/// programs can't run (`library::vpx::Vpx::standalone`).
pub fn standalone_plays(shared: &Shared) -> bool {
    let layout = shared.0.lock().unwrap().layout.clone();
    layout.as_ref().and_then(::library::vpx::to_play).is_some_and(|v| v.has_addons() && v.standalone())
}

/// What a classic program can't do in VPX's standalone build, said where one is asked for there.
pub const NOT_IN_STANDALONE: &str = "VPX's standalone build plays with VPX's own add-ons only: the classic programs run in VPX with its Windows editor (Settings › Library › Get VPX).";

/// One classic program a part plays with now, where VPX's standalone build would put VPX's own in
/// its place: the part's name and the program's.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassicUse {
    pub part: &'static str,
    pub classic: &'static str,
}

/// The classic programs the parts play with now: those set to one, and those not set yet that a
/// build running them would give one (`decide_first`).
pub fn classic_in_use() -> Vec<ClassicUse> {
    let entries = vpi_settings::read_all();
    PARTS
        .iter()
        .filter(|p| match enabled(&entries, p.id) {
            Some(own) => !own && p.classic.is_some(),
            None => classic_whole(p),
        })
        .filter_map(|p| Some(ClassicUse { part: p.name, classic: p.classic?.1 }))
        // the classic DOF runs inside B2S Server: one program, said once
        .filter(|c| c.part != "Toys (DOF)")
        .collect()
}

#[tauri::command]
pub fn addons(shared: State<'_, Shared>) -> Vec<PartView> {
    let standalone = standalone_plays(&shared);
    let entries = vpi_settings::read_all();
    // the classic program of the part by this ID, where it isn't installed
    let missing = |id: &str| part(id).filter(|q| !classic_installed(q)).and_then(|q| q.classic.map(|c| c.1));
    PARTS
        .iter()
        .map(|p| {
            let needs = match p.id {
                "PinMAME" => missing("B2S"),
                "B2S" | "DOF" => missing("PinMAME"),
                _ => p.also.iter().find(|a| !registered(a.0)).map(|a| a.1),
            };
            PartView { id: p.id, name: p.name, own: enabled(&entries, p.id).unwrap_or(false), classic: p.classic.map(|c| c.1), classic_installed: classic_installed(p), needs, standalone }
        })
        .collect()
}

/// A part switched to VPX's own add-on (`own`) or to its classic program: VPX's own PinMAME takes
/// the add-ons that go with it along; the machines' and the backglasses' parts switch together
/// (`pair`); and as the classic DOF runs only inside the classic B2S Server, VPX's own backglass
/// add-on takes VPX's own DOF with it, and the classic DOF the classic B2S Server.
#[tauri::command]
pub fn addon_set(shared: State<'_, Shared>, id: String, own: bool) -> Result<(), String> {
    let part = PARTS.iter().find(|p| p.id == id).ok_or("That isn't one of VPX's add-ons.")?;
    if !own && part.classic.is_some() && standalone_plays(&shared) {
        return Err(NOT_IN_STANDALONE.into());
    }
    let set = |id: &str, on: bool| vpi_settings::Change::set(&format!("Plugin.{id}"), "Enable", i32::from(on));
    let mut changes = vec![set(part.id, own)];
    let pair = match (part.id, own) {
        ("PinMAME" | "B2S", _) => true,
        ("DOF", false) => {
            changes.push(set("B2S", false));
            true
        }
        _ => false,
    };
    if pair {
        changes.retain(|c| c.section != "Plugin.PinMAME" && c.section != "Plugin.B2S");
        changes.extend([set("PinMAME", own), set("B2S", own)]);
        changes.extend(WITH_PINMAME.iter().map(|w| set(w, own)));
        if own {
            changes.push(set("DOF", true));
        }
    }
    vpi_settings::save(&changes)?;
    // the user's own choice, where a build running the classic programs plays, over what was
    // remembered while the standalone build played (in which VPX's own is no choice)
    if !standalone_plays(&shared) {
        forget_classic(&changes.iter().filter_map(|c| c.section.strip_prefix("Plugin.")).collect::<Vec<_>>());
    }
    Ok(())
}

/// The machines' and the backglasses' parts, as they're set (`None` where not yet; `true` VPX's own,
/// `false` the classic program), with whether the classic VPinMAME and the classic B2S Server are
/// installed: what each is to be set to, `None` where it's left as it is. The classic pair stands
/// only where both classic programs are installed, VPX's own pair always: never set, the classic
/// pair where it stands, else VPX's own; one set, the other taken along where that pair stands, else
/// VPX's own pair. VPX's own backglass add-on beside the classic VPinMAME, where no ROM table's
/// machine runs, mended to the classic pair where it stands, else VPX's own. VPX's own PinMAME beside
/// the classic B2S Server, which takes its machine to the classic VPinMAME, left as set where the
/// classic VPinMAME is installed, else VPX's own pair.
fn pair(pinmame: Option<bool>, b2s: Option<bool>, vpinmame: bool, b2s_server: bool) -> (Option<bool>, Option<bool>) {
    let classic = vpinmame && b2s_server;
    let (machines, backglasses) = match (pinmame, b2s) {
        (None, None) => (!classic, !classic),
        (Some(own), None) | (None, Some(own)) => {
            let own = own || !classic;
            (own, own)
        }
        (Some(false), Some(true)) | (Some(false), Some(false)) => (!classic, !classic),
        (Some(true), Some(false)) if vpinmame => (true, false),
        (Some(true), _) => (true, true),
    };
    (pinmame.is_none_or(|v| v != machines).then_some(machines), b2s.is_none_or(|v| v != backglasses).then_some(backglasses))
}

/// Before each game in VPX's builds with add-ons: each part whose add-on isn't set yet gets VPX's
/// own where no classic program stands for it, and keeps the classic one where one does; the
/// machines' and the backglasses' parts together (`pair`), the add-ons that go with VPX's own
/// PinMAME with it. Only what isn't set is written, and what can't play mended to VPX's own: VPX's
/// own backglass add-on beside the classic VPinMAME, a classic pair with a program not installed,
/// a classic program that can't stand for its part (not installed, or not all of it). In VPX's
/// standalone build (`standalone`) no classic program stands, so each part is VPX's own: those set
/// to a classic program are remembered first (`remember_classic`), and set back to it once a build
/// that runs them plays again (`classic_back`), where it still stands.
pub fn decide_first(standalone: bool) -> Result<(), String> {
    if standalone {
        remember_classic()?;
    } else {
        classic_back()?;
    }
    let entries = vpi_settings::read_all();
    let mut changes: Vec<vpi_settings::Change> = Vec::new();
    let set = |id: &str, on: bool| vpi_settings::Change::set(&format!("Plugin.{id}"), "Enable", i32::from(on));
    // a classic program stands for its part: never in VPX's standalone build
    let stands = |prog_id: &str| !standalone && registered(prog_id);
    let (pinmame, b2s) = pair(enabled(&entries, "PinMAME"), enabled(&entries, "B2S"), stands("VPinMAME.Controller"), stands("B2S.Server"));
    if let Some(own) = pinmame {
        changes.push(set("PinMAME", own));
        // set before only where its own wasn't: VPX's own PinMAME mended in takes them all along
        let mended = enabled(&entries, "PinMAME").is_some();
        changes.extend(WITH_PINMAME.iter().filter(|w| mended || enabled(&entries, w).is_none()).map(|w| set(w, own)));
    }
    if let Some(own) = b2s {
        changes.push(set("B2S", own));
        // the backglass's part mended takes the toys' along: the classic DOF runs inside the
        // classic B2S Server, VPX's own backglass add-on with VPX's own DOF
        if enabled(&entries, "B2S").is_some() {
            changes.push(set("DOF", own));
        }
    }
    let b2s_own = b2s.or(enabled(&entries, "B2S")) == Some(true);
    for p in &PARTS {
        if p.id == "PinMAME" || p.id == "B2S" || changes.iter().any(|c| c.section == format!("Plugin.{}", p.id)) {
            continue;
        }
        let whole = !standalone && classic_whole(p);
        match enabled(&entries, p.id) {
            // a classic program chosen that can't stand for its part (not installed, or not all of
            // it): VPX's own
            Some(false) if !whole => changes.push(set(p.id, true)),
            // the classic DOF beside VPX's own backglass add-on runs nowhere: VPX's own
            Some(false) if p.id == "DOF" && b2s_own => changes.push(set(p.id, true)),
            Some(_) => {}
            // the classic DOF only runs inside the classic B2S Server: with VPX's own backglass
            // add-on (decided just before, or already), VPX's own DOF
            None => changes.push(set(p.id, !whole || (p.id == "DOF" && b2s_own))),
        }
    }
    if changes.is_empty() { Ok(()) } else { vpi_settings::save(&changes) }
}

/// Where the parts set to a classic program are remembered while VPX's standalone build plays.
fn classic_kept_file() -> Option<std::path::PathBuf> {
    Some(crate::library::data_folder()?.join("VPX").join("classic parts.json"))
}

/// The parts set to a classic program now, added to those remembered: as VPX's standalone build
/// plays, `decide_first` sets them to VPX's own.
fn remember_classic() -> Result<(), String> {
    let entries = vpi_settings::read_all();
    let Some(file) = classic_kept_file() else { return Ok(()) };
    let mut kept: Vec<String> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let before = kept.len();
    for p in PARTS.iter().filter(|p| p.classic.is_some() && enabled(&entries, p.id) == Some(false)) {
        if !kept.iter().any(|k| k == p.id) {
            kept.push(p.id.to_string());
        }
    }
    if kept.len() == before {
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, serde_json::to_vec_pretty(&kept).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", file.display()))
}

/// The parts remembered as set to a classic program before VPX's standalone build played, set
/// back to it — each still VPX's own, its classic program still standing for it, the machines' and
/// the backglasses' together as they go (`pair`) — once a build that runs them plays again.
fn classic_back() -> Result<(), String> {
    let Some(file) = classic_kept_file().filter(|f| f.is_file()) else { return Ok(()) };
    let kept: Vec<String> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let entries = vpi_settings::read_all();
    let set = |id: &str, on: bool| vpi_settings::Change::set(&format!("Plugin.{id}"), "Enable", i32::from(on));
    let mut changes = Vec::new();
    let back = |id: &str| kept.iter().any(|k| k == id) && enabled(&entries, id) == Some(true) && part(id).is_some_and(classic_whole);
    // the machines' and the backglasses' parts as a pair, as the classic pair stands; the classic
    // B2S Server alone where VPX's own PinMAME played beside it before, which `pair` keeps where the
    // classic VPinMAME is installed
    let machines_back = back("PinMAME");
    if back("B2S") && (machines_back || (enabled(&entries, "PinMAME") == Some(true) && registered("VPinMAME.Controller"))) {
        changes.push(set("B2S", false));
        if machines_back {
            changes.push(set("PinMAME", false));
            changes.extend(WITH_PINMAME.iter().map(|w| set(w, false)));
        }
    }
    for p in PARTS.iter().filter(|p| p.id != "PinMAME" && p.id != "B2S") {
        // the classic DOF runs inside the classic B2S Server alone
        if back(p.id) && (p.id != "DOF" || changes.iter().any(|c| c.section == "Plugin.B2S")) {
            changes.push(set(p.id, false));
        }
    }
    if !changes.is_empty() {
        vpi_settings::save(&changes)?;
    }
    // remembered no longer; a file that can't go is set back again next time, which changes nothing
    // already set back
    if let Err(e) = std::fs::remove_file(&file) {
        eprintln!("{}: {e}", file.display());
    }
    Ok(())
}

/// Parts the user has set themselves, forgotten from those remembered while VPX's standalone build
/// played, so a build that runs the classic programs doesn't set them back over the user's choice.
fn forget_classic(ids: &[&str]) {
    let Some(file) = classic_kept_file().filter(|f| f.is_file()) else { return };
    let kept: Vec<String> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let left: Vec<&String> = kept.iter().filter(|k| !ids.contains(&k.as_str())).collect();
    if left.len() == kept.len() {
        return;
    }
    let done = if left.is_empty() { std::fs::remove_file(&file) } else { serde_json::to_vec_pretty(&left).map_err(std::io::Error::other).and_then(|b| std::fs::write(&file, b)) };
    if let Err(e) = done {
        eprintln!("{}: {e}", file.display());
    }
}

/// The folders VPX's own add-ons look in when nothing is beside a table, set where VPX's settings
/// leave them empty: VPX's PinMAME add-on finds a machine's ROMs, memory and maps beside the table
/// (`pinmame\roms`), else only in the folder its setting names — with none, a table kept beside
/// others can't start its machine at all; its Serum, VNI and AltSound add-ons look beside the table,
/// then only where their own setting says — not in PinMAME's folder, where colourings (`altcolor`)
/// and AltSound packs (`altsound`) are kept for the classic VPinMAME — and its PinUP add-on in the
/// folder holding `PUPVideos` its setting names. What isn't there isn't written.
pub fn set_folders(layout: &::library::plan::Layout) -> Result<(), String> {
    let entries = vpi_settings::read_all();
    let empty = |section: &str, name: &str| vpi_settings::get(&entries, section, name).is_none_or(|v| v.trim().is_empty());
    let mut changes = Vec::new();
    if empty("Plugin.PinMAME", "PinMAMEPath") {
        // the app's own settings named it before VPX's kept the app's library (first setup wrote it
        // there), else the library's PinMAME folder
        let before = vpi_settings::settings_path()
            .and_then(|p| std::fs::read(p).ok())
            .map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b)))
            .and_then(|own| vpi_settings::get(&own, "Plugin.PinMAME", "PinMAMEPath").map(|v| std::path::PathBuf::from(vpi_settings::vpx_trim(v))));
        if let Some(dir) = before.into_iter().chain([layout.vpinmame.clone()]).find(|d| d.join("roms").is_dir()) {
            changes.push(vpi_settings::Change::set("Plugin.PinMAME", "PinMAMEPath", dir.display().to_string()));
        }
    }
    for (section, name, folder) in [("Plugin.Serum", "SerumPath", "altcolor"), ("Plugin.VNI", "VniPath", "altcolor"), ("Plugin.AltSound", "Folder", "altsound")] {
        let dir = layout.vpinmame.join(folder);
        if dir.is_dir() && empty(section, name) {
            changes.push(vpi_settings::Change::set(section, name, dir.display().to_string()));
        }
    }
    if layout.pup_videos.is_dir()
        && let Some(pinup) = layout.pup_videos.parent()
        && empty("Plugin.PUP", "PUPFolder")
    {
        changes.push(vpi_settings::Change::set("Plugin.PUP", "PUPFolder", pinup.display().to_string()));
    }
    // VPMU's add-on, where VPX's settings turn it on, reads its sets from PinMAME's folder, which its
    // own setting names: PinMAME's add-on's, else the library's
    if ::library::vpmu::enabled(&entries) && empty(::library::vpmu::SECTION, "PinMAMEPath") {
        let named = vpi_settings::get(&entries, "Plugin.PinMAME", "PinMAMEPath").map(|v| std::path::PathBuf::from(vpi_settings::vpx_trim(v)));
        if let Some(dir) = named.into_iter().chain([layout.vpinmame.clone()]).find(|d| d.join("roms").is_dir()) {
            changes.push(vpi_settings::Change::set(::library::vpmu::SECTION, "PinMAMEPath", dir.display().to_string()));
        }
    }
    if changes.is_empty() { Ok(()) } else { vpi_settings::save(&changes) }
}

#[cfg(test)]
mod tests {
    use super::pair;

    #[test]
    fn an_object_never_registered_isnt_found() {
        assert!(!super::registered("VisualPinballInfinite.NoSuchObject"));
    }

    #[test]
    fn the_machines_and_the_backglasses_parts_go_together() {
        // (VPinMAME installed, B2S Server installed) after each part as set
        // never set: the classic pair only where both classic programs are installed
        assert_eq!(pair(None, None, true, true), (Some(false), Some(false)));
        assert_eq!(pair(None, None, true, false), (Some(true), Some(true)));
        assert_eq!(pair(None, None, false, true), (Some(true), Some(true)));
        assert_eq!(pair(None, None, false, false), (Some(true), Some(true)));
        // one set: the other taken along where that pair stands, else VPX's own pair
        assert_eq!(pair(Some(false), None, true, true), (None, Some(false)));
        assert_eq!(pair(None, Some(true), true, true), (Some(true), None));
        assert_eq!(pair(Some(false), None, true, false), (Some(true), Some(true)));
        assert_eq!(pair(None, Some(false), false, true), (Some(true), Some(true)));
        // VPX's own backglass beside the classic VPinMAME mended: the classic pair where it
        // stands, else VPX's own
        assert_eq!(pair(Some(false), Some(true), true, true), (None, Some(false)));
        assert_eq!(pair(Some(false), Some(true), true, false), (Some(true), None));
        // VPX's own PinMAME beside the classic B2S Server: left as set where the classic VPinMAME
        // takes its machines, else VPX's own pair
        assert_eq!(pair(Some(true), Some(false), true, true), (None, None));
        assert_eq!(pair(Some(true), Some(false), false, true), (None, Some(true)));
        // the classic pair with a program uninstalled since: VPX's own pair
        assert_eq!(pair(Some(false), Some(false), true, true), (None, None));
        assert_eq!(pair(Some(false), Some(false), false, true), (Some(true), Some(true)));
        // VPX's own pair: left as set
        assert_eq!(pair(Some(true), Some(true), false, false), (None, None));
    }
}
