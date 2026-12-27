//! PLAY: a table played in VPX — the library's, 10.8.1 or, where Settings › Library chooses it,
//! 10.8.0 beside it (`library::vpx::to_play`) — as a front end starts it (`-Play <table>`), which
//! quits when the game ends; never in our player, which the app keeps as a tool. VPX 10.8.0 takes
//! no add-ons, so a game there is counted for achievements once it's over, from what it left; its
//! own settings file is the one a game's changes are made on, the game controller 10.8.1's settings
//! map among them where its own map none. VPX's own settings play it, but where a screen preset is chosen (the table's
//! own, `[VPI]` `ScreenPreset`, or cabinet mode's) or its score display is recorded for colouring:
//! then a copy of VPX's settings with those over them, for that game alone (`-Ini`) — what VPX
//! itself changes in it during the game kept in its own after (`keep_vpx_changes`) — and a
//! recording made by VPX's DMDUtil add-on in a folder of its own, VPX started there. A PinUP pack's
//! layout tried is put in the pack's own place for the game (`pup_packs::put_in_place`). A ROM
//! machine VPX's PinMAME has no memory of yet starts first unseen (`vpx_test::first_start`), so it
//! restores its factory settings then, not in the game; VPX is started, and waited for, on a thread
//! of its own. Once VPX has quit: the pack's own files put back, the game's scores read from its machine's memory where
//! VPX's PinMAME keeps it (or, for a table whose script keeps its own, a new best score), a
//! recording collected. A table's achievements are followed while it plays by our add-on in VPX
//! (`library::vpx_addon`, `engine/vpx-addon`), which hears the game from VPX's own PinMAME and B2S
//! add-ons and says how it went; where it heard nothing (the classic add-ons play the table), they're
//! counted from what the game left once VPX has quit (`achievements::count_after`).
//! The app is minimised once VPX's window shows (so the screen never stands empty between them) —
//! but for cabinet mode, which stays behind it — and back, its page focused, when the game ends.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use vpi_settings::Change;

use crate::achievements::Asked;
use crate::library::{self, Shared};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Ended {
    id: String,
    name: String,
    /// VPX's exit code; None when it was stopped.
    code: Option<i32>,
    /// VPX's log, where it keeps one.
    log: Option<PathBuf>,
    /// The achievements the game earned, by name.
    earned: Vec<String>,
    /// Why VPX didn't play it, where it didn't start.
    problem: Option<String>,
    /// What VPX's log says of the game that the player can do something about.
    notes: Vec<crate::game_notes::GameNote>,
}

/// How a table's played.
enum Run {
    /// PLAY, as it stands or softcore.
    Play(Asked),
    /// PLAY in VR, this game alone: VPX's VR on in the copy of its settings made for it.
    Vr,
    /// A PinUP pack's layout tried: the file listing its files (`pup_packs::trying`).
    TryLayout(PathBuf),
    /// Its score display recorded for colouring, into this file.
    Record(PathBuf),
    /// An achievement pack being made, tried: the file naming it.
    TryPack(PathBuf),
}

/// PLAY: `asked`, as it stands, Play Hardcore — what makes it softcore set aside for the game
/// (`hardcore`) — or Play Softcore, its achievements kept as softcore whatever it plays as. In VR,
/// the table's VR build in its place (`vr_build_for`); `own_tab`, a table file picked on its own
/// tab of its table's page.
pub fn play(app: &AppHandle, id: &str, preset: Option<&str>, stay: bool, asked: Asked, own_tab: bool) -> Result<(), String> {
    let run = Run::Play(asked);
    let vr = vr_build_for(app, id, &run, own_tab);
    start(app, vr.as_deref().unwrap_or(id), preset, stay, run)
}

/// The table played to try a layout of its PinUP pack, written down in `trying`: not counted as a
/// play.
pub fn try_layout(app: &AppHandle, id: &str, trying: PathBuf) -> Result<(), String> {
    start(app, id, None, false, Run::TryLayout(trying))
}

/// PLAY in a VR headset, this game alone, whatever Settings › VR says: VPX's BGFX program, 10.8.1
/// or newer, with its VR on in the game's copy of its settings.
pub fn play_vr(app: &AppHandle, id: &str, stay: bool, own_tab: bool) -> Result<(), String> {
    let vr = vr_build_for(app, id, &Run::Vr, own_tab);
    start(app, vr.as_deref().unwrap_or(id), None, stay, Run::Vr)
}

/// The table played with its score display's frames recorded for colouring it, into `dump`:
/// counted as a play.
pub fn play_recording(app: &AppHandle, id: &str, dump: PathBuf) -> Result<(), String> {
    start(app, id, None, false, Run::Record(dump))
}

/// The table played to try an achievement pack being made, the file naming it in `asked` in place
/// of its own packs': not counted as a play.
pub fn try_achievements(app: &AppHandle, id: &str, asked: PathBuf) -> Result<(), String> {
    start(app, id, None, false, Run::TryPack(asked))
}

/// The library's VPX to play a table in, as Settings › Library chooses (`vpx::to_play`): 10.8.0
/// or newer.
fn vpx_to_play(layout: Option<&::library::plan::Layout>) -> Result<::library::vpx::Vpx, String> {
    match layout.and_then(::library::vpx::to_play) {
        Some(v) if v.plays() => Ok(v),
        Some(v) => Err(format!(
            "Tables play in VPX 10.8.0 or newer, and the VPX found for this library is {}.{}.{} ({}). Settings › Library gets VPX {}.",
            v.version[0],
            v.version[1],
            v.version[2],
            v.program.parent().map(|d| d.display().to_string()).unwrap_or_default(),
            ::library::vpx::MADE_FOR_LINE
        )),
        None => Err(format!("VPX wasn't found for this library. Settings › Library says where it is, or gets VPX {}.", ::library::vpx::MADE_FOR_LINE)),
    }
}

/// The library's VPX for what needs 10.8.1 whichever plays — its quiet capture mode, its DMDUtil
/// add-on's recording: the one whose settings the app keeps (`library::vpx::settings_vpx`), the one
/// that plays where it's 10.8.1 or newer, else the newest that is.
fn vpx_with_addons(layout: Option<&::library::plan::Layout>, for_what: &str) -> Result<::library::vpx::Vpx, String> {
    layout.and_then(::library::vpx::settings_vpx).ok_or_else(|| format!("{for_what} needs VPX 10.8.1 or newer, and none was found for this library: Settings › Library gets one."))
}

/// Whether the process `pid` shows a window yet: a visible top-level window of its own.
#[cfg(windows)]
fn shows_window(pid: u32) -> bool {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, data: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
    }
    unsafe extern "system" fn each(hwnd: *mut c_void, data: isize) -> i32 {
        // SAFETY: `data` is the `(pid, found)` pair below, alive through EnumWindows
        let seek = unsafe { &mut *(data as *mut (u32, bool)) };
        let mut pid = 0;
        // SAFETY: a window Windows handed over
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == seek.0 && unsafe { IsWindowVisible(hwnd) } != 0 {
            seek.1 = true;
            return 0;
        }
        1
    }
    let mut seek = (pid, false);
    // SAFETY: the callback reads only the pair, which outlives the call
    unsafe { EnumWindows(each, &mut seek as *mut (u32, bool) as isize) };
    seek.1
}

#[cfg(not(windows))]
fn shows_window(_pid: u32) -> bool {
    true
}

/// Our add-on put in VPX's add-ons, or brought up to date, and switched on: whether it's there.
/// VPX 10.8.0 takes no add-ons.
fn addon_ready(vpx: &::library::vpx::Vpx) -> bool {
    if !vpx.has_addons() {
        return false;
    }
    if let Err(e) = ::library::vpx_addon::put_in_for(vpx, ::library::vpx::prefs_override().as_deref()) {
        eprintln!("{e}");
        return false;
    }
    let entries = vpi_settings::read_all();
    let section = format!("Plugin.{}", ::library::vpx_addon::ID);
    if !vpi_settings::get(&entries, &section, "Enable").and_then(vpi_settings::vpx_bool).unwrap_or(false)
        && let Err(e) = vpi_settings::save(&[Change::set(&section, "Enable", 1)])
    {
        eprintln!("the add-on couldn't be switched on: {e}");
        return false;
    }
    true
}

/// The keys a screenshot can be taken with while VPX plays, as `[VPI]` `ScreenshotKey` names them:
/// those VPX 10.8.1 leaves free, by Windows' key codes. F9 unless set.
pub const SCREENSHOT_KEYS: [(&str, u32); 8] = [("F1", 0x70), ("F2", 0x71), ("F4", 0x73), ("F5", 0x74), ("F6", 0x75), ("F7", 0x76), ("F8", 0x77), ("F9", 0x78)];

/// The key screenshots are taken with, as Windows codes it; None where they're off.
pub(crate) fn screenshot_key() -> Option<u32> {
    let entries = vpi_settings::read_all();
    match vpi_settings::get(&entries, "VPI", "ScreenshotKey").map(str::trim) {
        Some(k) if k.eq_ignore_ascii_case("off") => None,
        Some(k) => SCREENSHOT_KEYS.iter().find(|(name, _)| name.eq_ignore_ascii_case(k)).map(|(_, code)| *code).or(Some(0x78)),
        None => Some(0x78),
    }
}

