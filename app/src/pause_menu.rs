//! The app's own pause menu over VPX, where the app's settings ask for it (`prefs.pauseMenu`; VPX's
//! own menu where it's `vpx`): for each game a port of the app's on this PC, handed to our add-on in
//! VPX (`VPI_MENU_PORT`), which keeps VPX's own menu key for ours — F12, or the button a controller
//! has for VPX's menu — and tells the app when it's pressed, with where the achievements stand. The
//! menu opens as a window of the app's own over VPX's playfield, in front and with the focus, the
//! table showing through it darkened: VPX until build 7373 pauses by itself while its window hasn't
//! the focus, and plays on once it has it back; from it VPX plays on, so it's paused by its own Pause
//! key as the menu opens (add-ons can't press that one) and played on by it as the menu closes.
//! It shows what the app can tell of the game as it plays — the
//! volume and the level of each part of its sound, the table's rules (its own, kept in its file, and
//! the instruction cards and flyers of the front ends' media), the guide VPS links for its game
//! (Pinball Primer's own page, as the site draws it, in a view of its own over the menu), its
//! achievements, the keys and buttons it's played with — and what the menu asks of VPX — its own menu,
//! the game ended, the volume, a part's level — goes to the add-on. The levels are kept for the table,
//! and the volume in VPX's settings, once VPX has quit, as VPX writes its settings as it does.
//!
//! VPX 10.8.0 takes no add-on: there the app watches the menu's key and controller button itself, as
//! VPX 10.8.1's settings map them, while VPX's playfield window is in front (`start_older`); a game
//! there is given the button for no action of 10.8.0's and the key for none of its menus
//! (`library::controller_1080`). 10.8.0 pauses as its window loses the focus to the menu's too. What
//! the menu asks of it goes through its own close menu, with its own keys: that menu shown, or the
//! game ended from it. Its sound has no levels the menu can set. Future Pinball's games the same way
//! (`start_future_pinball`): its window found by its program, BAM's menu its own, Esc its way out —
//! but Future Pinball keeps the focus while the menu shows (`open_over_future_pinball`): it draws in
//! a full screen of its own, which gives way whenever its window loses the focus, so it's paused by
//! its own Pause key and the menu shows over it without the focus, the keyboard the menu's while it
//! shows (`menu_keys`).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::library::Shared;

/// The menu window's label.
const WINDOW: &str = "pause-menu";

/// The guide view's window label: a guide page as Pinball Primer draws it, over the menu's Guide page.
pub const GUIDE: &str = "pause-guide";

/// The guide view: whether the menu's Guide page wants it shown, the page asked for, whether that
/// page has loaded, and where it goes (desktop pixels: `x`, `y`, width, height).
struct GuideView {
    wanted: bool,
    page: String,
    loaded: bool,
    at: (i32, i32, i32, i32),
}

static GUIDE_VIEW: Mutex<GuideView> = Mutex::new(GuideView { wanted: false, page: String::new(), loaded: false, at: (0, 0, 1, 1) });

/// The game's link with our add-on, while a game plays.
#[derive(Default)]
pub struct PauseLink(Mutex<Option<Link>>);

/// What a game plays with, for what the menu says of it: the settings file VPX reads (a copy made
/// for the game, else VPX's own), the table's own settings file over it, the table file, and the
/// version of the VPX that plays it, where it's known.
pub struct Played {
    pub settings: Option<PathBuf>,
    pub table_settings: PathBuf,
    pub table: PathBuf,
    pub vpx: Option<[u16; 4]>,
}

struct Link {
    table_id: String,
    /// The add-on's end, once it's connected.
    stream: Option<TcpStream>,
    /// A game in VPX 10.8.0, which takes no add-on.
    older: Option<Older>,
    /// Where the achievements stood when the menu was last asked for.
    summary: Option<String>,
    lines: serde_json::Value,
    ended: Arc<AtomicBool>,
    played: Played,
    /// VPX's volume keys pressed for the menu this game, a hundredth of the volume each.
    volume_steps: i64,
    /// What the table's file says for the menu.
    facts: Facts,
    /// The add-ons' sources of sound when the menu was last asked for.
    sources: serde_json::Value,
    /// Each part of its sound's level, 1 as it came, and as they were when the game began.
    levels: BTreeMap<String, f64>,
    levels_then: BTreeMap<String, f64>,
    /// The key VPX was paused with for the menu showing now, to play on with as it closes: a VPX that
    /// plays on while its window hasn't the focus (`library::vpx::plays_on_unfocused`).
    paused_with: Option<u8>,
}

/// What the menu works a game with that takes no add-on — VPX 10.8.0's, or Future Pinball's: the
/// keys its own menu opens with and the game ends with, as DirectInput codes (10.8.0's Esc, where
/// its settings leave Esc on, and its exit key, pressed twice, as it opens its close menu first;
/// BAM's menu and Esc in Future Pinball), and VPX 10.8.1's settings as the game plays the controller
/// they map, for the list of controls.
struct Older {
    own_menu: Option<u8>,
    quit: Vec<u8>,
    controls: Vec<(String, String, String)>,
    /// Future Pinball's game: its window found by its program, its own menu BAM's.
    future_pinball: bool,
}

/// Whether the game the menu watches is Future Pinball's, whose window it finds by its program.
static FUTURE_PINBALL: AtomicBool = AtomicBool::new(false);

/// Whether the menu shows over a game that keeps the focus (Future Pinball's), the game paused by its
/// own key and the keyboard taken for the menu (`menu_keys`).
static OVER_GAME: AtomicBool = AtomicBool::new(false);

/// Where the menu's window over Future Pinball was placed and its page fitted, the game's window's
/// place and size: none since it was made. Kept hidden between showings, it's shown again as it was
/// while the game's window stays there, so it shows at once, its page as it was left.
static FITTED_AT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

/// One press of Future Pinball's Pause at a time: its pausing and its playing on, each a press and a
/// letting go, never mixed.
static TAPPING: Mutex<()> = Mutex::new(());

/// Whether the menu shows over a game that keeps the focus: a controller's buttons are the menu's
/// then, not passed to the game as its keys.
pub(crate) fn menu_over_game() -> bool {
    OVER_GAME.load(Ordering::Relaxed)
}

