//! A table's high scores, where its machine or its script keeps them, for its page — from the
//! machine's memory, VPX's brought over too, and from table scripts that keep their own: a ROM
//! machine's in its memory (`<rom>.nv`), read through
//! the Pinball Memory Maps project's maps of each game's memory (`pinmame-nvram`, MIT; the maps
//! ODbL), as our player keeps it and as VPX's PinMAME keeps it; a table whose script keeps its own,
//! in the values it saves (`SaveValue`: `HighScore1`, `HighScore1Name`, … and `TotalGamesPlayed`,
//! as most scripts name them), as our player keeps them (`VPReg.ini`) and as VPX does
//! (`VPReg.stg`, a compound file: a storage for each name, a stream of UTF-16 text for each value).
//! Ours.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

/// One place on the machine's or the script's list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// What the machine calls the place ("Grand Champion", "First Place"); None: its rank.
    pub label: Option<String>,
    pub initials: String,
    pub score: Option<u64>,
    /// What a champion's place counts besides, as the machine shows it ("12 loops", a time).
    pub extra: Option<String>,
}

/// One copy of a table's high scores: our player's, or VPX's.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    /// `ours` or `vpx`.
    pub by: &'static str,
    pub file: PathBuf,
    /// When the file last changed, in ms since 1970.
    pub changed: i64,
    pub scores: Vec<Entry>,
    /// A machine's mode champions.
    pub champions: Vec<Entry>,
    pub games_played: Option<u64>,
}

/// A table's high scores, as each copy keeps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HighScores {
    /// `machine` (its ROM's memory), `script` (the values its script saves), or `none`.
    pub kind: &'static str,
    /// The name they're kept under: the ROM set, or the script's own name.
    pub under: Option<String>,
    pub kept: Vec<Kept>,
    /// Why they can't be read, where they can't: no map for the machine's memory yet.
    pub problem: Option<String>,
}

fn changed(path: &Path) -> i64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

fn clean(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string()
}

/// Initials as the memory maps read them: `pinmame-nvram` writes a byte outside ASCII as the text
/// `\uXXXX`, and a slot the machine never filled holds bytes of 0xFF (Medieval Madness's Kings of
/// the Realm: "\u00FF\u00FF\u00FF"). Only ASCII letters,
/// digits, marks and spaces are kept — machines write their initials in nothing else — so an
/// unfilled slot's are none.
fn initials(text: &str) -> String {
    let mut decoded = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("\\u") {
        decoded.push_str(&rest[..at]);
        match rest.get(at + 2..at + 6).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
            Some(c) => {
                decoded.push(c);
                rest = &rest[at + 6..];
            }
            None => {
                decoded.push_str("\\u");
                rest = &rest[at + 2..];
            }
        }
    }
    decoded.push_str(rest);
    clean(&decoded.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect::<String>())
}

/// Whether an entry holds anything: a slot never filled has no initials and no score.
fn filled(e: &Entry) -> bool {
    !e.initials.is_empty() || e.score.is_some_and(|s| s > 0)
}

/// A machine's memory read: None when there's no map for the game.
fn machine_copy(by: &'static str, file: &Path) -> Result<Option<Kept>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let Some(mut nv) = pinmame_nvram::Nvram::open(file).map_err(fail)? else { return Ok(None) };
    let scores = nv
        .read_highscores()
        .map_err(fail)?
        .into_iter()
        .map(|h| Entry { label: h.label.map(|l| clean(&l)), initials: initials(&h.initials), score: Some(h.score), extra: None })
        .filter(filled)
        .collect();
    let champions = nv
        .read_mode_champions()
        .map_err(fail)?
        .unwrap_or_default()
        .into_iter()
        .map(|c| Entry { label: c.label.map(|l| clean(&l)), initials: c.initials.map(|i| initials(&i)).unwrap_or_default(), score: c.score, extra: c.suffix.or(c.timestamp).map(|x| clean(&x)).filter(|x| !x.is_empty()) })
        .filter(filled)
        .collect();
    Ok(Some(Kept { by, file: file.to_path_buf(), changed: changed(file), scores, champions, games_played: None }))
}

/// What a ROM machine's memory map lets the player read of its game as it plays: the names of its
/// game state (`game_over`, `current_ball`, `current_player`, `scores`, `credits`, `extra_balls`,
/// `tilted`, …), none where no map knows the machine. The map is found by the set's name, which
/// the reader takes from a memory file's: a passing empty one, deleted after.
pub fn game_facts(rom: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("vpi-map-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("{}.nv", rom.to_ascii_lowercase()));
    let _ = std::fs::write(&file, []);
    let facts = pinmame_nvram::Nvram::open(&file).ok().flatten().and_then(|nv| nv.map.game_state.as_ref().map(|g| g.keys().cloned().collect::<Vec<_>>())).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&dir);
    facts
}

