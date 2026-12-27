//! VPMU (VPMUnleashed's, its add-on GPLv3+ on PinMAME's core; not PinMAME's team's): an add-on of
//! VPX's beside its own PinMAME that runs the machines PinMAME doesn't — Stern's SPIKE 2 games,
//! Chicago Gaming's remakes, Pedretti Gaming's, Spooky Pinball's, American Pinball's and others' —
//! inside VPX, from tables made for it, each from a ROM set the player makes from their own machine's
//! software with VPMU's app. It isn't part of the app, nor shipped with it: got from VPMU's releases
//! on the player's word (`latest`, `install`), its add-on and its two script stubs put where VPX
//! loads them, in VPX's user folder, and its app in the data folder's `Programs\VPMU`; a table made
//! for it told by its script (`plays_through`); the sets it runs and their state asked of its app
//! (`games`), which also makes a set from the player's software (`build_command`) and turns its
//! add-on on (`fix_command`). Ours.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::vpx::Vpx;

/// VPMU's page, for a PC without it.
pub const PAGE: &str = "https://github.com/VPMUnleashed/vpmu";

/// VPMU's newest release, as GitHub's API lists it to anyone.
const LATEST: &str = "https://api.github.com/repos/VPMUnleashed/vpmu/releases/latest";

/// Its add-on's folder among VPX's add-ons (`plugins\vpmu`), and the section of VPX's settings that
/// turns it on and names its PinMAME folder.
pub const FOLDER: &str = "vpmu";
pub const SECTION: &str = "Plugin.VPMU";

/// Its app (the window, and the command line the app asks of), and its viewer, which runs a game on
/// its own.
const APP: &str = "VPMU.exe";
const VIEWER: &str = "vpmu_view.exe";

/// Its system scripts' stubs, for a table that loads the file itself (`LoadVPMALT "", "spike2.vbs",
/// 3.61`): the add-on holds the scripts, a stub has it run its own copy.
const SCRIPTS: [&str; 2] = ["spike2.vbs", "cgc.vbs"];

/// Whether a table's script (read without its comments) plays its machine through VPMU: it makes
/// VPMU's controller (`CreateObject("VPMU.Controller")`, the way VPMU asks tables for), or loads one
/// of VPMU's system scripts through `LoadVPMALT`, its older way.
pub fn plays_through(script: &str) -> bool {
    let low = script.to_lowercase();
    low.contains("\"vpmu.controller\"") || (low.contains("loadvpmalt") && SCRIPTS.iter().any(|s| low.contains(&format!("\"{s}\""))))
}

/// The set a table's script (read without its comments) hands VPMU's controller: the name it makes
/// the controller under (`Set Controller = CreateObject("VPMU.Controller")`), that name's
/// `GameName`, and what it's given there — a string, or a constant or a variable given one
/// (`Controller.GameName = cGameName`, `Const cGameName = "godzilla_116"`). None where the script
/// doesn't make the controller itself (an older table loading VPMU's system script) or names no plain
/// set: its game name stands for it then.
pub fn set_in(script: &str) -> Option<String> {
    static MADE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\bset\s+(\w+)\s*=\s*createobject\(\s*"vpmu\.controller"\s*\)"#).unwrap());
    let controller = MADE.captures(script)?[1].to_string();
    let given = Regex::new(&format!(r#"(?i)\b{}\.gamename\s*=\s*(?:"([^"]+)"|(\w+))"#, regex::escape(&controller))).ok()?;
    let c = given.captures(script)?;
    let set = match (c.get(1), c.get(2)) {
        (Some(s), _) => s.as_str().to_string(),
        (None, Some(name)) => value_of(script, name.as_str())?,
        _ => return None,
    };
    crate::installed::plain_name(&set).then_some(set)
}

/// The string a script gives a constant or a variable of that name, at a line's start or after a
/// `:` (`Const VpmuSet = "godzilla_116"`, `Dim x : x = "y"`).
fn value_of(script: &str, name: &str) -> Option<String> {
    let given = Regex::new(&format!(r#"(?im)(?:^|:)\s*(?:(?:public|private|dim)\s+)?(?:const\s+)?{}\s*=\s*"([^"]+)""#, regex::escape(name))).ok()?;
    given.captures(script).map(|c| c[1].to_string())
}

/// VPMU's add-on where a VPX loads it, and its version as its own description gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Plugin {
    pub folder: PathBuf,
    pub version: Option<String>,
}

/// VPX's user folder, where VPMU goes (VPX makes it on its first start): its preferences folder.
pub fn user_folder(vpx: &Vpx) -> Option<PathBuf> {
    vpi_settings::vpx_prefs_folder_for(vpx.version)
}

/// VPMU's add-on where `vpx` loads it: in VPX's own `plugins` folder first, as VPX looks there first
/// and skips the other, else in VPX's user folder, where VPMU's own installers put it.
pub fn plugin_for(vpx: &Vpx) -> Option<Plugin> {
    let own = vpx.program.parent().map(|d| d.join("plugins").join(FOLDER));
    own.into_iter().chain(user_folder(vpx).map(|u| u.join("plugins").join(FOLDER))).find_map(|folder| {
        let cfg = std::fs::read_to_string(folder.join("plugin.cfg")).ok()?;
        Some(Plugin { version: version_in(&cfg), folder })
    })
}

/// The version an add-on's description (`plugin.cfg`) gives: `version = "1.4.3"`.
pub fn version_in(cfg: &str) -> Option<String> {
    cfg.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim().eq_ignore_ascii_case("version")).then(|| value.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty())
    })
}

