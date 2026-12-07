// Follows Visual Pinball X (license:GPLv3+), build 7210 (commit bdc38aad2): its PinUP add-on's
// displays file — plugins/pup/PUPManager.cpp (LoadDisplays, CommitOverlayDoc) — read since build
// 6269 (commit cb456fb1c).
// Copyright (C) 2000-2026 Visual Pinball development team and contributors.
// This port is also GPL-3.0-or-later.

//! A PinUP pack's displays file (`displays.pup`, at the pack's top): where VPX's own PinUP add-on
//! draws the table's score display over the pack's windows, from build 6269 on, as VPX's menu
//! sets them in game ("Modify displays.pup"). A JSON list, `Displays`, of `{ Target, Source, X, Y,
//! W, H }` — the window (`Backglass`, also what anything else counts as, `ScoreView` or `Topper`),
//! the display (empty: the table's own DMD) and its place in that window's pixels from its top left
//! — with looks of their own (`Style`, `Dots`, `Tint`, `Glass`); a bare list read the same. VPX
//! writes the whole file again, four spaces deep. Here only the place of the table's own DMD over
//! the backglass window is set or taken out, everything else in the file kept as it is.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The file's name at the pack's top.
pub const FILE_NAME: &str = "displays.pup";

/// The first VPX build whose PinUP add-on reads the file (VPX's cb456fb1c).
pub const FROM_BUILD: u16 = 6269;

/// The file in a pack's folder: the one there whatever its letters' case, as VPX finds it, else
/// where it would be.
pub fn file_in(pack: &Path) -> PathBuf {
    std::fs::read_dir(pack)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(FILE_NAME)))
        .unwrap_or_else(|| pack.join(FILE_NAME))
}

/// Whether an entry is the table's own DMD over the backglass window, as VPX reads one: its window
/// `Backglass`, or none, or a name it doesn't know; its display empty or none.
fn is_backglass_dmd(entry: &Value) -> bool {
    let Some(e) = entry.as_object() else { return false };
    let target = e.get("Target").and_then(Value::as_str).unwrap_or("Backglass");
    let window = !target.eq_ignore_ascii_case("ScoreView") && !target.eq_ignore_ascii_case("Topper");
    window && e.get("Source").and_then(Value::as_str).unwrap_or("").is_empty()
}

/// A whole number of an entry, as VPX reads it (`value("X", 0)`: a number, else 0).
fn number(e: &Map<String, Value>, key: &str) -> i32 {
    e.get(key).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))).and_then(|v| i32::try_from(v).ok()).unwrap_or(0)
}

/// The file's list of displays: its `Displays`, or the file itself where it's a bare list.
fn list(json: &Value) -> Option<&Vec<Value>> {
    match json {
        Value::Object(o) => o.get("Displays").and_then(Value::as_array),
        Value::Array(a) => Some(a),
        _ => None,
    }
}

/// The table's own DMD's place over the backglass window, where the file has one: left, top, width
/// and height.
pub fn backglass_place(text: &[u8]) -> Option<[i32; 4]> {
    let json: Value = serde_json::from_slice(text).ok()?;
    let e = list(&json)?.iter().find(|e| is_backglass_dmd(e))?.as_object()?;
    Some([number(e, "X"), number(e, "Y"), number(e, "W"), number(e, "H")])
}

/// The file with the table's own DMD placed over the backglass window at `place` — the first entry
/// for it, else a new one at the end — or taken out (`None`: every entry for it), everything else
/// as it was; written as VPX writes it. None where the file's there but isn't one VPX reads.
pub fn with_backglass_place(before: Option<&[u8]>, place: Option<[i32; 4]>) -> Option<Vec<u8>> {
    let mut json: Value = match before.filter(|b| !b.iter().all(u8::is_ascii_whitespace)) {
        Some(b) => serde_json::from_slice(b).ok()?,
        None => Value::Object(Map::new()),
    };
    let displays = match &mut json {
        Value::Object(o) => {
            let d = o.entry("Displays").or_insert_with(|| Value::Array(Vec::new()));
            d.as_array_mut()?
        }
        Value::Array(a) => a,
        _ => return None,
    };
    match place {
        Some([x, y, w, h]) => match displays.iter_mut().find(|e| is_backglass_dmd(e)).and_then(Value::as_object_mut) {
            Some(e) => {
                for (key, v) in [("X", x), ("Y", y), ("W", w), ("H", h)] {
                    e.insert(key.into(), v.into());
                }
            }
            None => {
                let mut e = Map::new();
                e.insert("Target".into(), "Backglass".into());
                e.insert("Source".into(), "".into());
                for (key, v) in [("X", x), ("Y", y), ("W", w), ("H", h)] {
                    e.insert(key.into(), v.into());
                }
                displays.push(Value::Object(e));
            }
        },
        None => displays.retain(|e| !is_backglass_dmd(e)),
    }
    let mut out = Vec::new();
    let mut writer = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b"    "));
    serde::Serialize::serialize(&json, &mut writer).ok()?;
    Some(out)
}