/// A ROM machine's high scores: its memory as our player keeps it (`ours`, the player's PinMAME
/// `nvram` folder) and as VPX's PinMAME keeps it (`vpx`, VPinMAME's `nvram` folder), each that's there.
pub fn of_machine(rom: &str, ours: &Path, vpx: &Path) -> HighScores {
    let mut out = HighScores { kind: "machine", under: Some(rom.to_string()), ..Default::default() };
    for (by, dir) in [("ours", ours), ("vpx", vpx)] {
        // named as PinMAME names its sets, whatever case the script wrote: the map is found by it
        let file = dir.join(format!("{}.nv", rom.to_ascii_lowercase()));
        if !file.is_file() {
            continue;
        }
        match machine_copy(by, &file) {
            Ok(Some(k)) => out.kept.push(k),
            Ok(None) => {
                out.problem = Some(format!("Its machine's memory can't be read yet: the Pinball Memory Maps project has no map of {rom}'s."));
                break;
            }
            Err(e) => out.problem = Some(e),
        }
    }
    out
}

/// `HighScore1` … and `HighScore1Name` …, as most scripts name their high scores.
static HIGH_SCORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^high\s*score\s*(\d+)$").unwrap());

/// A saved number as text: VBScript's, a whole number or one with an exponent.
fn number(text: &str) -> Option<u64> {
    let t = text.trim();
    t.parse::<u64>().ok().or_else(|| t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0 && *v < 1.8e19).map(|v| v.round() as u64))
}

/// A script's high scores from its values (by name, lower case).
fn from_values(by: &'static str, file: &Path, values: &BTreeMap<String, String>) -> Option<Kept> {
    let mut ranked: Vec<(u32, Entry)> = values
        .iter()
        .filter_map(|(name, text)| {
            let n: u32 = HIGH_SCORE.captures(name)?[1].parse().ok()?;
            let initials = values.get(&format!("highscore{n}name")).map(|i| clean(i)).unwrap_or_default();
            Some((n, Entry { label: None, initials, score: number(text), extra: None }))
        })
        .collect();
    let games_played = values.get("totalgamesplayed").and_then(|t| number(t));
    if ranked.is_empty() && games_played.is_none() {
        return None;
    }
    ranked.sort_by_key(|(n, _)| *n);
    Some(Kept { by, file: file.to_path_buf(), changed: changed(file), scores: ranked.into_iter().map(|(_, e)| e).collect(), champions: Vec::new(), games_played })
}

/// The values kept under `name` in our player's file, by value name in lower case.
pub fn values_in_ini(file: &Path, name: &str) -> BTreeMap<String, String> {
    let text = std::fs::read(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    vpi_settings::parse_ini(&text).into_iter().filter(|(s, _, _)| s.eq_ignore_ascii_case(name)).map(|(_, k, v)| (k.to_lowercase(), v)).collect()
}

/// Whether one of VPX's files of saved values is its newer builds' ini file (`VPReg.ini`) rather than
/// its older compound file (`VPReg.stg`).
fn is_ini(file: &Path) -> bool {
    file.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini"))
}

/// The values kept under `name` in one of VPX's files of saved values, by value name in lower case:
/// its newer builds' `VPReg.ini`, kept as our player keeps them, or its older `VPReg.stg`; None when
/// it keeps none under it.
pub fn values_in_vpx(file: &Path, name: &str) -> Result<Option<BTreeMap<String, String>>, String> {
    if is_ini(file) {
        let values = values_in_ini(file, name);
        return Ok((!values.is_empty()).then_some(values));
    }
    values_in_stg(file, name)
}

/// The values kept under `name` in VPX's `VPReg.ini`, with the name and value names as it keeps them;
/// None when it keeps none under it.
fn ini_values(file: &Path, name: &str) -> Option<StgValues> {
    let text = std::fs::read(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let entries = vpi_settings::parse_ini(&text);
    let under = entries.iter().find(|(s, _, _)| s.eq_ignore_ascii_case(name))?.0.clone();
    Some((under.clone(), entries.into_iter().filter(|(s, _, _)| *s == under).map(|(_, k, v)| (k, v)).collect()))
}

/// The values kept under `name` in VPX's `VPReg.stg`, by value name in lower case; None when it
/// keeps none under it.
pub fn values_in_stg(file: &Path, name: &str) -> Result<Option<BTreeMap<String, String>>, String> {
    Ok(stg_values(file, name)?.map(|(_, values)| values.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect()))
}

/// The name values are kept under in VPX's `VPReg.stg`, and each value's name and text.
type StgValues = (String, Vec<(String, String)>);

/// The values kept under `name` in VPX's `VPReg.stg`, with the name and value names as VPX keeps
/// them; None when it keeps none under it.
fn stg_values(file: &Path, name: &str) -> Result<Option<StgValues>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut stg = cfb::open(file).map_err(fail)?;
    // the storage named as the script names it, in any case, as VPX's storage finds it
    let Some(storage) = stg.read_root_storage().filter(|e| e.is_storage()).map(|e| e.name().to_string()).find(|n| n.eq_ignore_ascii_case(name)) else { return Ok(None) };
    let streams: Vec<String> = stg.read_storage(format!("/{storage}")).map_err(fail)?.filter(|e| e.is_stream()).map(|e| e.name().to_string()).collect();
    let mut out = Vec::new();
    for stream in streams {
        let mut bytes = Vec::new();
        stg.open_stream(format!("/{storage}/{stream}")).map_err(fail)?.read_to_end(&mut bytes).map_err(fail)?;
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        out.push((stream, String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()));
    }
    Ok(Some((storage, out)))
}

/// The names VPX's `VPReg.stg` keeps values under, each with how many it keeps.
pub fn names_in_stg(file: &Path) -> Result<Vec<(String, usize)>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let stg = cfb::open(file).map_err(fail)?;
    let names: Vec<String> = stg.read_root_storage().filter(|e| e.is_storage()).map(|e| e.name().to_string()).collect();
    Ok(names.into_iter().map(|n| (n.clone(), stg.read_storage(format!("/{n}")).map_or(0, |s| s.count()))).collect())
}

