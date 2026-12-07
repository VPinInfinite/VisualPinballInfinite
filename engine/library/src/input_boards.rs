//! Cabinet input boards VPX names no layout of its own for, given their nudge and plunger in VPX's
//! settings — as VPX gives the boards it knows theirs as they show (its `SDLInputHandler`:
//! Pinscape's plunger and accelerometer). CSD's PinOne boards: their accelerometer nudging as VPX's
//! intent sensor and their plunger as a plunger sensor, on the axes the boards report them on unless
//! set otherwise in CSD's tool (X and Y the nudge, Z the plunger; Y the other way round, as CSD's
//! guide turns VPX 10.8's normal mounting off for it). Their buttons are left to the player's own
//! mapping: which number a button sends is the board's own setting, CSD's products number them
//! differently, and a board set to send keys sends VPX's keys already. A board is set up once, as it
//! first shows: what's changed after is the player's own.

use vpi_settings::Change;

/// A controller as the player's input test lists it: VPX's name for it in its settings
/// (`SDLJoy_<GUID>_<n>`) and SDL's name for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    pub id: String,
    pub name: String,
}

/// The USB vendor and product of CSD's PinOne boards: the PinOne Ultra's, then the first PinOne's.
pub const PINONE_USB: [(u16, u16); 2] = [(0x39F5, 0x9208), (0x0E8F, 0x9207)];

/// Whether a controller is one of CSD's PinOne boards, by SDL's name for it (the PinOne Ultra's
/// "PinOne V2", the first PinOne's). In its Xbox mode a board names itself an Xbox controller,
/// which VPX gives a gamepad's layout.
pub fn is_pinone(name: &str) -> bool {
    name.contains("PinOne")
}

/// A joystick's axis as VPX numbers its elements: 0x200 on.
const AXIS: u16 = 0x200;

/// One g, VPX's scale for an accelerometer's axis (its Pinscape layout's).
const ONE_G: f32 = 9.80665;

/// The USB vendor and product a controller's name in VPX's settings holds: SDL's GUID's vendor and
/// product words, low byte first, after the bus and the name's checksum.
pub fn usb_of(id: &str) -> Option<(u16, u16)> {
    let guid = id.strip_prefix("SDLJoy_")?.get(..32)?;
    let word = |at: usize| guid.get(at..at + 4).and_then(|w| u16::from_str_radix(w, 16).ok()).map(u16::swap_bytes);
    Some((word(8)?, word(16)?))
}

/// The boards the app has set up, by VPX's names for them (`[VPI]` `InputBoardsSetUp`).
pub fn set_up(entries: &[(String, String, String)]) -> Vec<String> {
    vpi_settings::get(entries, "VPI", "InputBoardsSetUp").map(|v| v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// The setting saying which boards the app has set up.
pub fn set_up_change(ids: &[String]) -> Change {
    Change::set("VPI", "InputBoardsSetUp", ids.join(";"))
}

/// A setting as the file has it, an empty one too (`None` where it isn't there).
fn raw<'a>(entries: &'a [(String, String, String)], section: &str, name: &str) -> Option<&'a str> {
    entries.iter().rev().find(|(s, n, _)| s.eq_ignore_ascii_case(section) && n.eq_ignore_ascii_case(name)).map(|e| e.2.trim())
}

/// Whether VPX's settings name a controller already: a mapping or a sensor on it, or its own lines.
pub fn named(entries: &[(String, String, String)], id: &str) -> bool {
    entries.iter().any(|(s, n, v)| s.eq_ignore_ascii_case("Input") && (n.starts_with(&format!("Device.{id}.")) || v.split(['|', '&', ';']).any(|w| w.trim() == id)))
}

