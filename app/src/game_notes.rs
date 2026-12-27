//! What a game left in VPX's log that the player can do something about, said on the table's page
//! once it ends: VPX out of graphics memory (its budget reached, pictures skipped), a screen the
//! settings name that VPX couldn't find, VPX's graphics failing with Direct3D 12 (with Direct3D 11
//! offered, `use_direct3d11`). The rest of the log stays for Report a problem.

use std::path::Path;

use serde::Serialize;
use tauri::State;

use crate::library::Shared;

/// One thing the last game's log says, for the table's page.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum GameNote {
    /// VPX reached its graphics-memory budget and skipped pictures; the supersampling it played at
    /// (`[Player]` `AAFactor`), the biggest share of that memory.
    #[serde(rename = "memory")]
    Memory { supersampling: f32 },
    /// A screen the settings name that VPX couldn't find, and the one it used instead; `fixed` where
    /// the app has since named it as VPX names screens.
    #[serde(rename = "screen")]
    Screen { asked: String, used: String, fixed: bool },
    /// The table's script stopped with an error: its line and VPX's words for it; `ball_id` where
    /// that line sets a ball's ID, which VPX 10.8.1 refuses (a ball's ID kept unique, VPX's
    /// `Ball::put_ID`) and 10.8.0 allowed; `older` where VPX 10.8.0 is in the library to play it with;
    /// `object`, the object the script couldn't create where that stopped it (`UltraDMD.DMDObject`),
    /// with the part of VPX's own that gives it where one does (`part`, in words), and `standalone`
    /// where the game played in VPX's standalone build, which runs no classic program.
    #[serde(rename = "script", rename_all = "camelCase")]
    Script { line: u32, text: String, ball_id: bool, older: bool, object: Option<String>, part: Option<&'static str>, standalone: bool },
    /// VPX's own add-ons whose file is gone from its folder, an antivirus's doing more often than
    /// not, so VPX played without them: their parts in words, and their files.
    #[serde(rename = "gone")]
    Gone { parts: Vec<&'static str>, files: Vec<String> },
    /// VPX tried to play in VR — its Enable VR setting (`[PlayerVR]` `AskToTurnOn`) on, or on
    /// Autodetect with a VR program on the PC — and couldn't, or VR went away during the game: the
    /// VR program VPX found (`SteamVR/OpenXR - 2.18.4`), and why where VPX's log tells (`why`):
    /// `program`, the VR program didn't start or answer as VPX asked for it (`Failed to create
    /// Instance`); `headset`, it answered without a headset, VPX never getting one, and played on
    /// the screens (`XR_ERROR_FORM_FACTOR_UNAVAILABLE`, nothing after); `lost`, the VR program went
    /// away during the game, which VPX ended (`Instance Loss Pending`); none, VPX couldn't start its
    /// session in the headset, so the table never played (`VRDevice::CreateSession`).
    #[serde(rename = "vr")]
    Vr { runtime: String, why: Option<String> },
    /// VPX crashed during the game: Windows' code it ended with (`0xC0000005`), the kind of error in
    /// words, and the add-on whose thread it crashed on where its log tells one (`PinMAME`); `no_avx`
    /// where it's an instruction the processor doesn't have and this PC's has no AVX, which VPX's
    /// 10.9.0 builds need (`library::vpx::MADE_FOR_NEEDS_AVX`).
    #[serde(rename = "crash", rename_all = "camelCase")]
    Crash { code: String, what: String, part: Option<String>, no_avx: bool },
    /// VPX's graphics library, BGFX, stopped VPX as it drew with Direct3D 12 — on an older graphics
    /// chip it can fail to make one of VPX's drawing steps (`Failed to create PSO!`), and VPX ends
    /// itself there (its `tBGFXCallback::fatal`): BGFX's words. VPX's Graphics Backend (`[Player]`
    /// `GfxBackend`) leaves the choice to BGFX unless set, which takes Direct3D 12 where Windows has it.
    #[serde(rename = "graphics")]
    Graphics { said: String },
    /// A game in VR drawn too slowly to play there: the frames a second VPX drew, as our add-on timed
    /// them (`vr_slow`).
    #[serde(rename = "vrSlow")]
    VrSlow { fps: u32 },
    /// The machine shows its scores on digit displays VPX's AlphaDMD add-on doesn't know, so it
    /// couldn't draw them as dots, which is how VPX shows a score display over a PinUP pack's
    /// backglass or on a DMD panel: the digits of each of its displays (`6, 6, 6, 6, 1, 1`, a Taito
    /// machine's), as VPX's log gives them.
    #[serde(rename = "digits")]
    Digits { layout: String },
}

/// Fewer frames a second than this in a headset is too few to play there (a headset shows 72 or
/// more; its VR program makes up some missed frames, not most).
const VR_TOO_SLOW_FPS: f64 = 30.0;

/// A game in VR drawn too slowly to play there, from what our add-on timed (`frames`, its JSON:
/// `frames`, `seconds`, `medianMs`) and VPX's log of the game (`log`, its last run): only where a
/// headset answered VPX, so the game played in it, for more than a few seconds.
pub fn vr_slow(frames: &str, log: &str) -> Option<GameNote> {
    let run = log.rfind("Starting VPX").map_or(log, |at| &log[at..]);
    if !run.contains("Headset recommended resolution") {
        return None;
    }
    let timed: serde_json::Value = serde_json::from_str(frames).ok()?;
    let (count, median) = (timed["frames"].as_u64()?, timed["medianMs"].as_f64()?);
    let fps = if median > 0.0 { 1000.0 / median } else { return None };
    (count >= 100 && fps < VR_TOO_SLOW_FPS).then(|| GameNote::VrSlow { fps: fps.round() as u32 })
}

/// Windows' codes a program ends with when it crashes (an exception nothing handled), in words; the
/// codes `library::vpx::stopped_loading` tells, Windows stopping it as it loads, and Ctrl+C's left
/// out.
fn crash_words(code: u32) -> Option<&'static str> {
    Some(match code {
        0xC000_0005 => "an access violation, memory it read or wrote that it shouldn't have",
        0xC000_00FD => "a stack overflow",
        0xC000_0374 => "its memory was damaged (heap corruption)",
        0xC000_0409 => "one of its own safety checks failed",
        0xC000_001D => "an instruction the processor doesn't have",
        0xC000_0094 => "a division by zero",
        0xC000_0096 => "a privileged instruction",
        0xC000_0417 => "an invalid parameter given to its runtime",
        0xE06D_7363 => "an error in its code that nothing caught",
        0x8000_0003 => "a failed check of its own (a breakpoint)",
        0xC000_0135 | 0xC000_0139 | 0xC000_007B | 0xC000_0142 | 0xC000_013A => return None,
        c if c >= 0xC000_0000 => "an error Windows stopped it for",
        _ => return None,
    })
}

