//! The Controls page's side — every game action on any button, pressed to assign it, and a live
//! test of the buttons, plunger and nudge: the player's own input test
//! (`vpi-player --input-test`) running while the page shows — the actions and their mappings, the
//! controllers, each press and the actions it makes, the nudge and plunger — its lines handed to
//! the page as they come (`input-test`); the mappings saved under VPX 5436's names (`[Input]`
//! `Mapping.<action>`), only those that differ from what the file says.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use vpi_settings::Change;

/// The input test running, while the Controls page shows.
#[derive(Default)]
pub struct Testing(pub Mutex<Option<Child>>);

/// The player's input test, unseen: the mappings as VPX keeps them, which the test reads — before a
/// newer VPX's first start, those it brings in.
fn input_test() -> Result<Command, String> {
    let mut command = Command::new(crate::screens::player()?);
    if let Some(vpx) = vpi_settings::vpx_settings_source() {
        command.env("VPI_SETTINGS", vpx);
    }
    command.arg("--input-test").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the player is a console program; no console shows
        command.creation_flags(0x0800_0000);
    }
    Ok(command)
}

/// A controller plugged in, from the test's line for it.
fn controller_of(line: &serde_json::Value) -> Option<::library::input_boards::Controller> {
    (line["t"] == "device" && line["on"] == true).then(|| ::library::input_boards::Controller { id: line["id"].as_str().unwrap_or("").to_string(), name: line["name"].as_str().unwrap_or("").to_string() }).filter(|c| !c.id.is_empty())
}

/// The player's input test started (one already running stopped first), each line it says handed
/// to the page. A board VPX names no layout for, plugged in and not set up yet, is given its nudge
/// and plunger (`input_boards::seen`), and the test started again, reading them.
pub fn start(app: &AppHandle) -> Result<(), String> {
    stop(app);
    let mut child = input_test()?.spawn().map_err(|e| format!("The player's input test didn't start: {e}"))?;
    let out = child.stdout.take().ok_or("no output from the input test")?;
    *app.state::<Testing>().0.lock().unwrap() = Some(child);
    let app = app.clone();
    std::thread::Builder::new()
        .name("input test".into())
        .spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                // its own lines are JSON; the player's notes (`controller: …`) aren't
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                    let _ = app.emit_to("main", "input-test", &v);
                    if let Some(board) = controller_of(&v)
                        && crate::input_boards::seen(&[board])
                    {
                        // the test read again, the board's sensors in it
                        if let Err(e) = start(&app) {
                            eprintln!("{e}");
                        }
                        return;
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The controllers plugged in now, as the player's input test lists them.
pub struct Listing {
    pub devices: Vec<::library::input_boards::Controller>,
}

/// The controllers plugged in now: the player's input test run for a moment, unseen — until a
/// moment after it lists the actions and the controllers it finds as it starts.
pub fn controllers_now() -> Result<Listing, String> {
    use std::time::{Duration, Instant};
    let mut child = input_test()?.spawn().map_err(|e| format!("The player's input test didn't start: {e}"))?;
    let out = child.stdout.take().ok_or("no output from the input test")?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    let last = started + Duration::from_millis(2500);
    let mut until = last;
    let mut listing = Listing { devices: Vec::new() };
    let mut listed = false;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let Ok(line) = rx.recv_timeout(left) else { break };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        if v["t"] == "actions" && !listed {
            listed = true;
            // SDL tells the controllers plugged in as it starts within a few hundredths of a second
            until = until.min(Instant::now() + Duration::from_millis(500));
        } else if let Some(c) = controller_of(&v) {
            listing.devices.push(c);
            until = last.min(Instant::now() + Duration::from_millis(300));
        }
    }
    // its input closed, which ends it, then made sure of
    drop(child.stdin.take());
    for _ in 0..20 {
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    eprintln!("controllers read in {} ms: {}", started.elapsed().as_millis(), listing.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", "));
    Ok(listing)
}

/// The input test stopped: its input closed, which ends it, then made sure of.
pub fn stop(app: &AppHandle) {
    if let Some(mut child) = app.state::<Testing>().0.lock().unwrap().take() {
        drop(child.stdin.take());
        std::thread::spawn(move || {
            for _ in 0..20 {
                if child.try_wait().ok().flatten().is_some() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

/// The mappings saved, by action: each written where it differs from what the file says (its own
/// value, else VPX's default the page was given), the rest of the file as it was.
pub fn save(mappings: &BTreeMap<String, String>, defaults: &BTreeMap<String, String>) -> Result<(), String> {
    let entries = vpi_settings::read_all();
    vpi_settings::save(&changes(&entries, mappings, defaults))
}

fn changes(entries: &[(String, String, String)], mappings: &BTreeMap<String, String>, defaults: &BTreeMap<String, String>) -> Vec<Change> {
    let mut out = Vec::new();
    for (action, text) in mappings {
        // an action's name, never anything else of the file's
        if action.is_empty() || !action.chars().all(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        let key = format!("Mapping.{action}");
        let now = vpi_settings::get(entries, "Input", &key).map(|v| v.trim().to_string()).or_else(|| defaults.get(action).cloned()).unwrap_or_default();
        if normalised(&now) != normalised(text) {
            out.push(Change::set("Input", &key, text.trim()));
        }
    }
    out
}

/// A mapping's text with its spacing made even, for comparing.
fn normalised(text: &str) -> String {
    text.split('|').map(|g| g.split('&').map(str::trim).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mappings_that_changed_are_written() {
        let file = "[Input]\nMapping.Start = Key;30\n; mine\n";
        let entries = vpi_settings::parse_ini(file);
        let defaults: BTreeMap<String, String> = [("Start", "Key;30"), ("LeftFlipper", "Key;225"), ("Tilt", "Key;23")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let mut mappings = defaults.clone();
        assert!(changes(&entries, &mappings, &defaults).is_empty());
        mappings.insert("LeftFlipper".into(), "Key;225 | SDLJoy_03000000_1;4".into());
        mappings.insert("Start".into(), "Key;30|Key;40".into());
        let out = vpi_settings::edit(file, &changes(&entries, &mappings, &defaults));
        assert!(out.contains("Mapping.Start = Key;30|Key;40") && out.contains("Mapping.LeftFlipper = Key;225 | SDLJoy_03000000_1;4") && out.contains("; mine"));
        assert!(!out.contains("Mapping.Tilt"));
        // no name but an action's goes in
        mappings.insert("Bad]\n[X".into(), "Key;1".into());
        assert!(!vpi_settings::edit(file, &changes(&entries, &mappings, &defaults)).contains("[X"));
    }
}
