//! BAM's own settings file, `BAM\bam.cfg` beside Future Pinball, read and changed in place: its keys
//! — each a printable character in quotes (`"Q"`) or a Windows virtual-key code in decimal (`192`,
//! the key under Esc), as BAM's manual gives them, 9999 for none — and the folders its screenshots
//! go in. BAM's own menu writes it too (its Redefine keys); the rest of BAM's settings are binary
//! files of its own (`default.cfg`, a table's `cfg\<table>.cfg`, `Reality.dat`), which only its menu
//! changes. Ours.

use std::path::{Path, PathBuf};

/// BAM's keys in its settings file, in its order, each with its name in words — what BAM's manual
/// says of it, else its own name made plain — and, for its menu's own keys, what BAM moves and
/// chooses with where none is set (its manual: the arrows move, Enter chooses).
pub const KEYS: [(&str, &str, Option<&str>); 19] = [
    ("Menu", "BAM's menu", None),
    ("Menu2", "BAM's menu, a second key", None),
    ("Left", "Left, in BAM's menu", Some("Left arrow")),
    ("Right", "Right, in BAM's menu", Some("Right arrow")),
    ("Up", "Up, in BAM's menu", Some("Up arrow")),
    ("Down", "Down, in BAM's menu", Some("Down arrow")),
    ("Enter", "Choose, in BAM's menu", Some("Enter")),
    ("Snapshot", "Screenshot", None),
    ("3DSwitch", "Stereo 3D on or off", None),
    ("SaveXML", "Save XML", None),
    ("HeadTracking", "Head tracking on or off", None),
    ("ForceArcadeMode", "Force Arcade Mode on or off", None),
    ("SwitchToNextBall", "Next ball", None),
    ("SwitchToPrevBall", "Previous ball", None),
    ("RoomOnOff", "The room on or off", None),
    ("Cam", "Camera", None),
    ("Overlay", "The overlay on or off", None),
    ("BallShadows", "Ball shadows on or off", None),
    ("OverlayAspectFix", "Overlay Aspect Fix on or off", None),
];

/// The folders BAM's screenshots go in (its manual: if both are the same, the backbox's take the
/// playfield's place).
pub const FOLDERS: [(&str, &str); 2] = [("SnapShotPath", "Playfield screenshots"), ("SnapShotBackboxPath", "Backbox screenshots")];

/// A key left without one, as BAM writes it.
pub const NONE: &str = "9999";

/// BAM's settings file's bytes as text: UTF-8 where they're UTF-8 beyond plain ASCII, else Windows'
/// older text, as an old Windows program like BAM writes it (each byte one character, as Latin-1
/// reads it, so every byte is written back as it was); whether it's UTF-8.
pub fn decode(bytes: &[u8]) -> (String, bool) {
    if !bytes.is_ascii()
        && let Ok(s) = std::str::from_utf8(bytes)
    {
        return (s.to_string(), true);
    }
    (bytes.iter().map(|&b| char::from(b)).collect(), false)
}

/// Text written back as BAM's settings file was (`utf8`, else Windows' older text); none where a
/// character has no place in Windows' older text (a folder named in another alphabet).
pub fn encode(text: &str, utf8: bool) -> Option<Vec<u8>> {
    if utf8 {
        return Some(text.as_bytes().to_vec());
    }
    text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect()
}

/// BAM's settings file in Future Pinball's folder (`folder`).
pub fn file_in(folder: &Path) -> PathBuf {
    folder.join("BAM").join("bam.cfg")
}

/// The settings in BAM's settings file (`text`), each `Name = value`, the value as written.
pub fn read(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('=')?;
            let name = name.trim();
            (!name.is_empty() && !name.starts_with([';', '#'])).then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// A setting's value in `entries`, by its name (as BAM writes it, case aside).
pub fn value_in<'a>(entries: &'a [(String, String)], name: &str) -> Option<&'a str> {
    entries.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

/// BAM's settings file (`text`) with `name` set to `value`, as written: its line changed in place,
/// else one added at the end, the file's own line ends kept.
pub fn with(text: &str, name: &str, value: &str) -> String {
    let end = if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" };
    let line = format!("{name} = {value}");
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| match l.split_once('=') {
            Some((n, _)) if !found && n.trim().eq_ignore_ascii_case(name) => {
                found = true;
                line.clone()
            }
            _ => l.to_string(),
        })
        .collect();
    if !found {
        out.push(line);
    }
    let mut joined = out.join(end);
    joined.push_str(end);
    joined
}

