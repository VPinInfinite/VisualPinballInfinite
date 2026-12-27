//! SPIKE 2 VPX's games in the library (`library::spike2`): from its 1.0, a table made for VPMU the
//! player chose to play through it (`User::through_spike2`), paired in its library with their card
//! or the VPMU set made from it; before, a table it prepared. Played through its own launcher, with
//! the card it pairs with the table, the app their front end as it is VPX's. Where it is —
//! Windows' list of installed programs, its newest, else where its installers put it — what a
//! table's page and Settings › Library say of it (`spike2_state`), its own window opened
//! (`spike2_open`), a table paired with its card or set by its own code (`spike2_prepare`), and a
//! game: how far its start has come in the tasks bar (a set made from the card first can take a
//! while), the app out of the way once VPX opens, the play counted once it ends, a problem told in
//! its launcher's words. What it printed is kept in `Logs\spike2.log`.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::library::Shared;

/// Where SPIKE 2 VPX is installed, and its version: where its installers say they put it — the
/// newest where Windows lists more than one, as an older one under Program Files can stay beside a
/// newer one in the user's own folder — else where they put it, the user's own Programs folder
/// (from its 1.0) or Program Files (before).
pub fn installed() -> Option<(PathBuf, Option<String>)> {
    let listed = registry::records().into_iter().map(|(folder, version)| (PathBuf::from(folder.trim().trim_end_matches('\\')), version));
    let usual = [std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs")), std::env::var_os("ProgramFiles").map(PathBuf::from)].into_iter().flatten().map(|p| (p.join(::library::spike2::FOLDER), None));
    let mut all: Vec<(PathBuf, Option<String>)> = listed
        .chain(usual)
        .filter(|(f, _)| ::library::spike2::is_install(f))
        .map(|(f, v)| {
            let v = v.or_else(|| ::library::spike2::version_in(&f));
            (f, v)
        })
        .collect();
    // the newest first; between equals, as Windows lists them
    all.sort_by_key(|(_, version)| std::cmp::Reverse(version_key(version.as_deref())));
    all.into_iter().next()
}

/// Where SPIKE 2 VPX is installed: its newest (`installed`).
pub fn install() -> Option<PathBuf> {
    installed().map(|(folder, _)| folder)
}

/// A version's numbers (`1.0.0-beta2` → 1, 0, 0), to tell the newest.
fn version_key(version: Option<&str>) -> Vec<u32> {
    version.unwrap_or("").trim().trim_start_matches('v').split('-').next().unwrap_or("").split('.').map(|p| p.trim().parse().unwrap_or(0)).collect()
}

/// Whether the SPIKE 2 VPX installed plays through VPMU, as its 1.0 and newer do.
fn plays_vpmu(version: Option<&str>) -> bool {
    version.is_some_and(::library::spike2::plays_vpmu)
}

/// What a table's page and Settings › Library say of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// Its folder, where it's installed, and its version, as its installer gave it.
    folder: Option<String>,
    version: Option<String>,
    /// Whether it plays through VPMU, tables made for VPMU, as its 1.0 and newer do; the tables an
    /// older one prepared don't play in it (`older`: how many the library has).
    vpmu: bool,
    older: usize,
    /// Its releases' page, for a PC without it.
    downloads: &'static str,
    /// For the table asked about: the game it pairs with it, as it reads it from the card, and the
    /// card's file — none where it isn't paired — and whether the card is still there.
    game: Option<String>,
    card: Option<String>,
    card_there: bool,
    /// How many of the library's tables it plays — from its 1.0 those made for VPMU, before those it
    /// prepared — and how many of those it has paired with their card.
    tables: usize,
    paired: usize,
    /// For the table asked about, one made for VPMU: whether it plays through it (`through_spike2`).
    through: bool,
    /// The VPX it starts, as its own settings choose it, and whether that's another than the one the
    /// app plays tables with.
    vpx: Option<String>,
    vpx_differs: bool,
    /// Whether Stern's screen is placed where Settings › Screens puts the score display, before each
    /// of its games (`place_lcd`), else where its own settings place it.
    screen_follows: bool,
    /// For the table asked about, not one it has prepared: the games whose cards it prepares it for,
    /// by its own maps (`library::spike2::fitting`), as its cards name them.
    fits: Vec<String>,
}

/// The games its maps prepare a table for, by its script, kept while the table file stays as it is.
fn fitting_games(folder: &Path, table: &Path) -> Vec<String> {
    static KEPT: Mutex<Option<HashMap<PathBuf, ((u64, Option<std::time::SystemTime>), Vec<String>)>>> = Mutex::new(None);
    let stamp = std::fs::metadata(table).map(|m| (m.len(), m.modified().ok())).unwrap_or((0, None));
    if let Some((s, games)) = KEPT.lock().unwrap().get_or_insert_with(HashMap::new).get(table)
        && *s == stamp
    {
        return games.clone();
    }
    let script = ::library::table::own_script(table).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let maps = ::library::spike2::maps(folder);
    let mut games: Vec<String> = ::library::spike2::fitting(&maps, &script).into_iter().map(|m| m.game.clone()).collect();
    games.dedup();
    KEPT.lock().unwrap().get_or_insert_with(HashMap::new).insert(table.to_path_buf(), (stamp, games.clone()));
    games
}

/// Whether Stern's screen follows Settings › Screens' score display (`[VPI]` `Spike2Screen`, on
/// unless set off).
fn screen_follows() -> bool {
    vpi_settings::get(&vpi_settings::read_all(), "VPI", "Spike2Screen").and_then(vpi_settings::vpx_bool).unwrap_or(true)
}

