//! Screens known by the maker, model and serial number they report of themselves (their EDID), so
//! each window stays on its own monitor when Windows arranges the screens anew, or swaps the places
//! of two of one model: VPX finds a screen by its name and its place on the desktop (`<name> [x,
//! y]`), and two monitors of one model share a name. Each place VPX's settings name a screen at is
//! remembered with the monitor that was there (`Library\screen-ids.json`), and before a game a
//! place now holding another monitor, or none, is named again where that monitor is now
//! (`screens::fit_moved_before_play`). A monitor reporting no serial number, or the same one as
//! another connected, isn't told apart this way: the place alone counts for it, as before.

use std::collections::BTreeMap;
use std::path::PathBuf;

use vpi_settings::Change;

/// A monitor Windows shows the desktop on: its top-left corner in pixels (as the player lists the
/// screens), and who it is where it says so of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub place: (i32, i32),
    /// Its maker's three letters, its model's number and its serial number, as its EDID gives
    /// them (`SAM0F9C 1129270864 H4ZR500123`); none where it gives no serial number.
    pub id: Option<String>,
}

/// Who a monitor is, from its EDID: `<maker><model>` (`SAM0F9C`) with its serial number, as a
/// number and as text where it gives either; none where it gives neither, as two of one model
/// can't then be told apart, or where the EDID isn't one.
pub fn identity(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 || edid[..8] != [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00] {
        return None;
    }
    // the maker: three letters of five bits each, A as 1
    let m = u16::from_be_bytes([edid[8], edid[9]]);
    let letter = |n: u16| char::from(b'@' + (n & 0x1F) as u8);
    let maker: String = [letter(m >> 10), letter(m >> 5), letter(m)].into_iter().collect();
    let model = u16::from_le_bytes([edid[10], edid[11]]);
    let number = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    // the serial number as text: a display descriptor of kind 0xFF, ended by a line feed
    let text = (0..4)
        .map(|i| &edid[54 + i * 18..72 + i * 18])
        .find(|d| d[..3] == [0, 0, 0] && d[3] == 0xFF)
        .map(|d| String::from_utf8_lossy(&d[5..18]).split('\n').next().unwrap_or_default().trim().to_string())
        .filter(|t| !t.is_empty() && t.chars().any(|c| c != '0'));
    if number == 0 && text.is_none() {
        return None;
    }
    let mut id = format!("{maker}{model:04X}");
    if number != 0 {
        id.push_str(&format!(" {number}"));
    }
    if let Some(t) = text {
        id.push(' ');
        id.push_str(&t);
    }
    Some(id)
}

/// The monitors Windows shows the desktop on now, each with who it is where its EDID says.
#[cfg(windows)]
pub fn monitors() -> Vec<Monitor> {
    crate::b2s_screen::screens().into_iter().map(|(place, number, _)| Monitor { place, id: edid_of(number).as_deref().and_then(identity) }).collect()
}

#[cfg(not(windows))]
pub fn monitors() -> Vec<Monitor> {
    Vec::new()
}

