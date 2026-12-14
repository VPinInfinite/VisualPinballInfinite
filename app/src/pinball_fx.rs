//! Pinball FX's tables in the library, played through Steam (`library::pinball_fx`): none put in by
//! themselves, as which tables a player owns isn't kept on the PC — the player adds the ones they
//! have from VPS's Pinball FX tables (the VPS browser, or the search for a table to add), each kept
//! by its VPS game, its file there and its number (`User::fx_tables`), shown as a table tagged FX,
//! and started by its number through Steam with the game mode chosen on its page. Steam is found by
//! its own record in the user's part of Windows' registry (`SteamExe`, else `SteamPath`), else its
//! usual folder.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::library::{FxTable, Shared};

/// A Pinball FX table's own name in the library, for its record and the player's lists (its
/// favourite, plays, ratings): no file is there, and no table file's path is one (a table file's is
/// whole, from its drive).
pub fn path_of(number: u32) -> PathBuf {
    PathBuf::from(format!("{PATH_START}{number}"))
}

/// How a Pinball FX table's own name in the library starts (`path_of`).
const PATH_START: &str = r"Pinball FX\Table ";

/// Whether `path` is a Pinball FX table's own name in the library (`path_of`), not a table file's.
pub fn is_path(path: &std::path::Path) -> bool {
    path.to_string_lossy().starts_with(PATH_START)
}

/// One of VPS's Pinball FX tables, for the search for a table to add: its game, its file there, its
/// number, its name, maker and year, its picture, whether it's in the library already.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FxOnVps {
    pub game: String,
    pub file: String,
    pub number: u32,
    pub name: String,
    pub maker: String,
    pub year: Option<i32>,
    pub picture: Option<String>,
    pub added: bool,
}