/// The changes giving a PinOne board (`board`) its nudge and plunger in VPX's settings (`entries`):
/// a nudge sensor and a plunger sensor of its own after those the file has, and the board's own
/// lines as VPX keeps them for a controller it maps. None where the settings name the board already.
pub fn pinone_changes(entries: &[(String, String, String)], board: &Controller) -> Vec<Change> {
    let id = board.id.as_str();
    if named(entries, id) {
        return Vec::new();
    }
    let mut changes = Vec::new();
    let count = |name: &str| vpi_settings::int(entries, "Input", name, 0, 100).unwrap_or(0);
    let nudge = count("NudgeSensorCount");
    changes.push(Change::set("Input", "NudgeSensorCount", nudge + 1));
    changes.push(Change::set("Input", &format!("Mapping.Nudge{nudge}.Type"), 1));
    changes.push(Change::set("Input", &format!("Mapping.Nudge{nudge}.Strength"), "1.0"));
    changes.push(Change::set("Input", &format!("Mapping.Nudge{nudge}.CabWeight"), "113.0"));
    changes.push(Change::set("Input", &format!("Mapping.Nudge{nudge}.AccX"), sensor(id, AXIS, 'A', ONE_G)));
    changes.push(Change::set("Input", &format!("Mapping.Nudge{nudge}.AccY"), sensor(id, AXIS | 1, 'A', -ONE_G)));
    let plunger = count("PlungerSensorCount");
    changes.push(Change::set("Input", "PlungerSensorCount", plunger + 1));
    changes.push(Change::set("Input", &format!("Mapping.Plunger{plunger}.Position"), sensor(id, AXIS | 2, 'P', 1.0)));
    // the controller listed and named, as VPX keeps a controller it maps, for its menu to name it
    // while it isn't plugged in
    let devices = raw(entries, "Input", "Devices").unwrap_or("");
    changes.push(Change::set("Input", "Devices", if devices.is_empty() { id.to_string() } else { format!("{devices};{id}") }));
    let number = id.rsplit('_').next().filter(|n| n.chars().all(|c| c.is_ascii_digit())).unwrap_or("1");
    changes.push(Change::set("Input", &format!("Device.{id}.Name"), format!("{} #{number}", board.name)));
    changes.push(Change::set("Input", &format!("Device.{id}.Type"), 2));
    changes
}

/// A sensor's mapping as VPX writes one (`PhysicsSensor::GetMappingString`): the controller, its
/// axis, the kind of reading, then its dead zone, scale and limit as C's `%f` writes them.
fn sensor(id: &str, axis: u16, kind: char, scale: f32) -> String {
    format!("{id};{axis};{kind};{:.6};{:.6};{:.6}", 0.0, scale, 1.0)
}