/// What a table's file says for the menu: its own rules, and what its script reads beyond the
/// usual controls.
#[derive(Clone, Default)]
struct Facts {
    rules: Option<String>,
    /// Its own pictures that show its rules, by name, where its rules name no picture.
    cards: Vec<String>,
    controls: Vec<(&'static str, &'static [&'static str])>,
    /// Its own levels for its sounds and its music, 0 to 1.
    sound_volume: f32,
    music_volume: f32,
    /// Whether its script plays music: then whether the song playing can be set too
    /// (`library::table::plays_music`).
    music: Option<bool>,
}

impl Facts {
    fn of(table: &Path) -> Facts {
        let own = ::library::table::own_facts(table).unwrap_or_else(|e| {
            eprintln!("the table's file: {e}");
            ::library::table::OwnFacts { rules: None, script: String::new(), sound_volume: 1.0, music_volume: 1.0 }
        });
        // a script beside the table plays in the table's own's place, as VPX plays it
        let beside = std::fs::read(table.with_extension("vbs")).map(|b| String::from_utf8_lossy(&b).into_owned()).ok();
        let script = beside.as_deref().unwrap_or(&own.script);
        let cards = if own.rules.as_deref().is_some_and(|r| r.contains("![")) { Vec::new() } else { ::library::table::rule_pictures(table).unwrap_or_default() };
        Facts { controls: ::library::table::own_controls(script), music: ::library::table::plays_music(script), rules: own.rules, cards, sound_volume: own.sound_volume, music_volume: own.music_volume }
    }
}

/// Whether the app's own menu is asked for (`prefs.pauseMenu`, VPX's own where it's `vpx`).
pub(crate) fn ours(app: &AppHandle) -> bool {
    app.state::<Shared>().0.lock().unwrap().user.prefs.get("pauseMenu").and_then(serde_json::Value::as_str) != Some("vpx")
}

/// The levels kept for a table, each a share of that part of the sound as it came: never above it.
fn as_kept(levels: Option<&BTreeMap<String, f64>>) -> BTreeMap<String, f64> {
    levels.into_iter().flatten().map(|(id, level)| (id.clone(), level.min(1.0))).collect()
}

/// One of a table's own levels, its share of the level the table was made with, as a script gives
/// it (a percentage).
fn percent_of(own: f32, level: f64) -> i64 {
    let own = if own > 0.0 { f64::from(own) } else { 1.0 };
    (own * level * 100.0).round() as i64
}

/// The levels kept for a table as our add-on starts from them.
fn levels_for_add_on(levels: &BTreeMap<String, f64>, facts: &Facts) -> serde_json::Value {
    let add_ons: BTreeMap<&String, &f64> = levels.iter().filter(|(id, _)| *id != "table" && *id != "music").collect();
    let mut out = serde_json::json!({ "addOns": add_ons });
    if let Some(level) = levels.get("table") {
        out["table"] = percent_of(facts.sound_volume, *level).into();
    }
    if let (Some(level), Some(now)) = (levels.get("music"), facts.music) {
        out["music"] = serde_json::json!({ "percent": percent_of(facts.music_volume, *level), "now": now });
    }
    out
}

/// The menu for the game of table `table_id` about to start: a port of the app's for the add-on in
/// VPX to connect to, and the levels kept for the table as the add-on takes them, where the app's own
/// menu is asked for; none otherwise. A thread waits for the add-on (none comes from a VPX without
/// the newer add-on interface, which keeps its own menu) and hears when the menu is asked for.
pub fn start(app: &AppHandle, table_id: &str, played: Played) -> Option<(u16, String)> {
    if !ours(app) {
        return None;
    }
    FUTURE_PINBALL.store(false, Ordering::Relaxed);
    let facts = Facts::of(&played.table);
    let levels = as_kept(app.state::<Shared>().0.lock().unwrap().user.levels.get(&crate::library::key(&played.table)));
    let kept = levels_for_add_on(&levels, &facts).to_string();
    let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    listener.set_nonblocking(true).ok()?;
    let ended = Arc::new(AtomicBool::new(false));
    *app.state::<PauseLink>().0.lock().unwrap() =
        Some(Link { table_id: table_id.to_string(), stream: None, older: None, summary: None, lines: serde_json::Value::Array(Vec::new()), ended: ended.clone(), played, volume_steps: 0, facts, sources: serde_json::Value::Array(Vec::new()), levels_then: levels.clone(), levels, paused_with: None });
    let app = app.clone();
    std::thread::Builder::new()
        .name("pause-menu".into())
        .spawn(move || {
            // the add-on connects as VPX starts the game; given up after two minutes, or the game over
            let until = Instant::now() + Duration::from_secs(120);
            let stream = loop {
                match listener.accept() {
                    Ok((s, _)) => break s,
                    Err(_) if ended.load(Ordering::Relaxed) || Instant::now() > until => return,
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_nodelay(true);
            if let Some(link) = app.state::<PauseLink>().0.lock().unwrap().as_mut() {
                link.stream = stream.try_clone().ok();
            }
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                if v.get("menu").and_then(serde_json::Value::as_str) != Some("open") {
                    continue;
                }
                let pause_with = match app.state::<PauseLink>().0.lock().unwrap().as_mut() {
                    Some(link) => {
                        link.summary = v.get("summary").and_then(serde_json::Value::as_str).map(str::to_string);
                        link.lines = v.get("lines").cloned().unwrap_or_default();
                        link.sources = v.get("sources").cloned().unwrap_or_default();
                        // a VPX that plays on behind the menu paused first, by its own Pause key
                        (link.paused_with.is_none() && link.played.vpx.is_some_and(::library::vpx::plays_on_unfocused)).then(|| pause_key_of(&link.played)).flatten()
                    }
                    None => None,
                };
                // the key goes to the window in front: VPX's, as its menu key was just pressed there
                if let Some(key) = pause_with
                    && vpx_in_front()
                {
                    tap_sdl(key);
                    if let Some(link) = app.state::<PauseLink>().0.lock().unwrap().as_mut() {
                        link.paused_with = Some(key);
                    }
                }
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || open_window(&handle));
            }
        })
        .ok()?;
    Some((port, kept))
}

/// A game in VPX 10.8.0, which takes no add-on: the menu opened by the app itself, on the key and
/// the controller button VPX 10.8.1's settings (`newer`) open VPX's menu with, pressed while VPX's
/// playfield window is in front. `own`: 10.8.0's own settings, which the game's copy keeps its keys
/// from.
pub fn start_older(app: &AppHandle, table_id: &str, played: Played, newer: &[(String, String, String)], own: &[(String, String, String)]) {
    if !ours(app) {
        return;
    }
    let key = ::library::controller_1080::menu_key(newer);
    let button = ::library::controller_1080::menu_button(newer, own);
    let (escape, exit) = ::library::controller_1080::close_keys(own);
    // the controller played as 10.8.1's settings map it: the app passes its buttons as keys
    let controls = newer.to_vec();
    let facts = Facts::of(&played.table);
    let ended = Arc::new(AtomicBool::new(false));
    FUTURE_PINBALL.store(false, Ordering::Relaxed);
    *app.state::<PauseLink>().0.lock().unwrap() = Some(Link {
        table_id: table_id.to_string(),
        stream: None,
        older: Some(Older { own_menu: Some(escape.unwrap_or(exit)), quit: vec![exit, exit], controls, future_pinball: false }),
        summary: None,
        lines: serde_json::Value::Array(Vec::new()),
        ended: ended.clone(),
        played,
        volume_steps: 0,
        facts,
        sources: serde_json::Value::Null,
        levels: BTreeMap::new(),
        levels_then: BTreeMap::new(),
        paused_with: None,
    });
    let app = app.clone();
    let _ = std::thread::Builder::new().name("pause-menu-1080".into()).spawn(move || watch_older(&app, &ended, key, button, None));
}

/// The app's own menu over a game in Future Pinball, where it's asked for: as over VPX 10.8.0, which
/// takes no add-on either — VPX's menu key and the controller's menu button, as Settings › Controls
/// maps them, watched while Future Pinball's window is in front; BAM's menu its own (Q), Esc its way
/// out; its controls the ones Settings › Controls gives its keys and the controller passed as them.
pub fn start_future_pinball(app: &AppHandle, table_id: &str, table: &Path) {
    if !ours(app) {
        return;
    }
    let newer = vpi_settings::read_all();
    let key = ::library::controller_1080::menu_key(&newer);
    let button = ::library::controller_1080::menu_button(&newer, &[]);
    // the button on a controller SDL reads another way (a PlayStation controller), as VPX reads it
    let element = ::library::controller_1080::menu_element(&newer);
    let ended = Arc::new(AtomicBool::new(false));
    FUTURE_PINBALL.store(true, Ordering::Relaxed);
    let played = Played { settings: None, table_settings: table.with_extension("ini"), table: table.to_path_buf(), vpx: None };
    *app.state::<PauseLink>().0.lock().unwrap() = Some(Link {
        table_id: table_id.to_string(),
        stream: None,
        older: Some(Older { own_menu: Some(crate::future_pinball::bam_menu_key()), quit: vec![::library::future_pinball::EXIT_KEY], controls: newer, future_pinball: true }),
        summary: None,
        lines: serde_json::Value::Array(Vec::new()),
        ended: ended.clone(),
        played,
        volume_steps: 0,
        // a Future Pinball table's file isn't one the table reader reads
        facts: Facts::default(),
        sources: serde_json::Value::Null,
        levels: BTreeMap::new(),
        levels_then: BTreeMap::new(),
        paused_with: None,
    });
    let app = app.clone();
    let _ = std::thread::Builder::new().name("pause-menu-fp".into()).spawn(move || watch_older(&app, &ended, key, button, element));
}

/// The menu's key and button watched while a game plays in VPX 10.8.0, until it ends: a press while
/// VPX's playfield window is in front and the menu isn't open opens the menu; one held from before
/// (the menu closed with it) waits for its release. The button on any controller XInput has
/// (`pads::AllPads`), or on the controller SDL reads another way that `element` names, as VPX
/// names it, read as VPX reads it (`pads::joystick`). In Future Pinball, only once its window has
/// answered Windows for a moment (`ANSWERING_FOR`), not while it still loads its table, which it
/// takes no keys in; from then on
/// for the rest of the game, the menu's window made then, hidden, so it shows at once when asked for.
fn watch_older(app: &AppHandle, ended: &AtomicBool, key: Option<u8>, button: Option<u16>, element: Option<(String, u32)>) {
    let vk = key.and_then(virtual_key);
    let mut armed = false;
    let mut all = crate::pads::AllPads::new();
    let mut joystick = element.as_ref().and_then(|(device, _)| crate::pads::joystick::Joystick::new(device));
    let mut answering_since: Option<Instant> = None;
    let mut asked = Instant::now() - Duration::from_secs(1);
    // Future Pinball's table loaded: its window answering for a moment
    let mut ready = false;
    while !ended.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(10));
        let shown = OVER_GAME.load(Ordering::Relaxed) || app.get_webview_window(WINDOW).is_some_and(|w| w.is_visible().unwrap_or(false));
        if shown || !vpx_in_front() {
            armed = false;
            continue;
        }
        let future_pinball = FUTURE_PINBALL.load(Ordering::Relaxed);
        if future_pinball && !ready {
            if asked.elapsed() >= Duration::from_millis(250) {
                asked = Instant::now();
                if game_window_answers() {
                    answering_since.get_or_insert(asked);
                } else {
                    answering_since = None;
                }
            }
            if answering_since.is_some_and(|s| s.elapsed() >= ANSWERING_FOR) {
                ready = true;
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || prepare_over_future_pinball(&handle));
            }
        }
        let pad = button.is_some_and(|mask| all.read().iter().any(|g| g.buttons & mask != 0))
            || joystick.as_mut().zip(element.as_ref()).is_some_and(|(j, (_, e))| {
                j.update();
                j.pressed(*e, None)
            });
        let down = pad || vk.is_some_and(key_down);
        if !down {
            armed = true;
        } else if armed {
            armed = false;
            if future_pinball && !ready {
                continue;
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || open_window(&handle));
        }
    }
}

/// How long Future Pinball's window has answered Windows before the menu opens over it.
const ANSWERING_FOR: Duration = Duration::from_secs(2);

/// Whether the game's playfield window answers Windows (its messages handled within a quarter of a
/// second): Future Pinball's doesn't while it loads its table, nor when it has stopped answering.
#[cfg(windows)]
pub(crate) fn game_window_answers() -> bool {
    vpx_window().is_some_and(|(hwnd, ..)| window_answers(hwnd))
}

#[cfg(not(windows))]
pub(crate) fn game_window_answers() -> bool {
    false
}

/// Whether a window answers Windows: a message that asks nothing (`WM_NULL`) handled within a
/// quarter of a second, none sent to one Windows already counts as not answering.
#[cfg(windows)]
pub(crate) fn window_answers(hwnd: isize) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(hwnd: *mut std::ffi::c_void, msg: u32, wparam: usize, lparam: isize, flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    let mut result = 0usize;
    // SAFETY: a window Windows found; a message that changes nothing; a number to fill
    unsafe { SendMessageTimeoutW(hwnd as *mut std::ffi::c_void, 0, 0, 0, SMTO_ABORTIFHUNG, 250, &mut result) != 0 }
}

#[cfg(not(windows))]
pub(crate) fn window_answers(_hwnd: isize) -> bool {
    false
}

/// Windows' virtual key for a DirectInput key code (a scan code; those from 0x80 the extended ones).
#[cfg(windows)]
fn virtual_key(dik: u8) -> Option<u32> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MapVirtualKeyW(code: u32, map: u32) -> u32;
    }
    let scan = if dik >= 0x80 { 0xE000 | u32::from(dik & 0x7F) } else { u32::from(dik) };
    // SAFETY: a scan code to look up (MAPVK_VSC_TO_VK_EX)
    let vk = unsafe { MapVirtualKeyW(scan, 3) };
    (vk != 0).then_some(vk)
}

#[cfg(not(windows))]
fn virtual_key(_dik: u8) -> Option<u32> {
    None
}

/// Whether a key is held down now, by its virtual key.
#[cfg(windows)]
pub(crate) fn key_down(vk: u32) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(vk: i32) -> i16;
    }
    // SAFETY: a virtual key's state asked for
    let state = unsafe { GetAsyncKeyState(vk as i32) };
    state < 0
}

#[cfg(not(windows))]
pub(crate) fn key_down(_vk: u32) -> bool {
    false
}

/// Whether VPX's playfield window is the one in front.
#[cfg(windows)]
pub(crate) fn vpx_in_front() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
    }
    // SAFETY: no arguments
    let front = unsafe { GetForegroundWindow() } as isize;
    vpx_window().is_some_and(|(hwnd, ..)| hwnd == front)
}

#[cfg(not(windows))]
pub(crate) fn vpx_in_front() -> bool {
    false
}

