//! VPX itself, as the app starts it to play a table: its program found beside the tables — one of
//! the programs VPX comes as, its renderers', the newest by the version each carries — started as a
//! front end starts it (`-Play <table>`, which quits when the game ends), and where VPX 10.8.1 and
//! its own add-ons keep what a game leaves beside a table (its `FileLayout.md`): the values a
//! script saves in the table folder's `user\VPReg.stg`, else VPX's own `user`; a machine's memory
//! in the table folder's `pinmame\nvram`, where the table brings its own `pinmame\roms`, else
//! PinMAME's folder's `nvram`. Ours.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::plan::Layout;

/// The programs VPX comes as, a renderer each (10.8.1's BGFX, OpenGL and Direct3D 9; 10.8.0's
/// OpenGL and Direct3D 9): among programs of the same version, the first named here is started —
/// each version's main one, BGFX from 10.8.1, Direct3D 9 before it (10.8.0's own, the one front ends
/// start), its OpenGL build last.
pub const PROGRAMS: [&str; 3] = ["VPinballX_BGFX64.exe", "VPinballX64.exe", "VPinballX_GL64.exe"];

/// The first version the app plays tables in: VPX 10.8.0, VPX's release before 10.8.1, started
/// minimized so it quits when the game ends (`play_command`).
pub const PLAYS_FROM: [u16; 4] = [10, 8, 0, 0];

/// The first version with VPX's own add-ons and the plugin interface the app's add-on is made for,
/// its quiet capture mode (`-CaptureAttract`) and its preferences folder given (`-PrefPath`):
/// VPX 10.8.1.
pub const ADDONS_FROM: [u16; 4] = [10, 8, 1, 0];

/// One VPX program and the version it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vpx {
    pub program: PathBuf,
    /// Its file version, as Windows reads it from the program (10.8.1.5436); zeros when it carries
    /// none.
    pub version: [u16; 4],
}

impl Vpx {
    /// Whether the app plays tables in it: 10.8.0 or newer.
    pub fn plays(&self) -> bool {
        self.version >= PLAYS_FROM
    }

    /// Whether it carries VPX's own add-ons, plays ours and runs quietly: 10.8.1 or newer.
    pub fn has_addons(&self) -> bool {
        self.version >= ADDONS_FROM
    }

    /// Its line, as `[VPI]` `PlayWith` names one: `10.8.0`.
    pub fn line(&self) -> String {
        format!("{}.{}.{}", self.version[0], self.version[1], self.version[2])
    }

    /// Whether it's VPX's standalone build, the one VPX's team makes for every platform, Windows
    /// too: it runs tables' scripts with its own VBScript (`STANDALONE_SCRIPTS`) and never starts
    /// Windows' COM, so it plays with VPX's own add-ons alone, none of the classic programs (the
    /// classic VPinMAME, B2S Server, PinUP Player, DOF, UltraDMD and FlexDMD run through COM).
    pub fn standalone(&self) -> bool {
        inside(&self.program).standalone
    }
}

/// The version a program carries in its version resource (VS_FIXEDFILEINFO's file version), as
/// Explorer shows it; None when it carries none.
#[cfg(windows)]
pub fn version(program: &Path) -> Option<[u16; 4]> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "version")]
    unsafe extern "system" {
        fn GetFileVersionInfoSizeW(file: *const u16, handle: *mut u32) -> u32;
        fn GetFileVersionInfoW(file: *const u16, handle: u32, len: u32, data: *mut c_void) -> i32;
        fn VerQueryValueW(block: *const c_void, sub_block: *const u16, buffer: *mut *mut c_void, len: *mut u32) -> i32;
    }
    let file: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let mut handle = 0;
    // SAFETY: a NUL-ended path
    let size = unsafe { GetFileVersionInfoSizeW(file.as_ptr(), &mut handle) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: `block` holds the `size` bytes asked for
    if unsafe { GetFileVersionInfoW(file.as_ptr(), 0, size, block.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let root: Vec<u16> = "\\".encode_utf16().chain([0]).collect();
    let (mut fixed, mut len): (*mut c_void, u32) = (std::ptr::null_mut(), 0);
    // SAFETY: the block read above; the root names its fixed part
    if unsafe { VerQueryValueW(block.as_ptr().cast(), root.as_ptr(), &mut fixed, &mut len) } == 0 || fixed.is_null() || len < 16 {
        return None;
    }
    // its signature, its own layout's version, then the file's version, its high half first
    // SAFETY: `fixed` points at `len` bytes inside `block`, which outlives the read
    let [signature, _, high, low] = unsafe { std::ptr::read_unaligned(fixed.cast::<[u32; 4]>()) };
    (signature == 0xFEEF_04BD).then_some([(high >> 16) as u16, high as u16, (low >> 16) as u16, low as u16])
}

#[cfg(not(windows))]
pub fn version(_program: &Path) -> Option<[u16; 4]> {
    None
}

/// The library VPX's standalone build runs tables' scripts with, its own VBScript (libwinevbs),
/// which its program loads as it starts: VPX's other builds for Windows use Windows' own.
pub const STANDALONE_SCRIPTS: &str = "winevbs64.dll";

/// Windows' flag for a console program started without a console window of its own
/// (`CREATE_NO_WINDOW`): VPX's standalone build is one.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A VPX program's version: as its version resource has it, else as VPX writes it into its program
/// as text, which its standalone build's program alone carries (it has no version resource).
pub fn program_version(program: &Path) -> Option<[u16; 4]> {
    version(program).or_else(|| inside(program).version)
}

/// What a VPX program carries inside beyond its version resource: its version as text, and whether
/// it loads VPX's own VBScript (`STANDALONE_SCRIPTS`), VPX's standalone build's mark. Read once for
/// each program file as it stands, by its size and date.
#[derive(Clone, Copy, Debug, Default)]
struct Inside {
    version: Option<[u16; 4]>,
    standalone: bool,
}

type Seen = (PathBuf, u64, Option<std::time::SystemTime>, Inside);

fn inside(program: &Path) -> Inside {
    static SEEN: std::sync::Mutex<Vec<Seen>> = std::sync::Mutex::new(Vec::new());
    let Ok(meta) = std::fs::metadata(program) else { return Inside::default() };
    let (len, modified) = (meta.len(), meta.modified().ok());
    if let Some(seen) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|s| s.0 == program && s.1 == len && s.2 == modified) {
        return seen.3;
    }
    let Ok(bytes) = std::fs::read(program) else { return Inside::default() };
    let found = Inside { version: version_text_in(&bytes), standalone: imports_of(&bytes).iter().any(|l| l.eq_ignore_ascii_case(STANDALONE_SCRIPTS)) };
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.retain(|s| s.0 != program);
    seen.push((program.to_path_buf(), len, modified, found));
    found
}

/// VPX's version as its program carries it as text (`10.9.0.7267`): the newest such in it, from
/// 10.8 on, its build at least a thousand, not inside a longer run of digits and dots.
fn version_text_in(bytes: &[u8]) -> Option<[u16; 4]> {
    let mut best: Option<[u16; 4]> = None;
    for at in 0..bytes.len().saturating_sub(10) {
        if bytes[at..at + 3] != b"10."[..] || (at > 0 && (bytes[at - 1].is_ascii_digit() || bytes[at - 1] == b'.')) {
            continue;
        }
        if let Some(v) = version_at(&bytes[at..])
            && v[1] >= 8
            && v[3] >= 1000
            && best.is_none_or(|b| v > b)
        {
            best = Some(v);
        }
    }
    best
}

/// Four numbers joined by dots at the start of `text`, none longer than five digits, the text not
/// going on with a digit or a dot.
fn version_at(text: &[u8]) -> Option<[u16; 4]> {
    let mut v = [0u16; 4];
    let mut p = 0;
    for (k, slot) in v.iter_mut().enumerate() {
        if k > 0 {
            if text.get(p) != Some(&b'.') {
                return None;
            }
            p += 1;
        }
        let digits = text.get(p..)?.iter().take(6).take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || digits > 5 {
            return None;
        }
        *slot = std::str::from_utf8(&text[p..p + digits]).ok()?.parse().ok()?;
        p += digits;
    }
    match text.get(p) {
        Some(b) if b.is_ascii_digit() || *b == b'.' => None,
        _ => Some(v),
    }
}

/// Every one of VPX's programs in `folders`, the newest first, the first named in `PROGRAMS` first
/// among equals.
pub fn all_in(folders: &[PathBuf]) -> Vec<Vpx> {
    let mut all: Vec<Vpx> = Vec::new();
    for folder in folders {
        for name in PROGRAMS {
            let program = folder.join(name);
            if program.is_file() && !all.iter().any(|v| v.program == program) {
                all.push(Vpx { version: program_version(&program).unwrap_or_default(), program });
            }
        }
    }
    // a stable sort: among equals, the order found
    all.sort_by_key(|v| std::cmp::Reverse(v.version));
    all
}

/// The newest of VPX's programs in `folders`, the first named in `PROGRAMS` among equals.
pub fn newest_in(folders: &[PathBuf]) -> Option<Vpx> {
    all_in(folders).into_iter().next()
}

/// The folders a library's VPX is looked for in: VPX's folder as the settings name it, the folder
/// above the tables (VPX keeps its `Tables` in its own folder), and the tables folder itself.
fn folders_of(layout: &Layout) -> Vec<PathBuf> {
    layout.vpx_folder.iter().cloned().chain(layout.tables.parent().map(Path::to_path_buf)).chain([layout.tables.clone()]).collect()
}

/// Every VPX program a library has: the one `VPI_VPX` names, or those in the folder it names; else
/// those in its folders (`folders_of`); the newest first.
pub fn all_for(layout: &Layout) -> Vec<Vpx> {
    if let Some(named) = std::env::var_os("VPI_VPX").map(PathBuf::from) {
        if named.is_file() {
            return vec![Vpx { version: program_version(&named).unwrap_or_default(), program: named }];
        }
        return all_in(&[named]);
    }
    all_in(&folders_of(layout))
}

/// The newest VPX a library has: the one its quiet runs use — tests, a machine's first start, the
/// script editor's check — which need 10.8.1's capture mode (`Vpx::has_addons`), whichever plays.
pub fn find(layout: &Layout) -> Option<Vpx> {
    all_for(layout).into_iter().next()
}

/// The VPX a library plays its tables in: the newest of the line the settings choose (`[VPI]`
/// `PlayWith`, `Layout::play_with`), where there's one; else the newest.
pub fn to_play(layout: &Layout) -> Option<Vpx> {
    choose(all_for(layout), layout.play_with.as_deref())
}

/// Of `all` (the newest first), the newest of `line` where there's one, else the newest.
fn choose(all: Vec<Vpx>, line: Option<&str>) -> Option<Vpx> {
    let chosen = line.and_then(|line| all.iter().find(|v| v.line() == line.trim()).cloned());
    chosen.or_else(|| all.into_iter().next())
}

/// Whether a library plays its tables in VPX 10.8.0, kept beside a newer one: the line its settings
/// choose, found.
pub fn plays_older(layout: &Layout) -> bool {
    to_play(layout).is_some_and(|v| !v.has_addons())
}

/// The preferences folder VPX is to use in place of its own, where `VPI_VPX_PREFS` names one (a
/// test library's, so VPX's own settings are never read or written).
pub fn prefs_override() -> Option<PathBuf> {
    std::env::var_os("VPI_VPX_PREFS").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

/// `table` played in `vpx` as a front end starts it, which quits when the game ends: `-Play
/// <table>` — 10.8.0's started minimized as front ends start it, its pause menu kept
/// (`-ExtMinimized`), as only then does it quit after the game (else its editor shows) — VPX's
/// preferences in `prefs` where they're not its own (`-PrefPath`, 10.8.1's), started in VPX's
/// folder.
pub fn play_command(vpx: &Vpx, table: &Path, prefs: Option<&Path>) -> Command {
    let mut command = Command::new(&vpx.program);
    if let Some(prefs) = prefs.filter(|_| vpx.has_addons()) {
        command.arg("-PrefPath").arg(prefs);
    }
    if !vpx.has_addons() {
        command.arg("-ExtMinimized");
    }
    command.arg("-Play").arg(table);
    if let Some(dir) = vpx.program.parent() {
        command.current_dir(dir);
    }
    if let Some(path) = runtime_path() {
        command.env("PATH", path);
    }
    // VPX's standalone build is a console program: started without a console window of its own
    // (the flag is passed over for VPX's other builds, which are windowed programs)
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Microsoft's C++ runtime as VPX's own libraries load it — its picture library, SDL and most of
/// its add-ons — which VPX's builds don't carry, so that a PC without it can't start VPX at all.
const RUNTIME: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

/// PATH for a VPX this program starts, with this program's folder last where it holds a copy of
/// Microsoft's C++ runtime, as the installer puts one beside the app: Windows looks there only after
/// its own folders, so a PC's own runtime, where it has one, is the one VPX loads, and VPX's folder
/// is left as it is. None where this program's folder holds none, as a development build's.
pub fn runtime_path() -> Option<std::ffi::OsString> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    runtime_path_with(&dir, std::env::var_os("PATH"))
}

/// `path` with `dir` last, where `dir` holds the runtime and isn't there already.
fn runtime_path_with(dir: &Path, path: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    if !RUNTIME.iter().all(|f| dir.join(f).is_file()) || dir.as_os_str().to_string_lossy().contains(';') {
        return None;
    }
    let mut path = path.unwrap_or_default();
    if std::env::split_paths(&path).any(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str())) {
        return Some(path);
    }
    if !path.is_empty() && !path.to_string_lossy().ends_with(';') {
        path.push(";");
    }
    path.push(dir.as_os_str());
    Some(path)
}

/// What a PC without Windows' VBScript is told: VPX runs every table's script with it, and where
/// Windows has none, VPX shows the table and runs nothing, saying nothing of it.
pub const NO_VBSCRIPT: &str = "Windows' VBScript is off on this PC, and VPX runs every table's script with it. To turn it on, open Windows' Settings › System › Optional features, choose View features, and add VBSCRIPT; then play again.";

/// Whether Windows gives VPX its VBScript engine, asked as VPX asks for it (`CoCreateInstance` of
/// its class): Windows 11 keeps VBScript as an optional part that can be turned off. Asked on a
/// thread of its own, so COM is set up there as VPX sets it up; true where it couldn't be asked.
#[cfg(windows)]
pub fn vbscript_ready() -> bool {
    use std::ffi::c_void;
    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(class: *const Guid, outer: *mut c_void, context: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
    }
    // VBScript's engine, {B54F3741-5B07-11CF-A4B0-00AA004A55E8}, as VPX names it, and IUnknown
    const VBSCRIPT: Guid = Guid { data1: 0xB54F_3741, data2: 0x5B07, data3: 0x11CF, data4: [0xA4, 0xB0, 0x00, 0xAA, 0x00, 0x4A, 0x55, 0xE8] };
    const IUNKNOWN: Guid = Guid { data1: 0, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    std::thread::spawn(|| {
        // SAFETY: COM set up on this thread alone, and taken down below where it was
        let init = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED) };
        let mut engine: *mut c_void = std::ptr::null_mut();
        // SAFETY: the GUIDs outlive the call; `engine` receives the object or stays null
        let made = unsafe { CoCreateInstance(&VBSCRIPT, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IUNKNOWN, &mut engine) };
        let ready = made >= 0 && !engine.is_null();
        if ready {
            // SAFETY: a COM object's first field points at its methods, IUnknown's Release third
            unsafe {
                let methods = *engine.cast::<*const usize>();
                let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*methods.add(2));
                release(engine);
            }
        }
        if init >= 0 {
            // SAFETY: as set up above
            unsafe { CoUninitialize() };
        }
        ready
    })
    .join()
    .unwrap_or(true)
}