/// Stern's screen placed where Settings › Screens puts the score display before each SPIKE 2 game,
/// or left to SPIKE 2 VPX's own settings.
#[tauri::command]
pub fn spike2_set_screen(follow: bool) -> Result<(), String> {
    vpi_settings::save(&[vpi_settings::Change::set("VPI", "Spike2Screen", i32::from(follow))])
}

/// SPIKE 2 VPX as it is now, for the table `id` where one's asked about.
#[tauri::command]
pub async fn spike2_state(app: AppHandle, id: Option<String>) -> State {
    tauri::async_runtime::spawn_blocking(move || state(&app, id)).await.unwrap_or_else(|_| State {
        folder: None,
        version: None,
        vpmu: false,
        older: 0,
        downloads: ::library::spike2::DOWNLOADS,
        game: None,
        card: None,
        card_there: false,
        tables: 0,
        paired: 0,
        through: false,
        vpx: None,
        vpx_differs: false,
        screen_follows: true,
        fits: Vec::new(),
    })
}

fn state(app: &AppHandle, id: Option<String>) -> State {
    let (folder, version) = installed().map_or((None, None), |(f, v)| (Some(f), v));
    let vpmu = plays_vpmu(version.as_deref());
    let pairings = ::library::spike2::pairings();
    let (paths, older, asked, through, ours) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        // the tables it plays: from its 1.0 those made for VPMU, before those it prepared
        let paths: Vec<PathBuf> = st.tables.iter().filter(|t| if vpmu { t.read.vpmu } else { t.read.spike2 }).map(|t| t.path.clone()).collect();
        let older = if vpmu { st.tables.iter().filter(|t| t.read.spike2).count() } else { 0 };
        let asked = id.and_then(|id| st.tables.iter().find(|t| t.id == id).map(|t| (t.path.clone(), t.read.spike2 || t.read.vpmu)));
        let through = asked.as_ref().is_some_and(|(p, _)| st.user.through_spike2.contains(&crate::library::key(p)));
        (paths, older, asked, through, st.layout.as_ref().and_then(::library::vpx::to_play).map(|v| v.program))
    };
    // the games its maps prepare a table for, before its 1.0 (which has none, a table made for VPMU
    // paired as it is)
    let fits = match (&folder, &asked) {
        (Some(f), Some((table, false))) if !vpmu && !::library::future_pinball::is_table(table) => fitting_games(f, table),
        _ => Vec::new(),
    };
    let asked = asked.map(|(path, _)| path);
    let vpx = ::library::spike2::settings_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| ::library::spike2::vpx_in(&String::from_utf8_lossy(&b)));
    let same = |a: &Path, b: &Path| {
        let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
        plain(a) == plain(b) || std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b)
    };
    let pairing = asked.as_deref().and_then(|p| ::library::spike2::pairing_for(&pairings, p));
    State {
        version,
        vpmu,
        older,
        folder: folder.map(|f| f.display().to_string()),
        downloads: ::library::spike2::DOWNLOADS,
        game: pairing.map(|p| p.title.clone()),
        card: pairing.and_then(|p| p.card.file_name()).map(|n| n.to_string_lossy().into_owned()),
        card_there: pairing.is_some_and(|p| p.card.is_file()),
        tables: paths.len(),
        paired: paths.iter().filter(|p| ::library::spike2::pairing_for(&pairings, p).is_some()).count(),
        through,
        vpx_differs: vpx.as_deref().zip(ours.as_deref()).is_some_and(|(v, o)| !same(v, o)),
        vpx: vpx.map(|v| v.display().to_string()),
        screen_follows: screen_follows(),
        fits,
    }
}

/// A Stern card dropped on the app: the board it's for, its game as Stern names it (`godzilla_le`),
/// whether SPIKE 2 VPX is on the PC, the tables its maps prepare for the game (by name, maker and
/// where), and the library's tables they fit — every build, and those it made for that game's card,
/// each with the game of the card it plays with now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardTables {
    /// `spike2`, `spike3` (Stern's newest board, which SPIKE 2 VPX doesn't play), or none.
    kind: Option<&'static str>,
    game: String,
    installed: bool,
    wanted: Vec<String>,
    tables: Vec<CardTable>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardTable {
    id: String,
    paired: Option<String>,
}

#[tauri::command]
pub async fn spike2_card_tables(app: AppHandle, card: String) -> CardTables {
    tauri::async_runtime::spawn_blocking(move || card_tables(&app, &card))
        .await
        .unwrap_or_else(|_| CardTables { kind: None, game: String::new(), installed: false, wanted: Vec::new(), tables: Vec::new() })
}

