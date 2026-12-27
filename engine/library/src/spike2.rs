//! SPIKE 2 VPX (Adam Bergh's, MIT): Stern's SPIKE 2 games played in VPX — from its 1.0, through
//! VPMU, VPX's add-on for the machines PinMAME doesn't run (`crate::vpmu`), a table made for VPMU
//! paired in its own library with the player's card or VPMU set; before, the machine's own program
//! run beside VPX, in a Linux of its own under WSL 2, from tables it prepared (`plays_through`). It
//! isn't part of the app, nor shipped with it: found where its installer puts it; which card or set
//! goes with which table read from its own library; a game started through the launcher it gives
//! front ends, so its own settings play it (the set made from the card, the Stern LCD, the cabinet's
//! lights, VR). Ours.

use std::path::{Path, PathBuf};

/// Where its releases are, for a PC without it.
pub const DOWNLOADS: &str = "https://github.com/ajbergh/spike2-vpx/releases/latest";

/// Its installer's record among Windows' installed programs: Inno Setup's, its `AppId` with `_is1`.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SPIKE2-VPX_is1";

/// The folder its installer puts it in: under Program Files before its 1.0, under the user's own
/// Programs folder since (`%LOCALAPPDATA%\Programs`).
pub const FOLDER: &str = "SPIKE 2 VPX";

/// The launcher it gives front ends, in its folder.
pub const LAUNCHER: &str = "Play-Spike2Vpx.ps1";

/// Whether `folder` holds it: its launcher there.
pub fn is_install(folder: &Path) -> bool {
    folder.join(LAUNCHER).is_file()
}

/// Whether a table's script plays through it (read without its comments): the system script it puts
/// beside a table it prepares, `PADSPIKE2.vbs`, loaded in VPinMAME's place, or its controller,
/// `Spike2Vpx.Controller`. Pinball Asset Decryptor's own controller alone isn't taken: a table made
/// for it may be another machine's.
pub fn plays_through(script: &str) -> bool {
    let low = script.to_lowercase();
    low.contains("padspike2.vbs") || low.contains("spike2vpx.controller")
}

/// A card it pairs with a table: the game as it reads it from the card (`godzilla_le`), the card's
/// image — from its 1.0, the VPMU set made from it, or the set the player gave — and the table: from
/// its 1.0 a table made for VPMU (`vpmu`), before, the one it prepared for the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub title: String,
    pub card: PathBuf,
    pub table: PathBuf,
    pub vpmu: bool,
}

/// Its own settings, where it keeps its pairings: `setup.json` in its folder of `%LOCALAPPDATA%`.
pub fn settings_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Spike2Vpx").join("setup.json"))
}

/// The pairings its settings' text holds (`games`): each with its game, its card and its table —
/// from its 1.0 a row's VPMU table (`vpmu_table`), before, the table it prepared (`table`), which
/// its 1.0 keeps in an older row it hasn't paired again; a row without them, or a text that isn't
/// its settings, left out.
pub fn pairings_in(text: &str) -> Vec<Pairing> {
    let Ok(settings) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    settings
        .get("games")
        .and_then(|g| g.as_array())
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let text = |key: &str| row.get(key).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
            let (table, vpmu) = match text("vpmu_table") {
                Some(t) => (t, true),
                None => (text("table")?, false),
            };
            Some(Pairing { title: text("title")?.to_string(), card: PathBuf::from(text("image")?), table: PathBuf::from(table), vpmu })
        })
        .collect()
}

/// Its pairings as it keeps them now, read each time they're asked for: they change as a card is
/// imported or a table chosen in its own window.
pub fn pairings() -> Vec<Pairing> {
    settings_file().and_then(|f| std::fs::read(f).ok()).map(|b| pairings_in(&String::from_utf8_lossy(&b))).unwrap_or_default()
}

/// The pairing that plays `table`: the one whose table it is, by its path — Windows' case and
/// separators let differ, else the same file however each names it.
pub fn pairing_for<'a>(pairings: &'a [Pairing], table: &Path) -> Option<&'a Pairing> {
    let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let wanted = plain(table);
    pairings.iter().find(|p| plain(&p.table) == wanted).or_else(|| {
        let real = std::fs::canonicalize(table).ok()?;
        pairings.iter().find(|p| std::fs::canonicalize(&p.table).is_ok_and(|t| t == real))
    })
}