#[cfg(not(windows))]
pub fn vbscript_ready() -> bool {
    true
}

/// Microsoft's page for its DirectX End-User Runtime, the web installer of the legacy DirectX
/// SDK's libraries (D3DX 9, XInput 1.3 and the rest), which Windows doesn't carry.
pub const DIRECTX_PAGE: &str = "https://www.microsoft.com/en-us/download/details.aspx?id=35";

/// The libraries a program has Windows load as it starts (its import table's names, not those it
/// loads only when first called), read from its file: none where it isn't a Windows program.
pub fn imports_of(file: &[u8]) -> Vec<String> {
    let u16_at = |at: usize| file.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let read = || -> Option<Vec<String>> {
        let pe = u32_at(0x3C)? as usize;
        if file.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let sections = u16_at(pe + 6)? as usize;
        let optional = pe + 24;
        let optional_size = u16_at(pe + 20)? as usize;
        // the import directory, the data directories' second: after 96 bytes in a 32-bit program's
        // optional header, 112 in a 64-bit one's
        let directories = match u16_at(optional)? {
            0x10b => optional + 96,
            0x20b => optional + 112,
            _ => return None,
        };
        let imports = u32_at(directories + 8)?;
        let table = optional + optional_size;
        let offset_of = |rva: u32| -> Option<usize> {
            (0..sections).find_map(|i| {
                let s = table + i * 40;
                let (size, va, raw_size, raw) = (u32_at(s + 8)?, u32_at(s + 12)?, u32_at(s + 16)?, u32_at(s + 20)?);
                (rva >= va && rva < va + size.max(raw_size)).then(|| (rva - va + raw) as usize)
            })
        };
        let mut names = Vec::new();
        let mut at = offset_of(imports)?;
        // twenty bytes for each library, its name's place the fourth word; the last all zeros
        while names.len() < 512 {
            let name = u32_at(at + 12)?;
            if name == 0 {
                break;
            }
            let start = offset_of(name)?;
            let end = start + file.get(start..)?.iter().take(260).position(|&b| b == 0)?;
            names.push(String::from_utf8_lossy(&file[start..end]).into_owned());
            at += 20;
        }
        Some(names)
    };
    read().unwrap_or_default()
}

/// Whether a library is one of the DirectX End-User Runtime's, which Windows doesn't carry: the
/// legacy DirectX SDK's D3DX, XInput 1.1 to 1.3, XAudio 2.0 to 2.7, X3DAudio, XAPOFX and the
/// HLSL compilers 33 to 43 (VPX 10.8.0's programs load XInput 1.3, its Direct3D 9 one D3DX 9).
pub fn from_directx(library: &str) -> bool {
    let l = library.to_ascii_lowercase();
    let numbered = |prefix: &str, range: std::ops::RangeInclusive<u32>| {
        l.strip_prefix(prefix).and_then(|rest| rest.strip_suffix(".dll")).and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| range.contains(&n))
    };
    ["d3dx9_", "d3dx10_", "d3dx11_", "x3daudio1_", "xapofx1_", "d3dcsx_"].iter().any(|p| l.starts_with(p))
        || ["xinput1_1.dll", "xinput1_2.dll", "xinput1_3.dll"].contains(&l.as_str())
        || numbered("xaudio2_", 0..=7)
        || numbered("d3dcompiler_", 33..=43)
}

/// One of VPX's add-ons whose library isn't in its folder any more, though its `plugin.cfg` there
/// still names it: VPX plays without it. Deleted, or taken away by an antivirus, which can take one
/// of VPX's files for something bad, as they carry no signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    /// Its name in VPX's settings (`PUP`).
    pub id: String,
    pub file: PathBuf,
}

/// The add-ons beside `program` whose library is gone (`Gone`).
pub fn addons_gone(program: &Path) -> Vec<Gone> {
    let Some(plugins) = program.parent().map(|d| d.join("plugins")) else { return Vec::new() };
    let key = if program.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("64")) { "windows.x64" } else { "windows.x86" };
    let mut gone: Vec<Gone> = std::fs::read_dir(plugins)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let dir = e.path();
            let text = std::fs::read_to_string(dir.join("plugin.cfg")).ok()?;
            let said = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name)?.trim_start().strip_prefix('=')?.trim().strip_prefix('"')?.split('"').next().map(str::to_string));
            let file = dir.join(said(key)?);
            (!file.exists()).then_some(Gone { id: said("id")?, file })
        })
        .collect();
    gone.sort_by(|a, b| a.id.cmp(&b.id));
    gone
}

/// The libraries a program has Windows load as it starts that Windows won't find, looked for where
/// Windows looks: beside it, in Windows' own folders (the 32-bit ones for a 32-bit program) and
/// along `path` (PATH as the program is given it, with this app's folder where it lends
/// Microsoft's C++ runtime). Windows' API sets (`api-ms-…`, `ext-ms-…`) are Windows' own.
pub fn missing_libraries(program: &Path, path: Option<&std::ffi::OsStr>) -> Vec<String> {
    let Ok(file) = std::fs::read(program) else { return Vec::new() };
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let pe = file.get(0x3C..0x40).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).unwrap_or(0);
    let thirty_two = file.get(pe + 4..pe + 6) == Some(&[0x4c, 0x01][..]) && windows.join("SysWOW64").is_dir();
    let mut folders: Vec<PathBuf> = program.parent().map(Path::to_path_buf).into_iter().collect();
    folders.push(windows.join(if thirty_two { "SysWOW64" } else { "System32" }));
    folders.push(windows.clone());
    if let Some(path) = path {
        folders.extend(std::env::split_paths(path));
    }
    imports_of(&file)
        .into_iter()
        .filter(|name| {
            let l = name.to_ascii_lowercase();
            !(l.starts_with("api-ms-") || l.starts_with("ext-ms-")) && !folders.iter().any(|f| f.join(name).is_file())
        })
        .collect()
}

/// What a player is told where VPX can't start for want of libraries (`missing`, as
/// `missing_libraries` finds them): the DirectX End-User Runtime's by name, which Microsoft's
/// installer brings (`DIRECTX_PAGE`); any other, VPX's own install not whole.
pub fn missing_said(vpx: &Vpx, missing: &[String]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let list = missing.join(", ");
    if missing.iter().all(|m| from_directx(m)) {
        let newer = if vpx.has_addons() { String::new() } else { format!(" Or get VPX {MADE_FOR_LINE} in Settings › Library, which doesn't need it.") };
        return Some(format!("VPX {} needs {DIRECTX_RUNTIME}, which isn't on this PC ({list}). Install it with Microsoft's installer, then play again.{newer}", vpx.line()));
    }
    Some(format!("VPX couldn't start: Windows can't find {list}, which it needs. VPX's own files may be missing from its folder: installing VPX again brings them back."))
}