/// The EDID of the monitor showing Windows' screen `\\.\DISPLAY<number>`, as Windows keeps it for
/// the monitor's device: found by the device's path (`\\?\DISPLAY#<model>#<instance>#{…}`) under
/// `HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<model>\<instance>\Device Parameters`.
#[cfg(windows)]
fn edid_of(number: u32) -> Option<Vec<u8>> {
    #[repr(C)]
    struct DisplayDevice {
        cb: u32,
        name: [u16; 32],
        string: [u16; 128],
        flags: u32,
        id: [u16; 128],
        key: [u16; 128],
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    }
    let screen: Vec<u16> = format!(r"\\.\DISPLAY{number}").encode_utf16().chain(Some(0)).collect();
    // the first monitor shown on that screen: DISPLAY_DEVICE_ACTIVE, its device's path asked for
    // (EDD_GET_DEVICE_INTERFACE_NAME)
    let path = (0..8).find_map(|i| {
        let mut d = DisplayDevice { cb: size_of::<DisplayDevice>() as u32, name: [0; 32], string: [0; 128], flags: 0, id: [0; 128], key: [0; 128] };
        // SAFETY: a NUL-terminated name, a DISPLAY_DEVICEW with its size set
        if unsafe { EnumDisplayDevicesW(screen.as_ptr(), i, &mut d, 1) } == 0 {
            return Some(None);
        }
        let len = d.id.iter().position(|&c| c == 0).unwrap_or(d.id.len());
        (d.flags & 1 != 0).then(|| Some(String::from_utf16_lossy(&d.id[..len])))
    })??;
    let mut parts = path.strip_prefix(r"\\?\")?.split('#');
    let (bus, model, instance) = (parts.next()?, parts.next()?, parts.next()?);
    if !bus.eq_ignore_ascii_case("DISPLAY") || model.is_empty() || instance.is_empty() {
        return None;
    }
    registry_bytes(&format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{model}\{instance}\Device Parameters"), "EDID")
}

/// A binary value from `HKEY_LOCAL_MACHINE`.
#[cfg(windows)]
fn registry_bytes(key: &str, value: &str) -> Option<Vec<u8>> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut std::ffi::c_void, size: *mut u32) -> i32;
    }
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    // RRF_RT_REG_BINARY
    const BINARY: u32 = 0x8;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (k, v) = (wide(key), wide(value));
    let mut buffer = vec![0u8; 1024];
    let mut bytes = buffer.len() as u32;
    // SAFETY: NUL-terminated names, a buffer of `bytes` bytes
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), BINARY, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut bytes) };
    (r == 0).then(|| {
        buffer.truncate(bytes as usize);
        buffer
    })
}

/// Who `monitors` names at `place`, where no other connected monitor is the same.
fn told_at(monitors: &[Monitor], place: (i32, i32)) -> Option<&str> {
    let id = monitors.iter().find(|m| m.place == place)?.id.as_deref()?;
    (monitors.iter().filter(|m| m.id.as_deref() == Some(id)).count() == 1).then_some(id)
}

/// Where the monitor `id` is now, where it's connected and the only one so.
fn place_of(monitors: &[Monitor], id: &str) -> Option<(i32, i32)> {
    let mut found = monitors.iter().filter(|m| m.id.as_deref() == Some(id));
    let m = found.next()?;
    found.next().is_none().then_some(m.place)
}

/// The places remembered: each screen setting's value as VPX writes it (`<name> [x, y]`), with who
/// was there.
type Known = BTreeMap<String, String>;

fn file() -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("Library").join("screen-ids.json"))
}