/// Whether a version of it (`1.0.0-beta2`) plays through VPMU, as every one from its 1.0 does, its
/// own engine gone: the tables an older one prepared don't play in it.
pub fn plays_vpmu(version: &str) -> bool {
    version.trim().trim_start_matches('v').split(['.', '-']).next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|major| major >= 1)
}

/// Its version as its installer put it beside it (`VERSION`, from its 1.0), where it's there.
pub fn version_in(folder: &Path) -> Option<String> {
    std::fs::read_to_string(folder.join("VERSION")).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && v.len() < 40)
}

/// Windows PowerShell, as its own launch scripts start its launcher.
fn powershell() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// The command that plays a paired table as the launch scripts it exports for front ends do: its
/// launcher with the card, the table and the game, so its own settings play it. It prints how far
/// the start has come, a line at a time, and lasts until VPX has quit; a problem comes on its error
/// output as `SPIKE 2 VPX: <what>`. In VR (`vr`) by its launcher's own switch, which its 1.0 has.
pub fn play_command(folder: &Path, pairing: &Pairing, vr: bool) -> std::process::Command {
    let mut command = std::process::Command::new(powershell());
    command
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(folder.join(LAUNCHER))
        .arg("-Card")
        .arg(&pairing.card)
        .arg("-Table")
        .arg(&pairing.table)
        .arg("-AppGame")
        .arg(&pairing.title)
        .current_dir(folder);
    if vr {
        command.arg("-Vr");
    }
    command
}

/// Its own window — where a card is imported, a table prepared and paired, its screens and the
/// Stern LCD set — as its Start menu shortcut starts it.
pub fn open_command(folder: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(folder.join("python").join("pythonw.exe"));
    command.arg(folder.join("Spike2Vpx.pyw")).current_dir(folder);
    command
}

/// The VPX it starts, as its own settings choose it (`vpx_exe`): none where they don't say.
pub fn vpx_in(text: &str) -> Option<PathBuf> {
    let settings = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).ok()?;
    settings.get("vpx_exe").and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Stern's card downloads by the board they're for, as Stern names them: a SPIKE 2 game's
/// `<game>-<version>.Release.<size>.sdcard.raw.zip` (or the image inside, `….sdcard.raw`); a SPIKE 3
/// game's `….sdcard-secure.raw.zip`, which SPIKE 2 VPX doesn't play. None for any other file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Spike2,
    Spike3,
}

pub fn card_of(file_name: &str) -> Option<Card> {
    let n = file_name.to_lowercase();
    if n.contains(".sdcard-secure.raw") {
        Some(Card::Spike3)
    } else if n.contains(".sdcard.raw") && (n.ends_with(".zip") || n.ends_with(".raw")) {
        Some(Card::Spike2)
    } else {
        None
    }
}

/// A card download's game as Stern names it, which SPIKE 2 VPX reads from the card: its name before
/// its version (`godzilla_le-1_16_0…` → `godzilla_le`).
pub fn card_game(file_name: &str) -> String {
    file_name.split('-').next().unwrap_or("").trim().to_lowercase()
}

/// A card download's game, as words a table's names may hold: without the edition (`le`, `pro`,
/// `premium`, `home`) and the little words, Stern's short names made whole (`mando`).
pub fn card_words(file_name: &str) -> Vec<String> {
    const LEFT_OUT: [&str; 11] = ["le", "pro", "prem", "premium", "home", "the", "pin", "spike", "and", "of", "60th"];
    card_game(file_name)
        .split('_')
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty() && !LEFT_OUT.contains(w))
        .map(|w| if w == "mando" { "mandalorian".to_string() } else { w.to_string() })
        .collect()
}