/// Keys pressed in VPX 10.8.0 once its window has the focus back from the menu's: each pressed and let
/// go, a moment apart, as its close menu opens as a key comes back up. On a thread of its own.
fn press_in_vpx(keys: Vec<u8>) {
    let _ = std::thread::Builder::new().name("pause-menu-keys".into()).spawn(move || {
        let until = Instant::now() + Duration::from_millis(1500);
        while !vpx_in_front() {
            if Instant::now() > until {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        // VPX playing on before it reads keys again
        std::thread::sleep(Duration::from_millis(200));
        for (n, key) in keys.into_iter().enumerate() {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
            if !vpx_in_front() {
                return;
            }
            tap(key);
        }
    });
}

/// A key pressed and let go in the window in front, by its DirectInput code, as a keyboard sends it.
fn tap(dik: u8) {
    send_key(dik, false);
    std::thread::sleep(Duration::from_millis(60));
    send_key(dik, true);
}

/// A key tapped in a VPX that reads the keyboard through SDL (VPX 10.9), as `tap`, but for the two
/// SDL reads the other way round from DirectInput: Pause (DirectInput's 0xC5), which Windows and SDL
/// tell by its scan code 0x45 unmarked, and Num Lock (0x45), by that code marked extended.
#[cfg(windows)]
fn tap_sdl(dik: u8) {
    const VK_PAUSE: u16 = 0x13;
    const VK_NUMLOCK: u16 = 0x90;
    const EXTENDED: u32 = 0x0001;
    const UP: u32 = 0x0002;
    let (vk, flags) = match dik {
        0xC5 => (VK_PAUSE, 0),
        0x45 => (VK_NUMLOCK, EXTENDED),
        _ => return tap(dik),
    };
    send_input(vk, 0x45, flags);
    std::thread::sleep(Duration::from_millis(60));
    send_input(vk, 0x45, flags | UP);
}

#[cfg(not(windows))]
fn tap_sdl(dik: u8) {
    tap(dik);
}

/// A key pressed (or let go, `up`) in the window in front, by its DirectInput code (a scan code;
/// those from 0x80 the extended ones), as a keyboard sends it.
#[cfg(windows)]
pub(crate) fn send_key(dik: u8, up: bool) {
    const EXTENDED: u32 = 0x0001;
    const UP: u32 = 0x0002;
    const SCANCODE: u32 = 0x0008;
    let flags = SCANCODE | if dik >= 0x80 { EXTENDED } else { 0 } | if up { UP } else { 0 };
    send_input(0, u16::from(dik & 0x7F), flags);
}

#[cfg(not(windows))]
pub(crate) fn send_key(_dik: u8, _up: bool) {}

/// One key's press or letting go sent as a keyboard sends it (`SendInput`): its virtual key, its
/// scan code and Windows' marks for it.
#[cfg(windows)]
fn send_input(vk: u16, scan: u16, flags: u32) {
    #[repr(C)]
    struct KeybdInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }
    #[repr(C)]
    struct Input {
        kind: u32,
        ki: KeybdInput,
        // the union's size, a mouse's input being the largest
        rest: [u8; 8],
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
    }
    const KEYBOARD: u32 = 1;
    let input = Input { kind: KEYBOARD, ki: KeybdInput { vk, scan, flags, time: 0, extra: 0 }, rest: [0; 8] };
    // SAFETY: one keyboard input, of the size Windows expects
    unsafe { SendInput(1, &input, std::mem::size_of::<Input>() as i32) };
}

/// Future Pinball's Pause pressed and let go in the window in front: its own key for pausing a game
/// and playing on, which no setting changes. Future Pinball reads the keyboard through DirectInput,
/// which names the Pause key 0xC5 — its scan code, 0x45, marked extended — and reads 0x45 unmarked
/// as Num Lock; so it's sent as its virtual key (`VK_PAUSE`), which Windows' own messages go by and
/// which leaves Num Lock as it is, with that scan code marked extended.
#[cfg(windows)]
fn tap_pause() {
    const VK_PAUSE: u16 = 0x13;
    const EXTENDED: u32 = 0x0001;
    const UP: u32 = 0x0002;
    let _one_at_a_time = TAPPING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    send_input(VK_PAUSE, 0x45, EXTENDED);
    std::thread::sleep(Duration::from_millis(60));
    send_input(VK_PAUSE, 0x45, EXTENDED | UP);
}

#[cfg(not(windows))]
fn tap_pause() {}

/// The volume as the game left it kept for the games after: in the table's own settings where they
/// set it, else in VPX's.
fn keep_volume(table: &Path, steps: i64) {
    let table_file = table.with_extension("ini");
    let own_text = std::fs::read(&table_file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let own = vpi_settings::parse_ini(&own_text);
    let main_text = vpi_settings::vpx_settings_text();
    let main = vpi_settings::parse_ini(&main_text);
    let (mut own_changes, mut main_changes) = (Vec::new(), Vec::new());
    for name in ["MusicVolume", "SoundVolume"] {
        let set_own = vpi_settings::int(&own, "Player", name, 0, 100);
        let was = set_own.or_else(|| vpi_settings::int(&main, "Player", name, 0, 100)).unwrap_or(100);
        let change = vpi_settings::Change::set("Player", name, (i64::from(was) + steps).clamp(0, 100));
        if set_own.is_some() { own_changes.push(change) } else { main_changes.push(change) }
    }
    if !own_changes.is_empty() && let Err(e) = std::fs::write(&table_file, vpi_settings::edit(&own_text, &own_changes)) {
        eprintln!("the volume wasn't kept: {e}");
    }
    if !main_changes.is_empty()
        && let Some(file) = vpi_settings::vpx_prefs_ready().ok().and_then(|_| vpi_settings::vpx_settings_path())
        && let Err(e) = std::fs::write(&file, vpi_settings::edit(&main_text, &main_changes))
    {
        eprintln!("the volume wasn't kept: {e}");
    }
}

/// The add-ons' sounds' levels the menu set this game, each a share of VPX's level for it as the game
/// began, written as VPX's own level for it in the table's own settings (`[Player]`
/// `AudioSource.<add-on>.Gain`), which VPX's sound settings show and play the next game at.
fn keep_gains(played: &Played, shares: &[(String, f64)]) {
    let main = played.settings.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(vpi_settings::vpx_settings_text);
    let main = vpi_settings::parse_ini(&main);
    let text = std::fs::read(&played.table_settings).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let own = vpi_settings::parse_ini(&text);
    let changes: Vec<vpi_settings::Change> = shares
        .iter()
        .map(|(id, share)| vpi_settings::Change::set("Player", &format!("AudioSource.{id}.Gain"), format!("{:.6}", (vpx_gain(&own, &main, id) * share).clamp(0.0, 2.0))))
        .collect();
    if let Err(e) = std::fs::write(&played.table_settings, vpi_settings::edit(&text, &changes)) {
        eprintln!("the sound's levels weren't kept in the table's settings: {e}");
    }
}

/// The game over: what the menu changed kept (VPX has quit, and writes its settings as it does), the
/// link let go, the menu closed if it's open.
pub fn end(app: &AppHandle) {
    FUTURE_PINBALL.store(false, Ordering::Relaxed);
    if OVER_GAME.swap(false, Ordering::SeqCst) {
        crate::menu_keys::stop();
    }
    if let Some(link) = app.state::<PauseLink>().0.lock().unwrap().take() {
        link.ended.store(true, Ordering::Relaxed);
        if link.volume_steps != 0 {
            keep_volume(&link.played.table, link.volume_steps);
        }
        // an add-on's sound's level kept where VPX keeps it, in the table's own settings, so VPX's
        // own menu has the same (a share kept by the app before taken into it)
        let add_ons: Vec<(String, f64)> = link.levels.iter().filter(|(id, share)| *id != "table" && *id != "music" && (*share - 1.0).abs() > 0.001).map(|(id, share)| (id.clone(), *share)).collect();
        if !add_ons.is_empty() {
            keep_gains(&link.played, &add_ons);
        }
        if link.levels != link.levels_then || !add_ons.is_empty() {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            let key = crate::library::key(&link.played.table);
            let levels: BTreeMap<String, f64> = link.levels.into_iter().filter(|(id, v)| (id == "table" || id == "music") && (v - 1.0).abs() > 0.001).collect();
            if levels.is_empty() {
                st.user.levels.remove(&key);
            } else {
                st.user.levels.insert(key, levels);
            }
            if let Err(e) = st.user.save() {
                eprintln!("the sound's levels weren't kept: {e}");
            }
        }
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        close_guide(&handle);
        if let Some(w) = handle.get_webview_window(WINDOW) {
            let _ = w.close();
        }
        *FITTED_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    });
}

/// The menu's window over VPX's playfield, in front and with the focus, the table seen through it;
/// shown again, and told so, where it's open already.
fn open_window(app: &AppHandle) {
    if FUTURE_PINBALL.load(Ordering::Relaxed) {
        return open_over_future_pinball(app);
    }
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.show();
        crate::cabinet::focus(&w);
        let _ = app.emit_to(WINDOW, "pause-menu-open", ());
        crate::pads::read_for(app, WINDOW);
        return;
    }
    let builder = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html#pause".into()))
        .title("Paused")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(true)
        .shadow(false)
        // the table seen through what the menu doesn't cover, darkened by the page
        .transparent(true)
        .background_color(tauri::webview::Color(0, 0, 0, 0));
    let at = vpx_window();
    let builder = match at {
        Some((_, x, y, w, h)) => crate::screens::made_at(builder, app, x, y, w, h),
        None => builder.maximized(true),
    };
    if let Ok(w) = builder.build() {
        // over VPX's window exactly, and the page inside made to take the window's size: on a screen
        // at another scale it starts smaller, in the window's corner
        match at {
            Some((_, x, y, width, height)) => crate::screens::place_and_show(&w, x, y, width, height),
            None => {
                let later = w.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    crate::screens::refit(&later);
                });
            }
        }
        crate::screens::refit(&w);
        // the window and the page in it, whose keys and controllers move through the menu
        crate::cabinet::focus(&w);
        // the controllers XInput lists, read by the app itself for the page, as VPX reads them
        crate::pads::read_for(app, WINDOW);
        // back in front once it has the focus again (a page opened in the browser set it back), and
        // given the focus back should the guide's view ever take it
        let handle = app.clone();
        w.on_window_event(move |event| match event {
            tauri::WindowEvent::Focused(true) => on_top_again(&handle),
            tauri::WindowEvent::Focused(false) => focus_back_from_guide(&handle),
            _ => {}
        });
    }
}

/// The menu over a game in Future Pinball, which keeps the focus: Future Pinball draws in a full
/// screen of its own, which gives way whenever its window loses the focus — the screen's mode
/// changed back, blank for a moment, and the sound a screen plays cut with it — so the game is
/// paused by its own key (Pause), the menu shows over it without taking the focus, the table seen
/// through it as over VPX, and the keyboard is the menu's while it shows (`menu_keys`), a
/// controller's as ever (`pads`). Over its playfield window exactly.
fn open_over_future_pinball(app: &AppHandle) {
    let Some((_, x, y, width, height)) = vpx_window() else { return };
    if OVER_GAME.swap(true, Ordering::SeqCst) {
        return;
    }
    // the game paused by its own key as the menu shows
    let _ = std::thread::Builder::new().name("pause-menu-pause".into()).spawn(tap_pause);
    let window = match app.get_webview_window(WINDOW) {
        Some(w) => w,
        None => match made_over_future_pinball(app, x, y, width, height) {
            Some(w) => w,
            None => {
                OVER_GAME.store(false, Ordering::SeqCst);
                let _ = std::thread::Builder::new().name("pause-menu-pause".into()).spawn(tap_pause);
                return;
            }
        },
    };
    let at = (x, y, width, height);
    {
        let mut fitted = FITTED_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *fitted == Some(at) {
            // shown before over the game's window where it is still: shown again as it was
            crate::screens::show_quietly(&window);
        } else {
            crate::screens::place_and_show_quietly(&window, x, y, width, height);
            *fitted = Some(at);
        }
    }
    let _ = app.emit_to(WINDOW, "pause-menu-open", ());
    crate::menu_keys::start(app, WINDOW);
    crate::pads::read_for(app, WINDOW);
    // kept above the game's window while it shows, as a game in a full screen of its own may put
    // itself back on top; what happened written in the app's log
    let app = app.clone();
    let _ = std::thread::Builder::new().name("pause-menu-above".into()).spawn(move || keep_above_game(&app));
}

/// The menu's window over Future Pinball's playfield window (`x`, `y`, `width`, `height`), made
/// hidden, never taking the focus, the table seen through it; none where it can't be made.
fn made_over_future_pinball(app: &AppHandle, x: i32, y: i32, width: i32, height: i32) -> Option<tauri::WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html#pause".into()))
        .title("Paused")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .shadow(false)
        // the table seen through what the menu doesn't cover, darkened by the page
        .transparent(true)
        .background_color(tauri::webview::Color(0, 0, 0, 0));
    *FITTED_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    match crate::screens::made_at(builder, app, x, y, width, height).build() {
        Ok(w) => Some(w),
        Err(e) => {
            eprintln!("The pause menu over Future Pinball couldn't be made: {e}");
            None
        }
    }
}

/// The menu's window made ahead, hidden, once Future Pinball's table has loaded, so it shows at once,
/// its page ready, when it's asked for. On the window thread.
fn prepare_over_future_pinball(app: &AppHandle) {
    if !FUTURE_PINBALL.load(Ordering::Relaxed) || OVER_GAME.load(Ordering::SeqCst) || app.get_webview_window(WINDOW).is_some() {
        return;
    }
    let Some((_, x, y, width, height)) = vpx_window() else { return };
    if made_over_future_pinball(app, x, y, width, height).is_some() {
        eprintln!("The pause menu over Future Pinball made ahead, hidden, over its window at {x}, {y}, {width} x {height}");
    }
}