fn card_tables(app: &AppHandle, card: &str) -> CardTables {
    let name = Path::new(card).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let kind = ::library::spike2::card_of(&name);
    let game = ::library::spike2::card_game(&name);
    let folder = install();
    let maps: Vec<::library::spike2::Map> = match (&folder, kind) {
        (Some(f), Some(::library::spike2::Card::Spike2)) => ::library::spike2::maps(f).into_iter().filter(|m| m.game.eq_ignore_ascii_case(&game)).collect(),
        _ => Vec::new(),
    };
    let mut wanted: Vec<String> = maps.iter().map(|m| m.table.clone()).filter(|t| !t.is_empty()).collect();
    wanted.dedup();
    let mut tables = Vec::new();
    if !maps.is_empty() {
        let pairings = ::library::spike2::pairings();
        // the library's tables whose names, makers or loaded scripts hold a word the maps look for,
        // or the card's game's own words — then each's script read, as its own code reads it
        let looked_for: Vec<String> = maps.iter().flat_map(|m| m.detect.iter().map(|w| w.to_lowercase())).chain(::library::spike2::card_words(&name)).collect();
        let candidates: Vec<(String, PathBuf, Option<String>)> = {
            let shared = app.state::<Shared>();
            let st = shared.0.lock().unwrap();
            st.tables
                .iter()
                .filter(|t| !::library::future_pinball::is_table(&t.path))
                .filter_map(|t| {
                    let paired = t.read.spike2.then(|| ::library::spike2::pairing_for(&pairings, &t.path).map(|p| p.title.clone())).flatten();
                    // one it made: its own card's game, whatever its script says now
                    if t.read.spike2 {
                        return paired.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&game)).then(|| (t.id.clone(), PathBuf::new(), paired.clone()));
                    }
                    let facts = [t.stem.as_str(), t.read.info_name.as_deref().unwrap_or(""), t.read.info_authors.as_deref().unwrap_or(""), t.read.game_name.as_deref().unwrap_or("")].join(" ").to_lowercase() + " " + &t.read.helpers.join(" ").to_lowercase();
                    looked_for.iter().any(|w| facts.contains(w.as_str())).then(|| (t.id.clone(), t.path.clone(), None))
                })
                .collect()
        };
        for (id, path, paired) in candidates {
            let fits = paired.is_some() || {
                let script = ::library::table::own_script(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                maps.iter().any(|m| ::library::spike2::fits(m, &script))
            };
            if fits {
                tables.push(CardTable { id, paired });
            }
        }
    }
    CardTables {
        kind: kind.map(|k| match k {
            ::library::spike2::Card::Spike2 => "spike2",
            ::library::spike2::Card::Spike3 => "spike3",
        }),
        game,
        installed: folder.is_some(),
        wanted,
        tables,
    }
}

/// SPIKE 2 VPX's own window opened, where its cards are imported and its tables paired.
#[tauri::command]
pub fn spike2_open() -> Result<(), String> {
    let folder = install().ok_or("SPIKE 2 VPX isn't on this PC.")?;
    ::library::spike2::open_command(&folder).spawn().map(|_| ()).map_err(|e| format!("SPIKE 2 VPX didn't open: {e}"))
}