/// The DirectX End-User Runtime as a player is told of it, the screens offering Microsoft's page
/// (`DIRECTX_PAGE`) where a notice names it.
pub const DIRECTX_RUNTIME: &str = "Microsoft's DirectX End-User Runtime";

/// Why VPX ended before it started, where Windows stopped it as it loaded its files: its exit
/// code, Windows' own, told in words. None for any other ending.
pub fn stopped_loading(code: i32) -> Option<String> {
    let why = match code as u32 {
        0xC000_0135 => "a file it needs isn't on this PC",
        0xC000_0139 => "a file it needs is older than it expects",
        0xC000_007B => "a file it needs is made for 32-bit Windows",
        0xC000_0142 => "a file it needs couldn't start",
        _ => return None,
    };
    Some(format!("VPX couldn't start: {why} (Windows' code 0x{:08X})", code as u32))
}

/// VPX's log: `vpinball.log` in its preferences folder — `prefs` where it's given one, else its
/// own, `%APPDATA%\VPinballX\<major>.<minor>`, kept apart for each minor version; 10.8.0's in the
/// folder it starts in, VPX's own, where its settings switch it on (`[Editor]` `EnableLog`).
pub fn log_file(vpx: &Vpx, prefs: Option<&Path>) -> Option<PathBuf> {
    if !vpx.has_addons() {
        return Some(vpx.program.parent()?.join("vpinball.log"));
    }
    Some(prefs_folder(vpx, prefs)?.join("vpinball.log"))
}

/// VPX 10.8.1's preferences folder, beside its settings: `prefs` where the app names another
/// (`-PrefPath`), else `%APPDATA%\VPinballX\<major>.<minor>`.
pub fn prefs_folder(vpx: &Vpx, prefs: Option<&Path>) -> Option<PathBuf> {
    match prefs {
        Some(p) => Some(p.to_path_buf()),
        None => Some(PathBuf::from(std::env::var_os("APPDATA")?).join("VPinballX").join(format!("{}.{}", vpx.version[0], vpx.version[1]))),
    }
}

/// VPX's preferences folder made ready for the app to write in, as VPX's first start makes it where
/// it isn't there yet, an older version's settings brought in (`vpi_settings::vpx_prefs_ready_for`):
/// `prefs` where the app names another (`-PrefPath`).
pub fn prefs_ready(vpx: &Vpx, prefs: Option<&Path>) -> Result<PathBuf, String> {
    match prefs {
        Some(p) => {
            std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok(p.to_path_buf())
        }
        None => vpi_settings::vpx_prefs_ready_for(vpx.version, vpx.program.parent()),
    }
}

/// The first of VPX's builds whose startup wizard — its machine's setup, which opens over a game
/// until it's finished — stays closed once `[Frontend]` `SetupDone` is set, as its "Don't ask
/// again" sets it.
pub const WIZARD_SETUP_DONE_FROM: [u16; 4] = [10, 9, 0, 7122];

/// VPX's startup wizard kept from opening over the games the app starts, the app setting up the
/// screens, the sound and the controls on its own settings pages: `[Frontend]` `SetupDone` set in
/// VPX's own settings, its preferences folder made ready first. It's still on VPX's own menu.
/// Whether it was set now.
pub fn keep_startup_wizard_closed(vpx: &Vpx) -> Result<bool, String> {
    if !vpx.has_addons() || vpx.version < WIZARD_SETUP_DONE_FROM {
        return Ok(false);
    }
    prefs_ready(vpx, None)?;
    let Some(file) = settings_file(vpx) else {
        return Ok(false);
    };
    let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let Some(done) = with_wizard_done(&text) else {
        return Ok(false);
    };
    std::fs::write(&file, done).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(true)
}

/// VPX's settings `text` with its startup wizard set as done, as its "Don't ask again" sets it
/// (`[Frontend]` `SetupDone = 1`), the rest as it was: none where it's set already.
fn with_wizard_done(text: &str) -> Option<String> {
    if vpi_settings::get(&vpi_settings::parse_ini(text), "Frontend", "SetupDone").and_then(vpi_settings::vpx_bool) == Some(true) {
        return None;
    }
    Some(vpi_settings::edit(text, &[vpi_settings::Change::set("Frontend", "SetupDone", 1)]))
}

/// Whether VPX is left to choose what its BGFX program draws with: `[Player]` `GfxBackend` not set,
/// or `Default`, as its settings `text` has it.
fn chooses_its_graphics(text: &str) -> bool {
    vpi_settings::get(&vpi_settings::parse_ini(text), "Player", "GfxBackend").is_none_or(|v| matches!(vpi_settings::vpx_trim(v), "" | "Default"))
}

/// Whether what this VPX draws with is left to it in its own settings, where its BGFX program takes
/// Direct3D 12 wherever Windows has it.
pub fn left_to_choose_its_graphics(vpx: &Vpx) -> bool {
    vpx.has_addons() && chooses_its_graphics(&settings_text(vpx))
}

/// Direct3D 11 set for a VPX left to choose what it draws with, in its own settings, its preferences
/// folder made ready first: for a PC whose graphics can't draw with VPX's Direct3D 12. What the user
/// chose is left as it is. Whether it was set now.
pub fn draw_with_direct3d11(vpx: &Vpx) -> Result<bool, String> {
    if !left_to_choose_its_graphics(vpx) {
        return Ok(false);
    }
    prefs_ready(vpx, None)?;
    let Some(file) = settings_file(vpx) else {
        return Ok(false);
    };
    let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let Some(set) = with_direct3d11(&text) else {
        return Ok(false);
    };
    std::fs::write(&file, set).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(true)
}

/// VPX's settings `text` with Direct3D 11 chosen (`[Player]` `GfxBackend`, its name letter for
/// letter as VPX reads it), the rest as it was: none where something is chosen already.
fn with_direct3d11(text: &str) -> Option<String> {
    chooses_its_graphics(text).then(|| vpi_settings::edit(text, &[vpi_settings::Change::set("Player", "GfxBackend", "Direct3D11")]))
}

/// The settings file the VPX that plays reads: 10.8.1's and newer's in their preferences folder,
/// their version's (`vpi_settings::vpx_settings_path_for`), which the app's settings pages keep
/// for the one they follow (`follow`); 10.8.0's its own (`vpi_settings::vpx_1080_settings_path`).
pub fn settings_file(vpx: &Vpx) -> Option<PathBuf> {
    if vpx.has_addons() { vpi_settings::vpx_settings_path_for(vpx.version, vpx.program.parent()) } else { vpi_settings::vpx_1080_settings_path(vpx.program.parent()) }
}

/// That file's text as VPX reads it, where it's there: for 10.8.1 and newer, before VPX has made
/// its preferences folder, the settings its first start brings in
/// (`vpi_settings::vpx_settings_text_for`).
pub fn settings_text(vpx: &Vpx) -> String {
    if vpx.has_addons() {
        return vpi_settings::vpx_settings_text_for(vpx.version, vpx.program.parent());
    }
    settings_file(vpx).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// The VPX whose settings the app's settings pages keep: the one that plays (`to_play`), where it's
/// 10.8.1 or newer; else, where 10.8.0 plays, the newest beside it that is.
pub fn settings_vpx(layout: &Layout) -> Option<Vpx> {
    settings_of(all_for(layout), layout.play_with.as_deref())
}

/// Of `all` (the newest first), the one whose settings are kept, as `settings_vpx` chooses.
fn settings_of(all: Vec<Vpx>, line: Option<&str>) -> Option<Vpx> {
    let playing = choose(all.clone(), line);
    playing.filter(Vpx::has_addons).or_else(|| all.into_iter().find(Vpx::has_addons))
}

/// The app's settings followed to that VPX's own (`vpi_settings::follow_vpx`), as each minor
/// version keeps its own preferences folder: the VPX.
pub fn follow(layout: &Layout) -> Option<Vpx> {
    let vpx = settings_vpx(layout);
    vpi_settings::follow_vpx(vpx.as_ref().map(|v| (v.version, v.program.parent().map(Path::to_path_buf))));
    vpx
}

/// Where VPX keeps the values a table's script saves (`SaveValue`), in the order it reads them:
/// `VPReg.ini`, an ini file, where its newer builds write them (its `ScriptGlobalTable`'s
/// `SaveValue`), then `VPReg.stg`, a compound file, where its older ones did, which it still reads a
/// value from where the ini has none; each in the table folder's `user` (a folder of the table's
/// own), the tables folder's (a table kept in the tables folder itself), else VPX's own `User`
/// (where VPX kept them before 10.8.1, and its legacy layout still does).
pub fn saved_values(layout: &Layout, table: Option<&Path>) -> Vec<PathBuf> {
    let own = layout.vpx_folder.clone().or_else(|| layout.tables.parent().map(Path::to_path_buf)).map(|v| v.join("User"));
    // VPX 10.8.0 keeps them in its own `User` alone
    if layout.play_with.as_deref().is_some_and(|l| l.trim() == "10.8.0") && plays_older(layout) {
        return own.map(|d| d.join("VPReg.stg")).into_iter().collect();
    }
    let mut files: Vec<PathBuf> = Vec::new();
    for name in ["VPReg.ini", "VPReg.stg"] {
        files.extend(table.and_then(Path::parent).map(|d| d.join("user").join(name)));
        files.push(layout.tables.join("user").join(name));
        files.extend(own.as_ref().map(|d| d.join(name)));
    }
    files.dedup();
    files
}

/// The folder VPX's PinMAME keeps a table's machine's memory in: the table folder's
/// `pinmame\nvram` where the table brings its own `pinmame\roms` (VPX 10.8.1's PinMAME add-on
/// looks there first), else the `nvram` of PinMAME's own folder (the add-on's `PinMAMEPath`, or
/// VPinMAME's).
pub fn machine_memory_folder(layout: &Layout, table: Option<&Path>) -> PathBuf {
    match table.and_then(Path::parent) {
        Some(dir) if dir.join("pinmame").join("roms").is_dir() => dir.join("pinmame").join("nvram"),
        _ => layout.vpinmame.join("nvram"),
    }
}

/// The runs of VPX's main automatic build of its newest code that succeeded on `master`, newest
/// first, as GitHub's API lists them to anyone.
const AUTOMATIC_RUNS: &str = "https://api.github.com/repos/vpinball/vpinball/actions/workflows/vpinball.yml/runs?branch=master&event=push&status=success&per_page=5";

/// One of VPX's builds for Windows: the zip of its BGFX program, as GitHub hands it out.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// Its tag (`v10.8.1-6758-0af977650`) and a title saying what it is.
    pub tag: String,
    pub title: String,
    pub prerelease: bool,
    pub zip: String,
    pub url: String,
    pub size: u64,
    /// The checksum GitHub keeps of the zip: SHA-256, in hex.
    pub sha256: String,
}

/// Which of VPX's builds for Windows: its regular build, with its Windows editor, run with Windows'
/// own VBScript and COM, so the classic programs run in it too; or its standalone build, the one
/// VPX's team makes for every platform and recommends on Windows from 10.9 on, carrying its own
/// VBScript and no COM (`Vpx::standalone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Regular,
    Standalone,
}

