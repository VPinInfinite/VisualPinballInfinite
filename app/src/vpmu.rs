//! VPMU in the app (`library::vpmu`): VPX's add-on for the machines PinMAME doesn't run — Stern's
//! SPIKE 2 games among them — whose tables play in VPX as any other, their machines from sets the
//! player makes from their own game software. Where it is in the library's VPX and the state of
//! each set its app lists, kept for the library's views (`refresh`, `State::vpmu_sets`); what
//! Settings › Library says of it (`vpmu_state`); Get VPMU, its newest release from its GitHub page,
//! checked against the checksum GitHub keeps, put in and turned on (`vpmu_get`); a set made from the
//! player's game software — a Stern card's image, or a folder of them — by VPMU's own app, in the
//! background, the tasks bar told how it goes (`vpmu_build`); and VPMU's own window (`vpmu_open`).

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::library::Shared;

/// The data folder's `Programs`, where the app puts VPMU's app.
fn programs() -> Option<PathBuf> {
    Some(crate::library::data_folder()?.join("Programs"))
}

/// The oldest VPX VPMU's add-on runs in: VPX 10.9, whose add-on interface it's made for.
const VPMU_FROM: [u16; 4] = [10, 9, 0, 0];

/// The library's VPX, which VPMU's add-on goes in: the one that plays its tables, where it's VPX
/// 10.9 or newer.
fn library_vpx(app: &AppHandle) -> Option<::library::vpx::Vpx> {
    let layout = app.state::<Shared>().0.lock().unwrap().layout.clone()?;
    ::library::vpx::to_play(&layout).filter(|v| v.version >= VPMU_FROM)
}

/// VPMU's sets and whether its add-on is in VPX, looked at afresh for the library's views: its app
/// asked for its list (a moment's work), none where it isn't there. On a thread of its own.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("vpmu".into()).spawn(move || refresh_now(&app));
}

pub(crate) fn refresh_now(app: &AppHandle) {
    let vpx = library_vpx(app);
    let there = vpx.as_ref().and_then(::library::vpmu::plugin_for).is_some();
    let sets = vpx.as_ref().filter(|_| there).and_then(|v| Some((::library::vpmu::app_for(v, programs().as_deref())?, v))).map(|(exe, v)| ::library::vpmu::games(&exe, v));
    let sets = match sets {
        Some(Ok(sets)) => sets,
        Some(Err(e)) => {
            eprintln!("VPMU's sets: {e}");
            Vec::new()
        }
        None => Vec::new(),
    };
    {
        let shared = app.state::<Shared>();
        let mut st = shared.0.lock().unwrap();
        st.vpmu_there = there;
        st.vpmu_sets = sets.into_iter().map(|s| (s.name.to_lowercase(), s)).collect();
    }
    let _ = app.emit("library-changed", ());
}

/// What Settings › Library says of VPMU.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// Whether the library has a VPX VPMU runs in (VPX 10.9 or newer), its home.
    vpx: bool,
    /// Its add-on's folder and version, where it's in that VPX, and whether VPX's settings turn it on.
    folder: Option<String>,
    version: Option<String>,
    enabled: bool,
    /// Whether its app is on this PC, which makes its sets and lists them.
    app: bool,
    /// Its sets: how many it runs, and how many of them are made here.
    sets: usize,
    ready: usize,
    /// The library's tables made for it, and how many of those have their set made.
    tables: usize,
    tables_ready: usize,
    /// Its page, for what it is.
    page: &'static str,
}

#[tauri::command]
pub async fn vpmu_state(app: AppHandle) -> State {
    tauri::async_runtime::spawn_blocking(move || state(&app)).await.unwrap_or(State { vpx: false, folder: None, version: None, enabled: false, app: false, sets: 0, ready: 0, tables: 0, tables_ready: 0, page: ::library::vpmu::PAGE })
}