/// VPX's crash, from the code it ended with and its last run's log: the code where it's a crash's;
/// else, with no code, a crash VPX's log tells (`… unhandled Windows exception: access violation
/// (0xc0000005) …`, as VPX's Serum add-on writes down any crash it sees). The part it crashed in:
/// the add-on whose log lines come from the crash's thread (PinMAME's emulation runs on a thread of
/// its own); none on VPX's main thread.
pub fn crash_of(code: Option<i32>, text: &str) -> Option<GameNote> {
    let run = text.rfind("Starting VPX").map_or(text, |at| &text[at..]);
    let line = run.lines().filter(|l| l.contains("unhandled Windows exception") || l.contains("Unhandled exception")).last();
    let code = match code {
        Some(c) => c as u32,
        None => {
            let at = line?.to_ascii_lowercase();
            let hex = at.split("(0x").nth(1)?.split(')').next()?;
            u32::from_str_radix(hex, 16).ok()?
        }
    };
    let what = crash_words(code)?;
    // `<date> <time> <level> [<thread>] [<where>] …`, an add-on's `<where>` its name, then a colon,
    // then its own (`PinMAME:PinMAME::OnLogMessage@256`); VPX's own `<class>::<function>`
    let thread_of = |l: &str| l.split_once('[').and_then(|(_, r)| r.split_once(']')).map(|(t, _)| t.to_string());
    let addon_of = |l: &str, thread: &str| -> Option<String> {
        let (_, rest) = l.split_once(&format!("[{thread}] ["))?;
        let (name, after) = rest.split(']').next()?.split_once(':')?;
        (!name.is_empty() && !after.starts_with(':')).then(|| name.to_string())
    };
    let part = line.and_then(thread_of).filter(|t| t != "Main").and_then(|thread| {
        let own = line.and_then(|l| addon_of(l, &thread));
        run.lines().filter_map(|l| addon_of(l, &thread)).filter(|p| Some(p) != own.as_ref()).last()
    });
    Some(GameNote::Crash { code: format!("0x{code:08X}"), what: what.to_string(), part, no_avx: code == 0xC000_001D && !::library::vpx::has_avx() })
}