/// The menu's window kept above Future Pinball's while it shows over it, without the focus: put back
/// on top whenever it's found under the game's window, looked at ten times a second; what was found
/// written in the app's log — the window in front as it opened and a moment after, how often it was
/// put back on top.
#[cfg(windows)]
fn keep_above_game(app: &AppHandle) {
    let started = Instant::now();
    let ours = app.get_webview_window(WINDOW).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    let Some(ours) = ours else {
        eprintln!("The pause menu over Future Pinball: its window wasn't found");
        return;
    };
    let game = vpx_window();
    eprintln!("The pause menu over Future Pinball opened: the game's window {:?}, in front: {}", game.map(|(_, x, y, w, h)| (x, y, w, h)), front_title());
    let Some((game, ..)) = game else { return };
    let mut raised = 0u32;
    let mut said = false;
    while OVER_GAME.load(Ordering::Relaxed) {
        if !is_above(ours, game) {
            raise_quietly(ours);
            raised += 1;
        }
        if !said && started.elapsed() >= Duration::from_millis(700) {
            said = true;
            eprintln!("The pause menu over Future Pinball a moment after: in front: {}; the menu above the game: {}", front_title(), is_above(ours, game));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("The pause menu over Future Pinball closed after {} ms, put back above the game {raised} times", started.elapsed().as_millis());
}

#[cfg(not(windows))]
fn keep_above_game(_app: &AppHandle) {}

/// The title of the window in front, and its program's, for the app's log.
#[cfg(windows)]
fn front_title() -> String {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
    }
    // SAFETY: no arguments
    let front = unsafe { GetForegroundWindow() } as isize;
    let game = crate::future_pinball::in_front();
    format!("\"{}\"{}", window_title(front), if game { " (Future Pinball)" } else { "" })
}

/// Whether window `a` is above window `b` among the desktop's windows, Windows' order of them from
/// the top.
#[cfg(windows)]
fn is_above(a: isize, b: isize) -> bool {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetTopWindow(hwnd: *mut c_void) -> *mut c_void;
        fn GetWindow(hwnd: *mut c_void, cmd: u32) -> *mut c_void;
    }
    const GW_HWNDNEXT: u32 = 2;
    // SAFETY: the desktop's first window, then each one's next, as Windows lists them
    let mut w = unsafe { GetTopWindow(std::ptr::null_mut()) };
    for _ in 0..20_000 {
        if w.is_null() {
            break;
        }
        if w as isize == a {
            return true;
        }
        if w as isize == b {
            return false;
        }
        // SAFETY: a window Windows listed
        w = unsafe { GetWindow(w, GW_HWNDNEXT) };
    }
    false
}

/// A window put on top of every window without the focus.
#[cfg(windows)]
fn raise_quietly(hwnd: isize) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowPos(hwnd: *mut std::ffi::c_void, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    const HWND_TOPMOST: isize = -1;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    // SAFETY: the app's own window; its place and size kept
    unsafe { SetWindowPos(hwnd as *mut std::ffi::c_void, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE) };
}

/// Future Pinball's playfield window brought to the front as its game starts, so the keyboard and a
/// controller reach it from the first moment: once it answers Windows (not while it loads its table),
/// for up to twenty seconds, until it has stayed in front for two or the game has ended; never while
/// the app's menu is over it. Another window may hold the front as it starts (the app's own, as it
/// gets out of the way, or a program asked something meanwhile).
#[cfg(windows)]
pub(crate) fn keep_future_pinball_in_front(ended: &AtomicBool) {
    let started = Instant::now();
    loop {
        if ended.load(Ordering::Relaxed) || started.elapsed() > Duration::from_secs(180) {
            return;
        }
        if future_pinball_window().is_some_and(|(hwnd, ..)| window_answers(hwnd)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let answering = Instant::now();
    let mut front_since: Option<Instant> = None;
    let mut brought = 0u32;
    while !ended.load(Ordering::Relaxed) && answering.elapsed() < Duration::from_secs(20) {
        if crate::future_pinball::in_front() {
            if front_since.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2) {
                break;
            }
        } else if !OVER_GAME.load(Ordering::Relaxed) {
            front_since = None;
            if let Some((hwnd, ..)) = future_pinball_window() {
                bring_forward(hwnd);
                brought += 1;
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if brought > 0 {
        eprintln!("Future Pinball's window brought to the front as its game started ({brought} times)");
    }
}

#[cfg(not(windows))]
pub(crate) fn keep_future_pinball_in_front(_ended: &AtomicBool) {}

/// The menu closed and the game given its play back: VPX the focus, to play on; Future Pinball, which
/// kept it, its keyboard and its Pause key again (`resume_over_game`), the menu's window kept hidden
/// for the next time, its page back on its first page.
fn close_and_resume(app: &AppHandle) {
    close_guide(app);
    let over_game = OVER_GAME.swap(false, Ordering::SeqCst);
    if over_game {
        crate::menu_keys::stop();
    }
    if let Some(w) = app.get_webview_window(WINDOW) {
        if over_game {
            let _ = app.emit_to(WINDOW, "pause-menu-close", ());
            crate::screens::hide_quietly(&w);
        } else {
            let _ = w.close();
        }
    }
    if over_game {
        resume_over_game();
    } else {
        focus_vpx();
    }
}

/// Future Pinball played on once the menu has gone: given the focus back where another window took
/// it meanwhile, then its Pause key pressed again, on a thread of its own.
fn resume_over_game() {
    let _ = std::thread::Builder::new().name("pause-menu-resume".into()).spawn(|| {
        if !vpx_in_front() {
            bring_vpx_forward();
        }
        let until = Instant::now() + Duration::from_millis(1500);
        while !vpx_in_front() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(25));
        }
        if vpx_in_front() {
            tap_pause();
        }
    });
}

/// What the menu shows: the table playing (its view, as its page has it), where its achievements
/// stood when the menu was asked for, the volume as the game plays it, the table's own rules and
/// the pictures of its own that show them (`cards`), the guide pages VPS links for its game
/// (`guide`), and the keys and buttons it's played with (`controls`), with the keys VPX's menu moves
/// by (`nav`).
/// `test`: in the app's test mode, a table named, shown as if paused (no game plays), its
/// achievements a made-up example.
#[tauri::command]
pub fn pause_menu_state(app: AppHandle, test: Option<String>) -> serde_json::Value {
    let testing = test.is_some() && crate::shot::from_args().is_some();
    let link = app.state::<PauseLink>();
    let (table_id, summary, lines, settings, table_settings, table, steps, facts, sources, levels, older) = {
        let guard = link.0.lock().unwrap();
        match guard.as_ref() {
            Some(l) => (
                l.table_id.clone(),
                l.summary.clone(),
                l.lines.clone(),
                l.played.settings.clone(),
                Some(l.played.table_settings.clone()),
                Some(l.played.table.clone()),
                l.volume_steps,
                Some(l.facts.clone()),
                l.sources.clone(),
                l.levels.clone(),
                l.older.as_ref().map(|o| (o.controls.clone(), o.future_pinball)),
            ),
            None if testing => (test.clone().unwrap_or_default(), None, serde_json::Value::Array(Vec::new()), None, None, None, 0, None, example_sources(), BTreeMap::new(), None),
            None => return serde_json::Value::Null,
        }
    };
    let (view, path, guide) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == table_id).or_else(|| {
            // the test mode names a table by part of its file's name
            let want = table_id.to_lowercase();
            testing.then(|| st.tables.iter().find(|t| t.stem.to_lowercase().contains(&want))).flatten()
        });
        match t {
            Some(t) => (serde_json::to_value(crate::library::view(&st, t)).unwrap_or_default(), Some(t.path.clone()), crate::library::guide_of(&st, t)),
            None => (serde_json::Value::Null, None, None),
        }
    };
    let table = table.or(path);
    // the test mode's table, read for its picture of the menu (a game's is read as it starts)
    let facts = facts.unwrap_or_else(|| table.as_deref().map(Facts::of).unwrap_or_default());
    // a game in 10.8.0: its controls as it plays them, from VPX 10.8.1's settings; no volume or
    // levels the menu sets
    let is_older = older.is_some();
    let future_pinball = older.as_ref().is_some_and(|(_, fp)| *fp);
    let main = match older {
        Some((controls, _)) => controls,
        None => vpi_settings::parse_ini(&settings.and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(vpi_settings::vpx_settings_text)),
    };
    let own = table_settings.or_else(|| table.as_ref().map(|t| t.with_extension("ini"))).and_then(|p| std::fs::read(p).ok()).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let (summary, lines) = if testing && summary.is_none() { example_achievements() } else { (summary, lines) };
    // where the table's own pictures its rules name are served, by name
    let pictures = view.get("id").and_then(serde_json::Value::as_str).map(|id| format!("{}u/{id}/", crate::pictures::base()));
    serde_json::json!({
        "table": view,
        "pictures": pictures,
        "summary": summary,
        "lines": lines,
        "volume": if is_older { serde_json::Value::Null } else { serde_json::json!(volume(&own, &main, steps)) },
        "levels": if is_older { Vec::new() } else { level_rows(&sources, &levels, facts.music.is_some(), &|id: &str| vpx_gain(&own, &main, id)) },
        "older": is_older,
        "program": if future_pinball { "fp" } else { "vpx" },
        "rules": facts.rules,
        "cards": facts.cards,
        "guide": guide,
        "controls": controls(&main, &facts.controls),
        "nav": nav(&main),
        "testing": testing,
    })
}

/// The guide pages VPS links for the game, each with the title it gives itself, read from Pinball
/// Primer's site into memory alone: those naming the game's year where VPS lists several.
#[tauri::command]
pub async fn pause_menu_guide(pages: Vec<String>, year: Option<i32>) -> Result<Vec<::library::guide::Page>, String> {
    tauri::async_runtime::spawn_blocking(move || ::library::guide::pages(&pages, year)).await.map_err(|e| e.to_string())?
}

/// A guide page shown as Pinball Primer draws it, in a window of the app's own over the menu's Guide
/// page, `x`, `y`, `width` by `height` of the page asking (the menu's own pixels). The window is owned
/// by the menu's, so always just above it and gone with it, and never takes the focus, so VPX's keys
/// and a controller stay with the menu, which scrolls it. Private, so nothing of the site is kept on
/// the PC; it goes nowhere but the site (a link off it opens in the user's browser) and downloads
/// nothing. Shown once its page has loaded, and the menu told (`pause-guide-loaded`). Not run on the
/// window's own thread, as a window made from there waits on that thread on Windows.
#[tauri::command]
pub async fn pause_menu_guide_show(app: AppHandle, window: tauri::WebviewWindow, page: String, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
    let address = ::library::guide::address_of(&page).ok_or("That isn't a page of the guides' site.")?;
    let url: tauri::Url = address.parse().map_err(|e| format!("{address}: {e}"))?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let origin = window.inner_position().map_err(|e| e.to_string())?;
    let at = (origin.x + (x * scale).round() as i32, origin.y + (y * scale).round() as i32, (width * scale).round().max(1.0) as i32, (height * scale).round().max(1.0) as i32);
    let existing = app.get_webview_window(GUIDE);
    // decided under the lock, done after it: the window's calls run its events, which take it too
    let (load, place) = {
        let mut view = GUIDE_VIEW.lock().unwrap();
        view.wanted = true;
        view.at = at;
        let load = existing.is_none() || view.page != page;
        if load {
            view.page = page;
            view.loaded = false;
        }
        (load, !load && view.loaded)
    };
    if let Some(view) = existing {
        if load {
            let _ = view.hide();
            view.navigate(url).map_err(|e| e.to_string())?;
        } else if place {
            show_guide(&view, at);
        }
        return Ok(());
    }
    let (on_load, on_new) = (app.clone(), app.clone());
    let builder = WebviewWindowBuilder::new(&app, GUIDE, WebviewUrl::External(url))
        .title("Guide")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .shadow(false)
        .visible(false)
        .incognito(true)
        .owner(&window)
        .map_err(|e| e.to_string())?
        .on_navigation(|to| ::library::guide::on_site(to.as_str()))
        .on_new_window(move |to, _| {
            if matches!(to.scheme(), "https" | "http") {
                let _ = browse(&on_new, to.as_str());
            }
            tauri::webview::NewWindowResponse::Deny
        })
        .on_download(|_, _| false)
        .on_page_load(move |view, payload| {
            if payload.event() != tauri::webview::PageLoadEvent::Finished {
                return;
            }
            let (wanted, at, page) = {
                let mut state = GUIDE_VIEW.lock().unwrap();
                state.loaded = true;
                (state.wanted, state.at, state.page.clone())
            };
            if wanted {
                show_guide(&view, at);
                focus_back_from_guide(&on_load);
            }
            let _ = on_load.emit("pause-guide-loaded", page);
        });
    crate::screens::made_at(builder, &app, at.0, at.1, at.2, at.3).build().map_err(|e| e.to_string())?;
    Ok(())
}