/// Whether a screenshot is taken when a game here makes the machine's high scores: the table's own
/// settings (`<table>.ini`), else the main ones (`[VPI]` `ScreenshotAtHighScore`).
fn screenshot_at_high_score(table: &Path) -> bool {
    let own = std::fs::read(table.with_extension("ini")).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
    vpi_settings::get(&own, "VPI", "ScreenshotAtHighScore")
        .or(vpi_settings::get(&vpi_settings::read_all(), "VPI", "ScreenshotAtHighScore"))
        .and_then(vpi_settings::vpx_bool)
        .unwrap_or(false)
}

/// A ROM machine's memory map put where VPX's PinMAME add-on reads it: it shares a machine's game
/// state and high scores with our add-on only where it finds one. A VPX whose PinMAME add-on carries
/// the community's maps (from build 6625) reads its own where no `memmaps` folder is beside the
/// table or in PinMAME's folder: for a ROM its maps know, none of ours is put in, and a folder
/// holding only ours, put in for a VPX that carried none, goes to the Recycle Bin, as it would hide
/// VPX's own maps from every other machine.
fn put_memory_map(table: &Path, rom: &str, vpx: &::library::vpx::Vpx) {
    use ::library::vpx_addon::{maps_know, memory_maps_folder, only_ours, own_maps};
    let entries = vpi_settings::read_all();
    let pinmame = vpi_settings::get(&entries, "Plugin.PinMAME", "PinMAMEPath");
    if let Some(own) = own_maps(vpx)
        && maps_know(&own, rom)
    {
        if let Some(folder) = memory_maps_folder(table, pinmame).filter(|f| f.is_dir() && only_ours(f))
            && let Err(e) = ::library::install::to_recycle_bin(&folder)
        {
            eprintln!("our memory maps couldn't be taken out: {e}");
        }
        if memory_maps_folder(table, pinmame).is_none_or(|f| !f.is_dir()) {
            return;
        }
    }
    if let Err(e) = ::library::vpx_addon::put_memory_map(table, rom, pinmame) {
        eprintln!("the machine's memory map couldn't be put in: {e}");
    }
}

/// A table's achievements followed while VPX plays it, as far as VPX's own add-ons share its game
/// (our add-on in place, `addon_ready`, and the machine's memory map, `put_memory_map`): the file
/// handed to the game (`asked`) told where the add-on says how it went — that file, beside it,
/// returned.
fn follow_while_playing(asked: &Path, table: &Path) -> Option<PathBuf> {
    let result = asked.with_file_name("played.json");
    let _ = std::fs::remove_file(&result);
    let entries = vpi_settings::read_all();
    let mut v: serde_json::Value = std::fs::read(asked).ok().and_then(|b| serde_json::from_slice(&b).ok())?;
    v["result"] = serde_json::Value::String(result.display().to_string());
    // the sound each one earned plays, as Settings › Sound has it
    let on = vpi_settings::get(&entries, "VPI", "AchievementSound").and_then(vpi_settings::vpx_bool).unwrap_or(true);
    let gain = vpi_settings::get(&entries, "VPI", "AchievementGain").and_then(vpi_settings::vpx_float).filter(|g| (0.0..=2.0).contains(g)).unwrap_or(1.0);
    v["sound"] = serde_json::json!({ "on": on, "gain": gain });
    v["popup"] = popup_asked(table, &entries);
    std::fs::write(asked, serde_json::to_vec_pretty(&v).ok()?).ok()?;
    Some(result)
}

/// The settings files a hardcore game plays with, put in the file handed to the add-on
/// (`hardcoreFiles`), for it to watch for what makes a game softcore being changed during it.
fn note_hardcore_files(asked: &Path, files: Vec<PathBuf>) {
    let Some(mut v) = std::fs::read(asked).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    v["hardcoreFiles"] = serde_json::Value::Array(files.iter().map(|f| serde_json::Value::String(f.display().to_string())).collect());
    if let Ok(bytes) = serde_json::to_vec_pretty(&v) {
        let _ = std::fs::write(asked, bytes);
    }
}

/// The card each achievement earned shows, as Settings › Screens has it: where and how big, and
/// VPX's priorities for that window's renderers, by which the add-on draws the window's own
/// picture under a card as VPX would.
fn popup_asked(table: &Path, main: &[(String, String, String)]) -> serde_json::Value {
    let (on, size) = crate::screens::popup_of(main);
    let Some(section) = popup_section(&on) else { return serde_json::json!({ "on": on, "size": size }) };
    let priorities: serde_json::Map<String, serde_json::Value> = renderer_priorities(table, main, section).into_iter().map(|(id, p)| (id, p.into())).collect();
    serde_json::json!({ "on": on, "size": size, "priorities": priorities })
}

/// The section of VPX's settings for the window the popup shows in; none for the playfield.
fn popup_section(on: &str) -> Option<&'static str> {
    match on {
        "backglass" => Some("Backglass"),
        "scoreview" => Some("ScoreView"),
        _ => None,
    }
}

/// VPX's priorities for a window's renderers, by their ids (`Priority.<id>` in the window's
/// section), as VPX reads them: the main settings', the table's own over them.
fn renderer_priorities(table: &Path, main: &[(String, String, String)], section: &str) -> Vec<(String, i64)> {
    let own = std::fs::read(table.with_extension("ini")).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let mut out: Vec<(String, i64)> = Vec::new();
    for entries in [main, &own[..]] {
        for (s, k, v) in entries {
            let (Some(id), true) = (k.strip_prefix("Priority."), s.eq_ignore_ascii_case(section)) else { continue };
            let Ok(p) = v.trim().parse::<i64>() else { continue };
            out.retain(|(i, _)| i != id);
            out.push((id.to_string(), p));
        }
    }
    out
}

/// What the add-on said of a game it followed, once VPX has quit: what was earned, by name; None
/// where it heard nothing of the game (or didn't run).
fn followed(result: Option<&Path>) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(result?).ok()?).ok()?;
    if v.get("followed").and_then(serde_json::Value::as_bool) != Some(true) {
        return None;
    }
    Some(v.get("earned").and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(|e| e.as_str().map(str::to_string)).collect())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// What VPX's settings are to be changed by for one game: the screens a preset gives — cabinet