/// A table made for VPMU played through SPIKE 2 VPX from now on (`on`), or in VPX as every table:
/// through it only where it's paired there — else false, for it to be paired first
/// (`spike2_prepare`, which plays it through SPIKE 2 VPX once it's done).
#[tauri::command]
pub fn spike2_through(app: AppHandle, id: String, on: bool) -> Result<bool, String> {
    let shared = app.state::<Shared>();
    let path = {
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        if !t.read.vpmu {
            return Err("SPIKE 2 VPX plays tables made for VPMU, and this one isn't one.".into());
        }
        t.path.clone()
    };
    if on {
        let (_, version) = installed().ok_or("SPIKE 2 VPX isn't on this PC: Settings › Library has its download page.")?;
        if !plays_vpmu(version.as_deref()) {
            return Err(format!("SPIKE 2 VPX {} plays no table made for VPMU: its 1.0 and newer do, and its download page has the newest.", version.as_deref().unwrap_or("installed here")));
        }
        if ::library::spike2::pairing_for(&::library::spike2::pairings(), &path).is_none() {
            return Ok(false);
        }
    }
    {
        let mut st = shared.0.lock().unwrap();
        let key = crate::library::key(&path);
        if on {
            st.user.through_spike2.insert(key);
        } else {
            st.user.through_spike2.remove(&key);
        }
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(true)
}

const NOT_PAIRED: &str = "SPIKE 2 VPX hasn't paired this table with its Stern card yet: in SPIKE 2 VPX's Games, import the card and choose this table, then play it here.";

const NOT_PAIRED_VPMU: &str = "SPIKE 2 VPX hasn't paired this table with its game yet: choose SPIKE 2 VPX again in Play this table with, on its page, or Add game in SPIKE 2 VPX's own window.";

/// A table SPIKE 2 VPX plays — from its 1.0 one made for VPMU, before one it prepared — played
/// through its launcher with the card it pairs with it.
pub fn play_table(app: &AppHandle, id: &str, table: &Path, vr: bool) -> Result<(), String> {
    let (folder, version) = installed().ok_or("SPIKE 2 VPX isn't on this PC: Settings › Library has its download page.")?;
    let made_for_vpmu = app.state::<Shared>().0.lock().unwrap().tables.iter().any(|t| t.id == id && t.read.vpmu);
    match (made_for_vpmu, plays_vpmu(version.as_deref())) {
        (false, true) => return Err("SPIKE 2 VPX prepared this copy of the table before its 1.0, which plays Stern's games through VPMU, its own engine gone: it no longer plays. The game's table made for VPMU does: Table files on VPS, on its page, lists them.".into()),
        (true, false) => return Err(format!("SPIKE 2 VPX {} plays no table made for VPMU: its 1.0 and newer do. Its download page has the newest; or play this table in VPX, chosen in Play this table with, on its page.", version.as_deref().unwrap_or("installed here"))),
        _ => {}
    }
    let pairings = ::library::spike2::pairings();
    let pairing = ::library::spike2::pairing_for(&pairings, table).cloned().ok_or(if made_for_vpmu { NOT_PAIRED_VPMU } else { NOT_PAIRED })?;
    if !pairing.card.is_file() {
        return Err(format!("The Stern card SPIKE 2 VPX pairs with it isn't there any more ({}): find it again in SPIKE 2 VPX's Games.", pairing.card.display()));
    }
    let name = table.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    {
        let shared = app.state::<Shared>();
        let mut st = shared.0.lock().unwrap();
        if st.playing.is_some() {
            return Err("A table is playing already.".into());
        }
        st.playing = Some(id.to_string());
    }
    // Stern's screen where Settings › Screens puts the score display
    match place_lcd(table) {
        Ok(Some(said)) => eprintln!("{name}: {said}"),
        Ok(None) => {}
        Err(e) => eprintln!("{name}: Stern's screen left where SPIKE 2 VPX's settings place it: {e}"),
    }
    // VPX's startup wizard kept from opening over the game, in the settings of the VPX it starts
    let mut vpx_version = None;
    if let Some(program) = ::library::spike2::settings_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| ::library::spike2::vpx_in(&String::from_utf8_lossy(&b)))
        && let Some(version) = ::library::vpx::program_version(&program)
    {
        vpx_version = Some(version);
        let vpx = ::library::vpx::Vpx { program, version };
        crate::direct3d::before_vpx(&vpx);
        match ::library::vpx::keep_startup_wizard_closed(&vpx) {
            Ok(true) => eprintln!("{name}: VPX's startup wizard set as done in its settings"),
            Ok(false) => {}
            Err(e) => eprintln!("{name}: VPX's startup wizard couldn't be set as done: {e}"),
        }
    }
    // a VPX already running isn't this game's
    let before: HashSet<u32> = vpx_running().into_iter().collect();
    let mut command = ::library::spike2::play_command(&folder, &pairing, vr);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // the app's own pause menu, as for VPX's games: its launcher hands VPX what it's started with,
    // so our add-on in VPX finds the app's port; VPX's pause pauses the Stern game with it (VPX's
    // own scripts pause a machine's controller with the table)
    let played = crate::pause_menu::Played { settings: None, table_settings: table.with_extension("ini"), table: table.to_path_buf(), vpx: vpx_version };
    if let Some((port, levels)) = crate::pause_menu::start(app, id, played) {
        command.env("VPI_MENU_PORT", port.to_string()).env("VPI_MENU_LEVELS", levels);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // its launcher's console unseen
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            crate::pause_menu::end(app);
            app.state::<Shared>().0.lock().unwrap().playing = None;
            return Err(format!("SPIKE 2 VPX's launcher didn't start: {e}"));
        }
    };
    let log = Arc::new(Mutex::new(open_log(table, &pairing)));
    let say = {
        let log = log.clone();
        move |line: &str| {
            if let Some(f) = log.lock().unwrap().as_mut() {
                let _ = writeln!(f, "{line}");
            }
        }
    };
    let task = Arc::new(Mutex::new(Some(crate::tasks::begin(app, format!("Starting {name} in SPIKE 2 VPX"), 0))));
    let opened = Arc::new(AtomicBool::new(false));
    let ended = Arc::new(AtomicBool::new(false));
    let at = Arc::new(Mutex::new(0i64));
    // VPX opening: the start's line in the tasks bar gone, the play counted, the app out of the way,
    // VPX's playfield window kept in front with the keys and the controller, as VPX 10.9 no longer
    // brings it there itself
    let open = {
        let (app, task, opened, at, table, ended) = (app.clone(), task.clone(), opened.clone(), at.clone(), table.to_path_buf(), ended.clone());
        move || {
            if opened.swap(true, Ordering::SeqCst) {
                return;
            }
            task.lock().unwrap().take();
            {
                let shared = app.state::<Shared>();
                let mut st = shared.0.lock().unwrap();
                *at.lock().unwrap() = crate::library::record_play(&mut st, &table);
            }
            let _ = app.emit("player-showing", ());
            if let Some(w) = crate::main_window::window(&app) {
                let _ = w.minimize();
            }
            let ended = ended.clone();
            let _ = std::thread::Builder::new().name("spike2-front".into()).spawn(move || crate::pause_menu::keep_vpx_in_front(&ended));
        }
    };
    // what it prints: each line kept; how far the start has come, told in the tasks bar until VPX opens
    let out = child.stdout.take().map(|o| {
        let (say, task, opened, open, name) = (say.clone(), task.clone(), opened.clone(), open.clone(), name.clone());
        std::thread::Builder::new().name("spike2-output".into()).spawn(move || {
            for line in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                say(&line);
                let line = line.trim();
                // `Opening VPX`, from its 1.0 `Opening VPX with VPMU`
                if line.to_ascii_lowercase().starts_with("opening vpx") {
                    open();
                } else if !line.is_empty() && !opened.load(Ordering::SeqCst)
                    && let Some(t) = task.lock().unwrap().as_ref()
                {
                    t.step(0, Some(format!("{name}: {}", line.chars().take(80).collect::<String>())));
                }
            }
        })
    });
    let problems = Arc::new(Mutex::new(String::new()));
    let err = child.stderr.take().map(|e| {
        let (say, problems) = (say.clone(), problems.clone());
        std::thread::Builder::new().name("spike2-errors".into()).spawn(move || {
            for line in std::io::BufReader::new(e).lines().map_while(Result::ok) {
                say(&line);
                let mut p = problems.lock().unwrap();
                p.push_str(&line);
                p.push('\n');
            }
        })
    });
    // VPX's own program started for this game, whatever words its launcher says it with
    {
        let (ended, opened, open) = (ended.clone(), opened.clone(), open.clone());
        let _ = std::thread::Builder::new().name("spike2-vpx".into()).spawn(move || {
            while !ended.load(Ordering::SeqCst) && !opened.load(Ordering::SeqCst) {
                if vpx_running().iter().any(|p| !before.contains(p)) {
                    open();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }
    let (app, table, id) = (app.clone(), table.to_path_buf(), id.to_string());
    std::thread::Builder::new()
        .name("spike2".into())
        .spawn(move || {
            let status = child.wait();
            ended.store(true, Ordering::SeqCst);
            for reader in [out, err].into_iter().flatten().flatten() {
                let _ = reader.join();
            }
            task.lock().unwrap().take();
            crate::pause_menu::end(&app);
            let played = opened.load(Ordering::SeqCst);
            {
                let shared = app.state::<Shared>();
                let mut st = shared.0.lock().unwrap();
                st.playing = None;
                if played {
                    crate::library::record_end(&mut st, &table, *at.lock().unwrap(), Vec::new());
                }
            }
            if played {
                if let Some(w) = crate::main_window::window(&app) {
                    let _ = w.unminimize();
                }
                crate::main_window::focus(&app);
            }
            // a start that failed, or a game that ended with a problem, in its launcher's words
            let problem = match &status {
                Ok(s) if s.success() => None,
                Ok(s) => Some(match ::library::spike2::problem_in(&problems.lock().unwrap()) {
                    Some(said) => format!("SPIKE 2 VPX: {said}"),
                    None => format!("SPIKE 2 VPX stopped with a problem{}.", s.code().map(|c| format!(" (code {c})")).unwrap_or_default()),
                }),
                Err(e) => Some(format!("SPIKE 2 VPX's launcher wasn't followed: {e}")),
            };
            eprintln!("{name} through SPIKE 2 VPX: {}", problem.as_deref().unwrap_or(if played { "played" } else { "ended before VPX opened" }));
            let _ = app.emit("player-ended", serde_json::json!({ "id": id, "name": name, "code": serde_json::Value::Null, "earned": [], "notes": [], "problem": problem }));
            let _ = app.emit("library-changed", ());
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// What SPIKE 2 VPX's own code is asked to do, by its own Python, as its window does it: a card
/// imported and a table paired with it (`prepare`: from its 1.0, a table made for VPMU, the set made
/// from the card or the set given; before, a table prepared for it), or another card for a table it
/// has paired (`card`). Its 1.0 told by its games' rows, which name a VPMU table (`vpmu_table`). How
/// far it's come, and what came of it, one JSON line at a time on its output.
const DRIVER: &str = r#"import dataclasses, json, sys
from pathlib import Path


def say(kind, **what):
    sys.stdout.write(json.dumps(dict(kind=kind, **what)) + "\n")
    sys.stdout.flush()


def main():
    mode, app, card, table = sys.argv[1:5]
    sys.path.insert(0, app)
    from spike2_vpx_setup import Setup
    from spike2_vpx import player as players

    player = players.Player(Setup())
    vpmu = "vpmu_table" in {f.name for f in dataclasses.fields(players.Game)}
    paired = (lambda g: g.vpmu_table) if vpmu else (lambda g: g.table)
    step = lambda message, *rest: say("step", text=str(message))
    if mode == "card":
        here = Path(table).resolve()
        previous = next((g for g in player.library() if paired(g) and Path(paired(g)).resolve() == here), None)
        if previous is None:
            raise ValueError("SPIKE 2 VPX has no card paired with this table any more.")
        image, _ = player.prepare_image(card, previous, progress=step)
        saved, _ = player.install_image(image, previous)
        say("done", table=paired(saved) or table, game=saved.title, card=saved.image)
        return
    image, _ = player.prepare_image(card, None, progress=step)
    step("Saving the game in SPIKE 2 VPX's library")
    image, _ = player.install_image(image, None)
    prepared = player.prepare_table(image, table) if vpmu else player.prepare_table(image, table, step)
    player.save(prepared)
    say("done", table=paired(prepared), game=prepared.title, card=prepared.image)


try:
    main()
except Exception as e:
    say("error", text=str(e) or type(e).__name__)
    sys.exit(1)
"#;

/// What came of a card's import.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Prepared {
    /// The table asked about, by its ID.
    id: String,
    /// The table that plays the game through SPIKE 2 VPX now: the copy it made, or the same.
    table: Option<String>,
    problem: Option<String>,
    /// Other tables made for VPMU that played through it, their pairing taken by this one (it keeps
    /// one table for a game and card): by their names, played in VPX directly from now.
    unpaired: Vec<String>,
}

/// A Stern card chosen in Windows' picker, imported by SPIKE 2 VPX's own code as its window imports
/// one: for a table `id` it has prepared and paired, another card for it, the same game's; else the
/// table prepared with it — a copy SPIKE 2 VPX makes beside it, another build of the table, or, for
/// one it has prepared already, that one paired. In the background, how far it's come in the tasks
/// bar, the library read again after it, what came of it told to the screens (`spike2-prepared`).
/// Its window stays closed meanwhile: it keeps its library in memory, and would write over what's
/// done here. Whether it began (a card chosen).
#[tauri::command]
pub async fn spike2_prepare(app: AppHandle, window: tauri::Window, id: String, card: Option<String>) -> Result<bool, String> {
    let (folder, version) = installed().ok_or("SPIKE 2 VPX isn't on this PC: Settings › Library has its download page.")?;
    let vpmu = plays_vpmu(version.as_deref());
    let (table, name, prepared, made_for_vpmu, set) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        // a table made for VPMU whose set is made: that set, which VPMU's app made from the card
        let made = t.holds.rom_set.as_deref().and_then(|s| st.vpmu_sets.get(&s.to_lowercase())).is_none_or(|s| s.state == ::library::vpmu::State::Ready);
        (t.path.clone(), crate::library::view(&st, t).short, t.read.spike2, t.read.vpmu, t.holds.rom.clone().filter(|_| t.read.vpmu && made))
    };
    if ::library::future_pinball::is_table(&table) {
        return Err("A Future Pinball table plays in Future Pinball alone.".into());
    }
    match (made_for_vpmu, vpmu) {
        (false, true) => return Err("SPIKE 2 VPX pairs tables made for VPMU from its 1.0, and this one isn't one: the game's table made for VPMU is among Table files on VPS, on its page.".into()),
        (true, false) => return Err(format!("SPIKE 2 VPX {} pairs no table made for VPMU: its 1.0 and newer do, and its download page has the newest.", version.as_deref().unwrap_or("installed here"))),
        _ => {}
    }
    let change = (prepared || made_for_vpmu) && ::library::spike2::pairing_for(&::library::spike2::pairings(), &table).is_some();
    // a card dropped on the app; else, for a table made for VPMU not paired yet, the set made from
    // the card; else one chosen in Windows' picker
    let card = match card {
        Some(c) => {
            let c = PathBuf::from(c);
            let named = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let low = named.to_lowercase();
            let fits = if vpmu { low.ends_with(".zip") || low.ends_with(".raw") } else { ::library::spike2::card_of(&named) == Some(::library::spike2::Card::Spike2) };
            if !c.is_file() || !fits {
                return Err(format!("{named} isn't a Stern SPIKE 2 card's download or image{}.", if vpmu { ", nor a VPMU set" } else { "" }));
            }
            c
        }
        None if !change && set.is_some() => set.unwrap_or_default(),
        None => {
            let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
            let title = format!("{}: its Stern card", name);
            let kinds = if vpmu { ("A Stern SD card's image, its download, or its VPMU set", "*.zip;*.raw") } else { ("A Stern SD card's image, or its download", "*.zip;*.raw") };
            let picked = tauri::async_runtime::spawn_blocking(move || crate::pick::file(owner, &title, &[kinds])).await.map_err(|e| e.to_string())??;
            let Some(c) = picked else { return Ok(false) };
            c
        }
    };
    let lock = window_closed()?;
    let driver = std::env::temp_dir().join(format!("vpi-spike2-{}.py", std::process::id()));
    std::fs::write(&driver, DRIVER).map_err(|e| format!("{}: {e}", driver.display()))?;
    let mut command = std::process::Command::new(folder.join("python").join("python.exe"));
    command
        .arg("-B")
        .arg(&driver)
        .arg(if change { "card" } else { "prepare" })
        .arg(&folder)
        .arg(&card)
        .arg(&table)
        .current_dir(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| format!("SPIKE 2 VPX's own Python didn't start: {e}"))?;
    let doing = match (change, made_for_vpmu) {
        (true, _) => format!("Changing {name}'s card"),
        (false, true) => format!("Pairing {name}"),
        (false, false) => format!("Preparing {name}"),
    };
    let task = crate::tasks::begin(&app, format!("{doing} with its Stern card, in SPIKE 2 VPX"), 0);
    let (out, err) = (child.stdout.take(), child.stderr.take());
    std::thread::Builder::new()
        .name("spike2-prepare".into())
        .spawn(move || {
            // its window kept closed until this is done
            let _lock = lock;
            let errors = err.map(|e| std::thread::spawn(move || std::io::BufReader::new(e).lines().map_while(Result::ok).collect::<Vec<_>>().join("\n")));
            let (mut done, mut problem) = (None, None);
            for line in out.into_iter().flat_map(|o| std::io::BufReader::new(o).lines().map_while(Result::ok)) {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                let text = |k: &str| v.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
                match v.get("kind").and_then(serde_json::Value::as_str) {
                    Some("step") => task.step(0, text("text").map(|s| format!("{name}: {}", s.chars().take(80).collect::<String>()))),
                    Some("done") => done = text("table"),
                    Some("error") => problem = text("text"),
                    _ => {}
                }
            }
            let status = child.wait();
            let errors = errors.and_then(|h| h.join().ok()).unwrap_or_default();
            let _ = std::fs::remove_file(&driver);
            drop(task);
            if done.is_none() && problem.is_none() {
                problem = Some(match status {
                    Ok(s) => format!("SPIKE 2 VPX's own code stopped{}{}", s.code().map(|c| format!(" (code {c})")).unwrap_or_default(), errors.lines().rev().find(|l| !l.trim().is_empty()).map(|l| format!(": {}", l.trim())).unwrap_or_default()),
                    Err(e) => e.to_string(),
                });
            }
            eprintln!("{name} with its Stern card through SPIKE 2 VPX: {}", problem.as_deref().unwrap_or("done"));
            let mut unpaired = Vec::new();
            if done.is_some() {
                // a table made for VPMU, paired: played through it from now on — and those it no
                // longer pairs, as it keeps one table for a game and card, played in VPX directly
                if made_for_vpmu {
                    let pairings = ::library::spike2::pairings();
                    let shared = app.state::<Shared>();
                    let mut st = shared.0.lock().unwrap();
                    let mine = crate::library::key(&table);
                    st.user.through_spike2.insert(mine.clone());
                    let gone: Vec<(String, String)> = st
                        .tables
                        .iter()
                        .filter(|t| {
                            let k = crate::library::key(&t.path);
                            k != mine && st.user.through_spike2.contains(&k) && ::library::spike2::pairing_for(&pairings, &t.path).is_none()
                        })
                        .map(|t| (crate::library::key(&t.path), crate::library::view(&st, t).name))
                        .collect();
                    for (k, n) in gone {
                        st.user.through_spike2.remove(&k);
                        unpaired.push(n);
                    }
                    if let Err(e) = st.user.save() {
                        eprintln!("{name} through SPIKE 2 VPX wasn't kept: {e}");
                    }
                }
                crate::library::start(app.clone());
            }
            let _ = app.emit("spike2-prepared", Prepared { id, table: done, problem, unpaired });
        })
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// SPIKE 2 VPX's window closed, and kept closed while its library is changed here: the lock its
/// window takes as it opens (`setup.lock` in its folder of `%LOCALAPPDATA%`), held until dropped.
fn window_closed() -> Result<std::fs::File, String> {
    let settings = ::library::spike2::settings_file().ok_or("no LOCALAPPDATA folder")?;
    let lock = settings.with_file_name("setup.lock");
    let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&lock).map_err(|e| format!("{}: {e}", lock.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err("Close SPIKE 2 VPX's window first: it keeps its library open while it shows, and would write over the card added here.".into()),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("{}: {e}", lock.display())),
    }
}

/// SPIKE 2 VPX's settings kept from its own saves while they're changed here: the lock each of its
/// saves takes (`settings.lock` beside them, as its window keeps `setup.lock` while it shows), waited
/// for as its saves wait for it, ten seconds at most, and held until dropped. Its versions before
/// that lock was made take none: there, its window kept closed is enough.
fn settings_held() -> Result<std::fs::File, String> {
    let settings = ::library::spike2::settings_file().ok_or("no LOCALAPPDATA folder")?;
    let lock = settings.with_file_name("settings.lock");
    let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&lock).map_err(|e| format!("{}: {e}", lock.display()))?;
    for _ in 0..40 {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(250)),
            Err(std::fs::TryLockError::Error(e)) => return Err(format!("{}: {e}", lock.display())),
        }
    }
    Err("SPIKE 2 VPX kept its settings busy: try again in a moment.".into())
}

/// Stern's screen placed where Settings › Screens puts the score display, for the table's game, in
/// SPIKE 2 VPX's own settings as its window's Cabinet Setup sets it (`cabinet_layout`: `lcd`, that
/// screen as it names one, and `lcd_rect`, the window's place on it, for one smaller than its
/// screen), its other roles kept: only for a score display in a window of its own — one inside the
/// table's window would go behind VPX's, which the app keeps in front, and with none SPIKE 2 VPX's
/// own place stands — and only while its window is closed, which would write over it. What was done.
fn place_lcd(table: &Path) -> Result<Option<String>, String> {
    if !screen_follows() {
        return Ok(None);
    }
    let view = crate::screens::load_for_table(table)?;
    let Some(w) = view.settings.windows.iter().find(|w| w.id == "scoreView" && w.output == "window") else { return Ok(None) };
    let screen = view.screens.iter().find(|s| s.name == w.screen).ok_or("the score display's screen isn't connected")?;
    let key = screen_key(screen.x, screen.y).ok_or("its screen wasn't found among Windows' screens")?;
    let whole = w.fullscreen || (w.width >= screen.width && w.height >= screen.height);
    // SPIKE 2 VPX's own limits for a region: 160 × 120 pixels or more, inside its screen
    let rect = (!whole).then(|| {
        let width = w.width.max(160).min(screen.width);
        let height = w.height.max(120).min(screen.height);
        serde_json::json!({ "rx": w.x.clamp(0, (screen.width - width).max(0)), "ry": w.y.clamp(0, (screen.height - height).max(0)), "w": width, "h": height })
    });
    let file = ::library::spike2::settings_file().ok_or("no LOCALAPPDATA folder")?;
    let _closed = window_closed()?;
    let _held = settings_held()?;
    let text = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut settings: serde_json::Value = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    if !with_lcd(&mut settings, &key, rect.clone()).ok_or("its settings aren't as it writes them")? {
        return Ok(None);
    }
    let part = file.with_extension("json.vpi-new");
    let out = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&part, out).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Some(match rect {
        Some(_) => format!("Stern's screen set where the score display shows: {} × {} at {}, {} on the screen at {}, {}", w.width, w.height, w.x, w.y, screen.x, screen.y),
        None => format!("Stern's screen set where the score display shows: the whole screen at {}, {}", screen.x, screen.y),
    }))
}