/// Whether VPX's settings turn VPMU's add-on on (`[Plugin.VPMU]` `Enable`): off unless they do, as
/// VPX leaves an add-on off.
pub fn enabled(settings: &[(String, String, String)]) -> bool {
    vpi_settings::get(settings, SECTION, "Enable").and_then(vpi_settings::vpx_bool) == Some(true)
}

/// VPMU's app on this PC: where the app puts it (`programs`, the data folder's `Programs`), else
/// where VPMU's own setup puts it, the user's own Programs folder, else where its record of the
/// install beside VPX's user folder says (`vpmu-setup\installed.txt`, `app=`).
pub fn app_for(vpx: &Vpx, programs: Option<&Path>) -> Option<PathBuf> {
    let ours = programs.map(|p| p.join("VPMU").join(APP));
    let setup = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs").join("VPMU").join(APP));
    let recorded = user_folder(vpx).and_then(|u| std::fs::read_to_string(u.join("vpmu-setup").join("installed.txt")).ok()).and_then(|text| {
        text.lines().find_map(|l| l.strip_prefix("app=")).map(|folder| PathBuf::from(folder.trim()).join(APP))
    });
    [ours, setup, recorded].into_iter().flatten().find(|p| p.is_file())
}

/// A set's state as VPMU's app tells it: there, with every file its checksums say (`Ready`); not there
/// (`Missing`); there with files that aren't the set's (`Wrong`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Ready,
    Missing,
    Wrong,
}

/// A set VPMU runs: its name (`godzilla_116h`), its state, the machine and code version it is
/// (`Godzilla (Limited Edition 1.16.0)`), and where it is, where it's there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Set {
    pub name: String,
    pub state: State,
    pub title: String,
    pub place: Option<String>,
}

/// The sets VPMU's app lists (`VPMU --games`), a line each, its parts parted by tabs: the set, its
/// state, its title and, where it's there, where (`roms folder`, or the tables keeping it).
pub fn sets_in(text: &str) -> Vec<Set> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t').map(str::trim);
            let name = parts.next().filter(|n| crate::installed::plain_name(n))?.to_string();
            let state = match parts.next()?.to_ascii_lowercase().as_str() {
                "ready" => State::Ready,
                "missing" => State::Missing,
                _ => State::Wrong,
            };
            let title = parts.next().unwrap_or_default().to_string();
            let place = parts.next().map(str::to_string).filter(|p| !p.is_empty());
            Some(Set { name, state, title, place })
        })
        .collect()
}

/// VPMU's app told which VPX it works for: VPX's user folder and its program folder, so it looks
/// nowhere else.
fn for_vpx(command: &mut Command, vpx: &Vpx) {
    if let Some(user) = user_folder(vpx) {
        command.arg("--vpx-user").arg(user);
    }
    if let Some(folder) = vpx.program.parent() {
        command.arg("--vpx-app").arg(folder);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // its command line opens no window, and no console either
        command.creation_flags(0x0800_0000);
    }
}