/// mode's, else the one the table's own settings choose — and, recording for colouring, VPX's
/// DMDUtil add-on writing the display's frames down (its displays left unlooked for, where it
/// isn't on already). Presets hold VPX 10.8.1's windows, which 10.8.0 has none of: for 10.8.0, the
/// game controller 10.8.1's settings map, where its own settings map none
/// (`library::controller_1080`), the menu's key and button left to the app's own menu where it's
/// asked for (`app_menu`). Played in VR (`vr`, or VPX's switch always on): VPX's VR switched on for
/// the game, its sharpening off (it draws a line in the headset); and wherever VPX may play it in
/// VR, the headset's resolution kept for the VR program it plays with (`vr::res_factor_change`).
fn run_changes(vpx: &::library::vpx::Vpx, table: &Path, pup_pack: Option<&Path>, preset: Option<&str>, recording: Option<&Path>, app_menu: bool, vr: bool, vr_room: bool, vpmu: bool) -> Vec<Change> {
    let main = vpi_settings::read_all();
    let mut changes = Vec::new();
    if !vpx.has_addons() {
        // 10.8.0: the controller, and what the settings pages set in 10.8.1's settings that 10.8.0
        // reads the same way: the sound outputs and volumes, the ball trail, the supersampling
        let own = vpi_settings::parse_ini(&::library::vpx::settings_text(vpx));
        let mut changes = ::library::controller_1080::changes(&main, &own);
        if app_menu {
            changes.extend(::library::controller_1080::menu_key_changes(&main, &own));
        }
        // the outputs numbered as VPX's own process lists them: Windows keeps an output of its own
        // for its program (`sound::route_older`), which DirectSound lists second there
        changes.extend(::library::settings_1080::changes(&main, &own, &crate::sound::direct_sound_outputs_for(&vpx.program), crate::sound::default_output().as_deref()));
        // its log written, as VPX's newer builds always write theirs (`vpinball.log` in its folder):
        // what the notes after a game read, and what a problem report takes
        if vpi_settings::get(&own, "Editor", "EnableLog").map(str::trim) != Some("1") {
            changes.push(Change::set("Editor", "EnableLog", "1"));
        }
        return changes;
    }
    let preset_text = match preset.filter(|p| !p.trim().is_empty()) {
        Some(name) => vpi_settings::preset_path(name).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()),
        None => {
            let own = std::fs::read(table.with_extension("ini")).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
            vpi_settings::preset_named(&own, &main).map(|(_, text)| text)
        }
    };
    if let Some(text) = preset_text {
        changes.extend(vpi_settings::parse_ini(&text).into_iter().filter(|(s, _, _)| !vpi_settings::own_section(s)).map(|(s, k, v)| Change::set(&s, &k, v)));
    }
    // the achievement popup's renderer asked first in its window: it is with no priorities set,
    // as the add-on puts it first; where another renderer's is set, ours is set above it
    let (popup_on, _) = crate::screens::popup_of(&main);
    if let Some(section) = popup_section(&popup_on)
        && renderer_priorities(table, &main, section).iter().any(|(id, p)| *p > 0 && id != ::library::vpx_addon::ID)
    {
        changes.push(Change::set(section, &format!("Priority.{}", ::library::vpx_addon::ID), 100));
    }
    // the classic programs' sound given the backglass's output as VPX's program's own
    // (`sound::route_older`): the table's sounds, left on Windows' default, named as it, so they
    // stay there rather than follow
    if classic_sound(vpx, &main)
        && vpi_settings::get(&main, "Player", "SoundDeviceBG").is_some_and(|v| !v.trim().is_empty())
        && vpi_settings::get(&main, "Player", "SoundDevice").is_none_or(|v| v.trim().is_empty())
        && let Some(name) = crate::sound::default_output()
    {
        changes.push(Change::set("Player", "SoundDevice", name));
    }
    // played in VR: VPX's own switch, Enabled, for this game; on where a headset answers, a copy
    // kept for the game all the same, for VR to be switched off in it where none answers as the game
    // starts (the game's thread asks first), so a game on the screens has the app's pause menu
    if vr {
        changes.push(Change::set("PlayerVR", "AskToTurnOn", 0));
    } else if vr_autodetect(vpx, &main) {
        changes.push(Change::set("PlayerVR", "AskToTurnOn", 1));
    }
    // a game VPX may play in a headset: the resolution kept for the VR program it plays with, so
    // one chosen for another program, which recommends its own size, isn't carried over
    if (vr || vr_may_start(vpx, &main))
        && let Some(change) = crate::vr::res_factor_change(vpx, &main)
    {
        changes.push(change);
    }
    // and the lighter picture kept for that VR program, where it's on: the screens keep VPX's own
    if vr || vr_may_start(vpx, &main) {
        changes.extend(crate::vr::lighter_changes(&main));
    }
    // a table with a VR room of its own, made for VR or for both, mostly has its own backglass in it:
    // VPX's added one left out for its game, as for the screens it changes nothing. A room with none
    // of its own, made for VPX to draw the backglass there itself (as 10.8.0 did in every VR game),
    // keeps VPX's where it's on (`library::table::room_backglass`; a table whose parts can't be read
    // counted as one with its own)
    if (vr || vr_may_start(vpx, &main))
        && vr_room
        && vpi_settings::get(&main, "PlayerVR", "AddBackglass").and_then(vpi_settings::vpx_bool) == Some(true)
        && ::library::table::room_backglass(table).unwrap_or(true)
    {
        changes.push(Change::set("PlayerVR", "AddBackglass", 0));
    }
    // VPX's sharpening draws a line in the headset: off for a game in VR, the screens keeping theirs
    let always_vr = vpi_settings::get(&main, "PlayerVR", "AskToTurnOn").and_then(vpi_settings::vpx_int) == Some(0);
    if (vr || always_vr) && vpx.has_addons() && vpi_settings::get(&main, "Player", "Sharpen").and_then(vpi_settings::vpx_int).is_some_and(|n| n != 0) {
        changes.push(Change::set("Player", "Sharpen", 0));
    }
    // VPX's DOF add-on with no configuration of toys where it reads one fires none, and its search
    // for a cabinet's boards, which VPX waits on each time a game is told to it, can hold VPX up and
    // stop it on some PCs: left out of the game, the user's own settings as they are
    if vpi_settings::get(&main, "Plugin.DOF", "Enable").and_then(vpi_settings::vpx_bool) == Some(true) && !crate::dof_config::vpx_finds_one(&main, vpi_settings::vpx_prefs_folder_for(vpx.version), table, vpx.program.parent(), vpx.version) {
        changes.push(Change::set("Plugin.DOF", "Enable", 0));
    }
    // a table whose machine runs in VPMU: its add-on on for the game where VPX's settings have it off
    if vpmu && !::library::vpmu::enabled(&main) {
        changes.push(Change::set(::library::vpmu::SECTION, "Enable", 1));
    }
    // the table's PinUP pack placing its score display over the pack's backglass, which VPX's PinUP
    // add-on draws only from a dot display: a machine that shows its scores on digits given one by
    // VPX's AlphaDMD add-on, which draws the digits as dots; a machine with a dot display of its own
    // unchanged, as AlphaDMD makes one only from digits
    if let Some(pack) = pup_pack
        && vpi_settings::get(&main, "Plugin.AlphaDMD", "Enable").and_then(vpi_settings::vpx_bool) != Some(true)
        && crate::pup_displays::places_score(table, pack)
    {
        changes.push(Change::set("Plugin.AlphaDMD", "Enable", 1));
    }
    if let Some(folder) = recording {
        let on = vpi_settings::get(&main, "Plugin.DMDUtil", "Enable").and_then(vpi_settings::vpx_bool).unwrap_or(false);
        changes.push(Change::set("Plugin.DMDUtil", "Enable", 1));
        changes.push(Change::set("Plugin.DMDUtil", "DumpDMDTxt", 1));
        // written where VPX starts in the builds before `DUMPS_EVERY_DISPLAY_FROM`, in the folder
        // this names since: the same one
        changes.push(Change::set("Plugin.DMDUtil", "DumpPath", folder.display().to_string()));
        if !on {
            changes.push(Change::set("Plugin.DMDUtil", "FindDisplays", 0));
        }
    }
    changes
}

/// Whether a game's machine, PinUP pack or Media Player's music play through the classic programs —
/// VPinMAME, PinUP's own, Windows Media Player — which play on Windows' default output, not VPX's:
/// always in VPX 10.8.0, which takes no add-on; in a newer VPX, where its own add-on for any of
/// them isn't on (off on Windows until set).
fn classic_sound(vpx: &::library::vpx::Vpx, main: &[(String, String, String)]) -> bool {
    !vpx.has_addons() || ["PinMAME", "PUP", "WMP"].iter().any(|id| vpi_settings::get(main, &format!("Plugin.{id}"), "Enable").and_then(vpi_settings::vpx_bool) != Some(true))
}

/// The VPX a game in VR plays in: VR is VPX's BGFX program's, 10.8.1 or newer — the library's VPX
/// to play where it's that, else another of its programs that is.
fn vpx_for_vr(layout: Option<&::library::plan::Layout>) -> Result<::library::vpx::Vpx, String> {
    let vpx = vpx_to_play(layout)?;
    if vpx.has_addons() && is_bgfx(&vpx.program) {
        return Ok(vpx);
    }
    layout
        .map(::library::vpx::all_for)
        .into_iter()
        .flatten()
        .find(|v| v.has_addons() && is_bgfx(&v.program))
        .ok_or_else(|| "VR plays in VPX's BGFX program, VPX 10.8.1 or newer, which isn't found for this library: Settings › Library gets it.".to_string())
}

/// Whether a VPX program is its BGFX one, the one that plays in VR.
pub(crate) fn is_bgfx(program: &Path) -> bool {
    program.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(::library::vpx::PROGRAMS[0]))
}

/// The table file to play in the table `id`'s place (`builds::vr_build_for`) where the game plays
/// in VR: Play it in VR, VPX's switch always on, or on where a headset answers as VPX would ask
/// (asked here only for a table with another to play, as VPX's own check comes later). None
/// otherwise.
fn vr_build_for(app: &AppHandle, id: &str, run: &Run, own_tab: bool) -> Option<String> {
    let shared = app.state::<Shared>();
    let (edition, layout) = {
        let st = shared.0.lock().unwrap();
        let edition = crate::builds::vr_build_for(&st, id, own_tab)?;
        let layout = st.tables.iter().find(|t| t.id == id).and_then(|t| crate::library::layout_for(&st, &t.path)).or_else(|| st.layout.clone());
        (edition, layout)
    };
    let in_vr = match run {
        Run::Vr => true,
        _ => {
            let vpx = vpx_to_play(layout.as_ref()).ok()?;
            let settings = vpi_settings::parse_ini(&::library::vpx::settings_text(&vpx));
            vr_always(&vpx, &settings) || (vr_autodetect(&vpx, &settings) && vpx.program.parent().map(crate::vr::check_in).is_some_and(|c| c.ready))
        }
    };
    if in_vr {
        eprintln!("in VR its VR build plays, {edition}, in the place of {id}");
    }
    in_vr.then_some(edition)
}

/// Whether VPX's VR switch is always on (`[PlayerVR]` `AskToTurnOn` 0), in its BGFX program.
fn vr_always(vpx: &::library::vpx::Vpx, settings: &[(String, String, String)]) -> bool {
    vpx.has_addons() && is_bgfx(&vpx.program) && vpi_settings::get(settings, "PlayerVR", "AskToTurnOn").and_then(vpi_settings::vpx_int) == Some(0)
}

/// Whether VPX's VR switch plays a game in a headset where one answers as the game starts
/// (`[PlayerVR]` `AskToTurnOn` 1, Autodetect), in its BGFX program.
fn vr_autodetect(vpx: &::library::vpx::Vpx, settings: &[(String, String, String)]) -> bool {
    vpx.has_addons() && is_bgfx(&vpx.program) && vpi_settings::get(settings, "PlayerVR", "AskToTurnOn").and_then(vpi_settings::vpx_int) == Some(1)
}

