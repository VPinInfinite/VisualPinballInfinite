//! VPinMAME's folders where a table's script reads them. A script may ask Windows' registry where
//! the classic VPinMAME keeps a machine's memory and its other files
//! (`HKEY_CURRENT_USER\Software\Freeware\Visual PinMame\globals`: `nvram_directory`, `rompath` and the
//! rest), which the classic VPinMAME writes as it's installed and first run, and VPX's own PinMAME
//! add-on never does: on a PC with VPX alone, the read stops the script. There, for each game in
//! VPX — and its machine's first start, and the app's own runs of the table unseen — they're written
//! where they aren't there, naming the folders VPX's PinMAME add-on plays that table's machine from
//! (the `pinmame` folder beside the table where it holds its ROMs, else the add-on's own folder,
//! `[Plugin.PinMAME]` `PinMAMEPath`), and taken out again after: when the game ends, or as the app
//! next starts where it stopped during one (`VPX\vpinmame folders.json`). The add-on itself reads them
//! only where it has no folder of its own, which the app always gives it. Where the classic VPinMAME
//! is installed, it keeps its own: nothing written.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Where the classic VPinMAME keeps its folders.
const KEY: &str = r"Software\Freeware\Visual PinMame\globals";

/// The keys above its folders, each made where it isn't there: taken out after, where nothing else is
/// in them by then. From the top down.
const KEYS: [&str; 3] = [r"Software\Freeware", r"Software\Freeware\Visual PinMame", KEY];

/// The classic VPinMAME's folder settings, each with the folder in its own it names, as its first run
/// sets them.
const FOLDERS: [(&str, &str); 12] = [
    ("rompath", "roms"),
    ("nvram_directory", "nvram"),
    ("samplepath", "samples"),
    ("cfg_directory", "cfg"),
    ("hiscore_directory", "hi"),
    ("memcard_directory", "memcard"),
    ("input_directory", "inp"),
    ("state_directory", "sta"),
    ("artwork_directory", "artwork"),
    ("snapshot_directory", "snap"),
    ("diff_directory", "diff"),
    ("wave_directory", "wave"),
];

/// What was written, kept until it's taken out again.
#[derive(Serialize, Deserialize)]
struct Record {
    /// Each setting written and its value.
    values: Vec<(String, String)>,
    /// The keys made for them.
    made: Vec<String>,
}

/// The games and runs holding the folders written, which come out when the last ends.
static HELD: Mutex<usize> = Mutex::new(0);

/// A game's, or a run's, hold on the folders written for it: they come out when the last hold ends.
pub struct Held(bool);

impl Drop for Held {
    fn drop(&mut self) {
        if !self.0 {
            return;
        }
        let mut held = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        *held = held.saturating_sub(1);
        if *held == 0 {
            take_out();
        }
    }
}

fn record_file() -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("VPX").join("vpinmame folders.json"))
}

/// VPinMAME's folders written for a game of `table`'s, or a run of it, where the classic VPinMAME
/// isn't installed and they aren't there: held until what's returned is dropped. A game while another
/// holds them shares theirs.
pub fn for_game(table: &Path, layout: Option<&::library::plan::Layout>) -> Held {
    if crate::addons::registered("VPinMAME.Controller") {
        return Held(false);
    }
    let mut held = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *held > 0 {
        *held += 1;
        return Held(true);
    }
    // what a game the app stopped during left, first
    take_out();
    let Some(folder) = pinmame_folder(table, layout) else { return Held(false) };
    match write(&folder) {
        Ok(0) => Held(false),
        Ok(n) => {
            eprintln!("VPinMAME's folders, as a table's script may read them: {n} written for the game, {}", folder.display());
            *held = 1;
            Held(true)
        }
        Err(e) => {
            eprintln!("VPinMAME's folders weren't written for the game: {e}");
            Held(false)
        }
    }
}

/// What a game the app stopped during left, taken out as the app starts.
pub fn put_back() {
    let _held = HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    take_out();
}

/// The folder VPX's own PinMAME add-on plays `table`'s machine from, as the add-on looks for it: the
/// `pinmame` folder beside the table where it holds its ROMs, else the add-on's own folder (the
/// table's own settings over the main ones), else the library's VPinMAME folder.
fn pinmame_folder(table: &Path, layout: Option<&::library::plan::Layout>) -> Option<PathBuf> {
    if let Some(beside) = table.parent().map(|d| d.join("pinmame"))
        && beside.join("roms").is_dir()
    {
        return Some(beside);
    }
    let own = vpi_settings::parse_ini(&crate::table_settings::read(&crate::table_settings::file_of(table)));
    let main = vpi_settings::read_all();
    let set = |entries: &[(String, String, String)]| {
        vpi_settings::get(entries, "Plugin.PinMAME", "PinMAMEPath").map(|v| PathBuf::from(vpi_settings::vpx_trim(v).trim())).filter(|p| p.is_absolute())
    };
    set(&own).or_else(|| set(&main)).or_else(|| layout.map(|l| l.vpinmame.clone())).filter(|p| p.is_dir())
}