/// SPIKE 2 VPX's settings with Stern's screen on the screen `key` names, at `rect` in it (none: the
/// whole screen), as its Cabinet Setup saves one: `cabinet_layout`'s `lcd` and `lcd_rect`, its other
/// roles kept, its older setting for the screen alone (`lcd_monitor`) taken out. Whether they
/// changed; None for settings that aren't its own.
fn with_lcd(settings: &mut serde_json::Value, key: &str, rect: Option<serde_json::Value>) -> Option<bool> {
    let root = settings.as_object_mut()?;
    let mut layout = root.get("cabinet_layout").and_then(serde_json::Value::as_object).cloned().unwrap_or_default();
    if (layout.get("lcd").and_then(serde_json::Value::as_str), layout.get("lcd_rect")) == (Some(key), rect.as_ref()) && !root.contains_key("lcd_monitor") {
        return Some(false);
    }
    layout.insert("lcd".into(), key.into());
    match rect {
        Some(r) => layout.insert("lcd_rect".into(), r),
        None => layout.remove("lcd_rect"),
    };
    root.insert("cabinet_layout".into(), serde_json::Value::Object(layout));
    root.remove("lcd_monitor");
    Some(true)
}

/// A screen as SPIKE 2 VPX names one (`cabinet.screen_key`): its monitor's device path as Windows
/// gives it (`EnumDisplayDevicesW`, `EDD_GET_DEVICE_INTERFACE_NAME`), else its display's name
/// (`\\.\DISPLAY<n>`); the screen found by its top-left corner in pixels.
#[cfg(windows)]
fn screen_key(x: i32, y: i32) -> Option<String> {
    #[repr(C)]
    struct DisplayDevice {
        size: u32,
        name: [u16; 32],
        string: [u16; 128],
        flags: u32,
        id: [u16; 128],
        key: [u16; 128],
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    }
    // the screen's display, by its top-left corner, as the B2S screen file finds it
    let (_, number, _) = crate::b2s_screen::screens().into_iter().find(|(at, _, _)| *at == (x, y))?;
    let display = format!(r"\\.\DISPLAY{number}");
    let wide: Vec<u16> = display.encode_utf16().chain(Some(0)).collect();
    let mut device = DisplayDevice { size: size_of::<DisplayDevice>() as u32, name: [0; 32], string: [0; 128], flags: 0, id: [0; 128], key: [0; 128] };
    // EDD_GET_DEVICE_INTERFACE_NAME: the monitor's device path in its `id`
    // SAFETY: the display's NUL-terminated name, a DISPLAY_DEVICEW with its size set
    let found = unsafe { EnumDisplayDevicesW(wide.as_ptr(), 0, &mut device, 1) } != 0;
    let id = if found { String::from_utf16_lossy(&device.id[..device.id.iter().position(|&c| c == 0).unwrap_or(device.id.len())]) } else { String::new() };
    Some(if id.is_empty() { display } else { id })
}