/// The sets VPMU runs, with their state, as its app lists them for `vpx` (`VPMU --games`).
pub fn games(app: &Path, vpx: &Vpx) -> Result<Vec<Set>, String> {
    let mut command = Command::new(app);
    command.arg("--games");
    for_vpx(&mut command, vpx);
    let out = command.output().map_err(|e| format!("VPMU's app: {e}"))?;
    if !out.status.success() {
        return Err(format!("VPMU's app couldn't list its games: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(sets_in(&String::from_utf8_lossy(&out.stdout)))
}

/// The command that makes VPMU's set from the player's own game software (a card's image, or a folder
/// of them, each making a set), as its Add a game does: where VPMU keeps its sets, checked against
/// each set's checksums; its log on its output, a line at a time; exit 0, or 1 where a set wasn't made.
pub fn build_command(app: &Path, vpx: &Vpx, software: &Path) -> Command {
    let mut command = Command::new(app);
    command.arg("--build").arg(software);
    for_vpx(&mut command, vpx);
    command
}

/// A set's line in its build's log, `Done: <file> (…)`: the set made, by its file — to its `.zip`,
/// as a folder's name can hold a bracket too (`Program Files (x86)`).
pub fn made_in(log: &str) -> Vec<PathBuf> {
    log.lines()
        .filter_map(|l| l.strip_prefix("Done:"))
        .map(|rest| {
            let rest = rest.trim();
            let end = rest.to_ascii_lowercase().rfind(".zip").map(|i| i + 4).or_else(|| rest.rfind(" ("));
            PathBuf::from(rest[..end.unwrap_or(rest.len())].trim())
        })
        .collect()
}

/// Why a build made no set, as its log says it (`Not built: …`), where it does.
pub fn not_built_in(log: &str) -> Option<String> {
    log.lines().find_map(|l| l.strip_prefix("Not built:")).map(|why| why.trim().to_string())
}

/// The command that sets right one of VPMU's needs in VPX's settings as its app's Check page does:
/// `enable` turns its add-on on, `pinmame` names VPX's PinMAME folder for it; each a byte-exact edit,
/// a copy kept first.
pub fn fix_command(app: &Path, vpx: &Vpx, what: &str) -> Command {
    let mut command = Command::new(app);
    command.arg("--fix").arg(what);
    for_vpx(&mut command, vpx);
    command
}

/// VPMU's window, as its Start menu entry opens it, for that VPX.
pub fn open_command(app: &Path, vpx: &Vpx) -> Command {
    let mut command = Command::new(app);
    if let Some(user) = user_folder(vpx) {
        command.arg("--vpx-user").arg(user);
    }
    if let Some(folder) = vpx.program.parent() {
        command.arg("--vpx-app").arg(folder);
    }
    command
}

/// VPMU's newest release's package for Windows (`VPMU-v<version>-windows-x64.zip`), with the
/// checksum GitHub keeps of it; its version is the release's tag less its `v`.
pub fn latest() -> Result<crate::vpx::Release, String> {
    let (code, body) = crate::vpx::github_get(LATEST)?;
    if code != 200 {
        return Err(format!("VPMU's releases couldn't be read from GitHub (HTTP {code})."));
    }
    release_in(&body).ok_or_else(|| "VPMU's newest release has no package for Windows.".to_string())
}

/// The Windows package in GitHub's JSON of one of VPMU's releases.
fn release_in(json: &str) -> Option<crate::vpx::Release> {
    use serde_json::Value;
    let r: Value = serde_json::from_str(json).ok()?;
    let tag = r.get("tag_name")?.as_str()?.to_string();
    let file = r.get("assets")?.as_array()?.iter().find(|a| a.get("name").and_then(Value::as_str).is_some_and(|n| n.starts_with("VPMU-v") && n.ends_with("-windows-x64.zip")))?;
    let sha256 = file.get("digest")?.as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
    Some(crate::vpx::Release {
        title: format!("VPMU {}", tag.trim_start_matches('v')),
        prerelease: r.get("prerelease").and_then(Value::as_bool).unwrap_or(false),
        zip: file.get("name")?.as_str()?.to_string(),
        url: file.get("browser_download_url")?.as_str()?.to_string(),
        size: file.get("size").and_then(Value::as_u64).unwrap_or(0),
        sha256,
        tag,
    })
}

/// Whether a release (`v1.4.3`) is newer than the version installed (`1.4.2`), by its numbers.
pub fn newer_than(release: &str, installed: &str) -> bool {
    let nums = |v: &str| v.trim_start_matches('v').split('.').map(|p| p.trim().parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    nums(release) > nums(installed)
}

/// VPMU put in from its package for Windows (`zip`), as its README installs it by hand: its add-on,
/// whole, in VPX's user folder's `plugins\vpmu` (any other file the player put there, a `memmaps`
/// folder, kept); its two script stubs in VPX's user folder's `scripts`, where none of another's is
/// there; its app and viewer, with its README and licences, in `programs\VPMU`. The version put in.
/// Never while VPX runs, which would write its settings back over the change.
pub fn install(zip: &Path, vpx: &Vpx, programs: &Path) -> Result<String, String> {
    let user = user_folder(vpx).filter(|u| u.is_dir()).ok_or("VPX's user folder isn't there yet: start VPX once, then get VPMU.")?;
    let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let file = std::fs::File::open(zip).map_err(|e| fail(zip, e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", zip.display()))?;
    let app_folder = programs.join("VPMU");
    let mut version = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("{}: {e}", zip.display()))?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else { continue };
        // the package's files under its own folder (`VPMU-v1.4.3-windows-x64\…`)
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let inner: Vec<&str> = parts.iter().skip(1).map(String::as_str).collect();
        let to = match inner.as_slice() {
            ["plugins", "vpmu", rest @ ..] if !rest.is_empty() => rest.iter().fold(user.join("plugins").join(FOLDER), |p, part| p.join(part)),
            ["scripts", name] if SCRIPTS.iter().any(|s| s.eq_ignore_ascii_case(name)) => {
                let to = user.join("scripts").join(name);
                // one of another's there before is VPX's to find, left as it is
                if to.is_file() && !is_stub(&to) {
                    continue;
                }
                to
            }
            [name] if [APP, VIEWER, "README.md", "LICENSE", "THIRD_PARTY_NOTICES.md"].iter().any(|n| n.eq_ignore_ascii_case(name)) => app_folder.join(name),
            _ => continue,
        };
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
        }
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut bytes).map_err(|e| fail(&to, e))?;
        if to.file_name().is_some_and(|n| n.eq_ignore_ascii_case("plugin.cfg")) {
            version = version_in(&String::from_utf8_lossy(&bytes));
        }
        // written beside, then put in place, so a file VPX holds open fails without a half file
        let part = to.with_extension("vpi-part");
        std::fs::write(&part, &bytes).map_err(|e| fail(&part, e))?;
        std::fs::rename(&part, &to).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            fail(&to, e)
        })?;
    }
    version.ok_or_else(|| format!("{} holds no VPMU add-on.", zip.display()))
}