/// The high scores a table's script keeps among its values, under the first of `names` that holds
/// any: as our player keeps them (`ours`, its `VPReg.ini`) and as VPX does (each of `vpx`, its
/// `VPReg.ini` and `VPReg.stg` files, the first that holds them).
pub fn of_values(names: &[String], ours: &Path, vpx: &[PathBuf]) -> HighScores {
    let mut out = HighScores { kind: "script", ..Default::default() };
    for name in names {
        let mut kept = Vec::new();
        if let Some(k) = from_values("ours", ours, &values_in_ini(ours, name)) {
            kept.push(k);
        }
        for file in vpx.iter().filter(|f| f.is_file()) {
            match values_in_vpx(file, name) {
                Ok(Some(values)) => {
                    if let Some(k) = from_values("vpx", file, &values) {
                        kept.push(k);
                    }
                    break;
                }
                Ok(None) => {}
                Err(e) => out.problem = Some(e),
            }
        }
        if !kept.is_empty() {
            out.under = Some(name.clone());
            out.kept = kept;
            return out;
        }
    }
    out.under = names.first().cloned();
    out
}

/// A value Future Pinball keeps in a table's saved games: a number, a text, or something else.
#[derive(Clone, Debug, PartialEq)]
enum FpValue {
    Number(u32),
    Text(String),
    Other,
}

/// The records of a Future Pinball table's saved games (`fpRAM\<table>.fpRAM`), in their order: a
/// compound file whose `nvRam` stream is a run of records, each its length (four bytes), a
/// four-letter name stored with every bit turned over, and its value — a number (four bytes), or a
/// text (its length, four bytes, then its letters).
fn fp_records(file: &Path) -> Result<Vec<(String, FpValue)>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut stg = cfb::open(file).map_err(fail)?;
    let Some(stream) = stg.read_root_storage().filter(|e| e.is_stream()).map(|e| e.name().to_string()).find(|n| n.eq_ignore_ascii_case("nvRam")) else {
        return Ok(Vec::new());
    };
    let mut bytes = Vec::new();
    stg.open_stream(format!("/{stream}")).map_err(fail)?.read_to_end(&mut bytes).map_err(fail)?;
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(head) = bytes.get(at..at + 4) {
        let length = word(head) as usize;
        let Some(record) = bytes.get(at + 4..at + 4 + length) else { break };
        at += 4 + length;
        let Some((name, value)) = record.split_at_checked(4) else { continue };
        let name: String = name.iter().map(|b| char::from(!b)).collect();
        let value = match value.len() {
            4 => FpValue::Number(word(value)),
            n if n > 4 && word(value) as usize == n - 4 => FpValue::Text(value[4..].iter().map(|&b| char::from(b)).collect()),
            _ => FpValue::Other,
        };
        out.push((name, value));
    }
    Ok(out)
}

