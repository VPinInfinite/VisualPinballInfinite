//! Windows' graphics preference for the VPX that plays, on a PC with more than one graphics chip — a
//! laptop's own beside its fast one. VPX's BGFX builds don't ask NVIDIA's or AMD's drivers for the
//! fast one (`NvOptimusEnablement` and `AmdPowerXpressRequestHighPerformance` are exported by its
//! Direct3D 9 build alone, `VPApp.cpp`), so Windows hands them the power-saving one unless told
//! otherwise, and a table on a large screen runs at a fraction of its pace there. Where the user
//! hasn't chosen one for the program (Windows' Settings › System › Display › Graphics, kept as
//! `GpuPreference` under the program's path in `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`:
//! `0` Windows deciding, `1` power saving, `2` high performance), high performance is set before a
//! game, the rest of the program's entry kept. Ours.

use std::path::Path;

const KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const PREFERENCE: &str = "GpuPreference";

/// A program's entry's graphics preference, where one is there: `0`, `1` or `2`.
fn preference_in(entry: &str) -> Option<&str> {
    entry.split(';').filter_map(|p| p.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(PREFERENCE)).map(|(_, v)| v.trim())
}

/// A program's entry with high performance set, where its preference isn't chosen (none, or Windows
/// deciding): what to write, `None` where it's left as it is. Its other settings kept, each ending
/// in `;` as Windows writes them.
fn with_high_performance(entry: Option<&str>) -> Option<String> {
    let entry = entry.unwrap_or("");
    if preference_in(entry).is_some_and(|v| v != "0") {
        return None;
    }
    let mut out: String = entry
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty() && !p.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(PREFERENCE)))
        .map(|p| format!("{p};"))
        .collect();
    out.push_str(&format!("{PREFERENCE}=2;"));
    Some(out)
}

/// The graphics chips Windows' Direct3D sees, Windows' own software one left out.
#[cfg(windows)]
fn graphics_chips() -> usize {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    // SAFETY: COM calls on interfaces DXGI hands back, each checked
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return 0 };
    let mut chips = 0;
    for i in 0.. {
        // SAFETY: as above; the enumeration ends with an error past the last one
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
        // SAFETY: as above
        if let Ok(desc) = unsafe { adapter.GetDesc1() }
            && desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
        {
            chips += 1;
        }
    }
    chips
}

#[cfg(not(windows))]
fn graphics_chips() -> usize {
    1
}

/// Before a game: high performance set for VPX's program (`program`) where the PC has more than one
/// graphics chip and its preference isn't chosen, said in the app's log.
pub fn before_play(program: &Path) {
    if graphics_chips() < 2 {
        return;
    }
    let name = program.display().to_string();
    let was = registry::read_text(KEY, &name);
    let Some(now) = with_high_performance(was.as_deref()) else { return };
    match registry::write_text(KEY, &name, &now) {
        Ok(()) => eprintln!("Windows' graphics preference for {name}: high performance, the PC's fast graphics chip, as none was chosen for it"),
        Err(e) => eprintln!("Windows' graphics preference for {name} wasn't set: {e}"),
    }
}

/// The graphics preference chosen for `program`, as the player's graphics check takes it; none
/// where Windows decides.
pub fn chosen(program: &Path) -> Option<&'static str> {
    match registry::read_text(KEY, &program.display().to_string()).as_deref().and_then(preference_in) {
        Some("1") => Some("power-saving"),
        Some("2") => Some("high-performance"),
        _ => None,
    }
}

/// Windows' graphics preference for `program`, in words, with the PC's count of graphics chips: for
/// a problem report.
pub fn said(program: &Path) -> String {
    let chips = graphics_chips();
    let entry = registry::read_text(KEY, &program.display().to_string());
    let preference = match entry.as_deref().and_then(preference_in) {
        Some("2") => "high performance",
        Some("1") => "power saving",
        _ => "Windows decides",
    };
    format!("{preference} ({chips} graphics chip{})", if chips == 1 { "" } else { "s" })
}

#[cfg(windows)]
mod registry {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(hkey: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
        fn RegSetKeyValueW(hkey: isize, sub_key: *const u16, value: *const u16, kind: u32, data: *const c_void, len: u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A text in the user's `key`, where it's there.
    pub fn read_text(key: &str, name: &str) -> Option<String> {
        let (key, n) = (wide(key), wide(name));
        let mut text = vec![0u16; 1024];
        let mut bytes = (text.len() * 2) as u32;
        // SAFETY: NUL-ended names; a buffer of `bytes` bytes for a text
        (unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut bytes) } == 0).then(|| {
            let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
            String::from_utf16_lossy(&text[..len])
        })
    }

    /// A text set in the user's `key`, the key made where it isn't there.
    pub fn write_text(key: &str, name: &str, text: &str) -> Result<(), String> {
        let (key, n, w) = (wide(key), wide(name), wide(text));
        // SAFETY: NUL-ended names; the text's bytes and length
        let done = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), n.as_ptr(), REG_SZ, w.as_ptr().cast(), (w.len() * 2) as u32) };
        if done == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(done).to_string()) }
    }
}

#[cfg(not(windows))]
mod registry {
    pub fn read_text(_key: &str, _name: &str) -> Option<String> {
        None
    }

    pub fn write_text(_key: &str, _name: &str, _text: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{preference_in, with_high_performance};

    #[test]
    fn high_performance_set_only_where_none_is_chosen() {
        // none yet, or Windows deciding: high performance, the entry's other settings kept
        assert_eq!(with_high_performance(None).as_deref(), Some("GpuPreference=2;"));
        assert_eq!(with_high_performance(Some("GpuPreference=0;")).as_deref(), Some("GpuPreference=2;"));
        assert_eq!(with_high_performance(Some("SwapEffectUpgradeEnable=1;")).as_deref(), Some("SwapEffectUpgradeEnable=1;GpuPreference=2;"));
        assert_eq!(with_high_performance(Some("GpuPreference=0;VRROptimizeEnable=0;")).as_deref(), Some("VRROptimizeEnable=0;GpuPreference=2;"));
        // chosen by the user: left as it is
        assert_eq!(with_high_performance(Some("GpuPreference=1;")), None);
        assert_eq!(with_high_performance(Some("GpuPreference=2;SwapEffectUpgradeEnable=1;")), None);
        assert_eq!(preference_in("SwapEffectUpgradeEnable=1;GpuPreference=1;"), Some("1"));
    }

    /// This PC's graphics chips and Windows' preference for a program: `VPI_PROGRAM=<VPX's program>
    /// cargo test -p app graphics_preference_on_this_pc -- --ignored --nocapture` (nothing written).
    #[test]
    #[ignore]
    fn graphics_preference_on_this_pc() {
        let program = std::path::PathBuf::from(std::env::var_os("VPI_PROGRAM").unwrap_or_else(|| r"C:\vPinball\VisualPinball\VPinballX_BGFX64.exe".into()));
        println!("{}: {}", program.display(), super::said(&program));
    }
}