/// The guide's page scrolled by `by` of the menu's pixels, smoothly where `smooth` (a key's step;
/// a controller's stick moves it a little each moment).
#[tauri::command]
pub fn pause_menu_guide_scroll(app: AppHandle, by: f64, smooth: bool) -> Result<(), String> {
    let view = app.get_webview_window(GUIDE).ok_or("The guide isn't showing.")?;
    if !by.is_finite() {
        return Ok(());
    }
    view.eval(format!("window.scrollBy({{ top: {by:.1}, behavior: '{}' }})", if smooth { "smooth" } else { "instant" })).map_err(|e| e.to_string())
}

/// The guide's view hidden, the menu's Guide page left; the page stays loaded for going back to it.
#[tauri::command]
pub fn pause_menu_guide_hide(app: AppHandle) {
    GUIDE_VIEW.lock().unwrap().wanted = false;
    if let Some(view) = app.get_webview_window(GUIDE) {
        let _ = view.hide();
    }
}

/// A guide page opened in the user's own browser.
#[tauri::command]
pub fn pause_menu_guide_browse(app: AppHandle, page: String) -> Result<(), String> {
    let address = ::library::guide::address_of(&page).ok_or("That isn't a page of the guides' site.")?;
    browse(&app, &address)
}

/// A web page opened in the user's browser, in front of the game: the menu, and the guide's view it
/// owns, kept on top no more until the menu has the focus again (`on_top_again`).
fn browse(app: &AppHandle, address: &str) -> Result<(), String> {
    for label in [WINDOW, GUIDE] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_always_on_top(false);
        }
    }
    crate::shell::open_link(address)
}

/// The menu, and the guide's view it owns, kept on top of the game again.
fn on_top_again(app: &AppHandle) {
    for label in [WINDOW, GUIDE] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_always_on_top(true);
        }
    }
}

/// The guide's view closed with the menu.
fn close_guide(app: &AppHandle) {
    GUIDE_VIEW.lock().unwrap().wanted = false;
    if let Some(view) = app.get_webview_window(GUIDE) {
        let _ = view.close();
    }
}

/// The guide's view shown where it goes (`at`, desktop pixels): over a game that keeps the focus
/// (Future Pinball's), without taking it.
fn show_guide(view: &tauri::WebviewWindow, at: (i32, i32, i32, i32)) {
    if OVER_GAME.load(Ordering::Relaxed) {
        crate::screens::place_and_show_quietly(view, at.0, at.1, at.2, at.3);
    } else {
        crate::screens::place_and_show(view, at.0, at.1, at.2, at.3);
    }
}

/// The menu given the focus back where the guide's view took it (a click in its page): VPX's keys and
/// a controller are the menu's — over a game that keeps the focus, the game given it back, the
/// keyboard the menu's all the same. Whatever else takes the focus — the user's browser, another
/// program — keeps it.
fn focus_back_from_guide(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // once Windows has moved the focus
        std::thread::sleep(Duration::from_millis(80));
        let (Some(view), Some(menu)) = (app.get_webview_window(GUIDE), app.get_webview_window(WINDOW)) else { return };
        if OVER_GAME.load(Ordering::Relaxed) {
            if in_front(&view) || in_front(&menu) {
                bring_vpx_forward();
            }
        } else if in_front(&view) {
            crate::cabinet::focus(&menu);
        }
    });
}

/// Whether a window of the app's is the one in front, with the focus.
#[cfg(windows)]
fn in_front(window: &tauri::WebviewWindow) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
    }
    let Ok(hwnd) = window.hwnd() else { return false };
    // SAFETY: asks Windows which window is in front; nothing is passed
    let front = unsafe { GetForegroundWindow() };
    front == hwnd.0
}

#[cfg(not(windows))]
fn in_front(_: &tauri::WebviewWindow) -> bool {
    false
}

/// What the menu asks: `resume` (VPX plays on), `vpx-menu` (VPX's own menu opened), `quit` (the game
/// ended), `volume` (`steps` of VPX's volume, a hundredth each, up or down, the menu staying: the
/// volume it's at then returned), `level` (the part `id` of the sound set to `value`, 1 as it came).
#[tauri::command]
pub fn pause_menu_do(app: AppHandle, what: String, steps: Option<i64>, id: Option<String>, value: Option<f64>) -> Result<Option<i64>, String> {
    let link = app.state::<PauseLink>();
    // a game that takes no add-on: its own menu shown (VPX 10.8.0's close menu, BAM's), or the game
    // ended (10.8.0's exit key opens its close menu and in it ends the game; Future Pinball's Esc),
    // once its window has the focus back
    let older = link.0.lock().unwrap().as_ref().and_then(|l| l.older.as_ref().map(|o| (o.own_menu, o.quit.clone(), o.future_pinball)));
    if let Some((own_menu, quit, future_pinball)) = older {
        let keys = match what.as_str() {
            "resume" => Vec::new(),
            "vpx-menu" => own_menu.into_iter().collect(),
            "quit" => quit,
            _ if future_pinball => return Err("Future Pinball sets its sound in BAM's menu.".into()),
            _ => return Err("VPX 10.8.0 sets its sound in its own menu.".into()),
        };
        if future_pinball && what == "quit" {
            crate::future_pinball::asked_to_end();
        }
        close_and_resume(&app);
        if !keys.is_empty() {
            press_in_vpx(keys);
        }
        return Ok(None);
    }
    let mut now = None;
    let line = match what.as_str() {
        "resume" => None,
        "vpx-menu" | "quit" => Some(serde_json::json!({ "do": what })),
        "volume" => {
            let mut guard = link.0.lock().unwrap();
            let l = guard.as_mut().ok_or("VPX isn't playing any more.")?;
            // never past what VPX's own keys reach, so the count stays the volume's
            let main = l.played.settings.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(vpi_settings::vpx_settings_text);
            let main = vpi_settings::parse_ini(&main);
            let own = std::fs::read(&l.played.table_settings).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
            let before = volume(&own, &main, l.volume_steps);
            let after = (before + steps.unwrap_or(0).clamp(-100, 100)).clamp(0, 100);
            l.volume_steps += after - before;
            now = Some(after);
            (after != before).then(|| serde_json::json!({ "do": "volume", "steps": after - before }))
        }
        "level" => {
            let mut guard = link.0.lock().unwrap();
            let l = guard.as_mut().ok_or("VPX isn't playing any more.")?;
            let id = id.ok_or("Which part of the sound?")?;
            // an add-on's sound at VPX's own level for it: the add-on given the share of the level VPX
            // started the game with, which VPX's settings take at the game's end (`end`)
            let share = if id == "table" || id == "music" {
                value.unwrap_or(1.0).clamp(0.0, 1.0)
            } else {
                let main = l.played.settings.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(vpi_settings::vpx_settings_text);
                let own = std::fs::read(&l.played.table_settings).map(|b| vpi_settings::parse_ini(&String::from_utf8_lossy(&b))).unwrap_or_default();
                let gain = vpx_gain(&own, &vpi_settings::parse_ini(&main), &id);
                if gain > 0.0 { value.unwrap_or(gain).clamp(0.0, 2.0) / gain } else { 1.0 }
            };
            l.levels.insert(id.clone(), share);
            Some(level_line(&id, share, &l.facts))
        }
        _ => return Err(format!("The pause menu can't {what}.")),
    };
    if let Some(line) = line {
        let mut guard = link.0.lock().unwrap();
        let stream = guard.as_mut().and_then(|l| l.stream.as_mut()).ok_or("VPX isn't playing any more.")?;
        stream.write_all(format!("{line}\n").as_bytes()).map_err(|e| format!("VPX couldn't be told: {e}"))?;
    }
    if what != "volume" && what != "level" {
        // a VPX paused for the menu by its Pause key played on by it again — but where the menu
        // handed over to VPX's own, which plays on as it closes, or ended the game
        let paused_with = link.0.lock().unwrap().as_mut().and_then(|l| l.paused_with.take());
        close_and_resume(&app);
        if let Some(key) = paused_with
            && what == "resume"
        {
            play_on_with(&app, key);
        }
    }
    Ok(now)
}

/// The key VPX pauses a game with and plays it on again, as the settings the game plays with map it
/// (`library::controller_1080::pause_key`).
fn pause_key_of(played: &Played) -> Option<u8> {
    let text = played.settings.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(vpi_settings::vpx_settings_text);
    ::library::controller_1080::pause_key(&vpi_settings::parse_ini(&text))
}

