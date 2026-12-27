//! Real DMD panels plugged in by USB, told by their USB IDs, for VPX's own DMD add-on (`[Plugin.
//! DMDUtil]`), which sends the score display to a panel only of the kinds its settings switch on
//! (`ZeDMD`, `PIN2DMD`, `Pixelcade`, `PinDMD3`, each off until set). A PIN2DMD has an ID of its own,
//! so one plugged in is set up by itself before a game, once; a ZeDMD is built on a USB chip many
//! other boards use — a cabinet's LED strip controller among them, which VPX's search for a ZeDMD
//! would reset — so one is only said on the Picture page, where the player switches it on; a
//! Pixelcade or a PinDMD3 has no ID to tell it by.

use serde::Serialize;

/// PIN2DMD's own USB ID, as libdmdutil finds the panel.
pub const PIN2DMD_USB: (u16, u16) = (0x0314, 0xE457);

/// The USB chips a ZeDMD is built on, as libzedmd looks for one: the ESP32-S3's own USB, and the
/// serial bridges ESP32 boards carry.
pub const ZEDMD_CHIPS: [((u16, u16), &str); 4] = [
    ((0x303A, 0x1001), "an ESP32-S3’s own USB"),
    ((0x1A86, 0x55D3), "a CH343 serial chip"),
    ((0x1A86, 0x7523), "a CH340 serial chip"),
    ((0x10C4, 0xEA60), "a CP210x serial chip"),
];

/// A panel plugged in, as the Picture page says it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    /// The setting switching its kind on in VPX's DMD add-on: `PIN2DMD`, `ZeDMD`.
    pub kind: &'static str,
    /// Told by an ID of its own; else a chip it may be built on.
    pub sure: bool,
    /// The chip, where not sure.
    pub chip: Option<&'static str>,
}

/// The panels among the USB devices `present` (vendor, product): a PIN2DMD for sure, a ZeDMD
/// perhaps, once each.
pub fn among(present: &[(u16, u16)]) -> Vec<Panel> {
    let mut out = Vec::new();
    if present.contains(&PIN2DMD_USB) {
        out.push(Panel { kind: "PIN2DMD", sure: true, chip: None });
    }
    if let Some((_, chip)) = ZEDMD_CHIPS.iter().find(|(id, _)| present.contains(id)) {
        out.push(Panel { kind: "ZeDMD", sure: false, chip: Some(chip) });
    }
    out
}

/// The panels plugged in now.
pub fn plugged_in() -> Vec<Panel> {
    among(&crate::input_boards::present_usb())
}

/// The changes setting VPX's DMD add-on up for a sure panel plugged in, once for each kind: the
/// add-on on and that kind on, where VPX's own PinMAME add-on plays the machines (with the classic
/// VPinMAME, its own display device drives a panel, and two programs can't both hold it). Kept as
/// done in `[VPI]` `DmdPanelsSetUp`, so what the player changes after stays theirs.
fn set_up_changes(entries: &[(String, String, String)], panels: &[Panel]) -> Vec<vpi_settings::Change> {
    let own_pinmame = vpi_settings::get(entries, "Plugin.PinMAME", "Enable").and_then(vpi_settings::vpx_bool) == Some(true);
    if !own_pinmame {
        return Vec::new();
    }
    let done: Vec<String> = vpi_settings::get(entries, "VPI", "DmdPanelsSetUp").unwrap_or_default().split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
    let new: Vec<&Panel> = panels.iter().filter(|p| p.sure && !done.iter().any(|d| d.eq_ignore_ascii_case(p.kind))).collect();
    if new.is_empty() {
        return Vec::new();
    }
    let mut changes = vec![vpi_settings::Change::set("Plugin.DMDUtil", "Enable", 1)];
    changes.extend(new.iter().map(|p| vpi_settings::Change::set("Plugin.DMDUtil", p.kind, 1)));
    let all: Vec<String> = done.into_iter().chain(new.iter().map(|p| p.kind.to_string())).collect();
    changes.push(vpi_settings::Change::set("VPI", "DmdPanelsSetUp", all.join(",")));
    changes
}

/// Before a game in a VPX with add-ons: a PIN2DMD plugged in for the first time given VPX's DMD
/// add-on, so the game's score display shows on it.
pub fn before_play() {
    if !vpi_settings::follows_vpx() {
        return;
    }
    let panels = plugged_in();
    if panels.is_empty() {
        return;
    }
    let changes = set_up_changes(&vpi_settings::read_all(), &panels);
    if changes.is_empty() {
        return;
    }
    match vpi_settings::save(&changes) {
        Ok(()) => eprintln!("a PIN2DMD plugged in: VPX's DMD add-on set up to show the score display on it"),
        Err(e) => eprintln!("a PIN2DMD plugged in, but VPX's DMD add-on couldn't be set up for it: {e}"),
    }
}

/// The DMD panels plugged in, for the Picture page.
#[tauri::command]
pub async fn dmd_panels() -> Vec<Panel> {
    tauri::async_runtime::spawn_blocking(plugged_in).await.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(pairs: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        pairs.iter().map(|(s, k, v)| (s.to_string(), k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn panels_told_by_their_usb_ids() {
        assert!(among(&[(0x046D, 0xC547)]).is_empty());
        assert_eq!(among(&[(0x0314, 0xE457)]), vec![Panel { kind: "PIN2DMD", sure: true, chip: None }]);
        let maybe = among(&[(0x10C4, 0xEA60), (0x1A86, 0x7523)]);
        assert_eq!(maybe.len(), 1);
        assert_eq!((maybe[0].kind, maybe[0].sure), ("ZeDMD", false));
    }

    #[test]
    fn a_pin2dmd_set_up_once_where_vpxs_pinmame_plays() {
        let pin2dmd = among(&[PIN2DMD_USB]);
        let own = entries(&[("Plugin.PinMAME", "Enable", "1")]);
        let changes = set_up_changes(&own, &pin2dmd);
        assert_eq!(
            changes,
            vec![
                vpi_settings::Change::set("Plugin.DMDUtil", "Enable", 1),
                vpi_settings::Change::set("Plugin.DMDUtil", "PIN2DMD", 1),
                vpi_settings::Change::set("VPI", "DmdPanelsSetUp", "PIN2DMD"),
            ]
        );
        // set up before: what the player has since is theirs
        let done = entries(&[("Plugin.PinMAME", "Enable", "1"), ("VPI", "DmdPanelsSetUp", "PIN2DMD"), ("Plugin.DMDUtil", "Enable", "0")]);
        assert!(set_up_changes(&done, &pin2dmd).is_empty());
        // the classic VPinMAME plays the machines: its own display device drives the panel
        assert!(set_up_changes(&entries(&[("Plugin.PinMAME", "Enable", "0")]), &pin2dmd).is_empty());
        assert!(set_up_changes(&[], &pin2dmd).is_empty());
        // a ZeDMD's chip alone sets nothing up
        assert!(set_up_changes(&own, &among(&[(0x10C4, 0xEA60)])).is_empty());
    }
}