/// The first script error of VPX's last run, as `Player::OnScriptError` logs one: `Runtime error
/// on line <n>, col <c>: <words>` (or `Compile error …`).
fn script_error(run: &str) -> Option<(u32, String)> {
    run.lines().find_map(|l| {
        let at = l.find(" error on line ")?;
        if !(l[..at].ends_with("Runtime") || l[..at].ends_with("Compile")) {
            return None;
        }
        let rest = &l[at + " error on line ".len()..];
        let (line, rest) = rest.split_once(',')?;
        let text = rest.split_once(": ").map_or("", |(_, t)| t).trim().to_string();
        Some((line.trim().parse().ok()?, text))
    })
}

/// Whether a script's line sets a ball's ID (`ball.ID = 3`, `BOT(i).ID = …`, a new ball's
/// `Kicker1.CreateSizedBallWithMass(BallSize / 2, BallMass).ID = 5`): a statement of its own
/// starting with a name ending `.ID`, a call's arguments in it, then `=`; a comparison after `If`,
/// `ElseIf`, `While`, `Until` or `Case` doesn't count, nor text in quotes.
pub fn sets_a_balls_id(line: &str) -> bool {
    line.split(':').any(|statement| {
        let s = statement.trim();
        let lower = s.to_ascii_lowercase();
        if ["if ", "elseif ", "while ", "do ", "loop ", "case ", "select "].iter().any(|k| lower.starts_with(k)) {
            return false;
        }
        let Some(eq) = lower.find('=') else { return false };
        let target = lower[..eq].trim_end();
        target.ends_with(".id") && target.chars().all(|c| c.is_ascii_alphanumeric() || "_.(), /*+-".contains(c))
    })
}