/// VR switched off in a game's copy of VPX's settings (`[PlayerVR]` `AskToTurnOn` 2), for a game no
/// headset answered for: VPX plays it on the screens, with VPX's own anti-aliasing factor and picture
/// (`own`, VPX's settings), where the copy gave it the headset's (`vr::res_factor_change`,
/// `vr::lighter_changes`).
fn switch_vr_off(copy: &Path, own: &[(String, String, String)]) {
    let text = std::fs::read(copy).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut changes = vec![Change::set("PlayerVR", "AskToTurnOn", 2), crate::vr::own_aa_factor(own)];
    changes.extend(crate::vr::own_picture(own));
    if let Err(e) = std::fs::write(copy, vpi_settings::edit(&text, &changes)) {
        eprintln!("VR wasn't switched off for the game: {e}");
    }
}

/// Whether VPX may play a game in a headset as its settings stand: its BGFX program, its VR switch
/// on, or on where a headset answers as the game starts (`[PlayerVR]` `AskToTurnOn` 0 or 1; 2, off,
/// unless set).
fn vr_may_start(vpx: &::library::vpx::Vpx, settings: &[(String, String, String)]) -> bool {
    vpx.has_addons() && is_bgfx(&vpx.program) && vpi_settings::get(settings, "PlayerVR", "AskToTurnOn").and_then(vpi_settings::vpx_int).is_some_and(|n| n == 0 || n == 1)
}

/// What VPX itself changed during a game played with a copy of its settings, carried back into its
/// own: VPX keeps what's set during a game in the settings it plays with, and writes them as it
/// quits — what's changed in its menu, the room fitted in VR, a controller's layout or Don't ask
/// again where it offers one, its touch notice counted down — so without this the copy alone would
/// have them, and VPX would ask again at every game. `own_then` is VPX's own settings as the copy
/// was made from them, `before` the copy as VPX was handed it (`changed_in_copy`).
fn keep_vpx_changes(vpx: &::library::vpx::Vpx, copy: &Path, own_then: &str, before: &str) {
    let Some(own_file) = ::library::vpx::settings_file(vpx) else {
        return;
    };
    let text = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let own_now = text(&own_file);
    let changes = changed_in_copy(own_then, before, &text(copy), &own_now);
    if changes.is_empty() {
        return;
    }
    let names: Vec<String> = changes.iter().map(|c| format!("[{}] {}", c.section, c.name)).collect();
    let more = names.len().saturating_sub(12);
    eprintln!("kept in VPX's own settings, as VPX changed them during the game: {}{}", names[..names.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
    if let Err(e) = std::fs::write(&own_file, vpi_settings::edit(&own_now, &changes)) {
        eprintln!("what VPX changed in its settings during the game wasn't kept: {e}");
    }
}

/// A settings file's values by their section and name in any case, each with its own spelling.
type Values = std::collections::HashMap<(String, String), (String, String, String)>;

/// A settings file's values as `vpi_settings::get` reads them: the last one set counts, an empty
/// one counts as none.
fn values_of(text: &str) -> Values {
    let mut values = Values::new();
    for (section, name, value) in vpi_settings::parse_ini(text) {
        if !value.is_empty() {
            values.insert((section.to_ascii_lowercase(), name.to_ascii_lowercase()), (section, name, value));
        }
    }
    values
}

/// Two values of a setting the same as VPX reads them: both none, the same text, or the same number
/// however it's written (a `1` that VPX keeps as a fraction comes back from it as `1.0`).
fn same_value(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(x, y)| x == y),
        _ => false,
    }
}

/// The changes carrying into VPX's own settings (`own_now`'s) what VPX changed in a game's copy of
/// them: each setting it left (`after`) other than the copy had it as VPX was handed it (`before`),
/// one it took out (back to its default) taken out — but those the copy gave a value of its own
/// for that game alone, other than VPX's own as the copy was made from them (`own_then`): a
/// preset's windows, VR switched on or off, the headset's resolution, a recording's add-on, what
/// Play Hardcore sets aside. A setting VPX's own already has as VPX left it is left alone.
fn changed_in_copy(own_then: &str, before: &str, after: &str, own_now: &str) -> Vec<Change> {
    fn value<'a>(values: &'a Values, key: &(String, String)) -> Option<&'a str> {
        values.get(key).map(|(_, _, v)| v.as_str())
    }
    let [own_then, before, after, own_now] = [own_then, before, after, own_now].map(values_of);
    let mut keys: Vec<&(String, String)> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| {
            let left = value(&after, key);
            !same_value(value(&before, key), left) && same_value(value(&own_then, key), value(&before, key)) && !same_value(value(&own_now, key), left)
        })
        .filter_map(|key| {
            let (section, name, _) = after.get(key).or_else(|| before.get(key))?;
            Some(match value(&after, key) {
                Some(v) => Change::set(section, name, v),
                None => Change::remove(section, name),
            })
        })
        .collect()
}

/// A folder of the app's own for one run of VPX, made empty.
fn run_folder(name: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("vpi-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// The first VPX build whose DMDUtil add-on writes every machine's display down as the machine sends
/// it, whatever colours it, in the folder `DumpPath` names.
const DUMPS_EVERY_DISPLAY_FROM: u16 = 7311;

/// The frames VPX's DMDUtil add-on wrote down in `folder` (`<ROM set>-<time>.txt`, the colouring
/// editor's text: each frame its time as `0x` and eight hex digits, then a line for each row; its
/// other dumps, `….lum.txt` and `….888.txt`, where the user's settings ask for them too, left out)
/// gzipped into `to`, how many it holds written beside it (`<to>.frames`). Whether there were any.
fn collect_recording(folder: &Path, to: &Path) -> Result<bool, String> {
    use std::io::Write as _;
    let Some(file) = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            name.ends_with(".txt") && !name.ends_with(".lum.txt") && !name.ends_with(".888.txt")
        })
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
    else {
        return Ok(false);
    };
    let text = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let frames = text.split(|&b| b == b'\n').filter(|l| l.starts_with(b"0x")).count();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&text).map_err(|e| e.to_string())?;
    let packed = gz.finish().map_err(|e| e.to_string())?;
    std::fs::write(to, packed).map_err(|e| format!("{}: {e}", to.display()))?;
    std::fs::write(format!("{}.frames", to.display()), frames.to_string()).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(true)
}

/// What a table whose script keeps its own counts says of its games, as VPX keeps them: how many
/// it's played and its best score.
fn script_tally(layout: &::library::plan::Layout, table: &Path, saved_under: &[String]) -> (Option<u64>, Option<u64>, Option<u64>) {
    let s = ::library::scores::for_table(layout, Some(table), None, saved_under);
    let vpx = s.kept.iter().find(|k| k.by == "vpx");
    // the lowest score on its list: a game past it makes a new high score
    let lowest = vpx.and_then(|k| k.scores.iter().filter_map(|e| e.score).filter(|&s| s > 0).min());
    (vpx.and_then(|k| k.games_played), vpx.and_then(|k| k.scores.first()).and_then(|e| e.score), lowest)
}

/// What a game needs made before VPX starts: its own copy of VPX's settings, where it changes them,
/// and VPX's own as the copy was made from them; the folder VPX starts in, recording; where the
/// achievements add-on says how it went; the table's own settings for it, played hardcore.
struct Prepared {
    ini: Option<PathBuf>,
    vpx_settings: String,
    folder: Option<PathBuf>,
    result: Option<PathBuf>,
    table_ini: Option<PathBuf>,
}

