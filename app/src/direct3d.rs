//! VPX kept from Direct3D 12 on a PC whose graphics can't draw with it. VPX 10.8.1 and newer's BGFX
//! program, left to choose (`[Player]` `GfxBackend` `Default`), takes Direct3D 12 wherever Windows
//! has it, and its shaders for it are made for shader model 6.0, its Direct3D 11 ones for 5.0. An
//! older graphics chip, or one with an old driver, has a Direct3D 12 that stops at 5.1: it refuses
//! VPX's first drawing step (`BGFX FATAL 1: Failed to create graphics PSO`), and VPX ends itself
//! before any table plays. So before the app starts VPX — a game, a test, a machine's first start, a
//! script's check, and as a VPX is put in — the chip Windows gives VPX is asked how far its
//! Direct3D 12 goes (`vpi-player --graphics-check`), once while the app runs, and where that's too
//! short Direct3D 11 is set in VPX's own settings (`library::vpx::draw_with_direct3d11`). A choice
//! of the user's is left as it is. Ours.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The shader model VPX's Direct3D 12 shaders are made for, 6.0, in tens.
const VPX_NEEDS: u32 = 60;

/// The graphics chip Windows gives a program, and its Direct3D 12's highest shader model up to 6.0,
/// in tens: none where it has no Direct3D 12, or where nothing answered.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chip {
    pub name: String,
    pub shader_model: Option<u32>,
}

impl Chip {
    /// Whether VPX's Direct3D 12 can't draw on it: it has one, which stops short of what VPX's
    /// shaders need. With none at all, VPX takes Direct3D 11 by itself.
    fn stops_vpx(&self) -> bool {
        self.shader_model.is_some_and(|m| m < VPX_NEEDS)
    }

    /// How far its Direct3D 12 goes, in words.
    fn said(&self) -> String {
        match self.shader_model {
            Some(m) => format!("shader model {}.{}", m / 10, m % 10),
            None => "none".into(),
        }
    }
}

/// The chips asked about while the app runs, by the graphics preference each was asked with.
static ASKED: Mutex<Vec<(Option<&'static str>, Chip)>> = Mutex::new(Vec::new());

/// The chip Windows gives VPX's program, asked the first time.
fn chip_for(program: &Path) -> Chip {
    let preference = crate::gpu_preference::chosen(program);
    let mut asked = ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, chip)) = asked.iter().find(|(p, _)| *p == preference) {
        return chip.clone();
    }
    let chip = crate::screens::player().and_then(|player| ask(&player, preference)).unwrap_or_else(|e| {
        eprintln!("what this PC's graphics can do couldn't be asked: {e}");
        Chip::default()
    });
    asked.push((preference, chip.clone()));
    chip
}

/// The player at `player` asked about the chip for a graphics preference, at most ten seconds: a
/// program of its own, as an old graphics driver can stop the one that asks.
fn ask(player: &Path, preference: Option<&str>) -> Result<Chip, String> {
    use std::process::Stdio;
    let mut command = std::process::Command::new(player);
    command.arg("--graphics-check").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(p) = preference {
        command.arg("--preference").arg(p);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // a console program: no console window shows
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                return Err("no answer in ten seconds".into());
            }
        }
    }
    let mut out = String::new();
    if let Some(mut s) = child.stdout.take() {
        use std::io::Read as _;
        s.read_to_string(&mut out).map_err(|e| e.to_string())?;
    }
    serde_json::from_str(out.trim()).map_err(|_| "it said nothing".to_string())
}

/// Before the app starts this VPX, and as it's put in: Direct3D 11 set in its settings where it's
/// left to choose and its Direct3D 12 can't draw on this PC, said in the app's log.
pub fn before_vpx(vpx: &::library::vpx::Vpx) {
    if !crate::play::is_bgfx(&vpx.program) || !::library::vpx::left_to_choose_its_graphics(vpx) {
        return;
    }
    let chip = chip_for(&vpx.program);
    if !chip.stops_vpx() {
        return;
    }
    match ::library::vpx::draw_with_direct3d11(vpx) {
        Ok(true) => eprintln!(
            "VPX draws with Direct3D 11 on this PC, set in its settings: its Direct3D 12 needs shader model {}.{}, and {}'s stops at {}",
            VPX_NEEDS / 10,
            VPX_NEEDS % 10,
            chip.name,
            chip.said()
        ),
        Ok(false) => {}
        Err(e) => eprintln!("VPX couldn't be set to draw with Direct3D 11: {e}"),
    }
}