/// One of its table maps, as its own code reads them (`padvpx.maps`): a table it prepares for a
/// game's card — the game (its `game`, else its `title`), the words the table's script holds
/// (`detect`) and doesn't (`detect_not`), the release the script declares where the map names one
/// (`table.script_version`: a constant and its values), and the table as the map names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Map {
    pub title: String,
    pub game: String,
    pub detect: Vec<String>,
    pub detect_not: Vec<String>,
    pub release: Option<(String, Vec<String>)>,
    /// The table's name, who made it and where it is, as the map says.
    pub table: String,
    preferred: bool,
}

/// Where its maps are, in its folder.
pub fn maps_folder(folder: &Path) -> PathBuf {
    folder.join("tools").join("spike2_emu").join("vpx")
}

/// A map file's object, another map's wiring under it where it names one (`base_map`, a sibling
/// shadow map: `padlaunch.read_table_map`).
fn map_object(path: &Path) -> Option<serde_json::Map<String, serde_json::Value>> {
    let text = std::fs::read(path).ok()?;
    let mut map = serde_json::from_slice::<serde_json::Value>(&text).ok()?.as_object()?.clone();
    let Some(base) = map.remove("base_map") else { return Some(map) };
    let base = base.as_str().filter(|b| b.ends_with(".shadow.json") && b[..b.len() - 12].chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))?;
    let wiring = serde_json::from_slice::<serde_json::Value>(&std::fs::read(path.with_file_name(base)).ok()?).ok()?.as_object()?.clone();
    if wiring.contains_key("base_map") {
        return None;
    }
    let mut merged = wiring;
    merged.extend(map);
    Some(merged)
}

/// Its table maps, those of SPIKE 2's games, as its own code reads them (`padvpx.maps`): every
/// `*.shadow.json` and `*.vpxmap.json` in its maps' folder by name, a later one of a title over an
/// earlier, the preferred ones first.
pub fn maps(folder: &Path) -> Vec<Map> {
    let dir = maps_folder(folder);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".shadow.json") || n.ends_with(".vpxmap.json"))
        .collect();
    names.sort();
    let mut out: Vec<Map> = Vec::new();
    for name in names {
        let Some(m) = map_object(&dir.join(&name)) else { continue };
        let text = |k: &str| m.get(k).and_then(|v| v.as_str()).map(str::to_string).filter(|v| !v.is_empty());
        if text("platform").is_some_and(|p| !p.eq_ignore_ascii_case("spike2")) {
            continue;
        }
        let words = |k: &str| m.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|w| w.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let title = text("title").unwrap_or_else(|| name.split('.').next().unwrap_or("").to_string());
        let table = m.get("table").and_then(|t| t.as_object());
        let release = table.and_then(|t| t.get("script_version")).and_then(|r| {
            let constant = r.get("constant")?.as_str()?.to_string();
            let values = r.get("values")?.as_array()?.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            Some((constant, values))
        });
        let said = |k: &str| table.and_then(|t| t.get(k)).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
        let named = [said("name").map(str::to_string), said("by").map(|b| format!("by {b}")), said("where").filter(|w| !w.starts_with("not ")).map(|w| format!("({w})"))].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let map = Map { game: text("game").unwrap_or_else(|| title.clone()), title, detect: words("detect"), detect_not: words("detect_not"), release, table: named, preferred: m.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false) };
        out.retain(|o| o.title != map.title);
        out.push(map);
    }
    out.sort_by_key(|m| !m.preferred);
    out
}

/// Whether a map fits a table's script, as its own code tells (`padvpx.fitting`): every word it
/// detects in the script and none it keeps off, whatever their case, and the release the script
/// declares one it names, where it names any (`matches_script_release`).
pub fn fits(map: &Map, script: &str) -> bool {
    let low = script.to_lowercase();
    !map.detect.is_empty()
        && map.detect.iter().all(|w| low.contains(&w.to_lowercase()))
        && !map.detect_not.iter().any(|w| low.contains(&w.to_lowercase()))
        && release_fits(map, script)
}