fn start(app: &AppHandle, id: &str, preset: Option<&str>, stay: bool, run: Run) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let counted = matches!(run, Run::Play(_) | Run::Vr | Run::Record(_));
    // a page made for its game before its table file: nothing to play yet
    if shared.0.lock().unwrap().tables.iter().any(|t| t.id == id && t.waiting) {
        return Err("Its table file isn't here yet: get one from Table files on VPS on its page, or drop yours onto its page.".into());
    }
    // one of Pinball FX's tables: started by its number through Steam
    if shared.0.lock().unwrap().tables.iter().any(|t| t.id == id && t.fx.is_some()) {
        return match run {
            Run::Play(_) => crate::pinball_fx::play_table(app, id, stay),
            Run::Vr => Err("Pinball FX plays on your screens: VR is for VPX's and Future Pinball's tables.".into()),
            _ => Err("That's for VPX's tables, and this one plays in Pinball FX.".into()),
        };
    }
    // a Future Pinball table: played in Future Pinball, through BAM
    let fp = shared.0.lock().unwrap().tables.iter().find(|t| t.id == id && ::library::future_pinball::is_table(&t.path)).map(|t| t.path.clone());
    if let Some(path) = fp {
        // a game alone, on the screens or in VR: a layout or a pack tried, or the display recorded,
        // are VPX's
        return match run {
            Run::Play(_) => crate::future_pinball::play_table_as_set(app, Some(id), &path),
            Run::Vr => crate::future_pinball::play_table_vr(app, Some(id), &path),
            _ => Err("That's for VPX's tables, and this one plays in Future Pinball.".into()),
        };
    }
    // a table SPIKE 2 VPX plays, through its own launcher with the card it pairs with it, as its own
    // settings have it: one it prepared (before its 1.0), played through it alone (in VR where its
    // Enable VR is ticked); one made for VPMU the player chose to play through it, a game through it
    // (in VR where asked, its launcher's own switch), the rest in VPX as any table
    let spike2 = {
        let st = shared.0.lock().unwrap();
        st.tables.iter().find(|t| t.id == id).and_then(|t| {
            if t.read.spike2 {
                Some((t.path.clone(), false))
            } else if t.read.vpmu && st.user.through_spike2.contains(&library::key(&t.path)) {
                Some((t.path.clone(), true))
            } else {
                None
            }
        })
    };
    match (spike2, &run) {
        (Some((path, _)), Run::Play(_)) => return crate::spike2::play_table(app, id, &path, false),
        (Some((path, true)), Run::Vr) => return crate::spike2::play_table(app, id, &path, true),
        (Some((_, false)), Run::Vr) => return Err("SPIKE 2 VPX plays its games in VR itself: tick Enable VR beside Play in its Games, then play it here.".into()),
        (Some((_, false)), _) => return Err("That's for tables VPX plays by itself, and this one plays through SPIKE 2 VPX.".into()),
        _ => {}
    }
    // the ROM its script asks for not here, and another of its machine that is: that one played
    if let Some((from, to)) = crate::library::use_usable_rom(app, id) {
        let name = {
            let st = shared.0.lock().unwrap();
            st.tables.iter().find(|t| t.id == id).map(|t| library::view(&st, t).name).unwrap_or_default()
        };
        let _ = app.emit("rom-chosen", crate::library::RomChosen { name, from, to });
    }
    // the library's layout, with the VPX this table plays with: Settings › Library's, or the one
    // chosen for it
    let (layout, library_layout) = {
        let st = shared.0.lock().unwrap();
        let layout = match st.tables.iter().find(|t| t.id == id) {
            Some(t) => crate::library::layout_for(&st, &t.path),
            None => st.layout.clone(),
        };
        (layout, st.layout.clone())
    };
    // VPX's settings kept for the VPX the library plays, one put in VPX's folder meanwhile too
    if let Some(l) = &library_layout {
        ::library::vpx::follow(l);
    }
    // recording for colouring needs VPX 10.8.1's DMDUtil add-on, whichever VPX plays
    let vpx = match run {
        Run::Record(_) => vpx_with_addons(layout.as_ref(), "Recording the display for coloring")?,
        Run::Vr => vpx_for_vr(layout.as_ref())?,
        _ => vpx_to_play(layout.as_ref())?,
    };
    let prefs = ::library::vpx::prefs_override();
    // a table whose machine runs in VPMU: VPMU in the VPX that plays it and its set made, else
    // refused in words before anything's set for the game
    let vpmu_of = |st: &crate::library::State| {
        st.tables.iter().find(|t| t.id == id && t.read.vpmu).map(|t| {
            let set = t.holds.rom_set.clone();
            let made = match set.as_deref().and_then(|s| st.vpmu_sets.get(&s.to_lowercase())) {
                Some(listed) => listed.state == ::library::vpmu::State::Ready,
                None => t.holds.rom.is_some(),
            };
            (library::view(st, t).name, set, made)
        })
    };
    let mut found = vpmu_of(&shared.0.lock().unwrap());
    // a set made since VPMU's list was asked for, in its own window or SPIKE 2 VPX's: asked again
    if found.as_ref().is_some_and(|(_, _, made)| !made) && ::library::vpmu::plugin_for(&vpx).is_some() {
        crate::vpmu::refresh_now(app);
        found = vpmu_of(&shared.0.lock().unwrap());
    }
    let vpmu_table = match found {
        Some((name, set, made)) => {
            if let Some(problem) = crate::vpmu::problem(&vpx, &name, set.as_deref(), made) {
                return Err(problem);
            }
            true
        }
        None => false,
    };
    let (path, name, at, rom, saved_under, achievements, rom_only, pup_pack, vr_room, colour_folder) = {
        let mut st = shared.0.lock().unwrap();
        if st.playing.is_some() {
            return Err("A table is playing already.".into());
        }
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        // its achievement packs, counted once VPX has quit; a pack being made in their place while
        // it's tried; none while a PinUP layout's only tried
        let achievements = match &run {
            Run::Play(asked) => crate::achievements::for_play(&st, t, *asked),
            Run::Vr => crate::achievements::for_play(&st, t, Asked::AsItStands),
            Run::Record(_) => crate::achievements::for_play(&st, t, Asked::AsItStands),
            Run::TryPack(asked) => Some(asked.clone()),
            Run::TryLayout(_) => None,
        };
        // a machine VPMU runs is none of PinMAME's: no machine memory, first start or coloring of PinMAME's for it
        let (path, name, rom, saved_under) = (t.path.clone(), t.stem.clone(), t.holds.rom_set.clone().filter(|_| !t.read.vpmu), t.read.saved_under.clone());
        // its PinUP pack, for its VR layout in a game in VR; whether it brings a VR room of its own
        let pup_pack = t.holds.pup_pack.clone();
        let vr_room = matches!(crate::builds::made_for(&st, t).key(), "vr" | "hybrid");
        // Play Hardcore keeps a script beside it that only changes its ROM
        let rom_only = matches!(run, Run::Play(Asked::Hardcore)) && crate::achievements::only_its_rom_changed_in(&st, t);
        // its colouring's folder, where a locked one waits to be unpacked
        let colour_folder = t.holds.colour.as_ref().map(|c| c.folder.clone());
        st.playing = Some(id.to_string());
        let at = if counted { library::record_play(&mut st, &path) } else { 0 };
        (path, name, at, rom, saved_under, achievements, rom_only, pup_pack, vr_room, colour_folder)
    };
    let recording = match &run {
        Run::Record(dump) => Some(dump.clone()),
        _ => None,
    };
    let hardcore = matches!(run, Run::Play(Asked::Hardcore));
    let vr_asked = matches!(run, Run::Vr);
    let trying_layout = matches!(run, Run::TryLayout(_));
    let prepared = (|| -> Result<Prepared, String> {
        // the PC's fast graphics chip for VPX's program, where it has more than one and none is
        // chosen for it: VPX's BGFX builds don't ask for it themselves
        crate::gpu_preference::before_play(&vpx.program);
        // Direct3D 11 for VPX where this PC's graphics can't draw with its Direct3D 12
        crate::direct3d::before_vpx(&vpx);
        // the add-ons VPX plays with, decided the first time, and the folders they look in: VPX
        // 10.8.1's, as 10.8.0 takes none
        if vpx.has_addons() {
            crate::addons::decide_first(vpx.standalone())?;
            if let Some(l) = &layout
                && let Err(e) = crate::addons::set_folders(l)
            {
                eprintln!("VPX's add-ons' folders couldn't be set: {e}");
            }
        }
        // a locked PIN2DMD colouring unpacked with the player's key, as VPX's VNI add-on reads only
        // the files inside it
        if vpx.has_addons()
            && let Some(folder) = &colour_folder
        {
            crate::colouring::unpack_before_play(folder);
        }
        // a screen the settings name where it no longer is — its own moved there, or another monitor
        // of its model there now — named again where it is now, as VPX would otherwise open its
        // window on the main screen, over the table, or on the other monitor; before B2S Server's
        // screen file, which follows the places
        if prefs.is_none()
            && vpx.has_addons()
            && let Some(l) = &layout
        {
            crate::screens::fit_moved_before_play(&path, &l.tables, preset);
        }
        // B2S Server's own screen file as the screens have it, where B2S Server shows the backglasses
        crate::b2s_screen::before_play(&vpx, layout.as_ref().map(|l| l.tables.as_path()));
        // PinUP Player's screens on Windows' screens, where it shows a pack rather than VPX's add-on
        if !vpx.has_addons() || vpi_settings::get(&vpi_settings::read_all(), "Plugin.PUP", "Enable").and_then(vpi_settings::vpx_bool) != Some(true) {
            crate::pinup_screens::before_play();
        }
        // our add-on: its achievements followed while it plays, where VPX's add-ons share the game,
        // and screenshots on a key
        let addon = addon_ready(&vpx);
        // the score display over its backglass's picture, for a VPX that keeps it in the file
        if let Some(l) = &layout {
            crate::backglass_dmd::before_play(l, &vpx, &path, rom.as_deref());
        }
        let at_high = addon && screenshot_at_high_score(&path);
        if let Some(rom) = rom.as_deref().filter(|_| addon && (achievements.is_some() || at_high)) {
            put_memory_map(&path, rom, &vpx);
        }
        let result = achievements.as_deref().filter(|_| addon).and_then(|a| follow_while_playing(a, &path));
        // VPX's startup wizard kept from opening over the game: the settings pages set the machine up
        if prefs.is_none() {
            match ::library::vpx::keep_startup_wizard_closed(&vpx) {
                Ok(true) => eprintln!("VPX's startup wizard set as done in its settings, the app's settings pages setting the machine up"),
                Ok(false) => {}
                Err(e) => eprintln!("VPX's startup wizard couldn't be set as done: {e}"),
            }
            // a cabinet board VPX names no layout for, plugged in for the first time: its makers'
            // layout in VPX's settings before VPX reads them
            if vpx.has_addons() {
                crate::input_boards::before_play();
                // a PIN2DMD plugged in for the first time: VPX's DMD add-on set up to show on it
                crate::dmd_panels::before_play();
            }
        }
        // the settings the VPX that plays reads: 10.8.1's, kept by the settings pages, or 10.8.0's own
        let vpx_settings = ::library::vpx::settings_text(&vpx);
        // Play Hardcore: what makes it softcore set aside for the game
        let (table_ini, hardcore_changes) = if hardcore { crate::hardcore::set_aside(&path, rom.as_deref(), rom_only, &vpi_settings::parse_ini(&vpx_settings))? } else { (None, Vec::new()) };
        // a recording made where VPX starts, a folder of its own
        let folder = if recording.is_some() { Some(run_folder("vpx-recording")?) } else { None };
        // VPX's settings for this game alone, where a preset, a recording or Play Hardcore changes them
        let mut changes = run_changes(&vpx, &path, pup_pack.as_deref(), preset, folder.as_deref(), crate::pause_menu::ours(app), matches!(run, Run::Vr), vr_room, vpmu_table);
        changes.extend(hardcore_changes);
        let ini = if changes.is_empty() {
            None
        } else {
            let file = run_folder("vpx-settings")?.join("VPinballX.ini");
            std::fs::write(&file, vpi_settings::edit(&vpx_settings, &changes)).map_err(|e| format!("VPX's settings for this game couldn't be written: {e}"))?;
            Some(file)
        };
        // a hardcore game: the settings files VPX plays it with — the game's own copies, else VPX's
        // and the table's own — for the add-on to watch for what makes a game softcore being changed
        // in VPX's menu during it
        if hardcore && let Some(asked) = achievements.as_deref().filter(|_| addon) {
            let main = ini.clone().or_else(|| ::library::vpx::settings_file(&vpx));
            let table = table_ini.clone().unwrap_or_else(|| path.with_extension("ini"));
            note_hardcore_files(asked, main.into_iter().chain([table]).collect());
        }
        if let Run::TryLayout(trying) = &run {
            crate::pup_packs::put_in_place(trying)?;
        }
        Ok(Prepared { ini, vpx_settings, folder, result, table_ini })
    })();
    let Prepared { ini, vpx_settings, folder, result, table_ini } = match prepared {
        Ok(p) => p,
        Err(e) => {
            if let Err(e) = crate::pup_packs::put_back() {
                eprintln!("{e}");
            }
            if let Err(e) = crate::hardcore::put_back() {
                eprintln!("{e}");
            }
            shared.0.lock().unwrap().playing = None;
            return Err(e);
        }
    };
    // what our player kept for it — a machine's memory, a script's saved scores — carried over
    // where VPX keeps none, so its high scores carry on
    if let Some(l) = &layout
        && let Err(e) = ::library::scores::carry_to_vpx(l, &path, rom.as_deref(), &saved_under)
    {
        eprintln!("what {name} keeps couldn't be carried over to VPX: {e}");
    }
    // a ROM machine VPX's PinMAME has no memory of yet: its first start, unseen, before the game
    let first_start = match (&rom, &layout) {
        (Some(rom), Some(l)) => !::library::vpx::machine_memory_folder(l, Some(&path)).join(format!("{}.nv", rom.to_ascii_lowercase())).is_file(),
        _ => false,
    };
    let _ = app.emit("library-changed", ());
    let app = app.clone();
    let id = id.to_string();
    std::thread::Builder::new()
        .name("vpx".into())
        .spawn(move || {
            // a Serum coloring made into the file this VPX reads, where it has only the older one:
            // here, as the window's own thread answers the app meanwhile
            if let (Some(folder), Some(rom)) = (&colour_folder, rom.as_deref()) {
                crate::colouring::make_before_play(&app, &vpx, folder, rom, &name);
            }
            // VPinMAME's folders where a table's script reads them from Windows' registry, written
            // for the game — its machine's first start too — where the classic VPinMAME isn't
            // installed, and taken out when it ends
            let _vpinmame_folders = crate::vpm_folders::for_game(&path, layout.as_ref());
            // a machine played by the classic VPinMAME (10.8.0's always; a newer VPX's with its own
            // PinMAME add-on off): VPinMAME registered, its program there and its ROM folder too,
            // else the game refused in words below, its machine's first start skipped
            let classic_pinmame = crate::classic_vpinmame::plays(&vpx);
            let vpinmame_problem = (classic_pinmame && rom.is_some()).then(|| crate::classic_vpinmame::problem(&vpx, layout.as_ref().map(|l| l.vpinmame.as_path()))).flatten();
            // the classic VPinMAME reading the library's ROM folder too, last, where ROMs dropped on
            // the app go: the player's own ROM folders still read first
            if classic_pinmame
                && rom.is_some()
                && vpinmame_problem.is_none()
                && let Some(l) = &layout
            {
                match crate::classic_vpinmame::take_in_library_roms(&l.vpinmame.join("roms")) {
                    Ok(true) => eprintln!("VPinMAME looks for ROMs in the library's folder too now, {}, after its own", l.vpinmame.join("roms").display()),
                    Ok(false) => {}
                    Err(e) => eprintln!("VPinMAME's ROM folders couldn't take in the library's: {e}"),
                }
            }
            // in 10.8.1's capture mode, whichever VPX plays: the machine's memory is where both keep it
            if let Some(quiet) = (first_start && vpinmame_problem.is_none()).then(|| vpx_with_addons(layout.as_ref(), "A machine's first start").ok()).flatten() {
                let _ = app.emit("vpx-first-start", &name);
                crate::direct3d::before_vpx(&quiet);
                if let Err(e) = ::library::vpx_test::first_start(&quiet, &path, &vpi_settings::vpx_settings_text()) {
                    eprintln!("{name}'s machine's first start: {e}");
                }
            }
            // what a script keeping its own counts says before the game, to tell what the game did
            let tally_before = match (&rom, &layout) {
                (None, Some(l)) if !saved_under.is_empty() => script_tally(l, &path, &saved_under),
                _ => (None, None, None),
            };
            let since = now_ms();
            // VPX 10.8.0: the shared scripts it was released with, beside the table for the game
            crate::scripts_1080::lend_for(&vpx, &path);
            // a machine played by the classic VPinMAME at the backglass's volume, as VPX's own add-on
            // plays it
            if classic_pinmame
                && let Some(rom) = rom.as_deref()
            {
                let backglass = ::library::settings_1080::backglass_volume(&vpi_settings::read_all(), &vpi_settings::parse_ini(&::library::vpx::settings_text(&vpx)));
                crate::machines::lower_volume_for(rom, backglass);
            }
            let mut command = ::library::vpx::play_command(&vpx, &path, prefs.as_deref());
            if let Some(ini) = &ini {
                command.arg("-Ini").arg(ini);
            }
            if let Some(table_ini) = &table_ini {
                command.arg("-TableIni").arg(table_ini);
            }
            if let Some(folder) = &folder {
                command.current_dir(folder);
            }
            if let Some(asked) = &achievements {
                command.env("VPI_ACHIEVEMENTS", asked);
            }
            if let (Some(folder), Some(key)) = (crate::screenshots::folder(&name), screenshot_key()) {
                command.env("VPI_SCREENSHOTS", folder).env("VPI_SCREENSHOT_KEY", key.to_string());
                if screenshot_at_high_score(&path) {
                    command.env("VPI_SCREENSHOT_AT_HIGH_SCORE", "1");
                    // a script keeping its own: the lowest score on its list, which a game past
                    // makes a new high score, as its backglass tells the scores
                    if let Some(lowest) = tally_before.2 {
                        command.env("VPI_SCREENSHOT_HIGH_SCORE_FROM", lowest.to_string());
                    }
                }
            }
            // the app's own pause menu, where it's asked for: our add-on keeps VPX's menu key for it;
            // in 10.8.0, which takes no add-on, the app watches the key and button itself
            let played = crate::pause_menu::Played { settings: ini.clone(), table_settings: table_ini.clone().unwrap_or_else(|| path.with_extension("ini")), table: path.clone(), vpx: Some(vpx.version) };
            // a game VPX may play in a headset: VPX's own menu, which works there, the app's on
            // the desktop out of sight
            let vpx_settings_now = vpi_settings::parse_ini(&::library::vpx::settings_text(&vpx));
            // the headset asked for first, as VPX would ask: for a game that must play in VR (Play in
            // VR, VPX's switch always on), so a headset that isn't there is said here rather than in
            // VPX's box asking to try again; for one VPX plays in VR where a headset answers, so a
            // game on the screens is started as one, with the app's pause menu, VR off in its copy
            let must_vr = vr_asked || vr_always(&vpx, &vpx_settings_now);
            let autodetect = !vr_asked && vr_autodetect(&vpx, &vpx_settings_now);
            let headset = (must_vr || autodetect).then(|| vpx.program.parent().map(crate::vr::check_in)).flatten();
            let no_headset = autodetect && !headset.as_ref().is_some_and(|c| c.ready);
            if no_headset {
                eprintln!("{name}: no headset answered, played on the screens");
                if let Some(copy) = &ini {
                    switch_vr_off(copy, &vpx_settings_now);
                }
            }
            // the copy as VPX is handed it, for what VPX changes in it during the game to be kept
            let copy_before = ini.as_ref().map(|c| std::fs::read(c).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default());
            let in_vr = vr_asked || (vr_may_start(&vpx, &vpx_settings_now) && !no_headset);
            // a game in VR: the table's PinUP pack's VR layout in its place for the game, where it
            // offers one, its own files put back after the game
            if in_vr
                && !trying_layout
                && let Some(pack) = &pup_pack
                && let Some(file) = crate::pup_packs::vr_layout_for_game(pack)
            {
                eprintln!("{name}: its PinUP pack's VR layout, {file}, in place for the game");
            }
            // the VR program chosen for VPX in Settings › VR, for its game alone, Windows' own left as
            // it is
            if in_vr && let Some(runtime) = crate::vr::chosen() {
                command.env("XR_RUNTIME_JSON", runtime);
            }
            // a game VPX may play in a headset: how fast it draws timed by our add-on, said after
            // the game where it was too slow to play there
            let frames_file = in_vr.then(|| std::env::temp_dir().join("vpi-frames.json"));
            if let Some(file) = &frames_file {
                let _ = std::fs::remove_file(file);
                command.env("VPI_FRAMES", file);
            }
            if in_vr {
                eprintln!("{name} may play in VR: VPX's own menu, not the app's");
            } else if vpx.has_addons() {
                if let Some((port, levels)) = crate::pause_menu::start(&app, &id, played) {
                    command.env("VPI_MENU_PORT", port.to_string()).env("VPI_MENU_LEVELS", levels);
                }
            } else {
                crate::pause_menu::start_older(&app, &id, played, &vpi_settings::read_all(), &vpi_settings::parse_ini(&::library::vpx::settings_text(&vpx)));
            }
            // no script runs in VPX without Windows' VBScript, and VPX says nothing of it; nor does
            // VPX start without the libraries it loads, Windows naming none of them; nor does a
            // machine's table without the VPinMAME that plays it: said here, VPX not started
            let path_given = ::library::vpx::runtime_path().or_else(|| std::env::var_os("PATH"));
            // when the game began: VPX's log read after it only where this game wrote it
            let began = std::time::SystemTime::now();
            let mut asw_off = false;
            let missing = ::library::vpx::missing_said(&vpx, &::library::vpx::missing_libraries(&vpx.program, path_given.as_deref()));
            // VPX's standalone build carries its own VBScript
            let started = if !vpx.standalone() && !::library::vpx::vbscript_ready() {
                Err(::library::vpx::NO_VBSCRIPT.to_string())
            } else if let Some(missing) = missing {
                Err(missing)
            } else if let Some(problem) = vpinmame_problem {
                Err(problem)
            } else if let Some(check) = headset.filter(|c| must_vr && !c.ready) {
                Err(format!(
                    "The headset didn't answer, so {name} wasn't started in VR: {}. Put it on and connect it to {} (Link or Air Link started on it, or Virtual Desktop connected), then play again.",
                    check.problem.unwrap_or_else(|| "no headset".into()),
                    check.runtime.unwrap_or_else(|| "your VR program".into())
                ))
            } else {
                // a game in VR through Meta's Link: its made-up frames off, where Settings › VR says
                asw_off = in_vr && crate::vr::asw_off_for_game(&vpi_settings::read_all());
                command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("VPX didn't start: {e}"))
            };
            let mut child = match started {
                Ok(c) => c,
                Err(problem) => {
                    if asw_off {
                        crate::vr::asw_back();
                    }
                    crate::pause_menu::end(&app);
                    crate::scripts_1080::take_back();
                    crate::machines::put_volume_back();
                    if let Err(e) = crate::pup_packs::put_back() {
                        eprintln!("{e}");
                    }
                    if let Err(e) = crate::hardcore::put_back() {
                        eprintln!("{e}");
                    }
                    app.state::<Shared>().0.lock().unwrap().playing = None;
                    eprintln!("{name}: {problem}");
                    let _ = app.emit("player-ended", Ended { id, name, code: None, log: None, earned: Vec::new(), problem: Some(problem), notes: Vec::new() });
                    let _ = app.emit("library-changed", ());
                    return;
                }
            };
            // the app out of the way once VPX's window shows (cabinet mode staying behind it), told
            // to the screens; given up after a minute, or once the game's ended
            let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            // 10.8.0: the controller's buttons and triggers passed to it as its keys, whenever it's on
            if !vpx.has_addons()
                && let Some(keys) = ::library::controller_1080::keys(&vpi_settings::read_all(), &vpi_settings::parse_ini(&::library::vpx::settings_text(&vpx)), crate::pause_menu::ours(&app))
            {
                crate::pad_keys::start(ended.clone(), keys, crate::pause_menu::vpx_in_front);
            }
            // the classic programs' sound — VPinMAME's, a PinUP pack's — on the backglass's output in
            // Settings › Sound
            if classic_sound(&vpx, &vpi_settings::read_all()) {
                let (pid, ended) = (child.id(), ended.clone());
                let _ = std::thread::Builder::new().name("vpx-sound-output".into()).spawn(move || crate::sound::route_older(pid, &ended));
            }
            {
                let (app, ended, pid) = (app.clone(), ended.clone(), child.id());
                let _ = std::thread::Builder::new().name("vpx-shows".into()).spawn(move || {
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    while !shows_window(pid) && std::time::Instant::now() < until {
                        if ended.load(std::sync::atomic::Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    if ended.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    let _ = app.emit("player-showing", ());
                    if !stay && let Some(w) = crate::main_window::window(&app) {
                        let _ = w.minimize();
                    }
                    // its playfield window in front with the keys and the controller, as VPX 10.9 no
                    // longer brings it there itself; a game that may play in VR the whole game long, as
                    // VPX takes the keyboard and a cabinet's buttons there only while its window on
                    // the desktop has the focus, which the headset's own programs can take
                    crate::pause_menu::keep_vpx_in_front(&ended);
                    if in_vr {
                        crate::pause_menu::keep_vpx_in_front_while(&ended);
                    }
                });
            }
            let code = child.wait().ok().and_then(|s| s.code());
            ended.store(true, std::sync::atomic::Ordering::Relaxed);
            crate::scripts_1080::take_back();
            crate::machines::put_volume_back();
            crate::pause_menu::end(&app);
            if let (Some(copy), Some(before)) = (&ini, &copy_before) {
                keep_vpx_changes(&vpx, copy, &vpx_settings, before);
            }
            if let Err(e) = crate::pup_packs::put_back() {
                eprintln!("{e}");
            }
            if hardcore && let Err(e) = crate::hardcore::put_back() {
                eprintln!("{e}");
            }
            if let (Some(folder), Some(dump)) = (&folder, &recording) {
                let problem = match collect_recording(folder, dump) {
                    Ok(true) => None,
                    // the builds before its add-on's dumps were reworked write down only some machines'
                    Ok(false) if vpx.version[3] < DUMPS_EVERY_DISPLAY_FROM => Some(format!(
                        "Nothing of {name}'s display was recorded: your VPX build doesn't write every machine's down. VPX {} does, from Settings › Library. Record it by itself needs no game.",
                        ::library::vpx::MADE_FOR_NAME
                    )),
                    Ok(false) => Some(format!("Nothing of {name}'s display was recorded: VPX wrote none of it down.")),
                    Err(e) => Some(format!("The recording of {name}'s display couldn't be kept: {e}")),
                };
                if let Some(problem) = &problem {
                    eprintln!("{problem}");
                }
                let _ = app.emit("colour-recorded", serde_json::json!({ "id": id, "problem": problem }));
                let _ = std::fs::remove_dir_all(folder);
            }
            // what the game left: a machine's last game, from its memory where VPX's PinMAME keeps
            // it and its map knows where; else, a script keeping its own, its games and best score
            let mut left = crate::achievements::GameLeft::default();
            if let (Some(rom), Some(layout)) = (&rom, &layout) {
                let memory = ::library::vpx::machine_memory_folder(layout, Some(&path)).join(format!("{}.nv", rom.to_ascii_lowercase()));
                if let Some(scores) = ::library::scores::last_game_in(&memory, since) {
                    left = crate::achievements::GameLeft { games: 1, scores };
                }
            } else if let Some(layout) = layout.as_ref().filter(|_| !saved_under.is_empty()) {
                let (games, best, _) = script_tally(layout, &path, &saved_under);
                let played = games.zip(tally_before.0).map_or(0, |(now, was)| now.saturating_sub(was)) as u32;
                let new_best = best.filter(|b| tally_before.1.is_none_or(|was| *b > was));
                left = crate::achievements::GameLeft { games: played.max(u32::from(new_best.is_some())), scores: new_best.into_iter().collect() };
            }
            // what the add-on earned as it followed the game; else what the game left, counted now
            let earned = match (&achievements, followed(result.as_deref())) {
                (Some(_), Some(earned)) => earned,
                (Some(asked), None) if left.games > 0 => crate::achievements::count_after(asked, &left).unwrap_or_else(|e| {
                    eprintln!("achievements: {e}");
                    Vec::new()
                }),
                _ => Vec::new(),
            };
            {
                let shared = app.state::<Shared>();
                let mut st = shared.0.lock().unwrap();
                st.playing = None;
                if counted {
                    library::record_end(&mut st, &path, at, left.scores.clone());
                }
            }
            if let Some(w) = crate::main_window::window(&app) {
                let _ = w.unminimize();
            }
            crate::main_window::focus(&app);
            // VPX's log as this game left it: none where VPX's log is off, which leaves the one from a
            // game before as it was
            let log = ::library::vpx::log_file(&vpx, prefs.as_deref()).filter(|l| l.is_file()).filter(|l| std::fs::metadata(l).and_then(|m| m.modified()).is_ok_and(|m| m + std::time::Duration::from_secs(2) >= began));
            let log_text = log.as_deref().and_then(|l| std::fs::read(l).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            // stopped by Windows as it loaded its files: why, said
            let problem = code.and_then(::library::vpx::stopped_loading);
            if let Some(p) = &problem {
                eprintln!("{name}: {p}");
            }
            if asw_off {
                crate::vr::asw_back();
            }
            // what VPX's log says of the game that the player can do something about
            let mut notes = crate::game_notes::from_log(&log_text, crate::game_notes::supersampling_of(&path, &vpi_settings::read_all()));
            if let Some(file) = &frames_file
                && let Ok(timed) = std::fs::read_to_string(file)
            {
                let _ = std::fs::remove_file(file);
                notes.extend(crate::game_notes::vr_slow(&timed, &log_text));
            }
            // VPX crashed during the game: said first, with the add-on it crashed in; but where its
            // graphics library ended it, which its own note says with what to do
            if problem.is_none()
                && !notes.iter().any(|n| matches!(n, crate::game_notes::GameNote::Graphics { .. }))
                && let Some(crash) = crate::game_notes::crash_of(code, &log_text)
            {
                if let crate::game_notes::GameNote::Crash { code, what, part, .. } = &crash {
                    eprintln!("{name}: VPX crashed during the game, Windows' code {code} ({what}){}", part.as_ref().map(|p| format!(", on its {p} add-on's thread")).unwrap_or_default());
                }
                notes.insert(0, crash);
            }
            // a script stopped with an error in VPX 10.8.1: whether it set a ball's ID, and whether
            // VPX 10.8.0, which allowed that, is there to play the table with instead
            let older = vpx.has_addons() && layout.as_ref().is_some_and(|l| ::library::vpx::all_for(l).iter().any(|v| v.plays() && !v.has_addons()));
            crate::game_notes::fill_script(&mut notes, &path, older, vpx.standalone());
            // one of VPX's own add-ons gone from its folder: said first, as what it plays is missing
            // (VPX 10.8.0 plays with none of them, though a newer VPX's may be beside it)
            let gone = if vpx.has_addons() { crate::addons::parts_gone(&vpx.program) } else { Vec::new() };
            if !gone.is_empty() {
                eprintln!("{name}: VPX played without its add-ons whose files are gone: {}", gone.iter().map(|(_, f)| f.as_str()).collect::<Vec<_>>().join(", "));
                let (parts, files) = gone.into_iter().unzip();
                notes.insert(0, crate::game_notes::GameNote::Gone { parts, files });
            }
            // a screen named alone, as builds before 5515 named one: named again as this VPX names
            // screens, in every file VPX reads one from
            if notes.iter().any(|n| matches!(n, crate::game_notes::GameNote::Screen { .. }))
                && let Some(l) = &layout
                && crate::screens::fit_screen_names(Some(&l.tables)).unwrap_or(0) > 0
            {
                for n in &mut notes {
                    if let crate::game_notes::GameNote::Screen { asked, fixed, .. } = n
                        && vpi_settings::split_display_id(asked).is_none()
                    {
                        *fixed = true;
                    }
                }
            }
            let _ = app.emit("player-ended", Ended { id, name, code, log, earned, problem, notes });
            let _ = app.emit("library-changed", ());
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_vpx_changes_in_a_games_copy_of_its_settings_is_kept() {
        let said = |changes: Vec<Change>| changes.into_iter().map(|c| (c.section, c.name, c.value)).collect::<Vec<_>>();
        let set = |s: &str, n: &str, v: &str| (s.to_string(), n.to_string(), Some(v.to_string()));
        let taken_out = |s: &str, n: &str| (s.to_string(), n.to_string(), None::<String>);

        // VR on Autodetect and no headset there: the copy switches VR off for the game. VPX offers a
        // controller's layout and is told Don't ask again, counts its touch notice down, writes a
        // number its own way and its settings left at their defaults empty
        let own = "[Player]\nAAFactor = 1\n[PlayerVR]\nAskToTurnOn = 1\n[Input]\nDevices = Key;SDLJoy_A_1\nDevice.SDLJoy_A_1.Type = 2\nDevice.SDLJoy_A_1.NoAutoLayout = \n";
        let before = own.replace("AskToTurnOn = 1", "AskToTurnOn = 2");
        let after = "[Player]\nAAFactor = 1.0\nNumberOfTimesToShowTouchMessage = 9\nBallTrail = \n[PlayerVR]\nAskToTurnOn = 2\n[Input]\nDevices = Key;SDLJoy_A_1\nDevice.SDLJoy_A_1.Type = 2\nDevice.SDLJoy_A_1.NoAutoLayout = 1\n";
        assert_eq!(said(changed_in_copy(own, &before, after, own)), [set("Input", "Device.SDLJoy_A_1.NoAutoLayout", "1"), set("Player", "NumberOfTimesToShowTouchMessage", "9")]);
        // VPX's own has them already: nothing to write
        assert!(changed_in_copy(own, &before, after, after).is_empty());
        // nothing changed during the game
        assert!(changed_in_copy(own, &before, &before, own).is_empty());

        // played in VR for this game alone, at the resolution kept for its VR program: the room
        // fitted in VPX's VR menu kept, the tilt taken back to its default taken out; VR's switch
        // and the resolution, the copy's for that game, left as VPX's own has them
        let own = "[Player]\nLockbarWidth = 70\nSoundVolume = 60\n[PlayerVR]\nAskToTurnOn = 2\nRoomYaw = 4\nSeatedTilt = 10\n";
        let before = "[Player]\nLockbarWidth = 70\nSoundVolume = 60\n[PlayerVR]\nAskToTurnOn = 0\nResFactor = 1.4\nRoomYaw = 4\nSeatedTilt = 10\n";
        let after = "[Player]\nLockbarWidth = 72.5\nSoundVolume = 60\n[PlayerVR]\nAskToTurnOn = 2\nResFactor = 1.2\nRoomYaw = 12.5\nRoomOffsetZ = -3\nSeatedTilt = \n";
        assert_eq!(
            said(changed_in_copy(own, before, after, own)),
            [set("Player", "LockbarWidth", "72.5"), set("PlayerVR", "RoomOffsetZ", "-3"), set("PlayerVR", "RoomYaw", "12.5"), taken_out("PlayerVR", "SeatedTilt")]
        );
        // the volume the app's own menu kept in VPX's own as the game ended, which VPX left alone
        let kept = own.replace("SoundVolume = 60", "SoundVolume = 70");
        assert!(!said(changed_in_copy(own, before, after, &kept)).iter().any(|(_, n, _)| n == "SoundVolume"));

        // a preset's window moved in VPX's menu during its game: the preset's place, not VPX's own
        let (own, before, after) = ("[Backglass]\nBackglassWndX = 0\n", "[Backglass]\nBackglassWndX = 1920\n", "[Backglass]\nBackglassWndX = 1940\n");
        assert!(changed_in_copy(own, before, after, own).is_empty());
    }

    #[test]
    fn the_popups_window_and_its_renderers_priorities_are_handed_over() {
        let dir = std::env::temp_dir().join(format!("vpi-popup-asked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let table = dir.join("A Table.vpx");
        // the table's own settings over the main ones; another window's and empty values left out
        std::fs::write(dir.join("A Table.ini"), "[Backglass]\nPriority.PUP = 5\n").unwrap();
        let main = vpi_settings::parse_ini("[VPI]\nAchievementPopupSize = small\n[Backglass]\nPriority.PUP = 1\nPriority.B2S = \nPriority.Nixie = 2\n[ScoreView]\nPriority.B2S = 9\n");
        let asked = popup_asked(&table, &main);
        assert_eq!(asked, serde_json::json!({ "on": "backglass", "size": "small", "priorities": { "Nixie": 2, "PUP": 5 } }));
        // the playfield: VPX's own notice, nothing more to say
        let pf = vpi_settings::parse_ini("[VPI]\nAchievementPopup = playfield\n");
        assert_eq!(popup_asked(&table, &pf), serde_json::json!({ "on": "playfield", "size": "medium" }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
