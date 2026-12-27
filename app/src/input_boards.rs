//! A cabinet input board VPX names no layout for — CSD's PinOne — given its nudge and plunger in
//! VPX's settings as it first shows (`library::input_boards`): as a game starts with one plugged in,
//! and as the Controls page or cabinet mode reads the controllers. Once for each board: what's
//! changed after is the player's own; its buttons are the player's to map.

use ::library::input_boards::{self as boards, Controller};

/// Before a game: where a PinOne is plugged in that the app hasn't set up yet, the controllers read
/// once (the player's input test, for a moment) and the board set up, so VPX plays the game with it.
/// Nothing is asked of the player while every board plugged in is set up.
pub fn before_play() {
    let present: Vec<(u16, u16)> = present_usb().into_iter().filter(|u| boards::PINONE_USB.contains(u)).collect();
    if present.is_empty() {
        return;
    }
    let done = boards::set_up(&vpi_settings::read_all());
    let unseen = boards::PINONE_USB.iter().any(|u| present.iter().filter(|p| *p == u).count() > done.iter().filter(|id| boards::usb_of(id) == Some(*u)).count());
    if !unseen {
        return;
    }
    match crate::controls::controllers_now() {
        Ok(now) => {
            seen(&now.devices);
        }
        Err(e) => eprintln!("the controllers couldn't be read for a PinOne: {e}"),
    }
}

/// Controllers seen (`devices`): each PinOne not set up yet given its nudge and plunger in VPX's
/// settings, where VPX's settings don't map it already. Whether anything was written. Nothing
/// where no VPX 10.8.1 or newer is there: VPX 10.8.0 reads a board's sensors from settings of its
/// own (`[Player]` `PlungerAxis` and the like), and its settings file stays as it is.
pub fn seen(devices: &[Controller]) -> bool {
    if !vpi_settings::follows_vpx() {
        return false;
    }
    let entries = vpi_settings::read_all();
    let mut done = boards::set_up(&entries);
    let before = done.len();
    let mut changes = Vec::new();
    for board in devices.iter().filter(|d| boards::is_pinone(&d.name)) {
        if done.contains(&board.id) {
            continue;
        }
        let now = boards::with_changes(&entries, &changes);
        let layout = boards::pinone_changes(&now, board);
        if layout.is_empty() {
            eprintln!("{} ({}): VPX's settings map it already, left as they are", board.name, board.id);
        } else {
            eprintln!("{} ({}): its nudge and plunger given in VPX's settings", board.name, board.id);
        }
        changes.extend(layout);
        done.push(board.id.clone());
    }
    if done.len() == before {
        return false;
    }
    changes.push(boards::set_up_change(&done));
    match vpi_settings::save(&changes) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("a PinOne's nudge and plunger couldn't be written in VPX's settings: {e}");
            false
        }
    }
}

/// The USB devices plugged in now, by vendor and product (Windows' configuration manager: its
/// present devices under USB, each `USB\VID_xxxx&PID_xxxx\…`).
#[cfg(windows)]
pub(crate) fn present_usb() -> Vec<(u16, u16)> {
    #[link(name = "cfgmgr32")]
    unsafe extern "system" {
        fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
        fn CM_Get_Device_ID_ListW(filter: *const u16, buffer: *mut u16, len: u32, flags: u32) -> u32;
    }
    const FILTER_ENUMERATOR: u32 = 0x1;
    const FILTER_PRESENT: u32 = 0x100;
    const CR_SUCCESS: u32 = 0;
    let filter: Vec<u16> = "USB".encode_utf16().chain([0]).collect();
    let flags = FILTER_ENUMERATOR | FILTER_PRESENT;
    let mut len = 0u32;
    // SAFETY: the size asked for into a local, the filter a NUL-ended wide string
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), flags) } != CR_SUCCESS || len == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u16; len as usize];
    // SAFETY: a buffer of the size Windows asked for
    if unsafe { CM_Get_Device_ID_ListW(filter.as_ptr(), buffer.as_mut_ptr(), len, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    String::from_utf16_lossy(&buffer).split('\0').filter_map(usb_ids).collect()
}

#[cfg(not(windows))]
pub(crate) fn present_usb() -> Vec<(u16, u16)> {
    Vec::new()
}

/// A USB device's vendor and product from Windows' ID for it: the device itself, its ID its vendor
/// and product alone, not one of its interfaces (`&MI_`) or the parts it lists (`&LAMPARRAY`).
fn usb_ids(instance: &str) -> Option<(u16, u16)> {
    let upper = instance.to_ascii_uppercase();
    let ids = upper.strip_prefix("USB\\")?.split('\\').next()?;
    if ids.split('&').count() != 2 {
        return None;
    }
    let hex = |key: &str| ids.split('&').find_map(|p| p.strip_prefix(key)).and_then(|h| u16::from_str_radix(h, 16).ok());
    Some((hex("VID_")?, hex("PID_")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usb_devices_ids_from_windows_name_for_it() {
        assert_eq!(usb_ids(r"USB\VID_39F5&PID_9208\PINONE-ULTRA-0001"), Some((0x39F5, 0x9208)));
        assert_eq!(usb_ids(r"USB\VID_39F5&PID_9208&MI_00\B&39891160&0&0000"), None);
        assert_eq!(usb_ids(r"USB\VID_046D&PID_C547&LAMPARRAY\A&20F23997&0&2_SLOT00"), None);
        assert_eq!(usb_ids(r"usb\vid_046d&pid_c547\9&3a944ce5&0&2"), Some((0x046D, 0xC547)));
        assert_eq!(usb_ids(r"USB\ROOT_HUB30\5&18297C0C&0&0"), None);
        assert_eq!(usb_ids(r"HID\VID_39F5&PID_9208&MI_00\C&BEB1CD&0&0001"), None);
    }

    /// What this PC has plugged in, and the PinOne boards among them; nothing written.
    #[test]
    #[ignore]
    fn usb_devices_on_this_pc() {
        let present = present_usb();
        println!("{} USB devices: {present:04X?}", present.len());
        println!("PinOne boards: {:04X?}", present.iter().filter(|u| boards::PINONE_USB.contains(u)).collect::<Vec<_>>());
        println!("set up: {:?}", boards::set_up(&vpi_settings::read_all()));
    }
}