fn release_fits(map: &Map, script: &str) -> bool {
    let Some((constant, values)) = &map.release else { return true };
    let pattern = format!(r#"(?im)^[ \t]*(?:(?:public|private)[ \t]+)?const[ \t]+{}[ \t]*=[ \t]*"([^"\r\n]+)"[ \t]*(?:'[^\r\n]*)?\r?$"#, regex::escape(constant));
    let Ok(re) = regex::Regex::new(&pattern) else { return false };
    let found: Vec<&str> = re.captures_iter(script).filter_map(|c| c.get(1).map(|m| m.as_str())).collect();
    found.len() == 1 && values.iter().any(|v| v == found[0])
}

/// The maps that fit a table's script, the preferred first.
pub fn fitting<'a>(maps: &'a [Map], script: &str) -> Vec<&'a Map> {
    maps.iter().filter(|m| fits(m, script)).collect()
}

/// What its launcher said of a problem, from its output: its own last word on one
/// (`SPIKE 2 VPX: <what>`), else its last line.
pub fn problem_in(output: &str) -> Option<String> {
    let lines: Vec<&str> = output.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines
        .iter()
        .rev()
        .find_map(|l| l.strip_prefix("SPIKE 2 VPX:").map(|w| w.trim().to_string()))
        .or_else(|| lines.last().map(|l| l.to_string()))
        .filter(|w| !w.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sterns_cards_told_by_their_names() {
        assert_eq!(card_of("deadpool_pro-1_16_0.Release.8G.sdcard.raw.zip"), Some(Card::Spike2));
        assert_eq!(card_of("godzilla_le-1_16_0_spike2.release.8g.sdcard.raw"), Some(Card::Spike2));
        assert_eq!(card_of("fallout_le-0_82_0_spike3.Release.64G.sdcard-secure.raw.zip"), Some(Card::Spike3));
        assert_eq!(card_of("ghostbusters-1_17.iso.zip"), None);
        assert_eq!(card_of("godzilla.vpx"), None);
    }

    #[test]
    fn a_card_named_for_its_game() {
        assert_eq!(card_game("godzilla_le-1_16_0_spike2.Release.8G.sdcard.raw.zip"), "godzilla_le");
        assert_eq!(card_words("deadpool_pro-1_16_0.Release.8G.sdcard.raw.zip"), ["deadpool"]);
        assert_eq!(card_words("dungeons_and_dragons_le-1_11_0_spike2.Release.16G.sdcard.raw.zip"), ["dungeons", "dragons"]);
        assert_eq!(card_words("mando_le-1_10_0.Release.8G.sdcard.raw.zip"), ["mandalorian"]);
        assert_eq!(card_words("elvira3-1_01_0.Release.8G.sdcard.raw.zip"), ["elvira"]);
    }

    #[test]
    fn its_maps_read_and_fitted_as_its_own_code_does() {
        let folder = std::env::temp_dir().join(format!("vpi-spike2-maps-{}", std::process::id()));
        let dir = maps_folder(&folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("godzilla_le.vpxmap.json"), r#"{"title": "godzilla_le", "detect": ["Godzilla", "SEGA.VBS"], "detect_not": ["godzillabwpup"], "table": {"name": "Godzilla Limited Edition v2.6", "by": "marty02", "where": "VPUniverse"}}"#).unwrap();
        std::fs::write(dir.join("deadpool_pro_v7.shadow.json"), r#"{"title": "deadpool_pro_v7", "game": "deadpool_pro", "detect": ["JP's Deadpool"], "table": {"name": "JP's Deadpool 7", "by": "jpsalas", "script_version": {"constant": "TableVersion", "values": ["7.0"]}}}"#).unwrap();
        std::fs::write(dir.join("deadpool_le.shadow.json"), r#"{"base_map": "deadpool_pro_v7.shadow.json", "title": "deadpool_le", "game": "deadpool_le"}"#).unwrap();
        std::fs::write(dir.join("fallout_le.shadow.json"), r#"{"title": "fallout_le", "platform": "spike3", "detect": ["Fallout"]}"#).unwrap();
        let maps = maps(&folder);
        let titles: Vec<&str> = maps.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, ["deadpool_le", "deadpool_pro_v7", "godzilla_le"]);
        let godzilla = maps.iter().find(|m| m.title == "godzilla_le").unwrap();
        assert_eq!((godzilla.game.as_str(), godzilla.table.as_str()), ("godzilla_le", "Godzilla Limited Edition v2.6 by marty02 (VPUniverse)"));
        // its words, whatever their case; one it keeps off; the release the script declares
        assert!(fits(godzilla, "LoadVPM \"01560000\", \"sega.vbs\", 3.10\n' GODZILLA\n"));
        assert!(!fits(godzilla, "' Godzilla\nLoadVPM \"01560000\", \"SEGA.VBS\", 3.10\n' GodzillaBWPup\n"));
        let deadpool = maps.iter().find(|m| m.title == "deadpool_pro_v7").unwrap();
        assert!(fits(deadpool, "' JP's Deadpool\nConst TableVersion = \"7.0\" ' this release\n"));
        assert!(!fits(deadpool, "' JP's Deadpool\nConst TableVersion = \"5.1.2\"\n"));
        // another map's wiring under one naming it
        let le = maps.iter().find(|m| m.title == "deadpool_le").unwrap();
        assert_eq!((le.game.as_str(), le.detect.as_slice()), ("deadpool_le", &["JP's Deadpool".to_string()][..]));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Its maps on this PC, and which fit the tables named, nothing written:
    /// `VPI_SPIKE2_TABLES=<table.vpx>;... cargo test -p library --lib spike2_maps_on_this_pc -- --ignored --nocapture`
    /// (its folder `VPI_SPIKE2_FOLDER`, else Program Files').
    #[test]
    #[ignore]
    fn spike2_maps_on_this_pc() {
        let folder = std::env::var_os("VPI_SPIKE2_FOLDER").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join(FOLDER));
        let maps = maps(&folder);
        for m in &maps {
            println!("{} (game {}): {}", m.title, m.game, m.table);
        }
        for table in std::env::var("VPI_SPIKE2_TABLES").unwrap_or_default().split(';').filter(|t| !t.is_empty()) {
            let script = crate::table::own_script(Path::new(table)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let fit: Vec<&str> = fitting(&maps, &script).iter().map(|m| m.title.as_str()).collect();
            println!("{table}: {fit:?}");
        }
    }

    #[test]
    fn the_vpx_it_starts_read_from_its_settings() {
        assert_eq!(vpx_in(r#"{"vpx_exe": "C:\\VPX\\VPinballX_BGFX64.exe", "games": []}"#), Some(PathBuf::from(r"C:\VPX\VPinballX_BGFX64.exe")));
        assert_eq!(vpx_in(r#"{"games": []}"#), None);
    }

    #[test]
    fn a_prepared_tables_script_told_apart() {
        assert!(plays_through("ExecuteGlobal GetTextFile(\"PADSPIKE2.vbs\")\nLoadVPM \"01000000\", \"PADSPIKE2.vbs\", 3.10\n"));
        assert!(plays_through("Set Controller = CreateObject(\"Spike2Vpx.Controller\")"));
        // Pinball Asset Decryptor's controller alone, and VPinMAME's, aren't
        assert!(!plays_through("Set Controller = CreateObject(\"PAD.Controller\")"));
        assert!(!plays_through("LoadVPM \"01560000\", \"SEGA.VBS\", 3.26"));
    }

    #[test]
    fn its_pairings_read_from_its_settings() {
        let text = "\u{feff}{\"vpx_exe\": \"C:\\\\vPinball\\\\VisualPinball\\\\VPinballX_BGFX64.exe\", \"games\": [\
            {\"title\": \"godzilla_le\", \"image\": \"G:\\\\Cards\\\\godzilla_le-1_16_0.raw\", \"table\": \"C:\\\\Tables\\\\Godzilla limited edition (PAD).vpx\", \"favorite\": true},\
            {\"title\": \"mando_le\", \"image\": \"G:\\\\Cards\\\\mando_le.raw\", \"table\": \"\"},\
            {\"image\": \"G:\\\\Cards\\\\x.raw\", \"table\": \"C:\\\\Tables\\\\x.vpx\"},\
            \"not a row\"]}";
        let p = pairings_in(text);
        assert_eq!(p, [Pairing { title: "godzilla_le".into(), card: PathBuf::from(r"G:\Cards\godzilla_le-1_16_0.raw"), table: PathBuf::from(r"C:\Tables\Godzilla limited edition (PAD).vpx"), vpmu: false }]);
        assert!(pairings_in("not its settings").is_empty());
        assert!(pairings_in("{\"games\": 3}").is_empty());
        // found by its table, Windows' case and separators let differ
        assert_eq!(pairing_for(&p, Path::new("c:/tables/GODZILLA limited edition (pad).vpx")).map(|p| p.title.as_str()), Some("godzilla_le"));
        assert_eq!(pairing_for(&p, Path::new(r"C:\Tables\Godzilla limited edition.vpx")), None);
    }

    #[test]
    fn its_10_pairings_of_vpmu_tables_read() {
        // its 1.0's rows: a VPMU table paired with the set made from the card; an older row it
        // hasn't paired again keeps the table an older one prepared
        let text = "{\"games\": [\
            {\"title\": \"godzilla_le\", \"image\": \"C:\\\\vPinball\\\\VisualPinball\\\\VPinMAME\\\\roms\\\\godzilla_116h.zip\", \"imported_set\": \"godzilla_116h\", \"vpmu_table\": \"C:\\\\Tables\\\\Godzilla (Sega 2021) VPMU.vpx\", \"table\": \"C:\\\\Tables\\\\Godzilla (PAD).vpx\"},\
            {\"title\": \"deadpool_pro\", \"image\": \"G:\\\\Cards\\\\deadpool_pro.raw\", \"table\": \"C:\\\\Tables\\\\Deadpool (PAD).vpx\"}]}";
        let p = pairings_in(text);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].table.as_path(), p[0].vpmu, p[0].card.as_path()), (Path::new(r"C:\Tables\Godzilla (Sega 2021) VPMU.vpx"), true, Path::new(r"C:\vPinball\VisualPinball\VPinMAME\roms\godzilla_116h.zip")));
        assert_eq!((p[1].table.as_path(), p[1].vpmu), (Path::new(r"C:\Tables\Deadpool (PAD).vpx"), false));
        assert!(plays_vpmu("1.0.0-beta2") && plays_vpmu("v1.2.0") && !plays_vpmu("0.9.2") && !plays_vpmu("0.5.1") && !plays_vpmu(""));
    }

    #[test]
    fn a_game_started_through_its_launcher() {
        let p = Pairing { title: "godzilla_le".into(), card: PathBuf::from(r"G:\Cards\godzilla le.raw"), table: PathBuf::from(r"C:\Tables\Godzilla's (PAD).vpx"), vpmu: false };
        let c = play_command(Path::new(r"C:\Program Files\SPIKE 2 VPX"), &p, false);
        assert!(c.get_program().to_string_lossy().to_lowercase().ends_with(r"windowspowershell\v1.0\powershell.exe"));
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(
            args,
            ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", r"C:\Program Files\SPIKE 2 VPX\Play-Spike2Vpx.ps1", "-Card", r"G:\Cards\godzilla le.raw", "-Table", r"C:\Tables\Godzilla's (PAD).vpx", "-AppGame", "godzilla_le"]
        );
        assert_eq!(c.get_current_dir(), Some(Path::new(r"C:\Program Files\SPIKE 2 VPX")));
        // in VR, by its launcher's own switch
        let vr = play_command(Path::new(r"C:\Users\x\AppData\Local\Programs\SPIKE 2 VPX"), &p, true);
        assert_eq!(vr.get_args().last().map(|a| a.to_string_lossy().into_owned()).as_deref(), Some("-Vr"));
    }

    #[test]
    fn its_word_on_a_problem() {
        assert_eq!(problem_in("Checking files\nStarting Stern\nSPIKE 2 VPX: The SD-card image was moved or is missing.\n").as_deref(), Some("The SD-card image was moved or is missing."));
        assert_eq!(problem_in("Checking files\n\nWSL is not running\n  \n").as_deref(), Some("WSL is not running"));
        assert_eq!(problem_in("\n \n"), None);
    }
}