impl Kind {
    /// The end of its tag, so that each kind put in keeps the files it replaced apart.
    fn tag_end(self) -> &'static str {
        match self {
            Kind::Regular => "",
            Kind::Standalone => "-standalone",
        }
    }

    /// In words, after the version.
    pub fn words(self) -> &'static str {
        match self {
            Kind::Regular => "with its Windows editor",
            Kind::Standalone => "standalone",
        }
    }
}

/// The VPX build the app is made and checked with: VPX 10.9.0's release candidate 4, build 7482,
/// VPX's release on its releases page, each file checked against the checksum GitHub keeps of it.
/// VPX's team takes a release's files down where it has a bad fault, as it did beta 1's: Get VPX then
/// takes VPX's newest release of the line, else its newest automatic build, which GitHub keeps 90
/// days.
pub const MADE_FOR: u16 = 7482;

/// That build's whole version.
pub const MADE_FOR_VERSION: [u16; 4] = [10, 9, 0, MADE_FOR];

/// Whether that build needs a processor with AVX: the compiler VPX's 10.9.0 builds are made with puts
/// an AVX instruction in its plain code (`vpxor`), so that without it VPX ends as a table loads, with
/// Windows' 0xC000001D, betas 1 and 2 and the release candidates alike, in either kind — a fault of
/// Microsoft's compiler, VPX's team says, fixed in a version of it not out yet. VPX means to play on
/// any processor with SSE4.2: off again once a build of it does.
pub const MADE_FOR_NEEDS_AVX: bool = true;

/// Whether this PC's processor has AVX: Intel's Pentium and Celeron went without it long after its
/// other processors had it (2011).
pub fn has_avx() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::arch::is_x86_feature_detected!("avx");
    #[cfg(not(target_arch = "x86_64"))]
    true
}

/// That build's line, the newer one the app gets and plays tables in.
pub const MADE_FOR_LINE: &str = "10.9.0";

/// That build's release on VPX's releases page, and its name there.
pub const MADE_FOR_TAG: &str = "v10.9.0-7482-60138bc76";
pub const MADE_FOR_NAME: &str = "10.9.0 release candidate 4";

/// That build, of either kind, as Get VPX downloads it.
pub fn made_for(kind: Kind) -> Release {
    // VPX's files as it names them since beta 2: its standalone build plainly, those with its
    // Windows editor `Legacy_<renderer>` (`zip_among`)
    let (start, size, sha256) = match kind {
        Kind::Regular => ("VPinballX-Legacy_BGFX", 128_705_442, "83c553b56bfc9043da5373cd3742fb43eac00ccc47d9f3996fa038b401bb6067"),
        Kind::Standalone => ("VPinballX", 124_191_466, "09fcb142f7ee4c2e0f464366eedfa842ff817673636604158d89d9a8437eafb8"),
    };
    let zip = format!("{start}-{}-windows-x64-Release.zip", MADE_FOR_TAG.trim_start_matches('v'));
    Release {
        tag: format!("{MADE_FOR_TAG}{}", kind.tag_end()),
        title: format!("VPX {MADE_FOR_NAME} (build {MADE_FOR}), {}", kind.words()),
        prerelease: true,
        url: format!("https://github.com/vpinball/vpinball/releases/download/{MADE_FOR_TAG}/{zip}"),
        zip,
        size,
        sha256: sha256.into(),
    }
}

/// Whether a VPX with add-ons (10.8.1 or newer) is older than the build the app is made for: the
/// builds are numbered by VPX's commits, across its lines.
pub fn older_than_made_for(version: [u16; 4]) -> bool {
    version[..3] >= [10, 8, 1][..] && version[3] < MADE_FOR
}

/// The first VPX whose score displays take 1 as the screen's white (`b815afb`): a DMD look's dot
/// brightness 25 by its default before, 0.85 to 2 since, a segment look's 5 before, 2.5 since, and
/// each now no more than 25 (100 before).
pub const DISPLAYS_SCALED_FROM: [u16; 4] = [10, 9, 0, 7352];

/// The score displays' brightness VPX's settings set (`[DMD]` `Profile1…7DotBrightness`, `[Alpha]`
/// `Profile1…8Brightness`) made into the scale of the VPX that plays them now (`to`), where they were
/// set for one on the other side of build 7352 (`from`): a DMD look's a 25th and a segment look's a
/// half going to the newer scale, as VPX's team advise for those kept from before, and back going
/// back; within each VPX's range. None where the settings leave them to VPX.
pub fn display_brightness_changes(settings: &[(String, String, String)], from: [u16; 4], to: [u16; 4]) -> Vec<vpi_settings::Change> {
    let newer = to >= DISPLAYS_SCALED_FROM;
    if (from >= DISPLAYS_SCALED_FROM) == newer {
        return Vec::new();
    }
    let most = if newer { 25.0 } else { 100.0 };
    let dmd = (1..=7).map(|n| ("DMD", format!("Profile{n}DotBrightness"), 25.0));
    let segments = (1..=8).map(|n| ("Alpha", format!("Profile{n}Brightness"), 2.0));
    dmd.chain(segments)
        .filter_map(|(section, name, factor)| {
            let level = vpi_settings::get(settings, section, &name)?.trim().parse::<f64>().ok().filter(|l| l.is_finite())?;
            let level = if newer { level / factor } else { level * factor };
            Some(vpi_settings::Change::set(section, &name, format!("{:.6}", level.clamp(0.001, most))))
        })
        .collect()
}

/// Whether a VPX plays on while its playfield window hasn't the focus: its builds from 10.9.0's
/// 7373 (`39720bd03`, "remove automatic pause on focus lost"), which pause only by their Pause action,
/// their own menu or their editor. Before, VPX paused whenever its window lost the focus, as to a
/// menu shown over it, and played on once it had it back.
pub fn plays_on_unfocused(version: [u16; 4]) -> bool {
    version >= [10, 9, 0, 7373]
}

/// Whether a VPX's editor empties a folder a table is saved into as a folder (VPX's VPZ folders):
/// its builds from 10.9.0 beta 1 (7267) to the last before its fix (`83584d705`, build 7282), which
/// delete all the folder picked holds, whatever it is. VPX's team took beta 1's files down for it.
/// Playing tables and saving them as files never do.
pub fn editor_empties_folders(version: [u16; 4]) -> bool {
    version[..3] == [10, 9, 0] && (7267..7282).contains(&version[3])
}

/// Whether GitHub still keeps the build the app is made for: its zip on its release's page, which
/// VPX's team takes down with a release that has a bad fault, its page staying, or an automatic
/// build, kept 90 days. `None` where GitHub can't tell.
pub fn made_for_kept(kind: Kind) -> Option<bool> {
    let Release { url, zip, .. } = made_for(kind);
    let Some(id) = artifact_of(&url) else {
        let (code, body) = github_get(&format!("{RELEASES}/tags/{MADE_FOR_TAG}")).ok()?;
        return match code {
            404 | 410 => Some(false),
            200 => Some(zips_of(&serde_json::from_str(&body).ok()?).iter().any(|a| name_of(a) == zip)),
            _ => None,
        };
    };
    let (code, body) = github_get(&format!("https://api.github.com/repos/vpinball/vpinball/actions/artifacts/{id}")).ok()?;
    match code {
        404 | 410 => Some(false),
        200 => serde_json::from_str::<serde_json::Value>(&body).ok()?.get("expired")?.as_bool().map(|expired| !expired),
        _ => None,
    }
}

/// The automatic build a nightly.link address hands out: its number on GitHub.
fn artifact_of(url: &str) -> Option<u64> {
    url.rsplit('/').next()?.strip_suffix(".zip")?.parse().ok()
}

/// VPX's releases page, as GitHub's API lists it to anyone, newest first.
const RELEASES: &str = "https://api.github.com/repos/vpinball/vpinball/releases";

/// The files a release or a run carries (GitHub's JSON of either), those there whole.
fn zips_of(made: &serde_json::Value) -> Vec<&serde_json::Value> {
    let whole = |f: &&serde_json::Value| f.get("state").is_none_or(|s| s == "uploaded");
    made.get("assets").or_else(|| made.get("artifacts")).and_then(|a| a.as_array()).into_iter().flatten().filter(whole).collect()
}

fn name_of(file: &serde_json::Value) -> &str {
    file.get("name").and_then(|n| n.as_str()).unwrap_or_default()
}

/// The zip of `line`'s BGFX program for Windows, of that kind, among `files`, and the build it is
/// (`7328-01908a0fb`). Since 10.9.0 beta 2 the builds with the Windows editor are named
/// `VPinballX-Legacy_<renderer>-…` and `VPinballX-…` is the standalone one; before, `VPinballX-…`
/// was the Direct3D 9 program and the BGFX ones `VPinballX_BGFX-…`, the standalone one's saying so
/// in its end.
fn zip_among<'a>(files: &[&'a serde_json::Value], line: &str, kind: Kind) -> Option<(&'a serde_json::Value, &'a str)> {
    const END: &str = "-windows-x64-Release.zip";
    let renamed = files.iter().any(|f| name_of(f).starts_with("VPinballX-Legacy_"));
    let (start, end) = match (renamed, kind) {
        (true, Kind::Regular) => ("VPinballX-Legacy_BGFX-", END),
        (true, Kind::Standalone) => ("VPinballX-", END),
        (false, Kind::Regular) => ("VPinballX_BGFX-", END),
        (false, Kind::Standalone) => ("VPinballX_BGFX-", "-windows-standalone-x64-Release.zip"),
    };
    files.iter().find_map(|f| {
        let made = name_of(f).strip_prefix(start)?.strip_prefix(line)?.strip_prefix('-')?.strip_suffix(end)?;
        // a build's number and its commit alone: not its libraries' zip, `…-dev-third-party`
        let (number, commit) = made.split_once('-')?;
        let plain = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) && !commit.is_empty() && commit.bytes().all(|b| b.is_ascii_hexdigit());
        plain.then_some((*f, made))
    })
}

/// VPX's newest release of `line` (`10.9.0`) for Windows, of that kind, on its releases page, for
/// where the build the app is made for is taken down: its zip, with the checksum GitHub keeps of it.
/// `None` where no release there has one of that line.
pub fn newest_release(line: &str, kind: Kind) -> Result<Option<Release>, String> {
    let (code, list) = github_get(&format!("{RELEASES}?per_page=20"))?;
    if code != 200 {
        return Err(format!("VPX's releases couldn't be read from GitHub (HTTP {code})."));
    }
    Ok(release_in(&list, line, kind))
}

/// The newest release of `line`, of that kind, in GitHub's list of VPX's releases (its JSON).
fn release_in(json: &str, line: &str, kind: Kind) -> Option<Release> {
    use serde_json::Value;
    let list: Value = serde_json::from_str(json).ok()?;
    list.as_array()?.iter().filter(|r| r.get("draft").and_then(Value::as_bool) != Some(true)).find_map(|r| {
        let (file, made) = zip_among(&zips_of(r), line, kind)?;
        let sha256 = file.get("digest")?.as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        let text = |key: &str| r.get(key).and_then(Value::as_str).unwrap_or_default();
        // `Visual Pinball X 10.9.0 Beta 2`, as its page is titled
        let title = text("name").trim_start_matches("Visual Pinball X").trim();
        Some(Release {
            tag: format!("{}{}", text("tag_name"), kind.tag_end()),
            title: format!("VPX {} (build {}), {}", if title.is_empty() { line } else { title }, made.split('-').next()?, kind.words()),
            prerelease: r.get("prerelease").and_then(Value::as_bool).unwrap_or(true),
            zip: name_of(file).to_string(),
            url: file.get("browser_download_url")?.as_str()?.to_string(),
            size: file.get("size").and_then(Value::as_u64).unwrap_or(0),
            sha256,
        })
    })
}