fn read() -> Known {
    file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write(known: &Known) {
    let Some(f) = file() else { return };
    if let Some(folder) = f.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Ok(text) = serde_json::to_vec_pretty(known)
        && let Err(e) = std::fs::write(&f, text)
    {
        eprintln!("the screens' serial numbers couldn't be kept: {e}");
    }
}

/// The screen settings' values in `entries` naming a screen with its place.
fn values_in(entries: &[(String, String, String)]) -> Vec<String> {
    vpi_settings::DISPLAY_SETTINGS
        .iter()
        .filter_map(|(s, k)| vpi_settings::get(entries, s, k))
        .map(|v| v.trim().to_string())
        .filter(|v| vpi_settings::split_display_id(v).is_some())
        .collect()
}

/// What's remembered, brought up to date with what the settings name: a value no setting names
/// forgotten (its place can then mean whichever monitor is there when it's chosen again); one
/// named for the first time, or `chosen` by hand just now, remembered with the monitor at its
/// place. `named`: every value the settings name now.
fn brought_up_to_date(mut known: Known, named: &[String], chosen: &[String], monitors: &[Monitor]) -> Known {
    known.retain(|v, _| named.contains(v));
    for v in named {
        if known.contains_key(v) && !chosen.contains(v) {
            continue;
        }
        let Some((_, x, y)) = vpi_settings::split_display_id(v) else { continue };
        match told_at(monitors, (x, y)) {
            Some(id) => {
                known.insert(v.clone(), id.to_string());
            }
            None if chosen.contains(v) => {
                known.remove(v);
            }
            None => {}
        }
    }
    known
}

/// The monitors at the places the screens have just been saved at, remembered: `values`, the
/// screen settings as saved. Every other settings file's values kept as remembered.
pub fn remember_chosen(values: &[String], others: &[Vec<(String, String, String)>]) {
    let monitors = monitors();
    if monitors.iter().all(|m| m.id.is_none()) {
        return;
    }
    let mut named: Vec<String> = values.to_vec();
    named.extend(others.iter().flat_map(|e| values_in(e)));
    let before = read();
    let known = brought_up_to_date(before.clone(), &named, values, &monitors);
    if known != before {
        write(&known);
    }
}

/// Changes naming each screen setting in `entries` where the monitor remembered at its place is
/// now, where that's elsewhere: by the name the screen there has (`displays`, their names as VPX's
/// settings write them) and its place. `known`: what's remembered.
fn moved_by_id(entries: &[(String, String, String)], displays: &[vpi_settings::Display], monitors: &[Monitor], known: &Known) -> Vec<Change> {
    vpi_settings::DISPLAY_SETTINGS
        .iter()
        .filter_map(|(section, key)| {
            let value = vpi_settings::get(entries, section, key)?.trim();
            let (_, x, y) = vpi_settings::split_display_id(value)?;
            let now = place_of(monitors, known.get(value)?)?;
            if now == (x, y) {
                return None;
            }
            let d = displays.iter().find(|d| (d.x, d.y) == now)?;
            Some(Change::set(section, key, vpi_settings::display_id(&d.name, now.0, now.1)))
        })
        .collect()
}

/// The monitors now, and what's remembered of the places the settings name, for a fit before a
/// game: none where no monitor tells its serial number.
pub struct Fit {
    monitors: Vec<Monitor>,
    known: Known,
}

impl Fit {
    /// The monitors now, and what's remembered brought up to date with every value `files`
    /// (each settings file's entries) name: each place met for the first time remembered with the
    /// monitor there.
    pub fn now(files: &[&[(String, String, String)]]) -> Option<Fit> {
        let monitors = monitors();
        if monitors.iter().all(|m| m.id.is_none()) {
            return None;
        }
        let named: Vec<String> = files.iter().flat_map(|e| values_in(e)).collect();
        let before = read();
        // a place remembered with a monitor that's now elsewhere is kept as it is, to be named again
        let known = brought_up_to_date(before.clone(), &named, &[], &monitors);
        if known != before {
            write(&known);
        }
        Some(Fit { monitors, known })
    }

    /// Whether some setting in `files` names a place the monitor remembered there has left.
    pub fn any_moved(&self, files: &[&[(String, String, String)]]) -> bool {
        files.iter().flat_map(|e| values_in(e)).any(|v| {
            let Some((_, x, y)) = vpi_settings::split_display_id(&v) else { return false };
            self.known.get(&v).and_then(|id| place_of(&self.monitors, id)).is_some_and(|now| now != (x, y))
        })
    }

    /// The changes naming each screen setting in `entries` where its monitor is now.
    pub fn changes(&self, entries: &[(String, String, String)], displays: &[vpi_settings::Display]) -> Vec<Change> {
        moved_by_id(entries, displays, &self.monitors, &self.known)
    }

    /// What's remembered after the settings were named again: each value moved remembered at its
    /// new place, the old forgotten.
    pub fn moved(&mut self, changes: &[(String, String)]) {
        let after = renamed(&self.known, &self.monitors, changes);
        if after != self.known {
            self.known = after;
            write(&self.known);
        }
    }
}

/// What's remembered after settings were named again, each value before and after (`changes`):
/// every value before let go first, as one setting's new value can be another's old (two monitors
/// swapping places), then each new value remembered with the monitor at its place now, where one
/// there is told apart — never carried over from the value before, which a fit by name alone gives
/// to another monitor.
fn renamed(known: &Known, monitors: &[Monitor], changes: &[(String, String)]) -> Known {
    let mut after = known.clone();
    for (from, _) in changes {
        after.remove(from);
    }
    for (_, to) in changes {
        if let Some((_, x, y)) = vpi_settings::split_display_id(to)
            && let Some(id) = told_at(monitors, (x, y))
        {
            after.insert(to.clone(), id.to_string());
        }
    }
    after
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An EDID's first block: a header, the maker and model, a serial number, and a descriptor of
    /// the serial number as text where given.
    fn edid(maker: &str, model: u16, number: u32, text: Option<&str>) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        let b = maker.as_bytes();
        let m = ((b[0] - b'@') as u16) << 10 | ((b[1] - b'@') as u16) << 5 | (b[2] - b'@') as u16;
        e[8..10].copy_from_slice(&m.to_be_bytes());
        e[10..12].copy_from_slice(&model.to_le_bytes());
        e[12..16].copy_from_slice(&number.to_le_bytes());
        // a monitor name descriptor first, as most give
        e[54..59].copy_from_slice(&[0, 0, 0, 0xFC, 0]);
        e[59..72].copy_from_slice(b"C34F791\n     ");
        if let Some(t) = text {
            e[72..77].copy_from_slice(&[0, 0, 0, 0xFF, 0]);
            let mut s = [b' '; 13];
            s[..t.len()].copy_from_slice(t.as_bytes());
            if t.len() < 13 {
                s[t.len()] = b'\n';
            }
            e[77..90].copy_from_slice(&s);
        }
        e
    }

    #[test]
    fn a_monitor_told_by_its_edid() {
        assert_eq!(identity(&edid("SAM", 0x0F9C, 1129270864, Some("H4ZR500123"))).as_deref(), Some("SAM0F9C 1129270864 H4ZR500123"));
        assert_eq!(identity(&edid("DEL", 0xA0F3, 0, Some("7K5Q2N3"))).as_deref(), Some("DELA0F3 7K5Q2N3"));
        assert_eq!(identity(&edid("GSM", 0x5B7F, 501, None)).as_deref(), Some("GSM5B7F 501"));
        // no serial number, or a text of zeros: not told apart
        assert_eq!(identity(&edid("GSM", 0x5B7F, 0, None)), None);
        assert_eq!(identity(&edid("GSM", 0x5B7F, 0, Some("0000000000"))), None);
        // not an EDID
        assert_eq!(identity(&[0u8; 128]), None);
        assert_eq!(identity(&edid("SAM", 1, 2, None)[..100]), None);
    }

    fn entries(pairs: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        pairs.iter().map(|(s, k, v)| (s.to_string(), k.to_string(), v.to_string())).collect()
    }

    fn display(name: &str, x: i32, y: i32) -> vpi_settings::Display {
        vpi_settings::Display { name: name.into(), x, y, width: 1920, height: 1080, density: 1.0, primary: x == 0 && y == 0, size_cm: None }
    }

    #[test]
    fn two_of_one_model_followed_when_they_swap() {
        let a = Monitor { place: (0, 0), id: Some("AOC2460 11".into()) };
        let b = Monitor { place: (1920, 0), id: Some("AOC2460 22".into()) };
        let settings = entries(&[("Player", "PlayfieldDisplay", "2460G5 [0, 0]"), ("Backglass", "BackglassDisplay", "2460G5 [1920, 0]")]);
        let named = values_in(&settings);
        // remembered as first met
        let known = brought_up_to_date(Known::new(), &named, &[], &[a.clone(), b.clone()]);
        assert_eq!(known.get("2460G5 [0, 0]").map(String::as_str), Some("AOC2460 11"));
        // Windows swaps them: each setting named where its own monitor is now
        let swapped = [Monitor { place: (1920, 0), ..a.clone() }, Monitor { place: (0, 0), ..b.clone() }];
        let displays = [display("2460G5", 0, 0), display("2460G5", 1920, 0)];
        let fit = Fit { monitors: swapped.to_vec(), known: brought_up_to_date(known.clone(), &named, &[], &swapped) };
        assert!(fit.any_moved(&[&settings]));
        let changes = fit.changes(&settings, &displays);
        assert_eq!(changes, vec![Change::set("Player", "PlayfieldDisplay", "2460G5 [1920, 0]"), Change::set("Backglass", "BackglassDisplay", "2460G5 [0, 0]")]);
        // as they were: nothing to change
        let fit = Fit { monitors: vec![a.clone(), b.clone()], known: known.clone() };
        assert!(!fit.any_moved(&[&settings]));
        assert!(fit.changes(&settings, &displays).is_empty());
        // what's remembered after the swap's fit: each value with the monitor now at its place,
        // so the next game finds nothing moved
        let pairs: Vec<(String, String)> = changes.iter().map(|c| (vpi_settings::get(&settings, &c.section, &c.name).unwrap().to_string(), c.value.clone().unwrap())).collect();
        let after = renamed(&known, &swapped, &pairs);
        assert_eq!(after.get("2460G5 [1920, 0]").map(String::as_str), Some("AOC2460 11"));
        assert_eq!(after.get("2460G5 [0, 0]").map(String::as_str), Some("AOC2460 22"));
        let refitted = entries(&[("Player", "PlayfieldDisplay", "2460G5 [1920, 0]"), ("Backglass", "BackglassDisplay", "2460G5 [0, 0]")]);
        let fit = Fit { monitors: swapped.to_vec(), known: brought_up_to_date(after, &values_in(&refitted), &[], &swapped) };
        assert!(!fit.any_moved(&[&refitted]));
    }

    #[test]
    fn a_fit_by_name_while_one_is_unplugged_takes_no_monitor_over() {
        let a = Monitor { place: (0, 0), id: Some("AOC2460 11".into()) };
        let known: Known = [("2460G5 [0, 0]".to_string(), "AOC2460 11".to_string()), ("2460G5 [1920, 0]".to_string(), "AOC2460 22".to_string())].into();
        // the second unplugged, its window named where the one of its name is: the first's place
        // stays the first's
        let after = renamed(&known, std::slice::from_ref(&a), &[("2460G5 [1920, 0]".into(), "2460G5 [0, 0]".into())]);
        assert_eq!(after.get("2460G5 [0, 0]").map(String::as_str), Some("AOC2460 11"));
        assert!(!after.contains_key("2460G5 [1920, 0]"));
    }

    #[test]
    fn a_place_forgotten_once_nothing_names_it_and_chosen_anew() {
        let a = Monitor { place: (0, 0), id: Some("AOC2460 11".into()) };
        let b = Monitor { place: (1920, 0), id: Some("AOC2460 22".into()) };
        let known: Known = [("2460G5 [0, 0]".to_string(), "AOC2460 11".to_string()), ("2460G5 [1920, 0]".to_string(), "AOC2460 22".to_string())].into();
        // only the first named now: the second forgotten
        let after = brought_up_to_date(known.clone(), &["2460G5 [0, 0]".into()], &[], &[b.clone(), a.clone()]);
        assert_eq!(after.len(), 1);
        // chosen by hand where the other monitor is now: that one remembered there
        let moved = [Monitor { place: (1920, 0), ..a.clone() }, Monitor { place: (0, 0), ..b.clone() }];
        let after = brought_up_to_date(known, &["2460G5 [0, 0]".into()], &["2460G5 [0, 0]".into()], &moved);
        assert_eq!(after.get("2460G5 [0, 0]").map(String::as_str), Some("AOC2460 22"));
    }

    #[test]
    fn monitors_sharing_a_serial_number_left_to_their_places() {
        let a = Monitor { place: (0, 0), id: Some("AOC2460 1".into()) };
        let b = Monitor { place: (1920, 0), id: Some("AOC2460 1".into()) };
        let named = vec!["2460G5 [0, 0]".to_string()];
        assert!(brought_up_to_date(Known::new(), &named, &[], &[a, b]).is_empty());
    }

    /// This PC's monitors as the app tells them — each one's maker and model, and whether it's told
    /// apart by a serial number (the number itself not printed) — nothing written.
    #[test]
    #[ignore]
    fn monitors_on_this_pc() {
        let all = monitors();
        for m in &all {
            let told = m.id.as_deref().map(|id| (id.split(' ').next().unwrap_or_default(), all.iter().filter(|o| o.id == m.id).count() == 1));
            match told {
                Some((model, true)) => println!("{:?}: {model}, told apart by its serial number", m.place),
                Some((model, false)) => println!("{:?}: {model}, its serial number shared with another connected", m.place),
                None => println!("{:?}: no serial number reported", m.place),
            }
        }
    }
}