/// A key's Windows virtual-key code, as BAM's settings file writes it: a character in quotes, or a
/// code in decimal; none for no key (9999).
pub fn key_of(value: &str) -> Option<u16> {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        let mut chars = inner.chars();
        let (c, None) = (chars.next()?, chars.next()) else { return None };
        return code_of_char(c);
    }
    v.parse::<u16>().ok().filter(|&k| k != 0 && v != NONE && k < 256)
}

/// A printable character's virtual-key code, on a US keyboard's layout.
fn code_of_char(c: char) -> Option<u16> {
    Some(match c {
        'a'..='z' | 'A'..='Z' | '0'..='9' => c.to_ascii_uppercase() as u16,
        ' ' => 32,
        ';' | ':' => 186,
        '=' | '+' => 187,
        ',' | '<' => 188,
        '-' | '_' => 189,
        '.' | '>' => 190,
        '/' | '?' => 191,
        '`' | '~' => 192,
        '[' | '{' => 219,
        '\\' | '|' => 220,
        ']' | '}' => 221,
        '\'' | '"' => 222,
        _ => return None,
    })
}

/// A key as BAM's settings file takes it: a letter or digit in quotes, as BAM writes them, any other
/// key by its virtual-key code; none, 9999.
pub fn written(code: Option<u16>) -> String {
    match code {
        Some(k @ (48..=57 | 65..=90)) => format!("\"{}\"", char::from(k as u8)),
        Some(k) => k.to_string(),
        None => NONE.to_string(),
    }
}

/// A key's name, as a keyboard shows it (a US keyboard's).
pub fn key_name(code: u16) -> String {
    let named = match code {
        8 => "Backspace",
        9 => "Tab",
        13 => "Enter",
        16 => "Shift",
        17 => "Ctrl",
        18 => "Alt",
        19 => "Pause",
        20 => "Caps Lock",
        27 => "Esc",
        32 => "Space",
        33 => "Page Up",
        34 => "Page Down",
        35 => "End",
        36 => "Home",
        37 => "Left arrow",
        38 => "Up arrow",
        39 => "Right arrow",
        40 => "Down arrow",
        44 => "Print Screen",
        45 => "Insert",
        46 => "Delete",
        106 => "Num *",
        107 => "Num +",
        109 => "Num -",
        110 => "Num .",
        111 => "Num /",
        144 => "Num Lock",
        145 => "Scroll Lock",
        160 => "Left Shift",
        161 => "Right Shift",
        162 => "Left Ctrl",
        163 => "Right Ctrl",
        164 => "Left Alt",
        165 => "Right Alt",
        186 => ";",
        187 => "=",
        188 => ",",
        189 => "-",
        190 => ".",
        191 => "/",
        192 => "~ (under Esc)",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        48..=57 | 65..=90 => return char::from(code as u8).to_string(),
        96..=105 => return format!("Num {}", code - 96),
        112..=135 => return format!("F{}", code - 111),
        _ => return format!("Key {code}"),
    };
    named.to_string()
}

/// A key's DirectInput code, as the app presses it (`0x80` for an extended key): the key at the
/// virtual-key code's place on a US keyboard.
pub fn dik_of(code: u16) -> Option<u8> {
    const LETTERS: [u8; 26] = [
        0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C,
    ];
    Some(match code {
        65..=90 => LETTERS[usize::from(code - 65)],
        49..=57 => (code - 49) as u8 + 0x02,
        48 => 0x0B,
        112..=121 => (code - 112) as u8 + 0x3B,
        122 => 0x57,
        123 => 0x58,
        8 => 0x0E,
        9 => 0x0F,
        13 => 0x1C,
        16 | 160 => 0x2A,
        161 => 0x36,
        17 | 162 => 0x1D,
        163 => 0x9D,
        18 | 164 => 0x38,
        165 => 0xB8,
        20 => 0x3A,
        27 => 0x01,
        32 => 0x39,
        33 => 0xC9,
        34 => 0xD1,
        35 => 0xCF,
        36 => 0xC7,
        37 => 0xCB,
        38 => 0xC8,
        39 => 0xCD,
        40 => 0xD0,
        44 => 0xB7,
        45 => 0xD2,
        46 => 0xD3,
        96 => 0x52,
        97 => 0x4F,
        98 => 0x50,
        99 => 0x51,
        100 => 0x4B,
        101 => 0x4C,
        102 => 0x4D,
        103 => 0x47,
        104 => 0x48,
        105 => 0x49,
        106 => 0x37,
        107 => 0x4E,
        109 => 0x4A,
        110 => 0x53,
        111 => 0xB5,
        144 => 0x45,
        145 => 0x46,
        186 => 0x27,
        187 => 0x0D,
        188 => 0x33,
        189 => 0x0C,
        190 => 0x34,
        191 => 0x35,
        192 => 0x29,
        219 => 0x1A,
        220 => 0x2B,
        221 => 0x1B,
        222 => 0x28,
        _ => return None,
    })
}