/// VPX's newest automatic build of `line` (`10.8.1`) for Windows, of that kind, for where GitHub no
/// longer keeps the build the app is made for: the BGFX program's zip from the newest successful
/// run of VPX's main build on `master`, through nightly.link, with the checksum GitHub keeps of it.
/// `None` where the newest runs made none of that line — VPX's newest code numbered a newer VPX
/// since.
pub fn newest_automatic(line: &str, kind: Kind) -> Result<Option<Release>, String> {
    let (code, runs) = github_get(AUTOMATIC_RUNS)?;
    if code != 200 {
        return Err(format!("VPX's automatic builds couldn't be read from GitHub (HTTP {code})."));
    }
    for run in run_ids(&runs) {
        let (code, made) = github_get(&format!("https://api.github.com/repos/vpinball/vpinball/actions/runs/{run}/artifacts?per_page=100"))?;
        if code != 200 {
            return Err(format!("VPX's automatic build couldn't be read from GitHub (HTTP {code})."));
        }
        if let Some(release) = bgfx_in(&made, line, kind) {
            return Ok(Some(release));
        }
    }
    Ok(None)
}

/// A GitHub API address read through Windows' own `curl.exe`, no sign-in: its HTTP status and body.
pub(crate) fn github_get(url: &str) -> Result<(u16, String), String> {
    let out = crate::vps::curl()
        .args(["--silent", "--show-error", "--location", "--max-time", "60", "--header", "Accept: application/vnd.github+json", "--write-out", "\\n%{http_code}", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("GitHub couldn't be reached: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", &text));
    Ok((code.trim().parse().unwrap_or(0), body.to_string()))
}

/// The runs in GitHub's list of a workflow's runs (its JSON), in its order.
fn run_ids(json: &str) -> Vec<u64> {
    let list: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    list.get("workflow_runs").and_then(|r| r.as_array()).into_iter().flatten().filter_map(|r| r.get("id")?.as_u64()).collect()
}

/// The zip of `line`'s BGFX program for Windows, of that kind, among what a run made (GitHub's
/// list of its artifacts, as JSON), while GitHub keeps it, as nightly.link hands it out.
fn bgfx_in(json: &str, line: &str, kind: Kind) -> Option<Release> {
    use serde_json::Value;
    let list: Value = serde_json::from_str(json).ok()?;
    let (a, made) = zip_among(&zips_of(&list), line, kind)?;
    if a.get("expired").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    let sha256 = a.get("digest")?.as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
    let build = made.split('-').next()?;
    let standalone = if kind == Kind::Standalone { ", standalone" } else { "" };
    Some(Release {
        tag: format!("v{line}-{made}{}", kind.tag_end()),
        title: format!("VPX {line} build {build}, an automatic build of VPX's code{standalone}"),
        prerelease: true,
        zip: name_of(a).to_string(),
        url: format!("https://nightly.link/vpinball/vpinball/actions/artifacts/{}.zip", a.get("id")?.as_u64()?),
        size: a.get("size_in_bytes").and_then(Value::as_u64).unwrap_or(0),
        sha256,
    })
}

/// Why a download of VPX wasn't kept.
#[derive(Debug, PartialEq, Eq)]
pub enum NotKept {
    /// It couldn't be fetched, or written: why.
    Unreachable(String),
    /// It came, but didn't match the checksum GitHub keeps of it.
    Mismatch,
}

impl std::fmt::Display for NotKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotKept::Unreachable(why) => f.write_str(why),
            NotKept::Mismatch => f.write_str("VPX's download doesn't match the checksum GitHub keeps of it, so it wasn't kept."),
        }
    }
}

/// `release`'s zip downloaded into `folder` through Windows' own `curl.exe` (as `<zip>.part` while
/// it comes, how much has come told as it grows), kept only where it matches the checksum GitHub
/// keeps of it. The zip.
pub fn download(release: &Release, folder: &Path, told: &dyn Fn(u64)) -> Result<PathBuf, NotKept> {
    let unreachable = NotKept::Unreachable;
    std::fs::create_dir_all(folder).map_err(|e| unreachable(format!("{}: {e}", folder.display())))?;
    let zip = folder.join(&release.zip);
    let part = folder.join(format!("{}.part", release.zip));
    let mut child = crate::vps::curl()
        .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "3600", "--output"])
        .arg(&part)
        .arg(&release.url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| unreachable(format!("curl: {e}")))?;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| unreachable(e.to_string()))? {
            break status;
        }
        told(std::fs::metadata(&part).map_or(0, |m| m.len()));
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(unreachable(format!("VPX couldn't be downloaded ({status}).")));
    }
    if sha256_of(&part).map_err(unreachable)? != release.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(NotKept::Mismatch);
    }
    std::fs::rename(&part, &zip).map_err(|e| unreachable(format!("{}: {e}", zip.display())))?;
    Ok(zip)
}

fn sha256_of(file: &Path) -> Result<String, String> {
    use sha2::Digest as _;
    use std::io::Read as _;
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut f = std::fs::File::open(file).map_err(fail)?;
    let (mut hash, mut buf) = (sha2::Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut buf).map_err(fail)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The add-on a file of VPX's belongs to, by its folder in `plugins`, in lower case.
fn addon_of(rel: &Path) -> Option<String> {
    let mut parts = rel.components();
    let first = parts.next()?.as_os_str().to_string_lossy().to_lowercase();
    let second = parts.next()?.as_os_str().to_string_lossy().to_lowercase();
    // a file directly in `plugins` belongs to none
    parts.next()?;
    (first == "plugins").then_some(second)
}

/// The files a VPX put in by `install` brought, as its `came in.txt` in `aside` lists them.
pub fn came_in(aside: &Path) -> Vec<String> {
    std::fs::read_to_string(aside.join("came in.txt")).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains("..")).map(str::to_string).collect()).unwrap_or_default()
}

/// VPX's files put into `folder` from its zip, so the VPX before can be put back (`put_back`):
/// every file it brings listed in `aside` first (`came in.txt`), then each of the folder's own it
/// replaces moved aside into `aside`, as it lay in the folder. The add-ons the VPX before brought
/// (`brought_before`, its own `came in.txt`) that this one doesn't — renamed or gone — are moved
/// aside too: built for that build's add-on interface, a later VPX loading them could crash. Ours,
/// which reads either interface, stays. How many files came in.
pub fn install(zip: &Path, folder: &Path, aside: &Path, brought_before: &[String]) -> Result<usize, String> {
    let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let file = std::fs::File::open(zip).map_err(|e| fail(zip, e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", zip.display()))?;
    let files: Vec<(usize, PathBuf)> = (0..archive.len())
        .filter_map(|i| {
            let entry = archive.by_index(i).ok()?;
            (!entry.is_dir()).then(|| entry.enclosed_name()).flatten().map(|rel| (i, rel))
        })
        .collect();
    std::fs::create_dir_all(aside).map_err(|e| fail(aside, e))?;
    let list: String = files.iter().map(|(_, rel)| format!("{}\n", rel.display())).collect();
    std::fs::write(aside.join("came in.txt"), list).map_err(|e| fail(aside, e))?;
    for (i, rel) in &files {
        let to = folder.join(rel);
        if to.is_file() {
            let kept = aside.join(rel);
            if let Some(dir) = kept.parent() {
                std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
            }
            if std::fs::rename(&to, &kept).is_err() {
                std::fs::copy(&to, &kept).map_err(|e| fail(&to, e))?;
                std::fs::remove_file(&to).map_err(|e| fail(&to, e))?;
            }
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
        }
        let mut entry = archive.by_index(*i).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&to).map_err(|e| fail(&to, e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| fail(&to, e))?;
    }
    // the earlier VPX's add-ons this one doesn't bring
    let brings: std::collections::HashSet<String> = files.iter().filter_map(|(_, rel)| addon_of(rel)).collect();
    let mut emptied = std::collections::BTreeSet::new();
    for rel in brought_before.iter().map(PathBuf::from) {
        let Some(addon) = addon_of(&rel) else { continue };
        if brings.contains(&addon) || addon == crate::vpx_addon::FOLDER {
            continue;
        }
        let from = folder.join(&rel);
        if !from.is_file() {
            continue;
        }
        let kept = aside.join(&rel);
        if let Some(dir) = kept.parent() {
            std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
        }
        if std::fs::rename(&from, &kept).is_err() {
            std::fs::copy(&from, &kept).map_err(|e| fail(&from, e))?;
            std::fs::remove_file(&from).map_err(|e| fail(&from, e))?;
        }
        emptied.insert(folder.join("plugins").join(&addon));
    }
    // their folders taken away where nothing's left in them (deepest first)
    for dir in emptied {
        let mut inner: Vec<PathBuf> = walk_dirs(&dir);
        inner.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        for d in inner.iter().chain(std::iter::once(&dir)) {
            let _ = std::fs::remove_dir(d);
        }
    }
    Ok(files.len())
}

/// Every folder under `dir`.
fn walk_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.push(p.clone());
                todo.push(p);
            }
        }
    }
    out
}