/// Whether a file holds anything once the table's own DMD over the backglass is taken out: none
/// left, it can go.
pub fn holds_others(text: &[u8]) -> bool {
    serde_json::from_slice::<Value>(text).ok().and_then(|j| list(&j).map(|l| l.iter().any(|e| !is_backglass_dmd(e)))).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_set_and_read_as_vpx_reads_it() {
        let made = with_backglass_place(None, Some([566, 885, 787, 194])).unwrap();
        let text = String::from_utf8(made.clone()).unwrap();
        assert!(text.starts_with("{\n    \"Displays\": [\n        {\n"), "{text}");
        assert_eq!(backglass_place(&made), Some([566, 885, 787, 194]));
        // moved: the same entry, nothing added
        let moved = with_backglass_place(Some(&made), Some([10, 20, 30, 40])).unwrap();
        let v: Value = serde_json::from_slice(&moved).unwrap();
        assert_eq!(list(&v).unwrap().len(), 1);
        assert_eq!(backglass_place(&moved), Some([10, 20, 30, 40]));
    }

    #[test]
    fn the_rest_of_a_file_is_kept() {
        // VPX's own: another display on the score view, a look and a glass on the backglass's
        let vpx = br#"{
    "Displays": [
        { "H": 120, "Source": "", "Target": "ScoreView", "W": 480, "X": 0, "Y": 0 },
        { "Glass": { "Image": "PUPDisplays/glass.png" }, "H": 100, "Source": "", "Style": "Neon Plasma", "Target": "backglass", "W": 400, "X": 1, "Y": 2 }
    ]
}"#;
        assert_eq!(backglass_place(vpx), Some([1, 2, 400, 100]));
        let after = with_backglass_place(Some(vpx), Some([5, 6, 7, 8])).unwrap();
        let v: Value = serde_json::from_slice(&after).unwrap();
        let l = list(&v).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["Target"], "ScoreView");
        assert_eq!(l[1]["Style"], "Neon Plasma");
        assert_eq!(l[1]["Glass"]["Image"], "PUPDisplays/glass.png");
        assert_eq!(backglass_place(&after), Some([5, 6, 7, 8]));
        // taken out: the score view's left
        let out = with_backglass_place(Some(&after), None).unwrap();
        assert_eq!(backglass_place(&out), None);
        assert!(holds_others(&out));
        assert!(!holds_others(&with_backglass_place(None, Some([1, 1, 1, 1])).unwrap()));
    }

    #[test]
    fn a_bare_list_and_another_display_read_as_vpx_reads_them() {
        // a bare list is a list; a display of another source isn't the table's own DMD
        let bare = br#"[ { "Source": "ctrl://other/display", "X": 1, "Y": 1, "W": 1, "H": 1 }, { "X": 3, "Y": 4, "W": 50, "H": 20 } ]"#;
        assert_eq!(backglass_place(bare), Some([3, 4, 50, 20]));
        let after = with_backglass_place(Some(bare), Some([9, 9, 90, 30])).unwrap();
        assert!(serde_json::from_slice::<Value>(&after).unwrap().is_array());
        assert_eq!(backglass_place(&after), Some([9, 9, 90, 30]));
        // a file that isn't VPX's left alone
        assert_eq!(with_backglass_place(Some(b"not json"), Some([1, 1, 1, 1])), None);
    }
}