/// The chip asked about before any game waits for the answer, where this VPX is left to choose:
/// nothing set yet.
pub fn ask_ahead(vpx: &::library::vpx::Vpx) {
    if crate::play::is_bgfx(&vpx.program) && ::library::vpx::left_to_choose_its_graphics(vpx) {
        chip_for(&vpx.program);
    }
}

/// The chip and how far its Direct3D 12 goes, in words, for a problem report.
pub fn said(program: &Path) -> String {
    let chip = chip_for(program);
    format!("{} (its Direct3D 12: {})", if chip.name.is_empty() { "unknown" } else { &chip.name }, chip.said())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_that_stops_short_of_vpxs_direct3d_12() {
        let chip = |model| Chip { name: "a chip".into(), shader_model: model };
        assert!(chip(Some(51)).stops_vpx());
        assert!(!chip(Some(60)).stops_vpx());
        // no Direct3D 12, or nothing known: VPX left to itself
        assert!(!chip(None).stops_vpx());
        assert!(!Chip::default().stops_vpx());
        assert_eq!(chip(Some(51)).said(), "shader model 5.1");
    }

    #[test]
    fn the_answer_read_as_the_player_gives_it() {
        let chip: Chip = serde_json::from_str(r#"{"name":"NVIDIA GeForce GT 730","shaderModel":51}"#).unwrap();
        assert_eq!(chip, Chip { name: "NVIDIA GeForce GT 730".into(), shader_model: Some(51) });
        let none: Chip = serde_json::from_str(r#"{"name":"an old chip","shaderModel":null}"#).unwrap();
        assert_eq!(none.shader_model, None);
    }

    /// A VPX on a pretend chip that stops at shader model 5.1, its settings a scratch folder's:
    /// `VPI_VPX_PREFS=<an empty folder, or one with a VPinballX.ini> cargo test -p app
    /// direct3d_11_set_for_an_older_chip -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn direct3d_11_set_for_an_older_chip() {
        let file = std::path::PathBuf::from(std::env::var_os("VPI_VPX_PREFS").expect("VPI_VPX_PREFS")).join("VPinballX.ini");
        let vpx = ::library::vpx::Vpx { program: r"C:\a library\VPinballX_BGFX64.exe".into(), version: [10, 9, 0, 7267] };
        ASKED.lock().unwrap().push((crate::gpu_preference::chosen(&vpx.program), Chip { name: "a chip".into(), shader_model: Some(51) }));
        println!("--- before\n{}", std::fs::read_to_string(&file).unwrap_or_default());
        for _ in 0..2 {
            before_vpx(&vpx);
            println!("--- after\n{}", std::fs::read_to_string(&file).unwrap_or_default());
        }
    }

    /// This PC's chip as a program of each graphics preference gets it, and whether VPX's Direct3D 12
    /// can draw on it: `cargo test -p app direct3d_on_this_pc -- --ignored --nocapture`, the player
    /// built for release (nothing written).
    #[test]
    #[ignore]
    fn direct3d_on_this_pc() {
        let player = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r"..\target\release\vpi-player.exe");
        for preference in [None, Some("power-saving"), Some("high-performance")] {
            let from = Instant::now();
            let chip = ask(&player, preference).expect("the player built for release");
            println!("{}: {}, VPX's Direct3D 12 {} draw on it ({} ms)", preference.unwrap_or("no preference"), chip.name, if chip.stops_vpx() { "can't" } else { "can" }, from.elapsed().as_millis());
            println!("  its Direct3D 12: {}", chip.said());
        }
    }
}