/// A Future Pinball table's high scores, as Future Pinball keeps them in its saved games, `saved`
/// (`future_pinball::Install::saved_games`; none before its first play): its high score list, each
/// place's score and initials side by side (`GS1S` and `GS1N`, … `GS9S`, then `GSaS` for the tenth),
/// a place with no score left out — a table's starting list, set in Future Pinball's table info,
/// may name initials with none.
pub fn of_future_pinball(saved: Option<&Path>) -> HighScores {
    let mut out = HighScores { kind: "fp", ..Default::default() };
    let Some(file) = saved.filter(|f| f.is_file()) else { return out };
    let records = match fp_records(file) {
        Ok(records) => records,
        Err(e) => {
            out.problem = Some(e);
            return out;
        }
    };
    let text = |name: &str| {
        records.iter().find_map(|(n, v)| match v {
            FpValue::Text(t) if n == name => Some(t.clone()),
            _ => None,
        })
    };
    let scores = records
        .iter()
        .filter_map(|(name, value)| {
            let place = name.strip_prefix("GS")?.strip_suffix('S').filter(|p| p.len() == 1)?;
            let FpValue::Number(score) = value else { return None };
            Some(Entry { label: None, initials: initials(&text(&format!("GS{place}N")).unwrap_or_default()), score: Some(u64::from(*score)), extra: None })
        })
        .filter(|e| e.score.is_some_and(|s| s > 0))
        .collect();
    out.kept.push(Kept { by: "fp", file: file.to_path_buf(), changed: changed(file), scores, champions: Vec::new(), games_played: None });
    out
}

/// A table's high scores, where the player and VPX keep them: a Future Pinball table's where
/// Future Pinball keeps them (`of_future_pinball`); a table driving PinMAME, `rom_set`
/// (after VPinMAME's aliases), in its machine's memory — our player's in its data folder's
/// `PinMAME\nvram`, VPX's where its PinMAME keeps it for the table (`vpx::machine_memory_folder`);
/// else, a table whose script keeps values under `saved_under`, among them — our player's
/// `VPReg.ini` in its data folder, VPX's `VPReg.stg` where VPX keeps it for the table
/// (`vpx::saved_values`). `table`: the table's file, for the places VPX 10.8.1 keeps beside it.
pub fn for_table(layout: &crate::plan::Layout, table: Option<&Path>, rom_set: Option<&str>, saved_under: &[String]) -> HighScores {
    if let Some(table) = table.filter(|t| crate::future_pinball::is_table(t)) {
        let saved = layout.future_pinball.as_deref().and_then(crate::future_pinball::Install::at).map(|i| i.saved_games(table));
        return of_future_pinball(saved.as_deref());
    }
    if let Some(rom) = rom_set {
        return of_machine(rom, &layout.data.join("PinMAME").join("nvram"), &crate::vpx::machine_memory_folder(layout, table));
    }
    if !saved_under.is_empty() {
        return of_values(saved_under, &layout.data.join("VPReg.ini"), &crate::vpx::saved_values(layout, table));
    }
    HighScores { kind: "none", ..Default::default() }
}

/// The last game's scores, each player's, from a machine's memory as our player keeps it, if it
/// changed since `since` (ms since 1970) — a game played since — and its map says where they are.
pub fn last_game(layout: &crate::plan::Layout, rom: &str, since: i64) -> Option<Vec<u64>> {
    last_game_in(&layout.data.join("PinMAME").join("nvram").join(format!("{}.nv", rom.to_ascii_lowercase())), since)
}

/// The last game's scores, each player's, from the machine's memory in `file`, if it changed since
/// `since` (ms since 1970) — a game played since — and its map says where they are.
pub fn last_game_in(file: &Path, since: i64) -> Option<Vec<u64>> {
    if changed(file) < since {
        return None;
    }
    let players = pinmame_nvram::Nvram::open(file).ok()??.read_last_game().ok()??;
    let scores: Vec<u64> = players.into_iter().map(|p| p.score).collect();
    // a one-player game's other places stay at nothing
    let played = scores.iter().rposition(|&s| s > 0).map_or(1, |n| n + 1);
    Some(scores.into_iter().take(played).collect())
}