fn state(app: &AppHandle) -> State {
    let vpx = library_vpx(app);
    let plugin = vpx.as_ref().and_then(::library::vpmu::plugin_for);
    let enabled = vpx.as_ref().is_some_and(|v| ::library::vpmu::enabled(&vpi_settings::parse_ini(&::library::vpx::settings_text(v))));
    let exe = vpx.as_ref().and_then(|v| ::library::vpmu::app_for(v, programs().as_deref()));
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    let ready = |set: &Option<String>| set.as_deref().and_then(|s| st.vpmu_sets.get(&s.to_lowercase())).is_some_and(|s| s.state == ::library::vpmu::State::Ready);
    let vpmu_tables: Vec<&crate::library::Table> = st.tables.iter().filter(|t| t.read.vpmu).collect();
    State {
        vpx: vpx.is_some(),
        folder: plugin.as_ref().map(|p| p.folder.display().to_string()),
        version: plugin.and_then(|p| p.version),
        enabled,
        app: exe.is_some(),
        sets: st.vpmu_sets.len(),
        ready: st.vpmu_sets.values().filter(|s| s.state == ::library::vpmu::State::Ready).count(),
        tables: vpmu_tables.len(),
        tables_ready: vpmu_tables.iter().filter(|t| ready(&t.holds.rom_set)).count(),
        page: ::library::vpmu::PAGE,
    }
}

/// VPMU's newest release's version, asked of GitHub, for Settings › Library's Update VPMU: kept for
/// six hours, as GitHub answers a PC only so many times an hour.
#[tauri::command]
pub async fn vpmu_latest() -> Result<String, String> {
    static KEPT: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);
    if let Some((at, version)) = KEPT.lock().unwrap().as_ref()
        && at.elapsed() < std::time::Duration::from_secs(6 * 3600)
    {
        return Ok(version.clone());
    }
    let version = tauri::async_runtime::spawn_blocking(|| ::library::vpmu::latest().map(|r| r.tag.trim_start_matches('v').to_string())).await.map_err(|e| e.to_string())??;
    *KEPT.lock().unwrap() = Some((std::time::Instant::now(), version.clone()));
    Ok(version)
}

/// Whether a VPX program runs now — VPX writes its settings back as it quits, over a change made
/// meanwhile — or one of VPMU's own, its window, its viewer or a set being made, which holds the
/// files Get VPMU replaces.
fn vpx_running() -> Option<&'static str> {
    let running = ::library::processes::running();
    let any = |start: &str| running.iter().any(|p| p.to_ascii_lowercase().starts_with(start));
    if any("vpinballx") {
        Some("Quit VPX first: it writes its settings back as it quits.")
    } else if any("vpmu") {
        Some("Close VPMU's window first, and wait for a set being made to be done: they hold the files Get VPMU replaces.")
    } else {
        None
    }
}