/// VPX played on once the menu has gone, by the key it was paused with, once its playfield has the
/// focus back (brought to the front where another window took it meanwhile): on a thread of its own.
/// Where it never has it back, the game stays paused, and the next menu leaves it so.
fn play_on_with(app: &AppHandle, key: u8) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("pause-menu-play-on".into()).spawn(move || {
        let until = Instant::now() + Duration::from_millis(1500);
        if !vpx_in_front() {
            std::thread::sleep(Duration::from_millis(100));
            if !vpx_in_front() {
                bring_vpx_forward();
            }
        }
        let mut back = true;
        while !vpx_in_front() {
            if Instant::now() > until {
                back = false;
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        if back {
            // VPX reading its keys with the focus
            std::thread::sleep(Duration::from_millis(50));
            back = vpx_in_front();
        }
        if back {
            tap_sdl(key);
        } else if let Some(link) = app.state::<PauseLink>().0.lock().unwrap().as_mut() {
            link.paused_with = Some(key);
        }
    });
}

/// What our add-on is told of a part's level: the table's own sounds and music by the table's own
/// levels for them, an add-on's sound by its ID.
fn level_line(id: &str, value: f64, facts: &Facts) -> serde_json::Value {
    match id {
        "table" => serde_json::json!({ "do": "table-sounds", "percent": percent_of(facts.sound_volume, value) }),
        "music" => serde_json::json!({ "do": "table-music", "percent": percent_of(facts.music_volume, value), "now": facts.music.unwrap_or(false) }),
        _ => serde_json::json!({ "do": "level", "id": id, "value": value }),
    }
}

/// VPX's own level for an add-on's sound (`[Player]` `AudioSource.<add-on>.Gain`, 0 to 2, as VPX's
/// sound settings set it), the table's own settings over the main ones, 1 where neither sets it.
fn vpx_gain(own: &[(String, String, String)], main: &[(String, String, String)], id: &str) -> f64 {
    let key = format!("AudioSource.{id}.Gain");
    vpi_settings::get(own, "Player", &key).or_else(|| vpi_settings::get(main, "Player", &key)).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(1.0).clamp(0.0, 2.0)
}

/// The parts of the sound the menu shows levels for: the table's own sounds, its machine's, its
/// music where its script plays some, then each other add-on with sound now, in that order, named as
/// a player knows them. The table's own sounds and music each from 0 to 1, 1 as it came; an
/// add-on's as VPX's own sound settings have its level (`gain`, 0 to 2, `vpx`), the share of it the
/// menu set this game (`levels`) taken in.
fn level_rows(sources: &serde_json::Value, levels: &BTreeMap<String, f64>, music: bool, gain: &dyn Fn(&str) -> f64) -> Vec<serde_json::Value> {
    let sources: Vec<(String, String)> = sources
        .as_array()
        .map(|a| a.iter().filter_map(|s| Some((s.get("id")?.as_str()?.to_string(), s.get("name")?.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    let row = |id: &str, label: &str| {
        let share = levels.get(id).copied().unwrap_or(1.0);
        if id == "table" || id == "music" {
            serde_json::json!({ "id": id, "label": label, "value": share, "max": 1.0 })
        } else {
            serde_json::json!({ "id": id, "label": label, "value": ((gain(id) * share).clamp(0.0, 2.0) * 100.0).round() / 100.0, "max": 2.0, "vpx": true })
        }
    };
    let known = [("PinMAME", "Machine"), ("AltSound", "Machine (AltSound)"), ("PUP", "PinUP pack"), ("WMP", "Media Player"), ("B2S", "Backglass sounds"), ("VPIAchievements", "Achievements")];
    let mut rows = vec![row("table", "Table sounds")];
    for (id, label) in &known[..2] {
        if sources.iter().any(|(s, _)| s == id) {
            rows.push(row(id, label));
        }
    }
    if music {
        rows.push(row("music", "Music"));
    }
    for (id, label) in &known[2..] {
        if sources.iter().any(|(s, _)| s == id) {
            rows.push(row(id, label));
        }
    }
    for (id, name) in sources.iter().filter(|(s, _)| !known.iter().any(|(k, _)| k == s)) {
        rows.push(row(id, name));
    }
    rows
}

/// The add-ons' sources of sound, made up, for the test mode's picture of the menu.
fn example_sources() -> serde_json::Value {
    serde_json::json!([{ "id": "PinMAME", "name": "PinMAME" }, { "id": "PUP", "name": "PUP" }, { "id": "VPIAchievements", "name": "Achievements" }])
}

/// The volume as VPX plays the game: its backglass's (`[Player]` `MusicVolume`, the one VPX's volume
/// keys say), the table's own settings over the main ones, with the steps the menu pressed since.
fn volume(own: &[(String, String, String)], main: &[(String, String, String)], steps: i64) -> i64 {
    let set = vpi_settings::int(own, "Player", "MusicVolume", 0, 100).or_else(|| vpi_settings::int(main, "Player", "MusicVolume", 0, 100)).unwrap_or(100);
    (i64::from(set) + steps).clamp(0, 100)
}

/// The keys VPX's menu moves by, as VPX's settings map them (its defaults where they don't): up,
/// down, left and right, and choosing (the launch button and Start) — the keyboard's alone, by the
/// numbers VPX's settings give keys (SDL's scancodes).
fn nav(main: &[(String, String, String)]) -> serde_json::Value {
    let keys = |action: &str| -> Vec<u32> {
        mapping(main, action)
            .split('|')
            .filter_map(|alt| {
                let parts: Vec<&str> = alt.split('&').map(str::trim).collect();
                // a key held alone
                match parts.as_slice() {
                    [one] => one.strip_prefix("Key;").and_then(|n| n.trim().parse().ok()),
                    _ => None,
                }
            })
            .collect()
    };
    let choose: Vec<u32> = [keys("LaunchBall"), keys("Start")].concat();
    serde_json::json!({
        "up": keys("UIUp"),
        "down": keys("UIDown"),
        "left": keys("UILeft"),
        "right": keys("UIRight"),
        "choose": choose,
    })
}

/// VPX's default keys for the actions the menu names, as VPX 10.8.1 sets them (`InputManager`):
/// what plays where its settings map nothing.
const DEFAULT_KEYS: [(&str, u32); 28] = [
    ("LeftFlipper", 225),
    ("RightFlipper", 229),
    ("LeftStagedFlipper", 225),
    ("RightStagedFlipper", 229),
    ("LeftMagna", 224),
    ("RightMagna", 228),
    ("UIUp", 224),
    ("UIDown", 228),
    ("UILeft", 225),
    ("UIRight", 229),
    ("LaunchBall", 40),
    ("LeftNudge", 29),
    ("RightNudge", 56),
    ("CenterNudge", 44),
    ("Tilt", 23),
    ("Credit1", 34),
    ("Credit2", 33),
    ("Start", 30),
    ("Lockbar", 226),
    ("Pause", 19),
    ("ExitGame", 41),
    ("InGameUI", 69),
    ("VolumeDown", 45),
    ("VolumeUp", 46),
    ("CoinDoor", 77),
    ("Service1", 36),
    ("Service2", 37),
    ("Service3", 38),
];

/// An action's mapping as VPX reads it: its settings' (`[Input]` `Mapping.<action>`), else VPX's
/// default key.
fn mapping(main: &[(String, String, String)], action: &str) -> String {
    let set = main.iter().rev().find(|(s, n, _)| s.eq_ignore_ascii_case("Input") && n.eq_ignore_ascii_case(&format!("Mapping.{action}"))).map(|e| e.2.trim().to_string());
    match set {
        // set, even to nothing: VPX's own
        Some(m) => m,
        None => DEFAULT_KEYS.iter().find(|(a, _)| *a == action).map(|(_, k)| format!("Key;{k}")).unwrap_or_default(),
    }
}

/// The Controls page's lines: the table's own controls, the game's, then the menu's and VPX's own,
/// each with the keys and buttons VPX's settings put it on.
fn controls(main: &[(String, String, String)], own: &[(&'static str, &'static [&'static str])]) -> Vec<serde_json::Value> {
    let named = |actions: &[&str]| -> String {
        let each: Vec<String> = actions
            .iter()
            .map(|a| {
                let names = names_of(main, &mapping(main, a));
                if names.is_empty() { "none".to_string() } else { names.join(" or ") }
            })
            .collect();
        // the actions side by side: left, right; one only once where they're alike
        let mut unique = each.clone();
        unique.dedup();
        unique.join("  ·  ")
    };
    let mut lines = Vec::new();
    let mut group = |section: &str, items: &[(&str, &[&str])]| {
        for (k, (label, actions)) in items.iter().enumerate() {
            lines.push(serde_json::json!({ "section": (k == 0).then_some(section), "label": label, "keys": named(actions) }));
        }
    };
    if !own.is_empty() {
        let items: Vec<(&str, &[&str])> = own.iter().map(|(l, a)| (*l, *a)).collect();
        group("This table", &items);
    }
    group(
        "Playing",
        &[
            ("Flippers", &["LeftFlipper", "RightFlipper"]),
            ("Launch the ball", &["LaunchBall"]),
            ("Start", &["Start"]),
            ("Coin", &["Credit1"]),
            ("Nudge", &["LeftNudge", "CenterNudge", "RightNudge"]),
        ],
    );
    group("While playing", &[("This menu", &["InGameUI"]), ("Pause", &["Pause"])]);
    let one = |action: &str| {
        let names = names_of(main, &mapping(main, action));
        if names.is_empty() { "none".to_string() } else { names.join(" or ") }
    };
    lines.push(serde_json::json!({ "section": null, "label": "Volume", "keys": format!("{} down  ·  {} up", one("VolumeDown"), one("VolumeUp")) }));
    lines.push(serde_json::json!({ "section": null, "label": "Quit", "keys": one("ExitGame") }));
    if let Some(k) = crate::play::screenshot_key().and_then(|code| crate::play::SCREENSHOT_KEYS.iter().find(|(_, c)| *c == code).map(|(n, _)| *n)) {
        lines.push(serde_json::json!({ "section": null, "label": "Screenshot", "keys": k }));
    }
    lines
}

/// A mapping's alternatives in words, each the buttons held together joined by "+": keys as they're
/// called, the mouse's buttons, a controller's by its own labels where it's an Xbox controller, else
/// by its name and number.
fn names_of(main: &[(String, String, String)], mapping: &str) -> Vec<String> {
    let device = |id: &str| -> String {
        main.iter().rev().find(|(s, n, _)| s.eq_ignore_ascii_case("Input") && n.eq_ignore_ascii_case(&format!("Device.{id}.Name"))).map(|e| e.2.trim().to_string()).unwrap_or_default()
    };
    let mut out: Vec<String> = Vec::new();
    for alt in mapping.split('|') {
        let names: Vec<String> = alt.split('&').map(str::trim).filter(|b| !b.is_empty()).filter_map(|b| bind_name(b, &device)).collect();
        if names.is_empty() {
            continue;
        }
        let text = names.join(" + ");
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// One button of a mapping, `<device>;<element>[;<way>;<threshold>]`, in words.
fn bind_name(bind: &str, device: &dyn Fn(&str) -> String) -> Option<String> {
    let mut parts = bind.split(';');
    let (id, element) = (parts.next()?.trim(), parts.next()?.trim().parse::<u32>().ok()?);
    let (way, threshold) = (parts.next().map(str::trim), parts.next().and_then(|t| t.trim().parse::<f32>().ok()));
    match id {
        "Key" => Some(key_name(element)),
        "Mouse" => Some(match element {
            1 => "Left click".into(),
            2 => "Middle click".into(),
            3 => "Right click".into(),
            n => format!("Mouse button {n}"),
        }),
        _ => {
            let name = device(id);
            Some(pad_name(&name, element, way, threshold))
        }
    }
}

/// A key as VPX's settings number it (SDL's scancodes, USB's usage codes), in words.
fn key_name(code: u32) -> String {
    let plain = match code {
        4..=29 => return char::from(b'A' + (code - 4) as u8).to_string(),
        30..=38 => return char::from(b'1' + (code - 30) as u8).to_string(),
        58..=69 => return format!("F{}", code - 57),
        89..=97 => return format!("Keypad {}", code - 88),
        104..=115 => return format!("F{}", code - 91),
        39 => "0",
        40 => "Enter",
        41 => "Esc",
        42 => "Backspace",
        43 => "Tab",
        44 => "Space",
        45 => "-",
        46 => "=",
        47 => "[",
        48 => "]",
        49 => "\\",
        51 => ";",
        52 => "'",
        53 => "`",
        54 => ",",
        55 => ".",
        56 => "/",
        57 => "Caps Lock",
        70 => "Print Screen",
        71 => "Scroll Lock",
        72 => "Pause",
        73 => "Insert",
        74 => "Home",
        75 => "Page Up",
        76 => "Delete",
        77 => "End",
        78 => "Page Down",
        79 => "Right arrow",
        80 => "Left arrow",
        81 => "Down arrow",
        82 => "Up arrow",
        83 => "Num Lock",
        84 => "Keypad /",
        85 => "Keypad *",
        86 => "Keypad -",
        87 => "Keypad +",
        88 => "Keypad Enter",
        98 => "Keypad 0",
        99 => "Keypad .",
        224 => "Left Ctrl",
        225 => "Left Shift",
        226 => "Left Alt",
        227 => "Left Windows",
        228 => "Right Ctrl",
        229 => "Right Shift",
        230 => "Right Alt",
        231 => "Right Windows",
        _ => return format!("Key {code}"),
    };
    plain.to_string()
}

/// A controller's element as VPX's settings number them — its buttons from 0, its hats' four ways
/// from 0x100, its axes from 0x200, an axis past or below a point — by an Xbox controller's own
/// labels (SDL's order for it: A, B, X, Y, LB, RB, View, Menu, the sticks pressed; its axes the left
/// stick's two, LT, the right stick's two, RT), else by the controller's name and number.
fn pad_name(device: &str, element: u32, way: Option<&str>, threshold: Option<f32>) -> String {
    let xbox = device.to_lowercase().contains("xbox") || device.to_lowercase().contains("xinput");
    let short: String = device.split('#').next().unwrap_or(device).trim().chars().take(24).collect();
    let who = if short.is_empty() { "Controller".to_string() } else { short };
    let below = way == Some("x");
    if element < 0x100 {
        const XBOX: [&str; 11] = ["A", "B", "X", "Y", "LB", "RB", "View", "Menu", "Left stick press", "Right stick press", "Xbox button"];
        return match XBOX.get(element as usize).filter(|_| xbox) {
            Some(n) => (*n).to_string(),
            None => format!("{who} button {}", element + 1),
        };
    }
    if element < 0x200 {
        let hat = (element - 0x100) / 4;
        let dir = ["left", "right", "up", "down"][((element - 0x100) % 4) as usize];
        return if hat == 0 { format!("D-pad {dir}") } else { format!("{who} hat {} {dir}", hat + 1) };
    }
    let axis = element - 0x200;
    if xbox {
        let further = threshold.is_some_and(|t| t > 0.0);
        return match axis {
            0 => format!("Left stick {}", if below { "left" } else { "right" }),
            1 => format!("Left stick {}", if below { "up" } else { "down" }),
            3 => format!("Right stick {}", if below { "left" } else { "right" }),
            4 => format!("Right stick {}", if below { "up" } else { "down" }),
            2 => (if further { "LT, pressed further" } else { "LT" }).to_string(),
            5 => (if further { "RT, pressed further" } else { "RT" }).to_string(),
            n => format!("Axis {}", n + 1),
        };
    }
    format!("{who} axis {}", axis + 1)
}

/// Where the achievements stand, made up, for the test mode's picture of the menu.
fn example_achievements() -> (Option<String>, serde_json::Value) {
    let lines = serde_json::json!([
        { "heading": "**Example pack**" },
        { "line": "**First Blood** · Earned · 10 points\nScore a jackpot" },
        { "line": "**Halfway There** · 2 of 4 · 20 points\nLight every mode" },
        { "line": "**The Long Game** · 25 points\nReach 500 million in one game" },
    ]);
    (Some("Hardcore · 1 of 3 earned · 10 of 55 points".into()), lines)
}

/// The game's playfield window: VPX's by the title VPX gives it (in VR, its window on the desktop),
/// Future Pinball's by its program (`FUTURE_PINBALL`); its handle and where it is, in desktop pixels.
#[cfg(windows)]
fn vpx_window() -> Option<(isize, i32, i32, i32, i32)> {
    if FUTURE_PINBALL.load(Ordering::Relaxed) {
        return future_pinball_window();
    }
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut std::ffi::c_void;
        fn GetWindowRect(hwnd: *mut std::ffi::c_void, rect: *mut Rect) -> i32;
    }
    // its playfield's title, or in VR its window on the desktop's, which takes the keyboard and a
    // cabinet's buttons while it has the focus; from build 7464 the playfield named for the table's
    // file once a table plays
    let hwnd = ["Visual Pinball Player", "Visual Pinball Desktop Display"]
        .iter()
        .find_map(|name| {
            let title: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: a NUL-ended title; no class asked for
            let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            (!hwnd.is_null()).then_some(hwnd)
        })
        .or_else(playfield_named_for_its_table)?;
    let mut r = Rect::default();
    // SAFETY: a window Windows found, a rectangle to fill
    (unsafe { GetWindowRect(hwnd, &mut r) } != 0).then(|| (hwnd as isize, r.left, r.top, r.right - r.left, r.bottom - r.top))
}

#[cfg(not(windows))]
fn vpx_window() -> Option<(isize, i32, i32, i32, i32)> {
    None
}

/// The class of VPX's own windows, its playfield's and its other windows' alike, as its program
/// registers it with SDL (`SDL_RegisterApp`); its Windows editor's windows are of others.
const VPX_CLASS: &str = "VPPlayer";

/// VPX's playfield window as VPX names it from build 7464 (in 10.9.0's RC2) while a table plays: for
/// the table's file (`<file> - Visual Pinball`, a `*` before the dash where it has changes unsaved),
/// a window of VPX's own class shown — its other windows are titled for what they show (`Visual
/// Pinball Backglass`).
#[cfg(windows)]
fn playfield_named_for_its_table() -> Option<*mut std::ffi::c_void> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowExW(parent: *mut c_void, after: *mut c_void, class: *const u16, title: *const u16) -> *mut c_void;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
    }
    let class: Vec<u16> = VPX_CLASS.encode_utf16().chain(std::iter::once(0)).collect();
    let mut after: *mut c_void = std::ptr::null_mut();
    loop {
        // SAFETY: a NUL-ended class name; the window found last, or none to start from
        let hwnd = unsafe { FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), std::ptr::null()) };
        if hwnd.is_null() {
            return None;
        }
        // SAFETY: a window Windows found
        if unsafe { IsWindowVisible(hwnd) } != 0 && is_playfield_title(&window_title(hwnd as isize)) {
            return Some(hwnd);
        }
        after = hwnd;
    }
}

/// Whether one of VPX's windows is titled as its playfield is while a table plays, from build 7464.
fn is_playfield_title(title: &str) -> bool {
    title.ends_with(" - Visual Pinball")
}

/// Future Pinball's playfield window: the largest window shown of its program's, its handle and where
/// it is, in desktop pixels (its backbox the other, where it shows one).
fn future_pinball_window() -> Option<(isize, i32, i32, i32, i32)> {
    future_pinball_windows().into_iter().next()
}

/// Future Pinball's windows shown, the largest first: each one's handle and where it is, in desktop
/// pixels.
pub(crate) fn future_pinball_windows() -> Vec<(isize, i32, i32, i32, i32)> {
    windows_of(::library::processes::running_with_ids().into_iter().filter(|(_, name)| name.eq_ignore_ascii_case(::library::future_pinball::PROGRAM)).map(|(pid, _)| pid).collect())
}

/// The windows shown of these processes, the largest first: each one's handle and where it is, in
/// desktop pixels.
#[cfg(windows)]
pub(crate) fn windows_of(pids: Vec<u32>) -> Vec<(isize, i32, i32, i32, i32)> {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, data: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    }
    if pids.is_empty() {
        return Vec::new();
    }
    struct Search {
        pids: Vec<u32>,
        found: Vec<(isize, i32, i32, i32, i32)>,
    }
    unsafe extern "system" fn each(hwnd: *mut c_void, data: isize) -> i32 {
        // SAFETY: `data` is the search below, alive through EnumWindows
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0u32;
        // SAFETY: a window Windows lists, a number to fill
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        // SAFETY: the same window
        if !search.pids.contains(&pid) || unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut r = Rect::default();
        // SAFETY: the same window, a rectangle to fill
        if unsafe { GetWindowRect(hwnd, &mut r) } != 0 {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w > 0 && h > 0 {
                search.found.push((hwnd as isize, r.left, r.top, w, h));
            }
        }
        1
    }
    let mut search = Search { pids, found: Vec::new() };
    // SAFETY: the callback above, handed the search for the call's length
    unsafe { EnumWindows(each, &mut search as *mut Search as isize) };
    search.found.sort_by_key(|(_, _, _, w, h)| std::cmp::Reverse(i64::from(*w) * i64::from(*h)));
    search.found
}

#[cfg(not(windows))]
pub(crate) fn windows_of(_pids: Vec<u32>) -> Vec<(isize, i32, i32, i32, i32)> {
    Vec::new()
}

/// A window's title.
#[cfg(windows)]
pub(crate) fn window_title(hwnd: isize) -> String {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowTextW(hwnd: *mut std::ffi::c_void, text: *mut u16, len: i32) -> i32;
    }
    let mut text = [0u16; 256];
    // SAFETY: a window Windows found, a buffer of its length
    let n = unsafe { GetWindowTextW(hwnd as *mut std::ffi::c_void, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}

#[cfg(not(windows))]
pub(crate) fn window_title(_hwnd: isize) -> String {
    String::new()
}

/// A window asked to close, as its own close button would (`WM_CLOSE`).
#[cfg(windows)]
pub(crate) fn close_window(hwnd: isize) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostMessageW(hwnd: *mut std::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    const WM_CLOSE: u32 = 0x0010;
    // SAFETY: a window Windows found; the message waits in its queue
    unsafe { PostMessageW(hwnd as *mut std::ffi::c_void, WM_CLOSE, 0, 0) };
}

#[cfg(not(windows))]
pub(crate) fn close_window(_hwnd: isize) {}

/// VPX's playfield window kept in front as a game starts, so it has the keys and the controller:
/// VPX 10.9 no longer brings it to the front itself once it's ready, and makes its other windows
/// after it, so the keys went elsewhere until it was clicked (SDL hands a controller only to the
/// window with the focus). For up to twenty seconds from its showing, until it has stayed in front
/// for three, or the game has ended. Windows lets another program's window to the front only from
/// the program in front, so this one's input is joined to the front window's for the moment. A
/// message box VPX shows meanwhile — a table's script's as it starts, which VPX's Windows build waits
/// on — kept in front of the playfield rather than behind it, the time it shows not counted.
pub(crate) fn keep_vpx_in_front(ended: &AtomicBool) {
    let mut started = Instant::now();
    let mut front_since: Option<Instant> = None;
    let mut dialog_since: Option<Instant> = None;
    while !ended.load(Ordering::Relaxed) && started.elapsed() < Duration::from_secs(20) {
        if let Some(dialog) = vpx_window().and_then(|(hwnd, ..)| dialog_of(hwnd)) {
            // brought forward as it comes, and again whenever VPX's own playfield covers it; another
            // program the player chose left in front
            if dialog_since.is_none() || vpx_in_front() {
                bring_forward(dialog);
            }
            dialog_since.get_or_insert_with(Instant::now);
            front_since = None;
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        if let Some(since) = dialog_since.take() {
            started += since.elapsed();
        }
        if vpx_in_front() {
            let since = *front_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(3) {
                return;
            }
        } else {
            front_since = None;
            bring_vpx_forward();
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// VPX's window kept in front for the whole game, until it ends: a game in VR, where no one sees the
/// desktop, so its window losing the focus — to the headset's own programs — is never the player's
/// doing. Looked at each second; the app's own menu, when it shows, left in front.
pub(crate) fn keep_vpx_in_front_while(ended: &AtomicBool) {
    while !ended.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_secs(1));
        // only while it plays in the headset (a game left to VPX's own choice may play on the screens)
        if vpx_in_vr() && !vpx_in_front() && !ended.load(Ordering::Relaxed) {
            bring_vpx_forward();
        }
    }
}

/// Whether VPX plays in a headset now: its window on the desktop is there, which it makes only then.
#[cfg(windows)]
fn vpx_in_vr() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut std::ffi::c_void;
    }
    let title: Vec<u16> = "Visual Pinball Desktop Display".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-ended title; no class asked for
    !unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }.is_null()
}

#[cfg(not(windows))]
fn vpx_in_vr() -> bool {
    false
}

/// VPX's playfield window brought to the front with the keyboard's focus, from any program in front
/// — or, where VPX shows a message box (a table's script's, VPinMAME's, VPX's own), that box, which
/// the game waits on, never left behind the playfield. Future Pinball's own window alone, as its
/// full screen needs the focus.
#[cfg(windows)]
fn bring_vpx_forward() {
    let Some((hwnd, ..)) = vpx_window() else { return };
    let dialog = if FUTURE_PINBALL.load(Ordering::Relaxed) { None } else { dialog_of(hwnd) };
    bring_forward(dialog.unwrap_or(hwnd));
}

/// A message box the program of a window shows, where it shows one: a window of the dialog class
/// (`#32770`, as Windows' MessageBox and a script's MsgBox make), shown, of that program's.
#[cfg(windows)]
pub(crate) fn dialog_of(hwnd: isize) -> Option<isize> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(each: unsafe extern "system" fn(*mut c_void, isize) -> i32, data: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn GetClassNameW(hwnd: *mut c_void, name: *mut u16, max: i32) -> i32;
    }
    struct Search {
        pid: u32,
        found: Option<isize>,
    }
    unsafe extern "system" fn each(hwnd: *mut c_void, data: isize) -> i32 {
        // SAFETY: `data` is the search below, alive through EnumWindows
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0;
        // SAFETY: a window Windows handed over; a buffer of the size given
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != search.pid || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut class = [0u16; 16];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            if String::from_utf16_lossy(&class[..n.max(0) as usize]) == "#32770" {
                search.found = Some(hwnd as isize);
                return 0;
            }
        }
        1
    }
    let mut search = Search { pid: 0, found: None };
    // SAFETY: a window Windows found
    unsafe { GetWindowThreadProcessId(hwnd as *mut c_void, &mut search.pid) };
    if search.pid == 0 {
        return None;
    }
    // SAFETY: the callback reads the search, which outlives the enumeration
    unsafe { EnumWindows(each, &mut search as *mut Search as isize) };
    search.found
}

/// A window brought to the front with the keyboard's focus, from any program in front.
#[cfg(windows)]
fn bring_forward(hwnd: isize) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn AttachThreadInput(attach: u32, to: u32, on: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn BringWindowToTop(hwnd: *mut c_void) -> i32;
        fn SetFocus(hwnd: *mut c_void) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    let hwnd = hwnd as *mut c_void;
    // SAFETY: windows and threads Windows names; the input joined only for the calls between
    unsafe {
        let front = GetForegroundWindow();
        let theirs = if front.is_null() { 0 } else { GetWindowThreadProcessId(front, std::ptr::null_mut()) };
        let ours = GetCurrentThreadId();
        let joined = theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, 1) != 0;
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        SetFocus(hwnd);
        if joined {
            AttachThreadInput(ours, theirs, 0);
        }
    }
}

#[cfg(not(windows))]
fn bring_vpx_forward() {}

#[cfg(not(windows))]
pub(crate) fn dialog_of(_hwnd: isize) -> Option<isize> {
    None
}

#[cfg(not(windows))]
fn bring_forward(_hwnd: isize) {}

/// Future Pinball's playfield window brought to the front with the keyboard's focus, from any
/// program in front: whether it showed to be brought.
#[cfg(windows)]
pub(crate) fn bring_future_pinball_forward() -> bool {
    future_pinball_window().map(|(hwnd, ..)| bring_forward(hwnd)).is_some()
}

#[cfg(not(windows))]
pub(crate) fn bring_future_pinball_forward() -> bool {
    false
}


/// VPX's playfield window given the focus (the menu's window had it, so Windows lets it).
fn focus_vpx() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SetForegroundWindow(hwnd: *mut std::ffi::c_void) -> i32;
        }
        if let Some((hwnd, ..)) = vpx_window() {
            // SAFETY: a window Windows found
            unsafe { SetForegroundWindow(hwnd as *mut std::ffi::c_void) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message box told by its kind, among its program's own windows: a plain window and a dialog
    /// made off every screen and out of the taskbar, for the moment of the check.
    #[cfg(windows)]
    #[test]
    fn a_programs_message_box_found_beside_its_window() {
        use std::ffi::c_void;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: *mut c_void, menu: *mut c_void, inst: *mut c_void, param: *mut c_void) -> *mut c_void;
            fn DestroyWindow(hwnd: *mut c_void) -> i32;
        }
        const WS_POPUP: u32 = 0x8000_0000;
        const WS_VISIBLE: u32 = 0x1000_0000;
        const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
        const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
        let make = |class: &str| {
            let class: Vec<u16> = class.encode_utf16().chain([0]).collect();
            let title: Vec<u16> = "vpi check".encode_utf16().chain([0]).collect();
            let null = std::ptr::null_mut();
            // SAFETY: Windows' own classes, NUL-ended names; destroyed below
            unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), title.as_ptr(), WS_POPUP | WS_VISIBLE, -32000, -32000, 10, 10, null, null, null, null) }
        };
        let plain = make("Static");
        assert!(!plain.is_null());
        assert_eq!(dialog_of(plain as isize), None);
        let dialog = make("#32770");
        assert!(!dialog.is_null());
        assert_eq!(dialog_of(plain as isize), Some(dialog as isize));
        // SAFETY: the windows made above
        unsafe {
            DestroyWindow(dialog);
            DestroyWindow(plain);
        }
        assert_eq!(dialog_of(plain as isize), None);
    }

    fn ini(text: &str) -> Vec<(String, String, String)> {
        vpi_settings::parse_ini(text)
    }

    /// The keys and buttons named as a player knows them: a controller's by an Xbox controller's
    /// labels, its triggers past their rest and pressed further, VPX's defaults where nothing's set.
    #[test]
    fn controls_named_from_vpxs_mappings() {
        let main = ini(
            "[Input]\nDevice.SDLJoy_03_1.Name = Xbox Series X Controller #1\nMapping.LeftFlipper = Key;225 | SDLJoy_03_1;514;o;-0.300000\nMapping.RightFlipper = Key;229 | SDLJoy_03_1;517;o;-0.300000\n\
             Mapping.LeftStagedFlipper = Key;225 | SDLJoy_03_1;514;o;0.300000\nMapping.LaunchBall = Key;40 | SDLJoy_03_1;0\nMapping.Start = Key;30 | SDLJoy_03_1;1\nMapping.Credit1 = Key;34 | SDLJoy_03_1;3\n\
             Mapping.Service1 = Key;36 | SDLJoy_03_1;256\nMapping.Tilt = \nMapping.GenTournament = Key;226 & Key;30\n",
        );
        assert_eq!(names_of(&main, &mapping(&main, "LeftFlipper")), ["Left Shift", "LT"]);
        assert_eq!(names_of(&main, &mapping(&main, "LeftStagedFlipper")), ["Left Shift", "LT, pressed further"]);
        assert_eq!(names_of(&main, &mapping(&main, "LaunchBall")), ["Enter", "A"]);
        assert_eq!(names_of(&main, &mapping(&main, "Service1")), ["7", "D-pad left"]);
        assert_eq!(names_of(&main, &mapping(&main, "GenTournament")), ["Left Alt + 1"]);
        // unset: VPX's default; set to nothing: nothing
        assert_eq!(names_of(&main, &mapping(&main, "CenterNudge")), ["Space"]);
        assert!(names_of(&main, &mapping(&main, "Tilt")).is_empty());
        // another controller by its name and number
        assert_eq!(pad_name("Pinscape Controller", 4, None, None), "Pinscape Controller button 5");
        let lines = controls(&main, &[("Magna-saves", &["LeftMagna", "RightMagna"])]);
        assert_eq!(lines[0]["section"], "This table");
        assert_eq!(lines[0]["keys"], "Left Ctrl  ·  Right Ctrl");
        assert_eq!(lines[1]["label"], "Flippers");
        assert_eq!(lines[1]["keys"], "Left Shift or LT  ·  Right Shift or RT");
    }

    /// VPX 10.8.0's keys, by their DirectInput codes, as Windows knows them: F12, Esc, and the right
    /// Ctrl, an extended one.
    #[cfg(windows)]
    #[test]
    fn ten_eight_zeros_keys_as_windows_knows_them() {
        assert_eq!((virtual_key(0x58), virtual_key(0x01), virtual_key(0x9D)), (Some(0x7B), Some(0x1B), Some(0xA3)));
    }

    /// VPX's menu keys, the keyboard's alone, its defaults where its settings map nothing.
    #[test]
    fn the_menu_moves_by_vpxs_menu_keys() {
        let main = ini("[Input]\nMapping.UIUp = Key;224 | SDLJoy_03_1;258\nMapping.UIDown = Key;82\nMapping.Start = Key;30 & Key;225\n");
        let n = nav(&main);
        assert_eq!(n["up"], serde_json::json!([224]));
        assert_eq!(n["down"], serde_json::json!([82]));
        assert_eq!(n["left"], serde_json::json!([225]));
        // Start held with another key isn't a key of its own
        assert_eq!(n["choose"], serde_json::json!([40]));
    }

    /// The parts of the sound in the order they show, an unknown add-on's by its own name.
    #[test]
    fn the_parts_of_the_sound() {
        let sources = serde_json::json!([{ "id": "VPIAchievements", "name": "Achievements" }, { "id": "Other", "name": "Its sound" }, { "id": "PUP", "name": "PUP" }, { "id": "AltSound", "name": "AltSound" }]);
        let levels = BTreeMap::from([("PUP".to_string(), 0.5), ("table".to_string(), 0.4)]);
        // VPX's own levels: the machine's PinUP pack at 80%, the rest as they came
        let gain = |id: &str| if id == "PUP" { 0.8 } else { 1.0 };
        let rows = level_rows(&sources, &levels, true, &gain);
        let labels: Vec<&str> = rows.iter().map(|r| r["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["Table sounds", "Machine (AltSound)", "Music", "PinUP pack", "Achievements", "Its sound"]);
        // an add-on's as VPX has it, the menu's share this game taken in, up to 200%
        assert_eq!((rows[3]["value"].as_f64(), rows[3]["max"].as_f64(), rows[3]["vpx"].as_bool()), (Some(0.4), Some(2.0), Some(true)));
        assert_eq!((rows[4]["value"].as_f64(), rows[4]["max"].as_f64()), (Some(1.0), Some(2.0)));
        // the table's own sounds the app's alone, up to 100%
        assert_eq!((rows[0]["value"].as_f64(), rows[0]["max"].as_f64(), rows[0]["vpx"].as_bool()), (Some(0.4), Some(1.0), None));
        assert_eq!(level_rows(&serde_json::json!([]), &BTreeMap::new(), false, &gain).len(), 1);
        let main = ini("[Player]\nAudioSource.PinMAME.Gain = 0.8\nAudioSource.PUP.Gain = 0.8\n");
        let own = ini("[Player]\nAudioSource.PUP.Gain = 1.5\n");
        assert_eq!((vpx_gain(&own, &main, "PinMAME"), vpx_gain(&own, &main, "PUP"), vpx_gain(&own, &main, "WMP")), (0.8, 1.5, 1.0));
    }

    /// A part's level told to the add-on as it takes it, a table's own by its share of what the
    /// table was made with.
    #[test]
    fn a_parts_level_told_to_the_add_on() {
        let facts = Facts { sound_volume: 0.5, music_volume: 1.0, music: Some(true), ..Facts::default() };
        assert_eq!(level_line("table", 0.8, &facts), serde_json::json!({ "do": "table-sounds", "percent": 40 }));
        assert_eq!(level_line("music", 0.5, &facts), serde_json::json!({ "do": "table-music", "percent": 50, "now": true }));
        assert_eq!(level_line("PUP", 0.75, &facts), serde_json::json!({ "do": "level", "id": "PUP", "value": 0.75 }));
        let kept = BTreeMap::from([("PUP".to_string(), 0.75), ("table".to_string(), 0.8), ("music".to_string(), 0.5)]);
        let v = levels_for_add_on(&kept, &facts);
        assert_eq!(v["addOns"]["PUP"], 0.75);
        assert!(v["addOns"].get("table").is_none());
        assert_eq!(v["table"], 40);
        assert_eq!(v["music"]["percent"], 50);
    }

    /// A level kept above what the part came with is read as what it came with.
    #[test]
    fn a_level_never_above_as_it_came() {
        let kept = BTreeMap::from([("PUP".to_string(), 1.5), ("B2S".to_string(), 0.95)]);
        let levels = as_kept(Some(&kept));
        assert_eq!(levels["PUP"], 1.0);
        assert_eq!(levels["B2S"], 0.95);
        assert!(as_kept(None).is_empty());
    }

    /// The volume VPX's keys say: the table's own over the main settings, then what the menu pressed.
    #[test]
    fn the_volume_as_the_game_plays_it() {
        let main = ini("[Player]\nMusicVolume = 80\nSoundVolume = 60\n");
        assert_eq!(volume(&[], &main, 0), 80);
        assert_eq!(volume(&ini("[Player]\nMusicVolume = 50\n"), &main, -5), 45);
        assert_eq!(volume(&[], &main, 40), 100);
        assert_eq!(volume(&[], &[], 0), 100);
    }
}