/// The settings missing written, each its folder under `folder`, the record kept first: how many.
fn write(folder: &Path) -> Result<usize, String> {
    let missing = missing_in(folder, |name| registry::has_value(KEY, name));
    if missing.is_empty() {
        return Ok(0);
    }
    let made: Vec<String> = KEYS.iter().filter(|k| !registry::exists(k)).map(|k| k.to_string()).collect();
    let record = Record { values: missing.clone(), made };
    // the record first, so they're taken out even where the app stops during the game
    let file = record_file().ok_or("no data folder")?;
    file.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string())?;
    std::fs::write(&file, serde_json::to_vec(&record).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", file.display()))?;
    for (name, value) in &missing {
        if let Err(e) = registry::set_text(KEY, name, value) {
            take_out();
            return Err(e);
        }
    }
    Ok(missing.len())
}

/// The settings to write, those `there` says aren't there, each its folder under `folder`.
fn missing_in(folder: &Path, there: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    FOLDERS.iter().filter(|(name, _)| !there(name)).map(|(name, sub)| (name.to_string(), folder.join(sub).display().to_string())).collect()
}

/// The settings written taken out, each where it's still what was written (else someone's since),
/// then the keys made for them where nothing else is in them; the record with them.
fn take_out() {
    let Some(file) = record_file() else { return };
    let Ok(bytes) = std::fs::read(&file) else { return };
    if let Ok(record) = serde_json::from_slice::<Record>(&bytes) {
        for (name, value) in &record.values {
            if registry::text(KEY, name).as_deref() == Some(value.as_str())
                && let Err(e) = registry::remove(KEY, name)
            {
                eprintln!("VPinMAME's {name} wasn't taken out: {e}");
            }
        }
        for key in record.made.iter().rev() {
            if registry::is_empty(key) {
                let _ = registry::remove_key(key);
            }
        }
    }
    let _ = std::fs::remove_file(&file);
}

#[cfg(windows)]
pub(crate) mod registry {
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: isize, sub_key: *const u16, options: u32, access: u32, opened: *mut isize) -> i32;
        fn RegCloseKey(key: isize) -> i32;
        fn RegQueryInfoKeyW(key: isize, class: *mut u16, class_len: *mut u32, reserved: *mut u32, sub_keys: *mut u32, max_sub_key: *mut u32, max_class: *mut u32, values: *mut u32, max_value_name: *mut u32, max_value: *mut u32, security: *mut u32, written: *mut c_void) -> i32;
        fn RegSetKeyValueW(key: isize, sub_key: *const u16, value: *const u16, kind: u32, data: *const c_void, len: u32) -> i32;
        fn RegDeleteKeyValueW(key: isize, sub_key: *const u16, value: *const u16) -> i32;
        fn RegDeleteKeyW(key: isize, sub_key: *const u16) -> i32;
        fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, data_len: *mut u32) -> i32;
    }
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    /// Any kind of value (`RRF_RT_ANY`).
    const RRF_RT_ANY: u32 = 0x0000_ffff;
    const KEY_READ: u32 = 0x2_0019;
    const REG_SZ: u32 = 1;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// A text setting's value, where it's there.
    pub fn text(key: &str, name: &str) -> Option<String> {
        crate::b2s_screen::registry_text(crate::b2s_screen::HKEY_CURRENT_USER, key, name)
    }

    /// Whether a setting is there under `key`, of any kind and length: one the user set is never
    /// taken for missing, written over and then taken out as ours.
    pub fn has_value(key: &str, name: &str) -> bool {
        let (k, n) = (wide(key), wide(name));
        // SAFETY: NUL-ended names; nothing read, only whether it's there
        unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0 }
    }

    /// Whether a key is there.
    pub fn exists(key: &str) -> bool {
        let k = wide(key);
        let mut opened = 0isize;
        // SAFETY: a NUL-ended name; the key opened is closed
        let found = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ, &mut opened) } == 0;
        if found {
            unsafe { RegCloseKey(opened) };
        }
        found
    }

    /// Whether a key that's there holds no settings and no keys.
    pub fn is_empty(key: &str) -> bool {
        let k = wide(key);
        let mut opened = 0isize;
        // SAFETY: a NUL-ended name; the counts asked for alone; the key opened is closed
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ, &mut opened) } != 0 {
            return false;
        }
        let (mut keys, mut values) = (0u32, 0u32);
        let none = std::ptr::null_mut::<u32>;
        let asked = unsafe { RegQueryInfoKeyW(opened, std::ptr::null_mut(), none(), none(), &mut keys, none(), none(), &mut values, none(), none(), none(), std::ptr::null_mut()) };
        unsafe { RegCloseKey(opened) };
        asked == 0 && keys == 0 && values == 0
    }

    /// A text setting set, its key made where it isn't there.
    pub fn set_text(key: &str, name: &str, value: &str) -> Result<(), String> {
        let (k, n, v) = (wide(key), wide(name), wide(value));
        // SAFETY: NUL-ended names; the value's UTF-16 with its NUL, its length in bytes
        let done = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) };
        if done == 0 { Ok(()) } else { Err(format!("{name}: {}", std::io::Error::from_raw_os_error(done))) }
    }

    /// A setting taken out.
    pub fn remove(key: &str, name: &str) -> Result<(), String> {
        let (k, n) = (wide(key), wide(name));
        // SAFETY: NUL-ended names
        let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()) };
        if done == 0 || done == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(std::io::Error::from_raw_os_error(done).to_string()) }
    }

    /// A key taken out (an empty one: `is_empty` first).
    pub fn remove_key(key: &str) -> Result<(), String> {
        let k = wide(key);
        // SAFETY: a NUL-ended name
        let done = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()) };
        if done == 0 || done == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(std::io::Error::from_raw_os_error(done).to_string()) }
    }
}