/// The DirectInput code of the key that opens BAM's menu in Future Pinball's folder (`folder`): its
/// second key, else its first, as its settings file has them; Q where it says neither, as BAM is
/// set up (`future_pinball::BAM_MENU_KEY`).
pub fn menu_key(folder: &Path) -> u8 {
    let text = std::fs::read(file_in(folder)).map(|b| decode(&b).0).unwrap_or_default();
    let entries = read(&text);
    ["Menu2", "Menu"]
        .iter()
        .find_map(|name| value_in(&entries, name).and_then(key_of).and_then(dik_of))
        .unwrap_or(crate::future_pinball::BAM_MENU_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "Menu = 192\r\nMenu2 = \"Q\"\r\nLeft = 9999\r\nSnapshot = 44\r\nCam = \"C\"\r\nSnapShotPath = \r\n";

    #[test]
    fn bams_keys_read_as_its_file_writes_them() {
        let entries = read(FILE);
        assert_eq!(value_in(&entries, "Menu").and_then(key_of), Some(192));
        assert_eq!(value_in(&entries, "menu2").and_then(key_of), Some(81));
        assert_eq!(value_in(&entries, "Left").and_then(key_of), None);
        assert_eq!(value_in(&entries, "Snapshot").and_then(key_of), Some(44));
        assert_eq!(value_in(&entries, "SnapShotPath"), Some(""));
        assert_eq!(key_name(192), "~ (under Esc)");
        assert_eq!(key_name(44), "Print Screen");
        assert_eq!(key_name(81), "Q");
        assert_eq!(key_name(114), "F3");
        // the menu's key pressed by its place: Q, the key under Esc
        assert_eq!(dik_of(81), Some(0x10));
        assert_eq!(dik_of(192), Some(0x29));
        assert_eq!(dik_of(38), Some(0xC8));
    }

    #[test]
    fn a_key_written_as_bam_writes_it_its_line_changed_in_place() {
        assert_eq!(written(Some(73)), "\"I\"");
        assert_eq!(written(Some(192)), "192");
        assert_eq!(written(None), "9999");
        let changed = with(FILE, "Menu2", &written(Some(73)));
        assert!(changed.contains("Menu2 = \"I\"\r\n") && changed.contains("Menu = 192\r\n") && !changed.contains("\"Q\""), "{changed}");
        assert_eq!(changed.lines().count(), FILE.lines().count());
        // a setting the file hasn't, added at its end
        let added = with(FILE, "BallShadows", "66");
        assert!(added.ends_with("BallShadows = 66\r\n"), "{added}");
        // quoted characters other than letters: their keys on a US keyboard
        assert_eq!(key_of("\"~\""), Some(192));
        assert_eq!(key_of("\"q\""), Some(81));
    }

    #[test]
    fn bams_file_written_back_byte_for_byte_in_its_own_text() {
        // Windows' older text, as BAM writes it: a folder with an accent kept exactly
        let older = b"Menu = 192\r\nSnapShotPath = C:\\Jos\xe9\\shots\r\n";
        let (text, utf8) = decode(older);
        assert!(!utf8 && text.contains("Jos\u{e9}"));
        assert_eq!(encode(&text, utf8).as_deref(), Some(&older[..]));
        // a key changed, the rest as it was
        let changed = encode(&with(&text, "Menu", "\"I\""), utf8).unwrap();
        assert!(changed.windows(5).any(|w| w == b"Jos\xe9\\"));
        // a folder Windows' older text can't hold: refused
        assert_eq!(encode("SnapShotPath = C:\\\u{41f}\u{438}\u{43d}", false), None);
        // UTF-8 kept as UTF-8
        let (text, utf8) = decode("SnapShotPath = C:\\Jos\u{e9}".as_bytes());
        assert!(utf8 && encode(&text, utf8).unwrap() == "SnapShotPath = C:\\Jos\u{e9}".as_bytes());
    }
}