/// Before a table first plays in our player, VPX's copy of what it keeps taken as ours to start
/// from, so its high scores carry on from VPX's (VPX's pulled in by
/// themselves, no button; a copy from VPX, table by table): a machine's whole memory — its
/// high scores, settings and audits — or the values its script saves under its name, copied into
/// our player's only where ours has none, never in place of ours. VPX's files are only read.
/// Whether anything was taken.
pub fn start_from_vpx(layout: &crate::plan::Layout, table: Option<&Path>, rom_set: Option<&str>, saved_under: &[String]) -> Result<bool, String> {
    if let Some(rom) = rom_set {
        let from = crate::vpx::machine_memory_folder(layout, table).join(format!("{rom}.nv"));
        let to = layout.data.join("PinMAME").join("nvram").join(format!("{rom}.nv"));
        if to.exists() || !from.is_file() {
            return Ok(false);
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        return std::fs::copy(&from, &to).map(|_| true).map_err(|e| format!("{}: {e}", to.display()));
    }
    let ours = layout.data.join("VPReg.ini");
    let before = std::fs::read(&ours).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let kept = vpi_settings::parse_ini(&before);
    if saved_under.iter().any(|n| kept.iter().any(|(s, _, _)| s.eq_ignore_ascii_case(n))) {
        return Ok(false);
    }
    for file in crate::vpx::saved_values(layout, table).into_iter().filter(|f| f.is_file()) {
        for name in saved_under {
            let found = if is_ini(&file) { ini_values(&file, name) } else { stg_values(&file, name)? };
            let Some((under, values)) = found else { continue };
            let changes: Vec<vpi_settings::Change> = values.iter().filter(|(k, _)| !k.contains(['=', '\r', '\n'])).map(|(k, v)| vpi_settings::Change::set(&under, k, v.replace(['\r', '\n'], " "))).collect();
            let after = vpi_settings::edit(&before, &changes);
            if let Some(dir) = ours.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let new = ours.with_file_name("VPReg.ini.new");
            return std::fs::write(&new, after).and_then(|_| std::fs::rename(&new, &ours)).map(|_| true).map_err(|e| format!("{}: {e}", ours.display()));
        }
    }
    Ok(false)
}

/// Before a table first plays in VPX, what our player kept for it carried over where VPX keeps none
/// — the other way from `start_from_vpx` — so its high scores carry on from our player's: a
/// machine's whole memory, copied where VPX's PinMAME reads it for the table
/// (`vpx::machine_memory_folder`), or the values its script saved under its name, put in the table
/// folder's `user\VPReg.stg`, where VPX 10.8.1 keeps them (a storage for the name, a stream of
/// UTF-16 text for each value). Only where VPX keeps none of its own; ours only read. Whether
/// anything was carried over.
pub fn carry_to_vpx(layout: &crate::plan::Layout, table: &Path, rom_set: Option<&str>, saved_under: &[String]) -> Result<bool, String> {
    use std::io::Write as _;
    if let Some(rom) = rom_set {
        let name = format!("{}.nv", rom.to_ascii_lowercase());
        let (ours, theirs) = (layout.data.join("PinMAME").join("nvram").join(&name), crate::vpx::machine_memory_folder(layout, Some(table)).join(&name));
        if theirs.exists() || !ours.is_file() {
            return Ok(false);
        }
        if let Some(dir) = theirs.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        return std::fs::copy(&ours, &theirs).map(|_| true).map_err(|e| format!("{}: {e}", theirs.display()));
    }
    // VPX's own for the name, wherever it keeps them: nothing carried over
    for file in crate::vpx::saved_values(layout, Some(table)).iter().filter(|f| f.is_file()) {
        for name in saved_under {
            if values_in_vpx(file, name)?.is_some() {
                return Ok(false);
            }
        }
    }
    let ours = layout.data.join("VPReg.ini");
    let kept = vpi_settings::parse_ini(&std::fs::read(&ours).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default());
    let Some(under) = saved_under.iter().find(|n| kept.iter().any(|(s, _, _)| s.eq_ignore_ascii_case(n))) else { return Ok(false) };
    // VPX's newer builds read a value from the compound file where their ini file has none
    let Some(file) = crate::vpx::saved_values(layout, Some(table)).into_iter().find(|f| !is_ini(f)) else { return Ok(false) };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut stg = if file.is_file() { cfb::open_rw(&file).map_err(fail)? } else { cfb::create(&file).map_err(fail)? };
    stg.create_storage(format!("/{under}")).map_err(fail)?;
    for (_, key, value) in kept.iter().filter(|(s, _, _)| s.eq_ignore_ascii_case(under)) {
        let units: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
        stg.create_stream(format!("/{under}/{key}")).map_err(fail)?.write_all(&units).map_err(fail)?;
    }
    stg.flush().map_err(fail)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_our_player_kept_carried_to_vpx_where_vpx_keeps_none() {
        let root = std::env::temp_dir().join(format!("vpi-scores-carry-{}", std::process::id()));
        let layout = crate::plan::Layout::under(&root);
        // a machine's memory, ours
        let afm = layout.tables.join("Attack from Mars (Bally 1995)");
        std::fs::create_dir_all(afm.join("pinmame").join("roms")).unwrap();
        std::fs::create_dir_all(layout.data.join("PinMAME").join("nvram")).unwrap();
        std::fs::write(layout.data.join("PinMAME").join("nvram").join("afm_113b.nv"), b"ours").unwrap();
        let afm_table = afm.join("Attack from Mars (Bally 1995).vpx");
        let carried = carry_to_vpx(&layout, &afm_table, Some("afm_113b"), &[]).unwrap();
        let theirs = std::fs::read(afm.join("pinmame").join("nvram").join("afm_113b.nv")).unwrap();
        std::fs::write(layout.data.join("PinMAME").join("nvram").join("afm_113b.nv"), b"ours, later").unwrap();
        let again = carry_to_vpx(&layout, &afm_table, Some("afm_113b"), &[]).unwrap();
        // a script's saved values, ours, into the table's own user\VPReg.stg
        let lep = layout.tables.join("Leprechaun King (Orbital 2020)");
        std::fs::create_dir_all(&lep).unwrap();
        std::fs::write(layout.data.join("VPReg.ini"), "[Leprechaun]\nHighScore1 = 2500000\nHighScore1Name = VPI\n").unwrap();
        let lep_table = lep.join("Leprechaun King (Orbital 2020).vpx");
        let names = ["leprechaun".to_string()];
        let carried_values = carry_to_vpx(&layout, &lep_table, None, &names).unwrap();
        let read = for_table(&layout, Some(&lep_table), None, &names);
        let values_again = carry_to_vpx(&layout, &lep_table, None, &names).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(carried && theirs == b"ours" && !again);
        assert!(carried_values && !values_again);
        let vpx = read.kept.iter().find(|k| k.by == "vpx").unwrap();
        assert_eq!((vpx.scores[0].initials.as_str(), vpx.scores[0].score), ("VPI", Some(2_500_000)));
    }

    #[test]
    fn a_slot_never_filled_has_no_initials() {
        assert_eq!(initials("\\u00FF\\u00FF\\u00FF"), "");
        assert_eq!(initials(" SLL\0"), "SLL");
        assert_eq!(initials("A\\u00C4B"), "AB");
        assert!(!filled(&Entry { label: Some("King of the Realm #1".into()), initials: initials("\\u00FF\\u00FF\\u00FF"), score: None, extra: Some("2025-01-02 22:18".into()) }));
        assert!(filled(&Entry { label: None, initials: String::new(), score: Some(52_000_000), extra: None }));
    }

    #[test]
    fn a_scripts_scores_from_its_values() {
        let values: BTreeMap<String, String> = [
            ("highscore2", "500000000"),
            ("highscore1", "7.5E+08"),
            ("highscore1name", "AAA"),
            ("highscore2name", "BBB "),
            ("credits", "3"),
            ("totalgamesplayed", "12"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let k = from_values("ours", Path::new("VPReg.ini"), &values).unwrap();
        assert_eq!(k.scores.iter().map(|e| (e.initials.as_str(), e.score)).collect::<Vec<_>>(), [("AAA", Some(750_000_000)), ("BBB", Some(500_000_000))]);
        assert_eq!(k.games_played, Some(12));
        assert_eq!(from_values("ours", Path::new("x"), &BTreeMap::new()), None);
    }

    #[test]
    fn vpxs_values_taken_as_ours_to_start_from() {
        use std::io::Write as _;
        let root = std::env::temp_dir().join(format!("vpi-scores-over-{}", std::process::id()));
        let layout = crate::plan::Layout::under(&root);
        std::fs::create_dir_all(root.join("User")).unwrap();
        std::fs::create_dir_all(&layout.data).unwrap();
        // VPX's file as VPX writes it: a storage for the name, a stream of UTF-16 text for each value
        let stg_path = root.join("User").join("VPReg.stg");
        let mut stg = cfb::create(&stg_path).unwrap();
        stg.create_storage("/Leprechaun").unwrap();
        for (name, value) in [("HighScore1", "1300000"), ("HighScore1Name", "SCO"), ("TotalGamesPlayed", "2")] {
            let units: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
            stg.create_stream(format!("/Leprechaun/{name}")).unwrap().write_all(&units).unwrap();
        }
        drop(stg);
        std::fs::write(layout.data.join("VPReg.ini"), "[other]\nA = 1\n").unwrap();
        let names = ["leprechaun".to_string()];
        assert_eq!(for_table(&layout, None, None, &names).kept.iter().map(|k| k.by).collect::<Vec<_>>(), ["vpx"]);
        let took = start_from_vpx(&layout, None, None, &names).unwrap();
        let ours = std::fs::read_to_string(layout.data.join("VPReg.ini")).unwrap();
        let s = for_table(&layout, None, None, &names);
        // ours once there: never taken again
        std::fs::write(layout.data.join("VPReg.ini"), "[leprechaun]\nHighScore1 = 5\n").unwrap();
        let again = start_from_vpx(&layout, None, None, &names).unwrap();
        let after = std::fs::read_to_string(layout.data.join("VPReg.ini")).unwrap();
        // a machine's memory the same way
        std::fs::create_dir_all(layout.vpinmame.join("nvram")).unwrap();
        std::fs::write(layout.vpinmame.join("nvram").join("afm_113b.nv"), b"vpx's").unwrap();
        let machine = start_from_vpx(&layout, None, Some("afm_113b"), &[]).unwrap();
        let copied = std::fs::read(layout.data.join("PinMAME").join("nvram").join("afm_113b.nv")).unwrap();
        std::fs::write(layout.vpinmame.join("nvram").join("afm_113b.nv"), b"newer").unwrap();
        let machine_again = start_from_vpx(&layout, None, Some("afm_113b"), &[]).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(took && ours.contains("[other]\nA = 1") && ours.contains("HighScore1Name = SCO"), "{ours}");
        assert_eq!(s.kept[0].scores[0].score, Some(1_300_000));
        assert_eq!(s.kept[0].games_played, Some(2));
        assert!(!again && after == "[leprechaun]\nHighScore1 = 5\n", "{after}");
        assert!(machine && copied == b"vpx's" && !machine_again);
    }

    /// A Future Pinball table's saved games written as Future Pinball writes them: each record its
    /// length, its name with every bit turned over, and a number or a text.
    fn fp_saved_games(file: &Path, records: &[(&str, Result<u32, &str>)]) {
        use std::io::Write as _;
        let mut bytes = Vec::new();
        for (name, value) in records {
            let mut record: Vec<u8> = name.bytes().map(|b| !b).collect();
            match value {
                Ok(n) => record.extend(n.to_le_bytes()),
                Err(text) => {
                    record.extend((text.len() as u32).to_le_bytes());
                    record.extend(text.bytes());
                }
            }
            bytes.extend((record.len() as u32).to_le_bytes());
            bytes.extend(record);
        }
        let mut stg = cfb::create(file).unwrap();
        stg.create_stream("/nvRam").unwrap().write_all(&bytes).unwrap();
    }

    #[test]
    fn a_future_pinball_tables_high_scores_from_its_saved_games() {
        let root = std::env::temp_dir().join(format!("vpi-scores-fp-{}", std::process::id()));
        let fp = root.join("FuturePinball");
        std::fs::create_dir_all(fp.join("fpRAM")).unwrap();
        std::fs::write(fp.join("Future Pinball.exe"), b"").unwrap();
        let table = fp.join("Tables").join("Space Station (Original 2010).fpt");
        let file = fp.join("fpRAM").join("Space Station (Original 2010).fpRAM");
        fp_saved_games(
            &file,
            &[
                ("APGM", Ok(5)),
                ("KSC1", Ok(2500)),
                ("GS1S", Ok(1_500_000)),
                ("GS1N", Err("ACE")),
                // a starting list's place with initials and no score
                ("GS2S", Ok(0)),
                ("GS2N", Err("RED")),
                ("GS3S", Ok(900_000)),
                ("GS3N", Err("...")),
                ("GSaS", Ok(50)),
                ("GSaN", Err("TEN")),
                ("RPCN", Err("...")),
                ("LVOL", Ok(100)),
            ],
        );
        let mut layout = crate::plan::Layout::under(&root);
        layout.future_pinball = Some(fp.clone());
        let through_the_table = for_table(&layout, Some(&table), None, &[]);
        let read = of_future_pinball(Some(&file));
        let never_played = of_future_pinball(Some(&fp.join("fpRAM").join("Another (Original 2011).fpRAM")));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(read, through_the_table);
        assert_eq!(read.kind, "fp");
        let scores: Vec<(&str, Option<u64>)> = read.kept[0].scores.iter().map(|e| (e.initials.as_str(), e.score)).collect();
        assert_eq!(scores, [("ACE", Some(1_500_000)), ("...", Some(900_000)), ("TEN", Some(50))]);
        assert_eq!((read.kept[0].by, read.kept[0].games_played), ("fp", None));
        assert!(never_played.kept.is_empty() && never_played.problem.is_none());
    }

    /// The Future Pinball tables' saved games on this PC, each record as read: `VPI_FP_FOLDER=<Future
    /// Pinball's folder> cargo test -p library --lib future_pinball_saved_games_on_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn future_pinball_saved_games_on_this_pc() {
        let folder = std::env::var_os("VPI_FP_FOLDER").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\vPinball\FuturePinball"));
        for entry in std::fs::read_dir(folder.join("fpRAM")).into_iter().flatten().flatten() {
            let path = entry.path();
            let records = fp_records(&path).unwrap_or_default();
            println!("{}: {:?}", path.display(), records);
            println!("  high scores: {:?}", of_future_pinball(Some(&path)).kept.first().map(|k| &k.scores));
        }
    }

    #[test]
    fn what_vpx_10_8_1_keeps_beside_a_table_read_and_taken() {
        use std::io::Write as _;
        let root = std::env::temp_dir().join(format!("vpi-scores-own-folder-{}", std::process::id()));
        let layout = crate::plan::Layout::under(&root);
        let folder = layout.tables.join("Leprechaun King (Orbital 2020)");
        let table = folder.join("Leprechaun King (Orbital 2020).vpx");
        std::fs::create_dir_all(folder.join("user")).unwrap();
        std::fs::create_dir_all(&layout.data).unwrap();
        // the values its script saved, in its own folder's user, as VPX 10.8.1 keeps them
        let mut stg = cfb::create(folder.join("user").join("VPReg.stg")).unwrap();
        stg.create_storage("/Leprechaun").unwrap();
        for (name, value) in [("HighScore1", "2400000"), ("HighScore1Name", "VPX")] {
            let units: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
            stg.create_stream(format!("/Leprechaun/{name}")).unwrap().write_all(&units).unwrap();
        }
        drop(stg);
        let names = ["Leprechaun".to_string()];
        let s = for_table(&layout, Some(&table), None, &names);
        let without_the_table = for_table(&layout, None, None, &names);
        // a machine's memory beside the ROMs the table brings
        let afm = layout.tables.join("Attack from Mars (Bally 1995)");
        std::fs::create_dir_all(afm.join("pinmame").join("roms")).unwrap();
        std::fs::create_dir_all(afm.join("pinmame").join("nvram")).unwrap();
        std::fs::write(afm.join("pinmame").join("nvram").join("afm_113b.nv"), b"its own").unwrap();
        let took = start_from_vpx(&layout, Some(&afm.join("Attack from Mars (Bally 1995).vpx")), Some("afm_113b"), &[]).unwrap();
        let copied = std::fs::read(layout.data.join("PinMAME").join("nvram").join("afm_113b.nv")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!((s.kind, s.under.as_deref()), ("script", Some("Leprechaun")));
        assert_eq!(s.kept.iter().map(|k| (k.by, k.scores[0].score)).collect::<Vec<_>>(), [("vpx", Some(2_400_000))]);
        assert!(without_the_table.kept.is_empty());
        assert!(took && copied == b"its own");
    }

    /// VPX's newer builds keep a script's values in `VPReg.ini` in the table's user folder — the
    /// tables folder's, for a table kept in it — read before an older `VPReg.stg` beside it, and
    /// taken as ours to start from as well.
    #[test]
    fn what_vpxs_newer_builds_keep_in_their_ini_file_read() {
        use std::io::Write as _;
        let root = std::env::temp_dir().join(format!("vpi-scores-ini-{}", std::process::id()));
        let layout = crate::plan::Layout::under(&root);
        let table = layout.tables.join("Leprechaun King (Orbital 2020).vpx");
        let user = layout.tables.join("user");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&layout.data).unwrap();
        std::fs::write(user.join("VPReg.ini"), "[Leprechaun]\nHighScore1 = 3100000\nHighScore1Name = NEW\n[other]\nA = 1\n").unwrap();
        // what an older build kept, which the newer file comes before
        let mut stg = cfb::create(user.join("VPReg.stg")).unwrap();
        stg.create_storage("/Leprechaun").unwrap();
        for (name, value) in [("HighScore1", "900000"), ("HighScore1Name", "OLD")] {
            let units: Vec<u8> = value.encode_utf16().flat_map(u16::to_le_bytes).collect();
            stg.create_stream(format!("/Leprechaun/{name}")).unwrap().write_all(&units).unwrap();
        }
        drop(stg);
        let names = ["leprechaun".to_string()];
        let s = for_table(&layout, Some(&table), None, &names);
        let took = start_from_vpx(&layout, Some(&table), None, &names).unwrap();
        let ours = std::fs::read_to_string(layout.data.join("VPReg.ini")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(s.kept.iter().map(|k| (k.by, k.scores[0].initials.as_str(), k.scores[0].score)).collect::<Vec<_>>(), [("vpx", "NEW", Some(3_100_000))]);
        assert!(s.kept[0].file.ends_with("VPReg.ini"));
        assert!(took && ours.contains("[Leprechaun]") && ours.contains("HighScore1Name = NEW"), "{ours}");
    }

    #[test]
    fn our_values_file_read_by_name_in_any_case() {
        let dir = std::env::temp_dir().join(format!("vpi-scores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("VPReg.ini");
        std::fs::write(&file, "[gameofthrones]\nHighScore1 = 750000000\nHighScore1Name = AAA\n[other]\nHighScore1 = 5\n").unwrap();
        let s = of_values(&["GameOfThrones".to_string()], &file, &[]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((s.kind, s.under.as_deref(), s.kept.len()), ("script", Some("GameOfThrones"), 1));
        assert_eq!(s.kept[0].scores[0].score, Some(750_000_000));
    }
}
