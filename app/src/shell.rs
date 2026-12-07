//! Web links opened in the user's browser, and files and folders shown in Explorer, through
//! Windows' shell.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: *mut c_void, operation: *const u16, file: *const u16, parameters: *const u16, directory: *const u16, show: i32) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process: u32) -> i32;
}

/// Any process may take the foreground (`AllowSetForegroundWindow`).
const ASFW_ANY: u32 = u32::MAX;

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

const SW_SHOWNORMAL: i32 = 1;

fn open(target: &std::ffi::OsStr) -> Result<(), String> {
    let (op, file) = (wide("open".as_ref()), wide(target));
    // above 32 is success
    let done = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as usize;
    if done > 32 { Ok(()) } else { Err(format!("Windows couldn't open it (error {done})")) }
}

/// A web link, in the user's own browser; nothing but web links. The browser may come in front of
/// the app's window, a full-screen one too: a browser already running opens the link from a process
/// of its own, which Windows would otherwise keep behind, flashing on a taskbar a cabinet may not
/// show. Where Windows' shell can't open it, Explorer is asked; what went wrong said in words, and
/// written in the app's log either way.
pub fn open_link(url: &str) -> Result<(), String> {
    let link = web_link(url).ok_or("Only web links open from here.")?;
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let (op, file) = (wide("open".as_ref()), wide(link.as_str().as_ref()));
    // above 32 is success
    let done = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as usize;
    if done > 32 {
        return Ok(());
    }
    // the site alone in the log, which a problem report takes: a link's path and query can carry a
    // sign-in of the site's
    eprintln!("a web link: Windows' shell couldn't open it (error {done}), Explorer asked: {}://{}", link.scheme(), link.host_str().unwrap_or_default());
    // Explorer hands a web link to the browser Windows has for them; it reads commas on its command
    // line as its own separators, so the link goes to it with none left in it
    let for_explorer = link.as_str().replace(',', "%2C");
    if done != SE_ERR_NOASSOC && done != SE_ERR_ASSOCINCOMPLETE && !for_explorer.contains(['"', '\\']) && std::process::Command::new("explorer.exe").arg(&for_explorer).spawn().is_ok() {
        return Ok(());
    }
    Err(link_error(done))
}

/// A web link as a browser takes it: `http` or `https` with a site, written out again as the
/// standard writes it (spaces and quotes escaped, backslashes made slashes); none otherwise.
fn web_link(url: &str) -> Option<tauri::Url> {
    let link = tauri::Url::parse(url.trim()).ok()?;
    (matches!(link.scheme(), "http" | "https") && link.host_str().is_some_and(|h| !h.is_empty())).then_some(link)
}

const SE_ERR_ACCESSDENIED: usize = 5;
const SE_ERR_ASSOCINCOMPLETE: usize = 27;
const SE_ERR_NOASSOC: usize = 31;

/// Why Windows couldn't open a web link, in words: `ShellExecuteW`'s answer.
fn link_error(code: usize) -> String {
    match code {
        SE_ERR_NOASSOC | SE_ERR_ASSOCINCOMPLETE => "Windows has no browser set for web links: choose one in Windows' Settings › Apps › Default apps, then try again.".into(),
        2 | 3 => "The browser Windows has for web links isn't there any more: choose another in Windows' Settings › Apps › Default apps, then try again.".into(),
        SE_ERR_ACCESSDENIED => "Windows didn't let the app open your browser. Where the app runs as administrator, start it as yourself and try again.".into(),
        _ => format!("Windows couldn't open your browser (error {code})."),
    }
}

/// Windows' Settings opened on its Optional features page, where Windows' VBScript is turned on.
pub fn open_optional_features() -> Result<(), String> {
    open("ms-settings:optionalfeatures".as_ref())
}

/// A program on this PC started in its own folder through Windows' shell, which asks an
/// administrator's permission where the program's own manifest wants it.
pub fn run_program(path: &Path) -> Result<(), String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) || !path.is_file() {
        return Err(format!("It isn't there: {}", path.display()));
    }
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let (op, file) = (wide("open".as_ref()), wide(path.as_os_str()));
    let folder = path.parent().map(|f| wide(f.as_os_str()));
    // above 32 is success
    let done = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()), SW_SHOWNORMAL) } as usize;
    if done > 32 { Ok(()) } else { Err(format!("Windows didn't start {} (error {done}); where it asked for permission, answer Yes.", path.display())) }
}

/// A page on this PC (an `.html` file), in the user's own browser.
pub fn open_page(path: &Path) -> Result<(), String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("html")) || !path.is_file() {
        return Err("Only a page on this PC opens from here.".into());
    }
    open(path.as_os_str())
}

/// A folder opened, or a file shown selected in its folder.
pub fn show(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        return open(path.as_os_str());
    }
    if !path.exists() {
        return Err(format!("It isn't there any more: {}", path.display()));
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Explorer didn't start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_written_out_as_the_standard_writes_them() {
        assert!(web_link("file:///C:/Windows/System32/calc.exe").is_none());
        assert!(web_link("javascript:alert(1)").is_none());
        assert!(web_link("https://").is_none());
        assert!(web_link("ms-settings:optionalfeatures").is_none());
        let link = web_link("https://example.com/a b?q=\"x\",y").unwrap();
        assert!(!link.as_str().contains([' ', '"']), "{link}");
        // what Explorer is handed holds none of its own separators
        assert!(!link.as_str().replace(',', "%2C").contains([',', '"', '\\', ' ']));
        assert_eq!(web_link("http://example.com/x").unwrap().scheme(), "http");
    }
}
