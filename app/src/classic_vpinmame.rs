//! The classic VPinMAME checked before a game it plays a table's machine for — VPX 10.8.0's always,
//! a newer VPX's where its own PinMAME add-on is off: registered with Windows, from a program that's
//! there, and looking for ROMs in a folder that's there. A table's script creates it as the table
//! starts (`core.vbs`' `LoadVPM`), shows VPinMAME's own error when it can't, then stops on every
//! call with `Object required: 'Controller'`; so the game is refused in words before VPX starts,
//! with VPinMAME's own setup in the library's VPinMAME folder to open (`vpinmame_setup`): its
//! Install registers the copy in its folder, its Setup Paths… sets the folders it reads.

use std::path::{Path, PathBuf};

use tauri::State;

use crate::b2s_screen::{registry_text, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
use crate::library::Shared;

/// VPinMAME's setup for its 64-bit program, the one VPX's 64-bit programs load.
const SETUP: &str = "Setup64.exe";

/// The program Windows has registered for `VPinMAME.Controller`, as its registration writes it.
pub fn registered_program() -> Option<String> {
    let clsid = registry_text(HKEY_CLASSES_ROOT, r"VPinMAME.Controller\CLSID", "")?;
    registry_text(HKEY_CLASSES_ROOT, &format!(r"CLSID\{}\InprocServer32", clsid.trim()), "")
}

/// Whether a registered program's file is there; true where it can't be told (a path naming one of
/// Windows' variables).
pub fn program_there(program: &str) -> bool {
    let path = program.trim().trim_matches('"');
    path.contains('%') || Path::new(path).is_file()
}

/// Whether one of the folders VPinMAME looks for ROMs in (`rompath`, `;` between them) is there;
/// true where it can't be told.
fn rom_folders_there(rom_path: &str) -> bool {
    rom_path.split(';').map(|f| f.trim().trim_matches('"')).filter(|f| !f.is_empty()).any(|f| f.contains('%') || Path::new(f).is_dir())
}

/// What stops the classic VPinMAME playing a table's machine for `vpx`, in words with what to do:
/// none where it's ready. `folder`: the library's VPinMAME folder, whose setup registers its copy.
pub fn problem(vpx: &::library::vpx::Vpx, folder: Option<&Path>) -> Option<String> {
    let program = registered_program();
    let gone = program.as_deref().is_some_and(|p| !program_there(p));
    let rom_path = registry_text(HKEY_CURRENT_USER, GLOBALS, "rompath").filter(|p| !p.trim().is_empty());
    let roms_gone = rom_path.filter(|r| !rom_folders_there(r));
    said(&vpx.line(), vpx.has_addons(), program.as_deref(), gone, roms_gone.as_deref(), folder)
}

/// `problem`'s words: VPX's line and whether it has add-ons of its own, the program registered and
/// whether it's gone, the ROM folders set where none is there.
fn said(line: &str, has_addons: bool, program: Option<&str>, gone: bool, roms_gone: Option<&str>, folder: Option<&Path>) -> Option<String> {
    let instead = if has_addons {
        " Or turn on VPX's own PinMAME in Settings › Library › Its add-ons, which needs nothing installed.".to_string()
    } else {
        format!(" Or get VPX {} in Settings › Library, whose own PinMAME needs nothing installed.", ::library::vpx::MADE_FOR_LINE)
    };
    let roms_to = folder.map_or_else(|| "its roms folder".to_string(), |f| f.join("roms").display().to_string());
    let paths = if roms_gone.is_some() { format!(", then Setup Paths… and set Roms to {roms_to}") } else { String::new() };
    match (program, gone, roms_gone) {
        (None, _, _) => Some(format!("VPinMAME isn't installed on this PC, and VPX {line} plays this table's machine through it. Open VPinMAME's setup and choose Install{paths}; then play again.{instead}")),
        (Some(p), true, _) => Some(format!(
            "VPinMAME is registered with Windows from {}, which isn't there any more, so VPX {line} can't play this table's machine. Open VPinMAME's setup and choose Install{paths}; then play again.{instead}",
            p.trim().trim_matches('"')
        )),
        (Some(_), false, Some(r)) => Some(format!("VPinMAME looks for ROMs in {r}, which isn't there, so VPX {line} can't play this table's machine. Open VPinMAME's setup, choose Setup Paths… and set Roms to {roms_to}; then play again.")),
        _ => None,
    }
}

/// VPinMAME's own settings in Windows' registry, its folders among them.
const GLOBALS: &str = r"Software\Freeware\Visual PinMame\globals";

/// Whether the classic VPinMAME plays the machines of tables played with `vpx`: VPX 10.8.0, which
/// has no PinMAME of its own, or a newer VPX with its own PinMAME add-on off.
pub fn plays(vpx: &::library::vpx::Vpx) -> bool {
    !vpx.has_addons() || vpi_settings::get(&vpi_settings::read_all(), "Plugin.PinMAME", "Enable").and_then(vpi_settings::vpx_bool) != Some(true)
}

/// The folders VPinMAME's ROM setting names (`rompath`, `;` between them), as written; where it
/// names none, the one it reads by itself, `roms` beside its program.
fn rom_path_folders() -> Vec<String> {
    let set: Vec<String> = registry_text(HKEY_CURRENT_USER, GLOBALS, "rompath")
        .unwrap_or_default()
        .split(';')
        .map(|f| f.trim().trim_matches('"').to_string())
        .filter(|f| !f.is_empty())
        .collect();
    if !set.is_empty() {
        return set;
    }
    registered_program()
        .and_then(|p| Path::new(p.trim().trim_matches('"')).parent().map(|d| d.join("roms").display().to_string()))
        .into_iter()
        .collect()
}

/// Whether two folders are the same, as Windows compares their names.
fn same_folder(a: &str, b: &Path) -> bool {
    let norm = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(&b.to_string_lossy())
}

/// The classic VPinMAME's own ROM folders, beside the library's, where it plays the library's
/// tables' machines (`plays`, for the VPX the library plays with): those that are there.
pub fn rom_folders_where_it_plays(layout: &::library::plan::Layout) -> Vec<PathBuf> {
    let Some(vpx) = ::library::vpx::to_play(layout) else {
        return Vec::new();
    };
    if !plays(&vpx) || registered_program().is_none() {
        return Vec::new();
    }
    let library = layout.vpinmame.join("roms");
    rom_path_folders().into_iter().filter(|f| !same_folder(f, &library)).map(PathBuf::from).filter(|f| f.is_dir()).collect()
}

/// The library's ROM folder (`library_roms`) added at the end of the folders VPinMAME looks for ROMs
/// in, where it isn't among them, so a ROM the app puts there is found, the player's own folders still
/// read first (PinMAME reads each in turn, `;` between them): a game the classic VPinMAME plays.
/// Whether it was added.
pub fn take_in_library_roms(library_roms: &Path) -> Result<bool, String> {
    if !library_roms.is_dir() {
        return Ok(false);
    }
    let Some(rom_path) = with_library_roms(&rom_path_folders(), library_roms) else {
        return Ok(false);
    };
    crate::vpm_folders::registry::set_text(GLOBALS, "rompath", &rom_path)?;
    Ok(true)
}

/// VPinMAME's ROM setting with the library's ROM folder after its own (`folders`), where it isn't
/// among them already.
fn with_library_roms(folders: &[String], library_roms: &Path) -> Option<String> {
    if folders.iter().any(|f| same_folder(f, library_roms)) {
        return None;
    }
    let mut all = folders.to_vec();
    all.push(library_roms.display().to_string());
    Some(all.join(";"))
}

/// VPinMAME's setup in `folder`, where it's there.
fn setup_in(folder: &Path) -> Option<PathBuf> {
    Some(folder.join(SETUP)).filter(|p| p.is_file())
}

/// VPinMAME's setup in the library's VPinMAME folder opened, Windows asking an administrator's
/// permission as its setup asks.
#[tauri::command]
pub fn vpinmame_setup(shared: State<'_, Shared>) -> Result<(), String> {
    let folder = shared.0.lock().unwrap().layout.as_ref().map(|l| l.vpinmame.clone()).ok_or("The library's folders aren't known yet.")?;
    let Some(setup) = setup_in(&folder) else {
        return Err(format!("VPinMAME's setup ({SETUP}) isn't in {}: get VPinMAME from its makers' page on GitHub (vpinball/pinmame's releases), put it there, then open its setup.", folder.display()));
    };
    crate::shell::run_program(&setup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_librarys_rom_folder_added_after_vpinmames_own() {
        let library = Path::new(r"C:\vPinball\VisualPinball\VPinMAME\roms");
        // its own folders first, the library's last
        let own = vec![r"C:\Program Files (x86)\Visual Pinball\VPinMame\roms".to_string()];
        assert_eq!(with_library_roms(&own, library).as_deref(), Some(r"C:\Program Files (x86)\Visual Pinball\VPinMame\roms;C:\vPinball\VisualPinball\VPinMAME\roms"));
        // there already, however it's written: nothing changed
        let there = vec![r"D:\roms".to_string(), r"c:/vpinball/visualpinball/vpinmame/roms\".to_string()];
        assert_eq!(with_library_roms(&there, library), None);
    }

    #[test]
    fn vpinmame_not_ready_said_with_what_to_do() {
        let folder = Path::new(r"D:\Games\VPX\VPinMAME");
        // ready: nothing to say
        assert_eq!(said("10.8.0", false, Some(r"D:\Games\VPX\VPinMAME\VPinMAME64.dll"), false, None, Some(folder)), None);
        // not installed: Install, or VPX's own where there is one
        let none = said("10.9", true, None, false, None, Some(folder)).unwrap();
        assert!(none.starts_with("VPinMAME isn't installed") && none.contains("choose Install;") && none.contains("Its add-ons"), "{none}");
        // registered from a folder since moved or taken away, its ROM folder with it
        let gone = said("10.8.0", false, Some(r#""C:\Users\x\Desktop\VPX\VPMAME\VPinMAME64.dll""#), true, Some(r"C:\Users\x\Desktop\VPX\VPMAME\roms"), Some(folder)).unwrap();
        assert!(gone.starts_with(r"VPinMAME is registered with Windows from C:\Users\x\Desktop\VPX\VPMAME\VPinMAME64.dll, which isn't there"), "{gone}");
        assert!(gone.contains(r"choose Install, then Setup Paths… and set Roms to D:\Games\VPX\VPinMAME\roms; then play again.") && gone.contains("get VPX"), "{gone}");
        // there, but looking for ROMs in a folder that isn't
        let roms = said("10.8.0", false, Some(r"D:\Games\VPX\VPinMAME\VPinMAME64.dll"), false, Some(r"E:\old\roms"), Some(folder)).unwrap();
        assert!(roms.starts_with(r"VPinMAME looks for ROMs in E:\old\roms, which isn't there"), "{roms}");
    }

    /// The classic VPinMAME on this PC as the check before a game sees it: `cargo test -p app
    /// vpinmame_ready_on_this_pc -- --ignored --nocapture`. Nothing written.
    #[test]
    #[ignore]
    fn vpinmame_ready_on_this_pc() {
        let program = registered_program();
        let rom_path = registry_text(HKEY_CURRENT_USER, r"Software\Freeware\Visual PinMame\globals", "rompath");
        println!("registered: {program:?}, there: {:?}; roms: {rom_path:?}, there: {:?}", program.as_deref().map(program_there), rom_path.as_deref().map(rom_folders_there));
        let gone = program.as_deref().is_some_and(|p| !program_there(p));
        let roms_gone = rom_path.filter(|r| !rom_folders_there(r));
        println!("{:?}", said("10.8.0", false, program.as_deref(), gone, roms_gone.as_deref(), None));
    }

    #[test]
    fn folders_and_programs_told_there_or_not() {
        let dir = std::env::temp_dir().join(format!("vpi-vpinmame-check-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("roms")).unwrap();
        std::fs::write(dir.join("VPinMAME64.dll"), b"").unwrap();
        let program = dir.join("VPinMAME64.dll").display().to_string();
        assert!(program_there(&program) && program_there(&format!("\"{program}\"")));
        assert!(!program_there(&dir.join("gone.dll").display().to_string()));
        // a variable can't be told: taken as there
        assert!(program_there(r"%SystemRoot%\x.dll"));
        let roms = dir.join("roms").display().to_string();
        assert!(rom_folders_there(&format!(r"E:\gone;{roms}")) && !rom_folders_there(r"E:\gone;F:\gone too"));
        assert!(setup_in(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