#[cfg(not(windows))]
fn screen_key(_x: i32, _y: i32) -> Option<String> {
    None
}

/// The log of this start, begun afresh: which table, card and game.
fn open_log(table: &Path, pairing: &::library::spike2::Pairing) -> Option<std::fs::File> {
    let dir = crate::library::data_folder()?.join("Logs");
    std::fs::create_dir_all(&dir).ok()?;
    let mut f = std::fs::File::create(dir.join("spike2.log")).ok()?;
    let _ = writeln!(f, "{}\ncard: {}\ngame: {}\n", table.display(), pairing.card.display(), pairing.title);
    Some(f)
}

/// The processes of VPX's programs running now.
fn vpx_running() -> Vec<u32> {
    ::library::processes::running_with_ids().into_iter().filter(|(_, n)| ::library::vpx::PROGRAMS.iter().any(|p| p.eq_ignore_ascii_case(n))).map(|(id, _)| id).collect()
}

/// Its installer's record among Windows' installed programs (`library::spike2::UNINSTALL_KEY`): the
/// PC's, either view of it, then the user's own.
#[cfg(windows)]
mod registry {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    const RRF_SUBKEY_WOW6464KEY: u32 = 0x0001_0000;
    const RRF_SUBKEY_WOW6432KEY: u32 = 0x0002_0000;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(hkey: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A text of its record in one place, where it's there.
    fn text_in(root: isize, view: u32, name: &str) -> Option<String> {
        let (key, n) = (wide(::library::spike2::UNINSTALL_KEY), wide(name));
        let mut buf = vec![0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        // SAFETY: NUL-ended names; a buffer of `bytes` bytes for a text
        (unsafe { RegGetValueW(root, key.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ | view, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) } == 0).then(|| {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..len])
        })
    }