/// Get VPMU: its newest release's package for Windows downloaded, checked against the checksum
/// GitHub keeps of it, and put in — its add-on in the library's VPX, its app in the data folder —
/// then turned on in VPX's settings, with VPX's PinMAME folder for it, by its own app's fixes; the
/// library read again. The version put in.
#[tauri::command]
pub async fn vpmu_get(app: AppHandle) -> Result<String, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app = handle;
        let vpx = library_vpx(&app).ok_or("VPMU goes in VPX 10.9 or newer, and none was found for this library: Settings › Library gets VPX first.")?;
        if let Some(why) = vpx_running() {
            return Err(why.to_string());
        }
        // VPX loads add-ons from its own folder before its user folder: a VPMU there would be the one
        // that plays, whatever Get VPMU puts in the user folder
        if let Some(own) = ::library::vpmu::plugin_for(&vpx).filter(|p| vpx.program.parent().is_some_and(|d| p.folder.starts_with(d))) {
            return Err(format!("VPX loads VPMU from its own folder, {}, which VPX looks in first: take that copy out, then Get VPMU puts it in your VPX folder.", own.folder.display()));
        }
        let programs = programs().ok_or("no data folder")?;
        let task = crate::tasks::begin(&app, "Getting VPMU", 3);
        let release = ::library::vpmu::latest()?;
        task.step(1, Some(format!("Downloading {}", release.title)));
        let downloads = crate::library::data_folder().ok_or("no data folder")?.join("Downloads");
        let zip = ::library::vpx::download(&release, &downloads, &|_| {}).map_err(|e| match e {
            ::library::vpx::NotKept::Mismatch => "VPMU's download doesn't match the checksum GitHub keeps of it, so it wasn't kept.".to_string(),
            ::library::vpx::NotKept::Unreachable(why) => why,
        })?;
        task.step(2, Some(format!("Putting {} in VPX", release.title)));
        let version = ::library::vpmu::install(&zip, &vpx, &programs);
        let _ = std::fs::remove_file(&zip);
        let version = version?;
        // turned on, and given VPX's PinMAME folder, as its own app sets them right
        let exe = ::library::vpmu::app_for(&vpx, Some(&programs)).ok_or("VPMU's app didn't come with it.")?;
        for fix in ["enable", "pinmame"] {
            let out = ::library::vpmu::fix_command(&exe, &vpx, fix).output().map_err(|e| format!("VPMU's app: {e}"))?;
            if !out.status.success() {
                eprintln!("VPMU's fix {fix}: {}", String::from_utf8_lossy(&out.stdout).trim());
            }
        }
        drop(task);
        refresh_now(&app);
        eprintln!("VPMU {version} put in {}", vpx.program.display());
        Ok(version)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What a build of VPMU's sets came to: the sets made, and why none was, where none was.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Built {
    made: Vec<String>,
    problem: Option<String>,
}

/// A set made from the player's own game software by VPMU's app: `software` the file, or a folder
/// of such files, or — none given — one the player picks (`folder`: a folder, each file in it a
/// set). In the background, the tasks bar told each step VPMU's app reports; told to the screens as
/// `vpmu-built` when done, and the library read again. Whether it started.
#[tauri::command]
pub async fn vpmu_build(app: AppHandle, window: tauri::Window, software: Option<String>, folder: Option<bool>) -> Result<bool, String> {
    let vpx = library_vpx(&app).ok_or("VPMU goes in VPX 10.9 or newer, and none was found for this library.")?;
    let exe = ::library::vpmu::app_for(&vpx, programs().as_deref()).ok_or("VPMU isn't on this PC: Settings › Library gets it.")?;
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let software = match software {
        Some(s) => PathBuf::from(s),
        None => {
            let picked = tauri::async_runtime::spawn_blocking(move || {
                if folder.unwrap_or(false) {
                    crate::pick::folder(owner, "A folder of your game software (each card's image a set)", None)
                } else {
                    let kinds = [("Your game's software (a Stern card's image, its zip, or an update)", "*.zip;*.raw;*.img;*.iso;*.pkg;*.fun"), ("Every file", "*.*")];
                    crate::pick::file(owner, "Your game's software, to make its VPMU set", &kinds)
                }
            })
            .await
            .map_err(|e| e.to_string())??;
            let Some(picked) = picked else { return Ok(false) };
            picked
        }
    };
    if !software.exists() {
        return Err(format!("{} isn't there.", software.display()));
    }
    // the same software asked for again while it's being made, or waits its turn: once
    let asked = software.to_string_lossy().to_lowercase();
    if !ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(asked.clone()) {
        return Err("That one's set is being made already: the bar at the top shows how far it's got.".into());
    }
    let name = software.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let forget = asked.clone();
    std::thread::Builder::new()
        .name("vpmu-build".into())
        .spawn(move || {
            let task = crate::tasks::begin(&app, format!("Making VPMU's set from {name}"), 0);
            // one at a time: each a few gigabytes written
            let built = {
                task.step(0, Some("Waiting for the set being made first".into()));
                let _one = BUILDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                build(&exe, &vpx, &software, &|line| task.step(0, Some(line.to_string())))
            };
            ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&asked);
            drop(task);
            refresh_now(&app);
            let _ = app.emit("vpmu-built", built);
        })
        .map_err(|e| {
            ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&forget);
            e.to_string()
        })?;
    Ok(true)
}