/// The script that played the table: the one beside it (`<table>.vbs`, which VPX plays in its
/// own's place), else its own.
fn script_played(table: &Path) -> Option<String> {
    let beside = table.with_extension("vbs");
    let bytes = std::fs::read(&beside).ok().or_else(|| ::library::table::own_script(table).ok())?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The script error's note filled in: whether its line sets a ball's ID, read from the script that
/// played; whether VPX 10.8.0 is there to play the table with (`older`), and whether the game
/// played in VPX's standalone build (`standalone`), each decided by the caller.
pub fn fill_script(notes: &mut [GameNote], table: &Path, older: bool, standalone: bool) {
    for n in notes {
        if let GameNote::Script { line, ball_id, older: o, standalone: s, .. } = n {
            *ball_id = script_played(table).and_then(|s| s.lines().nth((*line as usize).saturating_sub(1)).map(sets_a_balls_id)).unwrap_or(false);
            *o = older;
            *s = standalone;
        }
    }
}

/// The object a script couldn't create, as VBScript words it (`ActiveX component can't create
/// object: 'UltraDMD.DMDObject'`): the name in quotes after it, where it gives one.
fn object_not_made(text: &str) -> Option<String> {
    let rest = &text[text.to_ascii_lowercase().find("create object")? + "create object".len()..];
    let open = rest.find(['\'', '"'])?;
    let quote = rest[open..].chars().next()?;
    let name = &rest[open + 1..];
    Some(name[..name.find(quote)?].trim().to_string()).filter(|n| !n.is_empty())
}

/// The notes VPX's log holds for its last run (from its last start): each kind once, each screen
/// once. `supersampling`: what VPX played at, for the memory note.
pub fn from_log(text: &str, supersampling: f32) -> Vec<GameNote> {
    let run = text.rfind("Starting VPX").map_or(text, |at| &text[at..]);
    let mut notes = Vec::new();
    if let Some((line, text)) = script_error(run) {
        let object = object_not_made(&text);
        let part = object.as_deref().and_then(crate::addons::part_giving);
        notes.push(GameNote::Script { line, text, ball_id: false, older: false, object, part, standalone: false });
    }
    if run.contains("GPU memory budget reached") {
        notes.push(GameNote::Memory { supersampling });
    }
    // BGFX's own fatal error while VPX drew with Direct3D 12 (`…renderer_d3d12.cpp:4623BGFX FATAL 1:
    // Failed to create PSO!`)
    if let Some(line) = run.lines().find(|l| l.contains("BGFX FATAL") && (l.contains("renderer_d3d12") || run.contains("using Direct3D 12 backend"))) {
        let said = line.split_once("BGFX FATAL").map_or("", |(_, r)| r.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == ':')).trim().to_string();
        notes.push(GameNote::Graphics { said });
    }
    // VPX's `VRDevice`: `OpenXR Runtime: <name>`, its errors `ERROR: OPENXR: <code> (<name>) <what>`,
    // `Headset recommended resolution` once a headset has answered it
    let xr_error = |what: &str| run.lines().any(|l| l.contains("ERROR: OPENXR:") && l.contains(what));
    let answered = run.contains("Headset recommended resolution");
    let why = if run.lines().any(|l| l.contains("[VRDevice::CreateSession") && l.contains("Failed to create Session")) {
        Some(None)
    } else if run.contains("OPENXR: Instance Loss Pending") && answered {
        Some(Some("lost"))
    } else if xr_error("Failed to create Instance") {
        Some(Some("program"))
    } else if xr_error("XR_ERROR_FORM_FACTOR_UNAVAILABLE") && !answered {
        Some(Some("headset"))
    } else {
        None
    };
    if let Some(why) = why {
        let runtime = run.lines().find_map(|l| l.split_once("OpenXR Runtime: ").map(|(_, r)| r.trim().to_string())).unwrap_or_default();
        notes.push(GameNote::Vr { runtime, why: why.map(str::to_string) });
    }
    // VPX's AlphaDMD add-on: `Unsupported segment layout (6 displays: 6, 6, 6, 6, 1, 1)`
    if let Some(layout) = run.lines().find_map(|l| l.split_once("Unsupported segment layout (")).map(|(_, r)| r.trim_end().trim_end_matches(')')) {
        let layout = layout.split_once(": ").map_or(layout, |(_, digits)| digits);
        notes.push(GameNote::Digits { layout: layout.trim().to_string() });
    }
    // VPX's `Window::GetDisplayConfig`: `The selected display "<asked>" is not available. Using
    // display "<used>" instead.`
    for line in run.lines() {
        let Some(rest) = line.split_once("The selected display \"").map(|(_, r)| r) else { continue };
        let Some((asked, rest)) = rest.split_once('"') else { continue };
        let used = rest.split_once("Using display \"").and_then(|(_, r)| r.split_once('"')).map_or("", |(u, _)| u);
        let shown = |d: &str| vpi_settings::split_display_id(d).map_or(d, |(name, _, _)| name).to_string();
        let note = GameNote::Screen { asked: asked.to_string(), used: shown(used), fixed: false };
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes
}

/// The supersampling a table plays at: its own settings', else the main ones', else VPX's 1.
pub fn supersampling_of(table: &Path, main: &[(String, String, String)]) -> f32 {
    let own = std::fs::read(table.with_extension("ini")).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
    [&own[..], main].iter().find_map(|e| vpi_settings::get(e, "Player", "AAFactor").and_then(vpi_settings::vpx_float)).filter(|f| (0.5..=2.0).contains(f)).unwrap_or(1.0)
}

/// Supersampling off, VPX's own 1×: in the main settings, and taken out of the table's own where
/// it sets one.
#[tauri::command]
pub fn supersampling_off(shared: State<'_, Shared>, id: Option<String>) -> Result<(), String> {
    vpi_settings::save(&[vpi_settings::Change::set("Player", "AAFactor", "1.0")])?;
    let table = id.and_then(|id| shared.0.lock().unwrap().tables.iter().find(|t| t.id == id).map(|t| t.path.clone()));
    if let Some(file) = table.map(|t| t.with_extension("ini"))
        && let Ok(bytes) = std::fs::read(&file)
    {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if vpi_settings::get(&vpi_settings::parse_ini(&text), "Player", "AAFactor").is_some() {
            let left = vpi_settings::edit(&text, &[vpi_settings::Change::remove("Player", "AAFactor")]);
            std::fs::write(&file, left).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    Ok(())
}

/// VPX drawing with Direct3D 11 (`[Player]` `GfxBackend`, its name as VPX reads it, letter for
/// letter), for a PC whose graphics fail it with Direct3D 12: in the main settings, and taken out of
/// the table's own where it sets one.
#[tauri::command]
pub fn use_direct3d11(shared: State<'_, Shared>, id: Option<String>) -> Result<(), String> {
    vpi_settings::save(&[vpi_settings::Change::set("Player", "GfxBackend", "Direct3D11")])?;
    let table = id.and_then(|id| shared.0.lock().unwrap().tables.iter().find(|t| t.id == id).map(|t| t.path.clone()));
    if let Some(file) = table.map(|t| t.with_extension("ini"))
        && let Ok(bytes) = std::fs::read(&file)
    {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if vpi_settings::get(&vpi_settings::parse_ini(&text), "Player", "GfxBackend").is_some() {
            let left = vpi_settings::edit(&text, &[vpi_settings::Change::remove("Player", "GfxBackend")]);
            std::fs::write(&file, left).map_err(|e| format!("{}: {e}", file.display()))?;
        }
    }
    Ok(())
}

/// VR off in VPX's settings, its own default: Enable VR Disabled (`[PlayerVR]` `AskToTurnOn = 2`), so
/// tables play on the screens.
#[tauri::command]
pub fn vr_off() -> Result<(), String> {
    vpi_settings::save(&[vpi_settings::Change::set("PlayerVR", "AskToTurnOn", "2")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vpx_trying_vr_and_failing_is_read_from_its_log() {
        let log = "2025-01-02 17:01:05.413 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.8.1 Beta (Rev. 6758 (0af977650), windows BGFX 64bits)\n\
            2025-01-02 17:01:06.299 INFO  [Main] [VRDevice::VRDevice@327] OpenXR Runtime: SteamVR/OpenXR - 2.18.4\n\
            2025-01-02 17:01:06.302 ERROR [Main] [XRD3D11Backend::XRD3D11Backend@76] ERROR: OPENXR: -1 (XR_ERROR_VALIDATION_FAILURE) Failed to find matching graphics adapter from xrGetD3D11GraphicsRequirementsKHR.\n\
            2025-01-02 17:01:06.722 ERROR [RenderThread] [VRDevice::CreateSession@710] ERROR: OPENXR: -38 (XR_ERROR_GRAPHICS_DEVICE_INVALID) Failed to create Session.\n";
        assert_eq!(from_log(log, 1.0), vec![GameNote::Vr { runtime: "SteamVR/OpenXR - 2.18.4".into(), why: None }]);
    }

    #[test]
    fn digits_vpx_cant_draw_as_dots_are_said() {
        let log = "2025-01-07 18:52:34.180 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.9.0 Beta (Rev. 7328 (01908a0fb), windows BGFX 64bits)\n\
            2025-01-07 18:52:36.411 INFO  [Main] [AlphaDMD:AlphaDMD::SetupRenderer::<lambda_1>::operator ()@612] Unsupported segment layout (6 displays: 6, 6, 6, 6, 1, 1)\n";
        assert_eq!(from_log(log, 1.0), vec![GameNote::Digits { layout: "6, 6, 6, 6, 1, 1".into() }]);
        // digits it knows: nothing to say
        let known = "Starting VPX\n[AlphaDMD:AlphaDMD::SetupRenderer::<lambda_1>::operator ()@617] Matched layout 4x7+2x2 (6 displays: 7, 7, 7, 7, 2, 2)\n";
        assert!(from_log(known, 1.0).is_empty());
    }

    #[test]
    fn a_game_in_vr_drawn_too_slowly_is_said() {
        let played = "2025-01-05 22:13:30.000 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\n2025-01-05 22:13:34.336 INFO  [Main] [VRDevice::SetupHMD@622] Headset recommended resolution: 3072x3264\n";
        // two frames a second in the headset
        assert_eq!(vr_slow(r#"{"frames":240,"seconds":120.0,"medianMs":500}"#, played), Some(GameNote::VrSlow { fps: 2 }));
        // 72 a second: nothing to say
        assert_eq!(vr_slow(r#"{"frames":8000,"seconds":111.0,"medianMs":14}"#, played), None);
        // played on the screens, or too short to tell, or nothing timed
        assert_eq!(vr_slow(r#"{"frames":240,"seconds":120.0,"medianMs":500}"#, "Starting VPX\nall well\n"), None);
        assert_eq!(vr_slow(r#"{"frames":20,"seconds":10.0,"medianMs":500}"#, played), None);
        assert_eq!(vr_slow("", played), None);
    }

    #[test]
    fn why_vr_didnt_play_is_read_from_vpxs_log() {
        let start = "2025-01-05 20:42:50.700 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.9.0 Beta (Rev. 7210, windows BGFX 64bits)\n";
        let runtime = "2025-01-05 20:42:50.822 INFO  [Main] [VRDevice::VRDevice@344] OpenXR Runtime: VirtualDesktopXR - 1.1.0\n";
        let vr = |why: Option<&str>, runtime: &str| vec![GameNote::Vr { runtime: runtime.into(), why: why.map(str::to_string) }];
        // Virtual Desktop answering without the headset: VPX played on the screens
        let headset = format!(
            "{start}{runtime}2025-01-05 20:42:50.824 ERROR [Main] [VRDevice::SetupHMD@508] ERROR: OPENXR: -35 (XR_ERROR_FORM_FACTOR_UNAVAILABLE) Failed to get SystemID.\n\
             2025-01-05 20:42:50.900 INFO  [Main] [VPX::Window::Window@364] Window #0 (3840x2160) was created on display Generic PnP Monitor [0, 0]\n"
        );
        assert_eq!(from_log(&headset, 1.0), vr(Some("headset"), "VirtualDesktopXR - 1.1.0"));
        // a headset found as VPX asked again: VR played, nothing to say
        let found = format!("{headset}2025-01-05 20:42:53.000 INFO  [Main] [VRDevice::SetupHMD@622] Headset recommended resolution: 3072x3264\n");
        assert!(from_log(&found, 1.0).is_empty());
        // the VR program not there: no runtime named yet
        let program = format!("{start}2025-01-05 20:42:50.824 ERROR [Main] [VRDevice::VRDevice@293] ERROR: OPENXR: -51 () Failed to create Instance.\n");
        assert_eq!(from_log(&program, 1.0), vr(Some("program"), ""));
        // the VR program gone during the game
        let lost = format!(
            "{start}{runtime}2025-01-05 22:13:34.336 INFO  [Main] [VRDevice::SetupHMD@622] Headset recommended resolution: 3072x3264\n\
             2025-01-05 22:20:00.000 INFO  [Main] [VRDevice::PollEvents@944] OPENXR: Instance Loss Pending at: 123\n"
        );
        assert_eq!(from_log(&lost, 1.0), vr(Some("lost"), "VirtualDesktopXR - 1.1.0"));
    }

    #[test]
    fn the_last_runs_notes_are_read_from_vpxs_log() {
        let log = "\u{feff}2025-01-02 21:28:43.026 INFO  [Main] [VPApp::InitInstance@332] Starting VPX - v10.8.1 Beta (Rev. 5436)\n\
            2025-01-02 21:29:00.000 WARN  [Main] [TextureManager::NotifyPressure@304] GPU memory budget reached: 15000 / 15977 MB used\n\
            2025-01-03 17:41:54.689 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.8.1 Beta (Rev. 6625 (2ad1916b2), windows BGFX 64bits)\n\
            2025-01-03 17:41:56.052 WARN  [Main] [VPX::Window::GetDisplayConfig@87] The selected display \"Wide Screen\" is not available. Using display \"Main Screen [0, 0]\" instead.\n\
            2025-01-03 17:42:31.730 WARN  [Main] [TextureManager::NotifyPressure@304] GPU memory budget reached: 13570 / 15977 MB used, 3432 MB of managed textures\n\
            2025-01-03 17:42:31.731 WARN  [Main] [TextureManager::NotifyPressure@304] GPU memory budget reached: 13570 / 15977 MB used, 3431 MB of managed textures\n\
            2025-01-03 17:42:40.000 WARN  [Main] [VPX::Window::GetDisplayConfig@87] The selected display \"Wide Screen\" is not available. Using display \"Main Screen [0, 0]\" instead.\n";
        assert_eq!(
            from_log(log, 2.0),
            vec![GameNote::Memory { supersampling: 2.0 }, GameNote::Screen { asked: "Wide Screen".into(), used: "Main Screen".into(), fixed: false }]
        );
        // a run without either: nothing, whatever runs before it said
        assert!(from_log(&format!("{log}2025-01-03 18:00:00.000 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\nall well\n"), 1.0).is_empty());
        // a script stopped by an error: its first one, its line and words
        let stopped = format!("{log}2025-01-03 18:10:00.000 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\n2025-01-03 18:10:05.000 ERROR [Main] [Player::OnScriptError@1663] Runtime error on line 1234, col 5: Unspecified error\n2025-01-03 18:10:06.000 ERROR [Main] [Player::OnScriptError@1663] Runtime error on line 99, col 1: Object required\n");
        assert_eq!(from_log(&stopped, 1.0), vec![GameNote::Script { line: 1234, text: "Unspecified error".into(), ball_id: false, older: false, object: None, part: None, standalone: false }]);
    }

    #[test]
    fn a_crash_told_from_vpxs_code_and_its_log() {
        let log = "2025-01-04 16:09:41.396 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.9.0 (Rev. 7053, windows BGFX 64bits)\n\
            2025-01-04 16:09:44.214 INFO  [Main] [PinMAME:PinMAME::Controller::SetGameName@149] Game found: name=nbaf_31\n\
            2025-01-04 16:09:44.258 INFO  [17884] [PinMAME:PinMAME::OnLogMessage@256] osd_display_loading_rom_message(): loading fb_g11.3_1  ...\n\
            2025-01-04 16:09:44.288 INFO  [17884] [PinMAME:PinMAME::OnLogMessage@256] osd_create_display: 60.00 fps\n\
            2025-01-04 16:11:11.574 WARN  [Main] [InputManager::OnFlipperRotateToEnd@1862] Late flip: right key\n\
            2025-01-04 16:12:13.781 INFO  [17884] [Serum:Serum::OnSerumLog@188] libserum fatal error in unhandled Windows exception: access violation (0xc0000005) while reading address 0000000277E94DF0 at 00007FF976B31B7B\n";
        let access = |part: Option<&str>| GameNote::Crash { code: "0xC0000005".into(), what: crash_words(0xC000_0005).unwrap().into(), part: part.map(str::to_string), no_avx: false };
        assert_eq!(crash_of(Some(0xC000_0005_u32 as i32), log), Some(access(Some("PinMAME"))));
        // no code: told by the log alone
        assert_eq!(crash_of(None, log), Some(access(Some("PinMAME"))));
        // a crash on VPX's main thread, or with no line in the log: no part
        assert_eq!(crash_of(Some(0xC000_0005_u32 as i32), &log.replace("[17884] [Serum", "[Main] [Serum")), Some(access(None)));
        assert_eq!(crash_of(Some(0xC000_0005_u32 as i32), "Starting VPX\nall well\n"), Some(access(None)));
        // on a thread of VPX's own: VPX's own lines there name no add-on
        let render = "2025-01-04 16:09:41.396 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\n\
            2025-01-04 16:10:00.000 INFO  [RenderThread] [RenderView::RenderStatics@847] Performing prerendering of static parts.\n\
            2025-01-04 16:12:13.781 INFO  [RenderThread] [Serum:Serum::OnSerumLog@188] libserum fatal error in unhandled Windows exception: access violation (0xc0000005) while reading address 0 at 0\n";
        assert_eq!(crash_of(Some(0xC000_0005_u32 as i32), render), Some(access(None)));
        // ended as usual, or stopped as it loaded (said apart): no crash
        assert_eq!(crash_of(Some(0), "Starting VPX\nall well\n"), None);
        assert_eq!(crash_of(Some(1), log), None);
        assert_eq!(crash_of(Some(0xC000_0135_u32 as i32), log), None);
        assert_eq!(crash_of(None, "Starting VPX\nall well\n"), None);
        // an earlier run's crash isn't this one's
        assert_eq!(crash_of(None, &format!("{log}2025-01-04 16:20:00.000 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\nall well\n")), None);
    }

    /// The notes a table's page would show after the last game in a VPX log (a problem report's
    /// `vpinball.log`, say), and the crash VPX's code `VPI_VPX_CODE` would add: `VPI_VPX_LOG=<file>
    /// cargo test -p app notes_of_a_vpx_log -- --ignored --nocapture`. Nothing written.
    #[test]
    #[ignore]
    fn notes_of_a_vpx_log() {
        let file = std::env::var_os("VPI_VPX_LOG").expect("VPI_VPX_LOG");
        let text = String::from_utf8_lossy(&std::fs::read(file).unwrap()).into_owned();
        println!("notes: {:?}", from_log(&text, 1.0));
        let code = std::env::var("VPI_VPX_CODE").ok().and_then(|c| i64::from_str_radix(c.trim_start_matches("0x"), 16).ok()).map(|c| c as u32 as i32);
        println!("crash: {:?}", crash_of(code, &text));
    }

    #[test]
    fn vpxs_graphics_failing_with_direct3d_12_is_read_from_its_log() {
        // VPX 10.9 on an Intel HD 520: BGFX on Direct3D 12 couldn't make a drawing step
        let log = "2025-01-06 08:28:21.426 INFO  [Main] [VPApp::InitInstance@354] Starting VPX - v10.9.0 Beta (Rev. 7053 (edf012dc7), windows BGFX 64bits)\n\
            2025-01-06 08:28:23.447 INFO  [RenderThread] [RenderDevice::RenderThread@554] BGFX initialized using Direct3D 12 backend (1366x768 RGBA8)\n\
            2025-01-06 08:28:23.875 INFO  [Main] [LoadProgress::SetProgress@39] Loading Textures... 45%\n\
            2025-01-06 08:28:23.910 ERROR [RenderThread] [RenderDevice::tBGFXCallback::fatal@98] D:\\a\\vpinball\\vpinball\\external\\windows-x64\\Release\\bgfx\\bgfx.cmake\\bgfx\\src\\renderer_d3d12.cpp:4623BGFX FATAL 1: Failed to create PSO!\n";
        assert_eq!(from_log(log, 1.0), vec![GameNote::Graphics { said: "Failed to create PSO!".into() }]);
        // with Direct3D 11, or a fatal error of another renderer's: not this note
        assert!(from_log(&log.replace("Direct3D 12 backend", "Direct3D 11 backend").replace("renderer_d3d12", "renderer_d3d11"), 1.0).is_empty());
        // an earlier run's isn't this one's
        assert!(from_log(&format!("{log}2025-01-06 09:00:00.000 INFO  [Main] [VPApp::InitInstance@354] Starting VPX\nall well\n"), 1.0).is_empty());
    }

    #[test]
    fn the_object_a_script_couldnt_create_is_read_from_its_error() {
        assert_eq!(object_not_made("ActiveX component can't create object: 'UltraDMD.DMDObject'"), Some("UltraDMD.DMDObject".into()));
        assert_eq!(object_not_made("ActiveX component can't create object: \"VPinMAME.Controller\""), Some("VPinMAME.Controller".into()));
        // no name given, or another error
        assert_eq!(object_not_made("ActiveX component can't create object"), None);
        assert_eq!(object_not_made("Object required: 'PState(...)'"), None);
        let log = "2025-01-04 18:00:00.000 INFO  [Main] Starting VPX\n2025-01-04 18:00:05.000 ERROR [Main] [Player::OnScriptError@1358] Runtime error on line 12, col 4: ActiveX component can't create object: 'B2S.Server'\n";
        let mut notes = from_log(log, 1.0);
        // one VPX's own add-on gives: its part named, not a program to install
        assert!(matches!(&notes[..], [GameNote::Script { line: 12, object: Some(o), part: Some("Backglasses"), standalone: false, .. }] if o == "B2S.Server"));
        assert_eq!(crate::addons::part_giving("ultradmd.dmdobject"), Some("FlexDMD and UltraDMD"));
        assert_eq!(crate::addons::part_giving("Scripting.FileSystemObject"), None);
        fill_script(&mut notes, Path::new("not there.vpx"), false, true);
        assert!(matches!(&notes[..], [GameNote::Script { standalone: true, .. }]));
    }

    #[test]
    fn a_line_setting_a_balls_id_is_told_from_a_comparison() {
        assert!(sets_a_balls_id("    BOT(b).ID = b"));
        assert!(sets_a_balls_id("Set aBall = kicker1.CreateBall : aBall.ID = 3"));
        assert!(sets_a_balls_id("ball.id=7 ' its number"));
        assert!(sets_a_balls_id("\tCapKicker1.CreateSizedBallWithMass (Ballsize/2,BallMass).ID=5"));
        assert!(sets_a_balls_id("Kicker1.CreateSizedBallWithMass(BallSize / 2, BallMass * 1.1).ID = 1"));
        assert!(!sets_a_balls_id("If ball.ID = 3 Then PlaySound \"x\""));
        assert!(!sets_a_balls_id("id = ball.ID"));
        assert!(!sets_a_balls_id("Select Case ball.ID"));
        assert!(!sets_a_balls_id("Debug.Print \"ball.ID = \" & ball.ID"));
    }
}