#[cfg(not(windows))]
pub(crate) mod registry {
    pub fn text(_key: &str, _name: &str) -> Option<String> {
        None
    }
    pub fn exists(_key: &str) -> bool {
        true
    }
    pub fn is_empty(_key: &str) -> bool {
        false
    }
    pub fn set_text(_key: &str, _name: &str, _value: &str) -> Result<(), String> {
        Err("VPinMAME's folders are Windows' own".into())
    }
    pub fn remove(_key: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }
    pub fn remove_key(_key: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_folders_missing_written_each_under_the_folder_vpx_plays_from() {
        let folder = Path::new(r"C:\Pinball\Tables\Taxi (Williams 1988)\pinmame");
        // every one there but the memory's: that one alone
        let one = missing_in(folder, |name| name != "nvram_directory");
        assert_eq!(one, vec![("nvram_directory".to_string(), r"C:\Pinball\Tables\Taxi (Williams 1988)\pinmame\nvram".to_string())]);
        // none there: each as the classic VPinMAME's first run names them
        let all = missing_in(folder, |_| false);
        assert_eq!(all.len(), 12);
        assert!(all.contains(&("rompath".to_string(), r"C:\Pinball\Tables\Taxi (Williams 1988)\pinmame\roms".to_string())));
        assert!(all.contains(&("hiscore_directory".to_string(), r"C:\Pinball\Tables\Taxi (Williams 1988)\pinmame\hi".to_string())));
        // all there: nothing
        assert!(missing_in(folder, |_| true).is_empty());
    }

    /// Windows' registry, written and read back under a throwaway key of the test's own, then taken
    /// out: never VPinMAME's. `cargo test -p app registry_round_trip_on_this_pc -- --ignored`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn registry_round_trip_on_this_pc() {
        let top = format!(r"Software\Visual Pinball Infinite test {}", std::process::id());
        let key = format!(r"{top}\globals");
        assert!(!registry::exists(&top));
        registry::set_text(&key, "nvram_directory", r"C:\Pinball\VPinMAME\nvram").unwrap();
        let read = registry::text(&key, "nvram_directory");
        let (made, full) = (registry::exists(&key), registry::is_empty(&key));
        registry::remove(&key, "nvram_directory").unwrap();
        let emptied = registry::is_empty(&key);
        registry::remove_key(&key).unwrap();
        registry::remove_key(&top).unwrap();
        assert_eq!(read.as_deref(), Some(r"C:\Pinball\VPinMAME\nvram"));
        assert!(made && !full && emptied);
        assert!(!registry::exists(&top));
    }

    #[test]
    fn the_folder_beside_a_table_holding_its_roms_first() {
        let dir = std::env::temp_dir().join(format!("vpi-vpm-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Taxi (Williams 1988)").join("pinmame").join("roms")).unwrap();
        let table = dir.join("Taxi (Williams 1988)").join("Taxi (Williams 1988).vpx");
        let found = pinmame_folder(&table, None);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found, Some(dir.join("Taxi (Williams 1988)").join("pinmame")));
    }
}