/// Settings with changes made to them, as the file reads after they're written.
pub fn with_changes(entries: &[(String, String, String)], changes: &[Change]) -> Vec<(String, String, String)> {
    let mut out = entries.to_vec();
    for c in changes {
        out.retain(|(s, n, _)| !(s.eq_ignore_ascii_case(&c.section) && n.eq_ignore_ascii_case(&c.name)));
        if let Some(v) = &c.value {
            out.push((c.section.clone(), c.name.clone(), v.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "SDLJoy_03006481f53900000892000000000000_1";

    fn board() -> Controller {
        Controller { id: ID.into(), name: "PinOne V2".into() }
    }

    #[test]
    fn a_boards_usb_ids_from_its_name_in_vpxs_settings() {
        assert_eq!(usb_of(ID), Some((0x39F5, 0x9208)));
        assert_eq!(usb_of("SDLJoy_0300fa675e040000130b000009057801_1"), Some((0x045E, 0x0B13)));
        assert_eq!(usb_of("Key"), None);
        assert_eq!(usb_of("SDLJoy_0300_1"), None);
        assert!(PINONE_USB.contains(&usb_of(ID).unwrap()));
    }

    #[test]
    fn a_pinones_nudge_and_plunger_after_vpxs_own() {
        let file = "[Input]
NudgeSensorCount = 2
PlungerSensorCount = 2
Devices = Key;SDLJoy_pad_1;OpenXR
Mapping.LeftFlipper = Key;225 | SDLJoy_pad_1;514;o;-0.300000
Mapping.Nudge0.Type = 0
";
        let entries = vpi_settings::parse_ini(file);
        let changes = pinone_changes(&entries, &board());
        let after = vpi_settings::parse_ini(&vpi_settings::edit(file, &changes));
        let get = |name: &str| vpi_settings::get(&after, "Input", name).unwrap_or("").to_string();
        // its sensors after the file's own
        assert_eq!(get("NudgeSensorCount"), "3");
        assert_eq!(get("Mapping.Nudge2.Type"), "1");
        assert_eq!(get("Mapping.Nudge2.AccX"), format!("{ID};512;A;0.000000;9.806650;1.000000"));
        assert_eq!(get("Mapping.Nudge2.AccY"), format!("{ID};513;A;0.000000;-9.806650;1.000000"));
        assert_eq!(get("PlungerSensorCount"), "3");
        assert_eq!(get("Mapping.Plunger2.Position"), format!("{ID};514;P;0.000000;1.000000;1.000000"));
        assert_eq!(get("Mapping.Nudge0.Type"), "0");
        // its buttons left to the player: the actions as they were
        assert_eq!(get("Mapping.LeftFlipper"), "Key;225 | SDLJoy_pad_1;514;o;-0.300000");
        assert!(changes.iter().all(|c| !c.name.starts_with("Mapping.") || c.name.starts_with("Mapping.Nudge") || c.name.starts_with("Mapping.Plunger")));
        // the board listed and named as VPX keeps a controller it maps
        assert_eq!(get("Devices"), format!("Key;SDLJoy_pad_1;OpenXR;{ID}"));
        assert_eq!(get(&format!("Device.{ID}.Name")), "PinOne V2 #1");
        assert_eq!(get(&format!("Device.{ID}.Type")), "2");
        // named now: nothing more
        assert!(named(&after, ID));
        assert!(pinone_changes(&after, &board()).is_empty());
    }

    #[test]
    fn a_board_vpxs_settings_name_already_left_as_it_is() {
        let entries = vpi_settings::parse_ini(&format!("[Input]\nMapping.Plunger0.Position = {ID};514;P;0.000000;1.000000;1.000000\n"));
        assert!(pinone_changes(&entries, &board()).is_empty());
        let entries = vpi_settings::parse_ini(&format!("[Input]\nDevice.{ID}.NoAutoLayout = 1\n"));
        assert!(pinone_changes(&entries, &board()).is_empty());
        // another controller's name holding it isn't it
        assert!(!named(&vpi_settings::parse_ini(&format!("[Input]\nMapping.Start = {ID}2;5\n")), ID));
    }

    #[test]
    fn two_boards_each_their_own_sensors() {
        let second = Controller { id: ID.replace("_1", "_2"), name: "PinOne V2".into() };
        let entries = vpi_settings::parse_ini("[Input]\n");
        let first = pinone_changes(&entries, &board());
        let between = with_changes(&entries, &first);
        let then = pinone_changes(&between, &second);
        let after = with_changes(&between, &then);
        assert_eq!(vpi_settings::get(&after, "Input", "NudgeSensorCount"), Some("2"));
        assert_eq!(vpi_settings::get(&after, "Input", "Mapping.Plunger1.Position"), Some(format!("{};514;P;0.000000;1.000000;1.000000", second.id).as_str()));
        assert_eq!(vpi_settings::get(&after, "Input", &format!("Device.{}.Name", second.id)), Some("PinOne V2 #2"));
    }

    /// What a board would be given in this PC's VPX's settings, nothing written:
    /// `VPI_BOARD_ID=<VPX's name for it> VPI_BOARD_NAME=<SDL's>` (the player's input test lists both).
    #[test]
    #[ignore]
    fn a_board_set_up_on_this_pc() {
        let (Ok(id), Ok(name)) = (std::env::var("VPI_BOARD_ID"), std::env::var("VPI_BOARD_NAME")) else {
            println!("VPI_BOARD_ID and VPI_BOARD_NAME name the board");
            return;
        };
        let entries = vpi_settings::read_all();
        println!("set up already: {:?}", set_up(&entries));
        for c in pinone_changes(&entries, &Controller { id, name }) {
            println!("[{}] {} = {}", c.section, c.name, c.value.unwrap_or_default());
        }
    }

    #[test]
    fn the_boards_set_up_read_and_written() {
        assert!(set_up(&[]).is_empty());
        let change = set_up_change(&[ID.to_string(), "SDLJoy_x_1".to_string()]);
        let entries = with_changes(&[], &[change]);
        assert_eq!(set_up(&entries), [ID.to_string(), "SDLJoy_x_1".to_string()]);
        assert!(is_pinone("PinOne V2") && is_pinone("Clev Soft PinOne") && !is_pinone("Xbox 360 Controller"));
    }
}