/// Every table VPS lists for Pinball FX, by name: those the search for a table to add offers.
#[tauri::command]
pub fn fx_on_vps(shared: tauri::State<'_, Shared>) -> Vec<FxOnVps> {
    let st = shared.0.lock().unwrap();
    let Some(db) = st.db.as_deref() else {
        return Vec::new();
    };
    let base = crate::pictures::base();
    let mut out: Vec<FxOnVps> = db
        .games
        .iter()
        .flat_map(|g| g.table_files.iter().filter(|f| f.table_format.as_deref() == Some(::library::pinball_fx::FORMAT)).map(move |f| (g, f)))
        .filter_map(|(g, f)| {
            let number = ::library::pinball_fx::number_in(f)?;
            Some(FxOnVps {
                game: g.id.clone(),
                file: f.id.clone(),
                number,
                name: g.name.clone(),
                maker: g.manufacturer.clone(),
                year: g.year,
                picture: st.vps_pictures.contains_key(&f.id).then(|| format!("{base}v/{}", f.id)).or_else(|| st.vps_pictures.contains_key(&g.id).then(|| format!("{base}v/{}", g.id))),
                added: st.user.fx_tables.contains_key(&number),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// One of VPS's Pinball FX tables added to the library, by its table `file` there: the table's ID, as
/// it's there already where it was added before.
#[tauri::command]
pub fn fx_add(app: AppHandle, file: String) -> Result<String, String> {
    let shared = app.state::<Shared>();
    let mut st = shared.0.lock().unwrap();
    let db = st.db.clone().ok_or("VPS's list isn't read yet: try again in a moment.")?;
    let (g, f) = db
        .games
        .iter()
        .find_map(|g| g.table_files.iter().find(|f| f.id == file).map(|f| (g, f)))
        .filter(|(_, f)| f.table_format.as_deref() == Some(::library::pinball_fx::FORMAT))
        .ok_or("That isn't one of Pinball FX's tables on VPS.")?;
    let number = ::library::pinball_fx::number_in(f).ok_or("VPS doesn't say which of Pinball FX's tables that is.")?;
    if let Some(t) = st.tables.iter().find(|t| t.fx == Some(number)) {
        return Ok(t.id.clone());
    }
    let named = match (g.manufacturer.trim(), g.year) {
        ("", None) => g.name.clone(),
        ("", Some(y)) => format!("{} ({y})", g.name),
        (m, None) => format!("{} ({m})", g.name),
        (m, Some(y)) => format!("{} ({m} {y})", g.name),
    };
    let fx = FxTable { game: g.id.clone(), file, number, name: named, mode: None, added: crate::library::now_ms() };
    st.user.fx_tables.insert(number, fx.clone());
    st.user.save()?;
    // the pictures it was given before, where it's added again
    let around = ::library::installed::AroundPinballFx::read(&st.layout.clone().unwrap_or_else(::library::plan::Layout::reference));
    let table = crate::library::fx_table(&fx, &around, &crate::added::load());
    let id = table.id.clone();
    st.tables.push(table);
    drop(st);
    let _ = app.emit("library-changed", ());
    Ok(id)
}

/// The game mode one of Pinball FX's tables starts in (`library::pinball_fx::MODES`; Classic, none
/// kept).
#[tauri::command]
pub fn fx_set_mode(app: AppHandle, id: String, mode: String) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut st = shared.0.lock().unwrap();
    let number = st.tables.iter().find(|t| t.id == id).and_then(|t| t.fx).ok_or("That isn't one of Pinball FX's tables.")?;
    let mode = ::library::pinball_fx::MODES.iter().find(|m| m.eq_ignore_ascii_case(&mode)).ok_or("Pinball FX has no such game mode.")?;
    let fx = st.user.fx_tables.get_mut(&number).ok_or("That table isn't in the library any more.")?;
    fx.mode = (*mode != "Classic").then(|| (*mode).to_string());
    st.user.save()?;
    drop(st);
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// One of Pinball FX's tables taken out of the library: nothing on the PC is removed, as its game is
/// Pinball FX's own; the player's own for it (its plays, favourite, ratings, the pictures given to
/// it) kept for when it's added again.
#[tauri::command]
pub fn fx_remove(app: AppHandle, id: String) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut st = shared.0.lock().unwrap();
    let number = st.tables.iter().find(|t| t.id == id).and_then(|t| t.fx).ok_or("That isn't one of Pinball FX's tables.")?;
    st.user.fx_tables.remove(&number);
    st.user.save()?;
    st.tables.retain(|t| t.id != id);
    drop(st);
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// How long Steam may take to start the game before it's given up for: it may update the game first.
const STARTING: std::time::Duration = std::time::Duration::from_secs(120);

/// One of Pinball FX's tables played, as PLAY plays a VPX table: started by its number through Steam
/// in the game mode chosen for it, the app minimised while the game runs (but where it `stay`s, as
/// cabinet mode does), the play counted as the game shows and its length once it has ended, and the
/// library told (`player-ended`, as a VPX game's end). Refused in words where Steam or Pinball FX
/// isn't on the PC, or a game of Pinball FX is running already (Steam would bring it back rather than
/// start the table).
pub fn play_table(app: &AppHandle, id: &str, stay: bool) -> Result<(), String> {
    let (number, mode, name, path) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let number = t.fx.ok_or("That isn't one of Pinball FX's tables.")?;
        let mode = st.user.fx_tables.get(&number).and_then(|f| f.mode.clone()).unwrap_or_else(|| "Classic".into());
        (number, mode, crate::library::view(&st, t).name, t.path.clone())
    };
    let install = install().ok_or("Pinball FX isn't found on this PC: it plays through Steam, where it's installed from its store page. Settings › Library says where the app looks.")?;
    if ::library::pinball_fx::running() {
        return Err("Pinball FX is running already: quit it, then play again, so Steam starts this table rather than the game that's open.".into());
    }
    {
        let shared = app.state::<Shared>();
        let mut st = shared.0.lock().unwrap();
        if st.playing.is_some() {
            return Err("A table is playing already.".into());
        }
        st.playing = Some(id.to_string());
    }
    if let Err(e) = ::library::pinball_fx::play_command(&install, number, &mode).spawn() {
        app.state::<Shared>().0.lock().unwrap().playing = None;
        return Err(format!("Steam didn't start: {e}"));
    }
    eprintln!("{name}: Pinball FX's table {number} started through Steam, in its {mode} mode");
    let (app, id) = (app.clone(), id.to_string());
    std::thread::Builder::new()
        .name("pinball-fx".into())
        .spawn(move || {
            // Steam's own program returns at once: the game's start and end told by its program
            let started = std::time::Instant::now();
            let mut at = None;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if ::library::pinball_fx::running() {
                    // the game showing: counted as played, the app out of its way
                    if at.is_none() {
                        at = Some(crate::library::record_play(&mut app.state::<Shared>().0.lock().unwrap(), &path));
                        let _ = app.emit("player-showing", ());
                        if !stay && let Some(w) = crate::main_window::window(&app) {
                            let _ = w.minimize();
                        }
                    }
                } else if at.is_some() || started.elapsed() > STARTING {
                    break;
                }
            }
            let seen = at.is_some();
            let problem = (!seen).then(|| "Pinball FX didn't start: Steam may want you to sign in, or to update the game first. Start it once from Steam, then play again.".to_string());
            {
                let shared = app.state::<Shared>();
                let mut st = shared.0.lock().unwrap();
                st.playing = None;
                if let Some(at) = at {
                    crate::library::record_end(&mut st, &path, at, Vec::new());
                }
            }
            if let Some(w) = crate::main_window::window(&app) {
                let _ = w.unminimize();
            }
            crate::main_window::focus(&app);
            let _ = app.emit("player-ended", serde_json::json!({ "id": id, "name": name, "code": serde_json::Value::Null, "earned": [], "notes": [], "problem": problem }));
            let _ = app.emit("library-changed", ());
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Steam's own program, where it's installed: its own record of it, else its usual folder.
pub fn steam() -> Option<PathBuf> {
    registry::steam_exe()
        .or_else(|| registry::steam_path().map(|p| p.join("steam.exe")))
        .map(|p| PathBuf::from(p.to_string_lossy().replace('/', "\\")))
        .filter(|p| p.is_file())
        .or_else(|| Some(PathBuf::from(r"C:\Program Files (x86)\Steam\steam.exe")).filter(|p| p.is_file()))
}

/// Pinball FX where Steam has it installed.
pub fn install() -> Option<::library::pinball_fx::Install> {
    ::library::pinball_fx::install_with(&steam()?)
}

/// Settings › Library's view of Pinball FX: Steam's and the game's folders, where they are.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FxState {
    pub steam: Option<String>,
    pub folder: Option<String>,
}

/// Where Steam and Pinball FX are, for Settings › Library.
#[tauri::command]
pub fn fx_state() -> FxState {
    let steam = steam();
    let folder = steam.as_deref().and_then(::library::pinball_fx::install_with).map(|i| i.folder.display().to_string());
    FxState { steam: steam.map(|s| s.display().to_string()), folder }
}

/// Steam's record of itself, in the user's part of Windows' registry.
#[cfg(windows)]
mod registry {
    use std::ffi::c_void;
    use std::path::PathBuf;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    const KEY: &str = r"Software\Valve\Steam";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(hkey: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A text value of Steam's key.
    fn text(name: &str) -> Option<String> {
        let (key, name) = (wide(KEY), wide(name));
        let mut text = vec![0u16; 1024];
        let mut bytes = (text.len() * 2) as u32;
        // SAFETY: NUL-ended names, a buffer of `bytes` bytes
        if unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut bytes) } != 0 {
            return None;
        }
        let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        Some(String::from_utf16_lossy(&text[..len])).filter(|t| !t.trim().is_empty())
    }

    /// Steam's program (`SteamExe`).
    pub fn steam_exe() -> Option<PathBuf> {
        text("SteamExe").map(PathBuf::from)
    }

    /// Steam's folder (`SteamPath`).
    pub fn steam_path() -> Option<PathBuf> {
        text("SteamPath").map(PathBuf::from)
    }
}

#[cfg(not(windows))]
mod registry {
    use std::path::PathBuf;
    pub fn steam_exe() -> Option<PathBuf> {
        None
    }
    pub fn steam_path() -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinball_fx_table_is_a_table_of_its_own() {
        let fx = FxTable { game: "g1".into(), file: "f1".into(), number: 109, name: "Medieval Madness (Williams 1997)".into(), mode: Some("Pro".into()), added: 1 };
        let t = crate::library::fx_table(&fx, &::library::installed::AroundPinballFx::default(), &crate::added::Added::default());
        // its own name in the library, never a table file's, its number kept
        assert!(is_path(&t.path) && t.fx == Some(109) && !t.waiting && t.on_vps.sure);
        assert!(!is_path(std::path::Path::new(r"C:\vPinball\VisualPinball\Tables\Table 109.vpx")));
        // shown as one of Pinball FX's, in the mode chosen for it
        let mut st = crate::library::State::default();
        st.user.fx_tables.insert(109, fx);
        st.tables = vec![t.clone()];
        let view = crate::library::view(&st, &t);
        assert_eq!(view.format, "fx");
        assert_eq!(view.fx.as_ref().map(|f| (f.number, f.mode.as_str())), Some((109, "Pro")));
        // what VPX alone does for a table refused for it
        assert!(crate::library::vpx_table(&t.path, "Test it").is_err());
    }

    /// This PC's Steam and Pinball FX, as Settings › Library shows them; nothing started.
    #[test]
    #[ignore]
    fn steam_and_pinball_fx_on_this_pc() {
        let state = fx_state();
        println!("Steam: {:?}\nPinball FX: {:?}", state.steam, state.folder);
    }
}