    /// Each record of it — its folder and its version — in the PC's, either view of it, then the
    /// user's own: an installer for every user writes the first, one for the user alone the last.
    pub fn records() -> Vec<(String, Option<String>)> {
        [(HKEY_LOCAL_MACHINE, RRF_SUBKEY_WOW6464KEY), (HKEY_LOCAL_MACHINE, RRF_SUBKEY_WOW6432KEY), (HKEY_CURRENT_USER, 0)]
            .into_iter()
            .filter_map(|(root, view)| Some((text_in(root, view, "InstallLocation")?, text_in(root, view, "DisplayVersion"))))
            .collect()
    }
}

#[cfg(not(windows))]
mod registry {
    pub fn records() -> Vec<(String, Option<String>)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sterns_screen_set_as_its_cabinet_setup_saves_it() {
        let mut settings = serde_json::json!({ "vpx_exe": "C:\\VPX\\VPinballX_BGFX64.exe", "lcd_monitor": 2, "cabinet_layout": { "playfield": "a", "lcd": "windowed" }, "games": [] });
        let rect = serde_json::json!({ "rx": 2748, "ry": 0, "w": 1077, "h": 607 });
        assert_eq!(with_lcd(&mut settings, "b", Some(rect.clone())), Some(true));
        assert_eq!(settings["cabinet_layout"], serde_json::json!({ "playfield": "a", "lcd": "b", "lcd_rect": rect }));
        assert!(settings.get("lcd_monitor").is_none());
        assert_eq!(settings["vpx_exe"], "C:\\VPX\\VPinballX_BGFX64.exe");
        // the same again: nothing to write; the whole screen: its place taken out
        assert_eq!(with_lcd(&mut settings, "b", Some(rect)), Some(false));
        assert_eq!(with_lcd(&mut settings, "b", None), Some(true));
        assert_eq!(settings["cabinet_layout"], serde_json::json!({ "playfield": "a", "lcd": "b" }));
        assert_eq!(with_lcd(&mut serde_json::json!([1, 2]), "b", None), None);
    }

    /// This PC's screens as SPIKE 2 VPX names them, nothing written:
    /// `cargo test -p app spike2_screens_on_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn spike2_screens_on_this_pc() {
        for (at, number, size) in crate::b2s_screen::screens() {
            println!("{at:?} DISPLAY{number} {size:?}: {:?}", screen_key(at.0, at.1));
        }
    }
}