/// The sets being made, one at a time.
static BUILDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// The game software asked to be made into sets, until each is done: by its path, lower case.
static ASKED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::LazyLock::new(Default::default);

/// VPMU's app run to make the sets of `software`, each line of its log handed to `told` as it comes.
fn build(exe: &Path, vpx: &::library::vpx::Vpx, software: &Path, told: &dyn Fn(&str)) -> Built {
    let mut command = ::library::vpmu::build_command(exe, vpx, software);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return Built { made: Vec::new(), problem: Some(format!("VPMU's app: {e}")) },
    };
    // what it says of a problem read beside, so neither pipe fills while the other is read
    let errors = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut err = String::new();
            let _ = std::io::Read::read_to_string(&mut e, &mut err);
            err
        })
    });
    let mut log = String::new();
    if let Some(out) = child.stdout.take() {
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                told(line.trim());
            }
            log.push_str(&line);
            log.push('\n');
        }
    }
    let status = child.wait();
    let err = errors.and_then(|h| h.join().ok()).unwrap_or_default();
    let made: Vec<String> = ::library::vpmu::made_in(&log).iter().filter_map(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).collect();
    let problem = if made.is_empty() {
        ::library::vpmu::not_built_in(&log).or_else(|| Some(err.trim().to_string()).filter(|e| !e.is_empty())).or_else(|| status.ok().filter(|s| !s.success()).map(|_| "VPMU made no set from it.".to_string()))
    } else {
        None
    };
    eprintln!("VPMU's build of {}: made {made:?}{}", software.display(), problem.as_deref().map(|p| format!(", {p}")).unwrap_or_default());
    Built { made, problem }
}

/// VPMU's own window: its games and their sets, Add a game, its checks.
#[tauri::command]
pub fn vpmu_open(app: AppHandle) -> Result<(), String> {
    let vpx = library_vpx(&app).ok_or("No VPX for VPMU was found for this library.")?;
    let exe = ::library::vpmu::app_for(&vpx, programs().as_deref()).ok_or("VPMU isn't on this PC: Settings › Library gets it.")?;
    let mut child = ::library::vpmu::open_command(&exe, &vpx).spawn().map_err(|e| format!("VPMU's app: {e}"))?;
    // the sets made in it meanwhile known once it closes
    let app = app.clone();
    let _ = std::thread::Builder::new().name("vpmu-window".into()).spawn(move || {
        let _ = child.wait();
        refresh_now(&app);
    });
    Ok(())
}

/// Why a table whose machine runs in VPMU can't play yet, in words, where it can't: VPMU's add-on
/// not in the VPX that plays it, or its set not made.
pub fn problem(vpx: &::library::vpx::Vpx, name: &str, set: Option<&str>, set_there: bool) -> Option<String> {
    if vpx.version < VPMU_FROM {
        return Some(format!("{name} runs its machine in VPMU, an add-on for VPX 10.9 and newer, and it's set to play in an older VPX: choose VPX 10.9 in Play this table with, on its page, or get it in Settings › Library."));
    }
    if ::library::vpmu::plugin_for(vpx).is_none() {
        return Some(format!("{name} runs its machine in VPMU, VPX's add-on for the machines PinMAME doesn't run, which isn't in this VPX yet: Settings › Library gets it."));
    }
    if !set_there {
        let set = set.unwrap_or("its set");
        return Some(format!("{name}'s machine runs in VPMU from {set}, a set made from your own game software, which isn't made yet: on its page, Make its set…"));
    }
    None
}