/// Whether a script is one of VPMU's stubs, which have its add-on run its own copy.
fn is_stub(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.contains("VPMU"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tables_script_for_vpmu_told_apart() {
        assert!(plays_through("ExecuteGlobal GetTextFile(\"controller.vbs\")\nSet Controller = CreateObject(\"VPMU.Controller\") : Controller.GameName = cGameName\n"));
        assert!(plays_through("LoadVPMALT \"\", \"spike2.vbs\", 3.61\n"));
        assert!(plays_through("LoadVPMALT \"\", \"cgc.vbs\", 3.61\n"));
        // SPIKE 2 VPX's own system script, and a classic table, aren't VPMU's
        assert!(!plays_through("LoadVPM \"01000000\", \"PADSPIKE2.vbs\", 3.10\n"));
        assert!(!plays_through("LoadVPM \"01560000\", \"WPC.VBS\", 3.26\n"));
    }

    #[test]
    fn the_set_a_script_hands_vpmus_controller() {
        // the usual way: the controller named so, its game name a constant
        assert_eq!(set_in("Const cGameName = \"godzilla_116h\"\nSet Controller = CreateObject(\"VPMU.Controller\") : Controller.GameName = cGameName\n").as_deref(), Some("godzilla_116h"));
        // a controller of its own name, its set a constant apart from the name scores are kept under
        let own = "Const cGameName = \"godzilla_pro_bwmod\"\nConst VpmuSet = \"godzilla_116\"\nSub VpmuStart\n  Set VpmuReal = CreateObject(\"VPMU.Controller\")\n  VpmuReal.GameName = VpmuSet\nEnd Sub\n";
        assert_eq!(set_in(own).as_deref(), Some("godzilla_116"));
        // a string, and a variable given one after a colon
        assert_eq!(set_in("Set c = CreateObject(\"VPMU.Controller\")\nc.GameName = \"swars_131h\"\n").as_deref(), Some("swars_131h"));
        assert_eq!(set_in("Dim s : s = \"dpool_116\"\nSet c = CreateObject(\"VPMU.Controller\")\nc.GameName = s\n").as_deref(), Some("dpool_116"));
        // an older table loading VPMU's system script, and a name that isn't plain
        assert_eq!(set_in("LoadVPMALT \"\", \"spike2.vbs\", 3.61\n"), None);
        assert_eq!(set_in("Set c = CreateObject(\"VPMU.Controller\")\nc.GameName = \"..\\x\"\n"), None);
    }

    #[test]
    fn its_sets_read_as_its_app_lists_them() {
        let text = "aero_115h\tMissing\tAerosmith (Limited Edition 1.15.0)\ngodzilla_116h\tReady\tGodzilla (Limited Edition 1.16.0)\troms folder\ndpool_116\tROMs wrong\tDeadpool (Pro 1.16.0)\troms folder\n..\\x\tReady\tnot a set\n";
        let sets = sets_in(text);
        assert_eq!(sets.len(), 3);
        assert_eq!((sets[0].name.as_str(), sets[0].state, sets[0].place.as_deref()), ("aero_115h", State::Missing, None));
        assert_eq!((sets[1].state, sets[1].title.as_str(), sets[1].place.as_deref()), (State::Ready, "Godzilla (Limited Edition 1.16.0)", Some("roms folder")));
        assert_eq!(sets[2].state, State::Wrong);
    }

    #[test]
    fn a_builds_log_read() {
        let log = "Image: godzilla_le-1_16_0_spike2.Release.8G.sdcard.raw.zip (…, 7497 MB)\nSet: godzilla_116h - Godzilla LE 1.16.0\nDone: C:\\vPinball\\VisualPinball\\VPinMAME\\roms\\godzilla_116h.zip (5954 MB, 1954 files, all ROM CRCs match)\n";
        assert_eq!(made_in(log), [PathBuf::from(r"C:\vPinball\VisualPinball\VPinMAME\roms\godzilla_116h.zip")]);
        // a folder named with a bracket
        assert_eq!(made_in("Done: C:\\Games (x86)\\VPinMAME\\roms\\dpool_116.zip (4100 MB, 900 files)\n"), [PathBuf::from(r"C:\Games (x86)\VPinMAME\roms\dpool_116.zip")]);
        assert_eq!(not_built_in(log), None);
        assert_eq!(not_built_in("Not built: Choose one file - only FunHouse 2.0's sets take several.\n").as_deref(), Some("Choose one file - only FunHouse 2.0's sets take several."));
    }

    #[test]
    fn its_version_and_releases_read() {
        assert_eq!(version_in("[configuration]\nid = \"VPMU\"\nversion = \"1.4.3\"\n").as_deref(), Some("1.4.3"));
        assert!(newer_than("v1.4.10", "1.4.3"));
        assert!(!newer_than("v1.4.3", "1.4.3"));
        let json = r#"{"tag_name":"v1.4.3","prerelease":false,"assets":[{"name":"SHA256SUMS.txt","digest":"sha256:aa"},{"name":"VPMU-v1.4.3-windows-x64-setup.exe","digest":"sha256:bb"},{"name":"VPMU-v1.4.3-windows-x64.zip","size":9536876,"digest":"sha256:E045","browser_download_url":"https://github.com/VPMUnleashed/vpmu/releases/download/v1.4.3/VPMU-v1.4.3-windows-x64.zip"}]}"#;
        let r = release_in(json).unwrap();
        assert_eq!((r.zip.as_str(), r.size, r.sha256.as_str(), r.title.as_str()), ("VPMU-v1.4.3-windows-x64.zip", 9_536_876, "e045", "VPMU 1.4.3"));
    }

    #[test]
    fn its_add_on_on_as_vpxs_settings_say() {
        assert!(enabled(&vpi_settings::parse_ini("[Plugin.VPMU]\nEnable = 1\n")));
        assert!(!enabled(&vpi_settings::parse_ini("[Plugin.VPMU]\nEnable = 0\n")));
        assert!(!enabled(&vpi_settings::parse_ini("[Plugin.PinMAME]\nEnable = 1\n")));
    }

    /// VPMU's sets and their state on this PC, as its app lists them for the library's VPX:
    /// `cargo test -p library --lib vpmu_on_this_pc -- --ignored --nocapture`. Nothing written.
    #[test]
    #[ignore]
    fn vpmu_on_this_pc() {
        let layout = crate::plan::Layout::from_folders(&vpi_settings::library_folders_now().expect("a library"));
        let vpx = crate::vpx::to_play(&layout).expect("the library's VPX");
        println!("its add-on: {:?}", plugin_for(&vpx));
        let programs = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Visual Pinball Infinite").join("Programs"));
        let app = app_for(&vpx, programs.as_deref());
        println!("its app: {app:?}");
        if let Some(app) = app {
            let sets = games(&app, &vpx).unwrap();
            println!("{} sets, ready: {:?}", sets.len(), sets.iter().filter(|s| s.state == State::Ready).map(|s| &s.name).collect::<Vec<_>>());
        }
    }
}