/// The VPX before put back into `folder` from what `install` kept in `aside`: each file the newer
/// one brought taken out (`recycle`: to the Recycle Bin), each it replaced moved back, then `aside`
/// emptied.
pub fn put_back(folder: &Path, aside: &Path, recycle: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    let list = std::fs::read_to_string(aside.join("came in.txt")).map_err(|e| format!("{}: {e}", aside.display()))?;
    for rel in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains("..")) {
        let file = folder.join(rel);
        if file.is_file() {
            recycle(&file)?;
        }
    }
    let mut kept = Vec::new();
    let mut folders = vec![aside.to_path_buf()];
    while let Some(dir) = folders.pop() {
        for e in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
            let path = e.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_name().is_some_and(|n| n != "came in.txt") {
                kept.push(path);
            }
        }
    }
    for from in kept {
        let Ok(rel) = from.strip_prefix(aside) else { continue };
        let to = folder.join(rel);
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        if std::fs::rename(&from, &to).is_err() {
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
    }
    std::fs::remove_dir_all(aside).map_err(|e| format!("{}: {e}", aside.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_displays_brightness_made_into_the_newer_scale_and_back() {
        let set = vpi_settings::parse_ini("[DMD]\nProfile1DotBrightness = 25.000000\nProfile2DotBrightness =\nProfile3DotBrightness = 100\n[Alpha]\nProfile1Brightness = 5.000000\nProfile8Brightness = 7\n");
        let said = |changes: Vec<vpi_settings::Change>| changes.into_iter().map(|c| format!("{} {} {}", c.section, c.name, c.value.unwrap_or_default())).collect::<Vec<_>>();
        let (beta2, rc4) = ([10, 9, 0, 7328], [10, 9, 0, 7482]);
        // a 25th and a half going to the newer scale, within its range; one left to VPX untouched
        assert_eq!(said(display_brightness_changes(&set, beta2, rc4)), ["DMD Profile1DotBrightness 1.000000", "DMD Profile3DotBrightness 4.000000", "Alpha Profile1Brightness 2.500000", "Alpha Profile8Brightness 3.500000"]);
        // from 10.8.1 the same; back again the other way
        assert_eq!(display_brightness_changes(&set, [10, 8, 1, 6758], rc4).len(), 4);
        let newer = vpi_settings::parse_ini("[DMD]\nProfile1DotBrightness = 1\n[Alpha]\nProfile1Brightness = 2.5\n");
        assert_eq!(said(display_brightness_changes(&newer, rc4, beta2)), ["DMD Profile1DotBrightness 25.000000", "Alpha Profile1Brightness 5.000000"]);
        // within the same scale, nothing
        assert!(display_brightness_changes(&set, [10, 9, 0, 7251], beta2).is_empty());
        assert!(display_brightness_changes(&newer, [10, 9, 0, 7447], rc4).is_empty());
    }

    #[test]
    fn the_runtime_beside_the_app_looked_for_after_windows_own_folders() {
        let dir = std::env::temp_dir().join(format!("vpi-runtime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let windows = std::ffi::OsString::from(r"C:\Windows\system32;C:\Windows");
        // none beside it: PATH left as it is
        assert_eq!(runtime_path_with(&dir, Some(windows.clone())), None);
        for f in RUNTIME {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        // last, after Windows' own folders, once
        let path = runtime_path_with(&dir, Some(windows.clone())).unwrap();
        let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(folders, [PathBuf::from(r"C:\Windows\system32"), PathBuf::from(r"C:\Windows"), dir.clone()]);
        assert_eq!(runtime_path_with(&dir, Some(path.clone())), Some(path));
        // a PATH ending in its separator, or none
        assert_eq!(std::env::split_paths(&runtime_path_with(&dir, Some(r"C:\Windows;".into())).unwrap()).filter(|p| !p.as_os_str().is_empty()).count(), 2);
        assert_eq!(runtime_path_with(&dir, None), Some(dir.clone().into_os_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(windows)]
    fn windows_vbscript_found_as_vpx_asks_for_it() {
        // a development PC plays tables in VPX: VBScript is there
        assert!(vbscript_ready());
        assert!(NO_VBSCRIPT.contains("VBSCRIPT"));
    }

    #[test]
    #[cfg(windows)]
    fn a_programs_libraries_read_from_its_file_and_looked_for_as_windows_looks() {
        let me = std::env::current_exe().unwrap();
        let imports = imports_of(&std::fs::read(&me).unwrap());
        assert!(imports.iter().any(|i| i.eq_ignore_ascii_case("kernel32.dll")), "{imports:?}");
        // all of a running program's are here
        assert_eq!(missing_libraries(&me, None), Vec::<String>::new());
        assert!(imports_of(b"MZ, not a program").is_empty());
        assert!(imports_of(&[]).is_empty());
    }

    #[test]
    fn the_directx_runtimes_libraries_told_from_windows_own() {
        for theirs in ["d3dx9_43.dll", "XINPUT1_3.dll", "xaudio2_7.dll", "X3DAudio1_7.dll", "d3dcompiler_43.dll", "d3dx11_43.dll"] {
            assert!(from_directx(theirs), "{theirs}");
        }
        for windows in ["xinput1_4.dll", "xinput9_1_0.dll", "xaudio2_9.dll", "d3dcompiler_47.dll", "d3d9.dll", "FreeImage64.dll"] {
            assert!(!from_directx(windows), "{windows}");
        }
        let older = Vpx { program: PathBuf::from(r"C:\VPX\VPinballX64.exe"), version: [10, 8, 0, 1983] };
        let said = missing_said(&older, &["d3dx9_43.dll".into(), "XINPUT1_3.dll".into()]).unwrap();
        assert!(said.starts_with("VPX 10.8.0 needs Microsoft's DirectX End-User Runtime, which isn't on this PC (d3dx9_43.dll, XINPUT1_3.dll)"), "{said}");
        assert!(said.contains(DIRECTX_RUNTIME) && said.contains(&format!("get VPX {MADE_FOR_LINE}")), "{said}");
        let own = missing_said(&older, &["FreeImage64.dll".into()]).unwrap();
        assert!(own.contains("FreeImage64.dll") && !own.contains(DIRECTX_RUNTIME), "{own}");
        assert_eq!(missing_said(&older, &[]), None);
    }

    /// What each VPX program in a folder has Windows load and what of it isn't on this PC:
    /// `VPI_VPX_FOLDER=<VPX's folder> cargo test -p library --lib vpx_programs_libraries -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn vpx_programs_libraries() {
        let folder = PathBuf::from(std::env::var("VPI_VPX_FOLDER").expect("VPI_VPX_FOLDER"));
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("vpinball")) {
                let imports = imports_of(&std::fs::read(&p).unwrap());
                println!("{}: {} libraries, missing {:?}", p.display(), imports.len(), missing_libraries(&p, runtime_path().as_deref()));
                // the version and kind the app tells it by
                let version = program_version(&p);
                let standalone = version.map(|version| Vpx { program: p.clone(), version }.standalone());
                println!("  version {version:?}, standalone {standalone:?}");
            }
        }
    }

    #[test]
    fn windows_stopping_vpx_as_it_loads_told_in_words() {
        assert_eq!(stopped_loading(0xC000_0135_u32 as i32).as_deref(), Some("VPX couldn't start: a file it needs isn't on this PC (Windows' code 0xC0000135)"));
        assert!(stopped_loading(0xC000_0139_u32 as i32).is_some());
        assert_eq!(stopped_loading(0), None);
        assert_eq!(stopped_loading(1), None);
        // a crash during play is VPX's log's to tell
        assert_eq!(stopped_loading(0xC000_0005_u32 as i32), None);
    }

    #[test]
    fn the_newest_automatic_build_found_in_githubs_lists() {
        let runs = r#"{"total_count": 2, "workflow_runs": [{"id": 44255688327, "run_number": 6445}, {"id": 44251321441}]}"#;
        assert_eq!(run_ids(runs), [44255688327, 44251321441]);
        assert!(run_ids("not json").is_empty());
        let made = r#"{"total_count": 5, "artifacts": [
            {"id": 1, "name": "VPinballX-10.8.1-6921-bdbccaf30-windows-x64-Release.zip", "size_in_bytes": 5, "expired": false, "digest": "sha256:aa"},
            {"id": 2, "name": "VPinballX_GL-10.8.1-6921-bdbccaf30-windows-x64-Release.zip", "size_in_bytes": 5, "expired": false, "digest": "sha256:bb"},
            {"id": 3, "name": "VPinballX_BGFX-10.8.1-6921-bdbccaf30-windows-x86-Release.zip", "size_in_bytes": 5, "expired": false, "digest": "sha256:cc"},
            {"id": 4, "name": "VPinballX_BGFX-10.8.1-6921-bdbccaf30-windows-x64-Debug.zip", "size_in_bytes": 5, "expired": false, "digest": "sha256:dd"},
            {"id": 14406868244, "name": "VPinballX_BGFX-10.8.1-6921-bdbccaf30-windows-standalone-x64-Release.zip", "size_in_bytes": 120000000, "expired": false, "digest": "sha256:5A1E"},
            {"id": 14406868243, "name": "VPinballX_BGFX-10.8.1-6921-bdbccaf30-windows-x64-Release.zip", "size_in_bytes": 130262029, "expired": false, "digest": "sha256:3FE5"}]}"#;
        let r = bgfx_in(made, "10.8.1", Kind::Regular).unwrap();
        assert_eq!(
            (r.tag.as_str(), r.url.as_str(), r.size, r.sha256.as_str(), r.prerelease),
            ("v10.8.1-6921-bdbccaf30", "https://nightly.link/vpinball/vpinball/actions/artifacts/14406868243.zip", 130_262_029, "3fe5", true)
        );
        assert_eq!(r.title, "VPX 10.8.1 build 6921, an automatic build of VPX's code");
        // the standalone build: its own zip, its tag kept apart from the regular one's
        let s = bgfx_in(made, "10.8.1", Kind::Standalone).unwrap();
        assert_eq!((s.tag.as_str(), s.url.as_str(), s.sha256.as_str()), ("v10.8.1-6921-bdbccaf30-standalone", "https://nightly.link/vpinball/vpinball/actions/artifacts/14406868244.zip", "5a1e"));
        assert_eq!(s.title, "VPX 10.8.1 build 6921, an automatic build of VPX's code, standalone");
        assert!(bgfx_in(made, "10.9.0", Kind::Regular).is_none());
        assert!(bgfx_in(&made.replace(r#""expired": false, "digest": "sha256:3FE5""#, r#""expired": true, "digest": "sha256:3FE5""#), "10.8.1", Kind::Regular).is_none());
        assert!(bgfx_in(&made.replace(r#""digest": "sha256:3FE5""#, r#""digest": null"#), "10.8.1", Kind::Regular).is_none());
    }

    #[test]
    fn an_add_on_whose_library_is_gone_is_told() {
        let top = std::env::temp_dir().join(format!("vpi-addons-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let program = top.join("VPinballX_BGFX64.exe");
        for (folder, id) in [("pup", "PUP"), ("b2s", "B2S")] {
            let dir = top.join("plugins").join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("plugin.cfg"), format!("[configuration]\nid = \"{id}\"\nname = \"x\"\n\n[libraries]\nwindows.x86 = \"plugin-{folder}.dll\"\nwindows.x64 = \"plugin-{folder}64.dll\"\n")).unwrap();
            std::fs::write(dir.join(format!("plugin-{folder}64.dll")), b"x").unwrap();
        }
        assert!(addons_gone(&program).is_empty());
        // one taken away: the file VPX loads in this program, whatever else is in its folder
        let pup = top.join("plugins").join("pup").join("plugin-pup64.dll");
        std::fs::remove_file(&pup).unwrap();
        assert_eq!(addons_gone(&program), [Gone { id: "PUP".into(), file: pup }]);
        // a VPX without add-ons has none to lose
        assert!(addons_gone(&top.join("nowhere").join("VPinballX64.exe")).is_empty());
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn vpxs_newest_release_found_where_the_one_before_is_taken_down() {
        // VPX's releases page as GitHub lists it: 10.9.0 beta 2, its files named anew, over beta 1,
        // whose files were taken down, over 10.8.0
        let file = |name: &str, size: u64, digest: &str| serde_json::json!({ "name": name, "state": "uploaded", "size": size, "digest": digest, "browser_download_url": format!("https://github.com/vpinball/vpinball/releases/download/v10.9.0-7328-01908a0fb/{name}") });
        let beta2 = serde_json::json!({ "tag_name": "v10.9.0-7328-01908a0fb", "name": "Visual Pinball X 10.9.0 Beta 2", "draft": false, "prerelease": true, "assets": [
            file("VPinballX-Legacy_GL-10.9.0-7328-01908a0fb-windows-x64-Release.zip", 122_789_691, "sha256:3810"),
            file("VPinballX-Legacy_BGFX-10.9.0-7328-01908a0fb-windows-x86-Release.zip", 123_263_634, "sha256:c4a4"),
            file("VPinballX-Legacy_BGFX-10.9.0-7328-01908a0fb-windows-x64-Release.zip", 128_282_184, "sha256:CFEA"),
            file("VPinballX-10.9.0-7328-01908a0fb-dev-third-party-windows-x64-Release.zip", 5, "sha256:0000"),
            file("VPinballX-10.9.0-7328-01908a0fb-windows-x64-Release.zip", 123_671_367, "sha256:bd07"),
            file("VPinballX-10.9.0-7328-01908a0fb-linux-x64-Release.tar.gz", 5, "sha256:1111")
        ] });
        let beta1 = serde_json::json!({ "tag_name": "v10.9.0-7267-6a54969e2", "name": "Visual Pinball X 10.9.0 Beta 1", "draft": false, "prerelease": true, "assets": [] });
        let older = serde_json::json!({ "tag_name": "v10.8.0-2051-28dd6c3", "name": "Visual Pinball X 10.8.0", "draft": false, "prerelease": false, "assets": [{ "name": "VPinballX_GL-10.8.0-2051-28dd6c3-Release-win-x64.zip", "state": "uploaded", "size": 1 }] });
        let page = serde_json::json!([beta2, beta1, older]).to_string();
        let standalone = release_in(&page, "10.9.0", Kind::Standalone).unwrap();
        assert_eq!((standalone.zip.as_str(), standalone.size, standalone.sha256.as_str()), ("VPinballX-10.9.0-7328-01908a0fb-windows-x64-Release.zip", 123_671_367, "bd07"));
        assert_eq!((standalone.tag.as_str(), standalone.title.as_str()), ("v10.9.0-7328-01908a0fb-standalone", "VPX 10.9.0 Beta 2 (build 7328), standalone"));
        assert!(standalone.url.ends_with("/v10.9.0-7328-01908a0fb/VPinballX-10.9.0-7328-01908a0fb-windows-x64-Release.zip"));
        let regular = release_in(&page, "10.9.0", Kind::Regular).unwrap();
        assert_eq!((regular.zip.as_str(), regular.sha256.as_str(), regular.tag.as_str()), ("VPinballX-Legacy_BGFX-10.9.0-7328-01908a0fb-windows-x64-Release.zip", "cfea", "v10.9.0-7328-01908a0fb"));
        // a release whose files are gone has none to give, though its page is still there
        assert!(zips_of(&beta1).is_empty());
        assert!(release_in(&serde_json::json!([beta1, older]).to_string(), "10.9.0", Kind::Standalone).is_none());
        // before the names changed, `VPinballX-…` was the Direct3D 9 program: never taken for the standalone build
        let before = serde_json::json!({ "assets": [{ "name": "VPinballX-10.8.1-6921-bdbccaf30-windows-x64-Release.zip" }, { "name": "VPinballX_BGFX-10.8.1-6921-bdbccaf30-windows-x64-Release.zip" }] });
        assert!(zip_among(&zips_of(&before), "10.8.1", Kind::Standalone).is_none());
        assert_eq!(zip_among(&zips_of(&before), "10.8.1", Kind::Regular).map(|(_, made)| made), Some("6921-bdbccaf30"));
    }

    #[test]
    fn vpxs_version_read_from_the_text_inside_its_program() {
        assert_eq!(version_text_in(b"\0VPX 10.9.0.7267\0"), Some([10, 9, 0, 7267]));
        // the newest where there are several, from 10.8 on, a build of at least a thousand
        assert_eq!(version_text_in(b"10.8.1.5436\x0010.9.0.7267\0"), Some([10, 9, 0, 7267]));
        assert_eq!(version_text_in(b"Windows 10.0.22621.0 SDK"), None);
        assert_eq!(version_text_in(b"10.9.0.12\0"), None);
        // inside a longer run of digits and dots: not a version of VPX's
        assert_eq!(version_text_in(b"110.9.0.7267\0"), None);
        assert_eq!(version_text_in(b"10.9.0.7267.5\0"), None);
        assert_eq!(version_text_in(b"1.10.9.0.7267\0"), None);
    }

    /// VPX's newest automatic build of each line as GitHub lists them today (`VPI_VPX_LINES`, else
    /// 10.8.1 and 10.9.0), and whether it still keeps the one the app is made for:
    /// `cargo test -p library --lib vpx::tests::on_github_today -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn on_github_today() {
        let lines = std::env::var("VPI_VPX_LINES").unwrap_or_else(|_| "10.8.1,10.9.0".into());
        for line in lines.split(',') {
            for kind in [Kind::Regular, Kind::Standalone] {
                match newest_automatic(line.trim(), kind).unwrap() {
                    Some(r) => {
                        println!("newest {line} {}: {} · {} · {} bytes · {}", kind.words(), r.tag, r.url, r.size, r.sha256);
                        assert_eq!(r.sha256.len(), 64);
                    }
                    None => println!("newest {line} {}: none among the newest runs", kind.words()),
                }
            }
        }
        for kind in [Kind::Regular, Kind::Standalone] {
            println!("build {MADE_FOR} {} still kept: {:?}", kind.words(), made_for_kept(kind));
            println!("the newest release of {MADE_FOR_LINE}: {:?}", newest_release(MADE_FOR_LINE, kind));
        }
    }

    #[test]
    fn vpxs_startup_wizard_set_as_done() {
        let done = |text: &str| with_wizard_done(text).map(|t| vpi_settings::get(&vpi_settings::parse_ini(&t), "Frontend", "SetupDone").map(str::to_string));
        // none set: its section made, the rest kept
        let text = "[Player]\r\nAAFactor = 1.000000\r\n";
        let made = with_wizard_done(text).unwrap();
        assert!(made.starts_with("[Player]\r\nAAFactor = 1.000000\r\n"), "{made}");
        assert_eq!(done(text), Some(Some("1".into())));
        // set off, or to nothing: set
        assert_eq!(done("[Frontend]\nSetupDone = 0\nTheme = \n"), Some(Some("1".into())));
        assert_eq!(done("[Frontend]\nSetupDone = \n"), Some(Some("1".into())));
        // done already: left as it is
        assert_eq!(done("[Frontend]\nSetupDone = 1\n"), None);
    }

    #[test]
    fn vpx_left_to_choose_its_graphics_given_direct3d_11() {
        let drawn_with = |text: &str| with_direct3d11(text).map(|t| vpi_settings::get(&vpi_settings::parse_ini(&t), "Player", "GfxBackend").map(str::to_string));
        // not set, or its own default: left to it, so Direct3D 11, the rest kept
        let text = "[Player]\r\nAAFactor = 1.000000\r\n[Editor]\r\nEnableLog = 1\r\n";
        let set = with_direct3d11(text).unwrap();
        assert!(set.starts_with("[Player]\r\nAAFactor = 1.000000\r\n") && set.ends_with("[Editor]\r\nEnableLog = 1\r\n"), "{set}");
        for left in [text, "", "[Player]\nGfxBackend = \n", "[Player]\nGfxBackend = Default\n"] {
            assert_eq!(drawn_with(left), Some(Some("Direct3D11".into())), "{left}");
        }
        // chosen, by the user or before: left as it is
        for chosen in ["Direct3D11", "Direct3D12", "OpenGL", "Vulkan"] {
            assert_eq!(drawn_with(&format!("[Player]\nGfxBackend = {chosen}\n")), None, "{chosen}");
        }
        assert_eq!(with_direct3d11(&set), None);
    }

    #[test]
    fn the_build_the_app_is_made_for() {
        for kind in [Kind::Regular, Kind::Standalone] {
            let r = made_for(kind);
            assert!(r.zip.contains(&format!("-{MADE_FOR}-")) && r.tag.contains(&format!("-{MADE_FOR}-")));
            // from VPX's release, where its files stay
            assert!(r.url.starts_with(&format!("https://github.com/vpinball/vpinball/releases/download/{MADE_FOR_TAG}/")) && r.url.ends_with(&r.zip));
            assert!(artifact_of(&r.url).is_none());
            assert_eq!(r.sha256.len(), 64);
            assert!(MADE_FOR_TAG.contains(&format!("-{MADE_FOR}-")));
        }
        // each kind's files kept apart when put in
        assert_ne!(made_for(Kind::Regular).tag, made_for(Kind::Standalone).tag);
        // named as VPX names each kind's zip, the one `zip_among` takes of a release's files
        let files: Vec<serde_json::Value> = [Kind::Regular, Kind::Standalone].into_iter().map(|k| serde_json::json!({ "name": made_for(k).zip })).collect();
        for kind in [Kind::Regular, Kind::Standalone] {
            let (file, made) = zip_among(&files.iter().collect::<Vec<_>>(), MADE_FOR_LINE, kind).unwrap();
            assert_eq!((name_of(file), format!("v{MADE_FOR_LINE}-{made}")), (made_for(kind).zip.as_str(), MADE_FOR_TAG.to_string()));
        }
        assert!(older_than_made_for([10, 8, 1, 5436]));
        assert!(older_than_made_for([10, 8, 1, 6758]));
        assert!(older_than_made_for([10, 9, 0, 6955]));
        assert!(older_than_made_for([10, 9, 0, 7267]));
        assert!(!older_than_made_for(MADE_FOR_VERSION));
        // beta 1, whose editor empties a folder, and the builds before its fix; not the one it's made for
        assert!([7267, 7281].iter().all(|&b| editor_empties_folders([10, 9, 0, b]) && older_than_made_for([10, 9, 0, b])));
        assert!(![[10, 9, 0, 7251], [10, 9, 0, 7282], MADE_FOR_VERSION, [10, 8, 1, 5436]].iter().any(|&v| editor_empties_folders(v)));
        assert!(!older_than_made_for([10, 9, 0, MADE_FOR + 1]));
        assert!(!older_than_made_for([10, 8, 0, 2051]));
        assert_eq!(MADE_FOR_LINE, format!("{}.{}.{}", MADE_FOR_VERSION[0], MADE_FOR_VERSION[1], MADE_FOR_VERSION[2]));
    }

    #[test]
    fn a_newer_vpx_put_in_and_the_one_before_put_back() {
        use std::io::Write as _;
        let root = std::env::temp_dir().join(format!("vpi-vpx-install-{}", std::process::id()));
        let (folder, aside) = (root.join("VPX"), root.join("aside"));
        std::fs::create_dir_all(folder.join("scripts")).unwrap();
        std::fs::write(folder.join("scripts").join("core.vbs"), b"10.8.0's").unwrap();
        std::fs::write(folder.join("VPinballX64.exe"), b"10.8.0").unwrap();
        let zip_file = root.join("vpx.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_file).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in [("VPinballX_BGFX64.exe", "10.8.1"), ("scripts/core.vbs", "10.8.1's")] {
            zip.start_file(name, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let came = install(&zip_file, &folder, &aside, &[]).unwrap();
        let after = (std::fs::read_to_string(folder.join("scripts").join("core.vbs")).unwrap(), std::fs::read_to_string(aside.join("scripts").join("core.vbs")).unwrap());
        put_back(&folder, &aside, &|f| std::fs::remove_file(f).map_err(|e| e.to_string())).unwrap();
        let back = std::fs::read_to_string(folder.join("scripts").join("core.vbs")).unwrap();
        let (bgfx_gone, old_kept, aside_gone) = (!folder.join("VPinballX_BGFX64.exe").exists(), folder.join("VPinballX64.exe").is_file(), !aside.exists());
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(came, 2);
        assert_eq!(after, ("10.8.1's".to_string(), "10.8.0's".to_string()));
        assert_eq!(back, "10.8.0's");
        assert!(bgfx_gone && old_kept && aside_gone);
    }

    #[test]
    fn the_add_ons_a_later_vpx_drops_kept_aside_and_put_back() {
        use std::io::Write as _;
        let root = std::env::temp_dir().join(format!("vpi-vpx-addons-{}", std::process::id()));
        let (folder, aside) = (root.join("VPX"), root.join("aside"));
        let file = |rel: &str, text: &str| {
            let p = folder.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        file("plugins/scoreview/plugin-scoreview64.dll", "5436");
        file("plugins/scoreview/layouts/lay.scv", "5436");
        file("plugins/b2s/plugin-b2s64.dll", "5436");
        file("plugins/vpi-achievements/plugin-vpi-achievements64.dll", "ours");
        file("plugins/someone-elses/plugin-x64.dll", "theirs");
        let before: Vec<String> = ["plugins\\scoreview\\plugin-scoreview64.dll", "plugins\\scoreview\\layouts\\lay.scv", "plugins\\b2s\\plugin-b2s64.dll"].map(String::from).to_vec();
        let zip_file = root.join("vpx.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_file).unwrap());
        for (name, text) in [("plugins/b2s/plugin-b2s64.dll", "6625"), ("plugins/nixie/plugin-nixie64.dll", "6625")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        install(&zip_file, &folder, &aside, &before).unwrap();
        let gone = !folder.join("plugins/scoreview").exists();
        let kept = std::fs::read_to_string(aside.join("plugins/scoreview/layouts/lay.scv")).unwrap();
        let stays = (folder.join("plugins/vpi-achievements/plugin-vpi-achievements64.dll").is_file(), folder.join("plugins/someone-elses/plugin-x64.dll").is_file());
        put_back(&folder, &aside, &|f| std::fs::remove_file(f).map_err(|e| e.to_string())).unwrap();
        let back = (std::fs::read_to_string(folder.join("plugins/scoreview/plugin-scoreview64.dll")).unwrap(), std::fs::read_to_string(folder.join("plugins/b2s/plugin-b2s64.dll")).unwrap());
        let _ = std::fs::remove_dir_all(&root);
        assert!(gone && kept == "5436" && stays == (true, true));
        assert_eq!(back, ("5436".to_string(), "5436".to_string()));
    }

    #[cfg(windows)]
    #[test]
    fn a_programs_version_read_as_windows_shows_it() {
        let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
        // Windows' own files carry its build (26100 on Windows 11 24H2), after a version of 6.2
        let kernel = version(&windows.join("System32").join("kernel32.dll")).unwrap();
        assert!(kernel[2] >= 10240, "{kernel:?}");
        assert_eq!(version(&std::env::current_exe().unwrap()), None);
        // VPX 10.8.1's own, where the repository's build folder holds a copy of it
        let vpx = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\vpx-build\vpx-10.8.1-5436\VPinballX\VPinballX_BGFX64.exe");
        if vpx.is_file() {
            assert_eq!(version(&vpx), Some([10, 8, 1, 5436]));
        }
        // VPX 10.9.0 beta 1's two builds, where it holds them: the standalone one carrying its
        // version only as text, and its own VBScript
        let build = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\vpx-build");
        let (regular, standalone) = (build.join(r"vpx-10.9.0-7267\VPinballX_BGFX64.exe"), build.join(r"vpx-10.9.0-7267-standalone\VPinballX_BGFX64.exe"));
        if regular.is_file() && standalone.is_file() {
            assert_eq!(program_version(&regular), Some([10, 9, 0, 7267]));
            assert_eq!(version(&standalone), None);
            assert_eq!(program_version(&standalone), Some([10, 9, 0, 7267]));
            assert!(!Vpx { program: regular, version: [10, 9, 0, 7267] }.standalone());
            assert!(Vpx { program: standalone, version: [10, 9, 0, 7267] }.standalone());
        }
        // beta 2's: its standalone build carries its version as a program does
        let (regular, standalone) = (build.join(r"vpx-10.9.0-7328\VPinballX_BGFX64.exe"), build.join(r"vpx-10.9.0-7328-standalone\VPinballX_BGFX64.exe"));
        if regular.is_file() && standalone.is_file() {
            assert_eq!((program_version(&regular), version(&standalone)), (Some([10, 9, 0, 7328]), Some([10, 9, 0, 7328])));
            assert!(!Vpx { program: regular, version: [10, 9, 0, 7328] }.standalone());
            assert!(Vpx { program: standalone, version: [10, 9, 0, 7328] }.standalone());
        }
    }

    #[test]
    fn the_settings_kept_are_the_playing_vpxs_or_the_newest_with_addons() {
        let v = |version: [u16; 4]| Vpx { program: PathBuf::from(format!("{}.{}.{}", version[0], version[1], version[2])), version };
        let (v109, v1081, v1080) = (v([10, 9, 0, 6948]), v([10, 8, 1, 6758]), v([10, 8, 0, 2058]));
        let all = vec![v109.clone(), v1081.clone(), v1080.clone()];
        // the newest plays; one chosen to play, its own; 10.8.0 chosen, the newest with add-ons
        assert_eq!(settings_of(all.clone(), None), Some(v109.clone()));
        assert_eq!(settings_of(all.clone(), Some("10.8.1")), Some(v1081.clone()));
        assert_eq!(settings_of(all.clone(), Some("10.8.0")), Some(v109.clone()));
        assert_eq!(settings_of(vec![v1081.clone(), v1080.clone()], Some("10.8.0")), Some(v1081));
        // 10.8.0 alone keeps its own settings: none followed
        assert_eq!(settings_of(vec![v1080], None), None);
        assert_eq!(settings_of(Vec::new(), None), None);
    }

    #[test]
    fn the_newest_program_plays_the_renderer_named_first_among_equals() {
        let root = std::env::temp_dir().join(format!("vpi-vpx-find-{}", std::process::id()));
        let (vpx, tables) = (root.join("VPX"), root.join("VPX").join("Tables"));
        std::fs::create_dir_all(&tables).unwrap();
        for name in ["VPinballX64.exe", "VPinballX_GL64.exe", "VPinballX_BGFX64.exe"] {
            std::fs::write(vpx.join(name), b"").unwrap();
        }
        let found = find(&Layout { tables: tables.clone(), ..Layout::under(&root) });
        // 10.8.0's two programs alone: its Direct3D 9 one, as front ends start it, not its OpenGL one
        std::fs::remove_file(vpx.join("VPinballX_BGFX64.exe")).unwrap();
        let older = find(&Layout { tables: tables.clone(), ..Layout::under(&root) });
        let none = newest_in(&[root.join("nothing")]);
        let _ = std::fs::remove_dir_all(&root);
        // carrying no version: the order of PROGRAMS alone, and never played in
        let found = found.unwrap();
        assert_eq!(found.program.file_name().unwrap(), "VPinballX_BGFX64.exe");
        assert_eq!(older.unwrap().program.file_name().unwrap(), "VPinballX64.exe");
        assert!(!found.plays());
        assert!(none.is_none());
        let (new, old) = (Vpx { program: PathBuf::from("BGFX"), version: [10, 8, 1, 5436] }, Vpx { program: PathBuf::from("DX9"), version: [10, 8, 0, 2058] });
        assert!(new.plays() && new.has_addons());
        assert!(old.plays() && !old.has_addons());
        assert!(!Vpx { program: PathBuf::new(), version: [10, 7, 3, 0] }.plays());
        // the line the settings choose, where it's there; else the newest
        let all = vec![new.clone(), old.clone()];
        assert_eq!(choose(all.clone(), Some("10.8.0")), Some(old.clone()));
        assert_eq!(choose(all.clone(), None), Some(new.clone()));
        assert_eq!(choose(all, Some("10.7.4")), Some(new));
        assert_eq!(old.line(), "10.8.0");
    }

    #[test]
    fn a_table_played_as_a_front_end_starts_it() {
        let vpx = Vpx { program: PathBuf::from(r"C:\VPX\VPinballX_BGFX64.exe"), version: [10, 8, 1, 5436] };
        let table = Path::new(r"C:\VPX\Tables\Attack from Mars (Bally 1995)\Attack from Mars (Bally 1995).vpx");
        let args = |c: &Command| c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let own = play_command(&vpx, table, None);
        let test = play_command(&vpx, table, Some(Path::new(r"C:\Test\prefs")));
        assert_eq!(args(&own), ["-Play", &table.to_string_lossy()]);
        assert_eq!(args(&test), ["-PrefPath", r"C:\Test\prefs", "-Play", &table.to_string_lossy()]);
        assert_eq!(own.get_current_dir(), Some(Path::new(r"C:\VPX")));
        assert_eq!(log_file(&vpx, Some(Path::new(r"C:\Test\prefs"))), Some(PathBuf::from(r"C:\Test\prefs\vpinball.log")));
        // 10.8.0 started minimized, as only then it quits after the game; it has no -PrefPath
        let older = Vpx { program: PathBuf::from(r"C:\VPX\VPinballX64.exe"), version: [10, 8, 0, 2058] };
        assert_eq!(args(&play_command(&older, table, Some(Path::new(r"C:\Test\prefs")))), ["-ExtMinimized", "-Play", &table.to_string_lossy()]);
        assert_eq!(log_file(&older, None), Some(PathBuf::from(r"C:\VPX\vpinball.log")));
    }

    #[test]
    fn what_a_game_leaves_found_where_vpx_keeps_it() {
        let root = std::env::temp_dir().join(format!("vpi-vpx-places-{}", std::process::id()));
        let layout = Layout::under(&root);
        let own_folder = layout.tables.join("Attack from Mars (Bally 1995)");
        let in_own = own_folder.join("Attack from Mars (Bally 1995).vpx");
        let flat = layout.tables.join("Black Knight (Williams 1980).vpx");
        std::fs::create_dir_all(own_folder.join("pinmame").join("roms")).unwrap();
        let memory_own = machine_memory_folder(&layout, Some(&in_own));
        let memory_flat = machine_memory_folder(&layout, Some(&flat));
        let _ = std::fs::remove_dir_all(&root);
        // a table bringing its own ROMs keeps its machine's memory beside them
        assert_eq!(memory_own, own_folder.join("pinmame").join("nvram"));
        assert_eq!(memory_flat, layout.vpinmame.join("nvram"));
        assert_eq!(machine_memory_folder(&layout, None), layout.vpinmame.join("nvram"));
        // saved values: the newer builds' ini files, then the older ones' compound files; the table's
        // own folder first, the tables folder's once, VPX's own last
        let places = |name: &str| [own_folder.join("user").join(name), layout.tables.join("user").join(name), root.join("User").join(name)];
        assert_eq!(saved_values(&layout, Some(&in_own)), [places("VPReg.ini"), places("VPReg.stg")].concat());
        assert_eq!(
            saved_values(&layout, Some(&flat)),
            [
                layout.tables.join("user").join("VPReg.ini"),
                root.join("User").join("VPReg.ini"),
                layout.tables.join("user").join("VPReg.stg"),
                root.join("User").join("VPReg.stg")
            ]
        );
    }
}
