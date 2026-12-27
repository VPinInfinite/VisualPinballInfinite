// Visual Pinball Infinite's app: a window drawn by Windows' web viewer showing the
// screens in ui/, our engine underneath — the library read on a thread of its own, the pictures by a
// protocol of the app's own, PLAY through our player.
#![windows_subsystem = "windows"]

mod added;
mod archive_passwords;
mod addons;
mod altsound_make;
mod cabinet;
mod classic_vpinmame;
mod achievements;
mod achievements_editor;
mod b2s_screen;
mod backglass_dmd;
mod colouring;
mod controls;
mod direct3d;
mod dof_config;
mod drop;
mod future_pinball;
mod hardcore;
mod game_notes;
mod gpu_preference;
mod ini_page;
mod input_boards;
mod inspector;
mod keep_shape;
mod layout_switch;
mod library;
mod location;
mod newer_vpx;
mod builds;
mod alt_pictures;
mod pause_menu;
mod machines;
mod main_window;
mod media_facts;
mod mediadb;
mod screen_ids;
mod dmd_panels;
mod downloads_watch;
mod menu_keys;
mod own_pictures;
mod own_screens;
mod pad_keys;
mod pads;
mod physics;
mod pick;
mod pictures;
mod pinball_fx;
mod pinup_screens;
mod placement;
mod play;
mod popper_media;
mod pup_displays;
mod pup_packs;
mod replies;
mod report;
mod rom_checks;
mod roms_page;
mod screens;
mod script_editor;
mod screenshots;
mod scripts_1080;
mod setup;
mod shell;
mod shot;
mod sound;
mod spike2;
mod table_settings;
mod tasks;
mod tunes;
mod updates;
mod versions;
mod vpm_folders;
mod vpmu;
mod vpx_setup;
mod vr;
mod web_view;

use serde::Serialize;
use tauri::webview::Color;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use library::{Shared, Status, TableView};
use shot::Shot;

#[derive(Serialize)]
struct LibraryReply<'a> {
    status: &'a Status,
    tables: Vec<TableView<'a>>,
    playlists: &'a [library::Playlist],
    /// PinUP Popper's media folder is there, for its media to be put in.
    popper: bool,
    /// The library's media folders in PinUP Popper's layout are its own, no PinUP Popper beside
    /// them (`frontends::own_media`): what's in them is the user's own.
    #[serde(rename = "ownMedia")]
    own_media: bool,
    /// The same of the media of Pinball FX's tables: kept where no PinUP Popper shows them
    /// (`pinball_fx::MediaHome`).
    #[serde(rename = "ownMediaFx")]
    own_media_fx: bool,
    /// What the Serum add-on of the VPX that plays reads (`library::serum`); none where it has none,
    /// or it's off.
    #[serde(rename = "serumReads")]
    serum_reads: Option<::library::serum::Reads>,
    /// The front ends whose lists the ratings set here can go in, by name.
    #[serde(rename = "ratingFronts")]
    rating_fronts: Vec<&'static str>,
    /// The tables an achievement pack kept is made for, by their IDs.
    packed: Vec<String>,
}

/// The library as it stands, with how far its reading has come: made off the window's own thread,
/// so the window draws on meanwhile; what was learned of the media files on the way kept for the
/// next start (`media_facts::keep`); the first one's time told in the app's log.
#[tauri::command]
async fn library(app: AppHandle) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        let made = std::time::Instant::now();
        let value = {
            let shared = app.state::<Shared>();
            let st = shared.0.lock().unwrap();
            let own_media = st.layout.as_ref().is_some_and(::library::frontends::own_media);
            let popper = st.layout.as_ref().and_then(::library::installed::pop_media).is_some() && !own_media;
            // the tables an achievement pack is made for: their tiles' tag, the library's filter
            let packs = achievements::installed();
            let packed = st.tables.iter().filter(|t| packs.iter().any(|(_, p)| achievements::fits(&st, t, p))).map(|t| t.id.clone()).collect();
            let reply = LibraryReply { status: &st.status, tables: st.tables.iter().map(|t| library::view(&st, t)).collect(), playlists: &st.user.playlists, popper, own_media, own_media_fx: !st.fx_media.popper, serum_reads: st.serum_reads, rating_fronts: library::rating_fronts(&st), packed };
            let first = st.status.phase == "ready" && !FIRST_VIEWS.swap(true, std::sync::atomic::Ordering::Relaxed);
            if first {
                eprintln!("the library's {} tables handed to the screens in {} ms, {} ms after the app started", st.tables.len(), made.elapsed().as_millis(), started().elapsed().as_millis());
            }
            serde_json::to_value(reply).unwrap_or_default()
        };
        media_facts::keep();
        value
    })
    .await
    .unwrap_or_default()
}

/// Whether the screens have had the library once it was read, for the log's start-up times.
static FIRST_VIEWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// When the app started, for the log's start-up times.
pub fn started() -> std::time::Instant {
    static AT: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    *AT
}

/// A moment of the page's start told in the app's log, with the time since the app started (the
/// library's first tiles shown).
#[tauri::command]
fn page_moment(what: String) {
    eprintln!("the page: {} ({} ms after the app started)", what.chars().take(200).collect::<String>(), started().elapsed().as_millis());
}

/// A table rated (none: cleared); what went wrong putting it in a front end's list, in words.
#[tauri::command]
async fn set_rating(app: AppHandle, id: String, stars: Option<u8>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || library::set_rating(&mut app.state::<Shared>().0.lock().unwrap(), &id, stars)).await.map_err(|e| e.to_string())?
}

/// Every rating set here put in the front ends' lists, once the user wants them there too.
#[tauri::command]
async fn ratings_to_fronts(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || library::send_all_ratings(&mut app.state::<Shared>().0.lock().unwrap())).await.map_err(|e| e.to_string())?
}

/// Every file VPS lists for a table's game, by kind.
#[tauri::command]
fn vps_files(shared: State<'_, Shared>, id: String) -> serde_json::Value {
    let st = shared.0.lock().unwrap();
    let files = st.tables.iter().find(|t| t.id == id).map(|t| library::vps_files(&st, t)).unwrap_or_default();
    serde_json::to_value(files).unwrap_or_default()
}

/// Every machine VPS lists, for the VPS browser.
#[tauri::command]
fn vps_browser(shared: State<'_, Shared>) -> library::Browser {
    library::browser(&shared.0.lock().unwrap())
}

/// A VPS game and every file VPS lists for it, for the drop window's "See them".
#[tauri::command]
fn vps_game(shared: State<'_, Shared>, game: String, file: Option<String>) -> serde_json::Value {
    let st = shared.0.lock().unwrap();
    serde_json::to_value(library::vps_game(&st, &game, file.as_deref())).unwrap_or_default()
}

#[tauri::command]
fn set_favourite(shared: State<'_, Shared>, id: String, on: bool) -> Result<(), String> {
    let mut st = shared.0.lock().unwrap();
    let key = library::key(&st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?.path);
    if on {
        st.user.favourites.insert(key);
    } else {
        st.user.favourites.remove(&key);
    }
    st.user.save()
}

/// The VPX line a table plays with, chosen for it over Settings › Library's (`10.8.0`), or none to
/// play with Settings › Library's again.
#[tauri::command]
fn set_play_with(app: AppHandle, shared: State<'_, Shared>, id: String, line: Option<String>) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let key = library::key(&st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?.path);
        match line.map(|l| l.trim().to_string()).filter(|l| !l.is_empty()) {
            Some(l) => {
                let found = st.layout.as_ref().map(::library::vpx::all_for).unwrap_or_default();
                if !found.iter().any(|v| v.plays() && v.line() == l) {
                    return Err(format!("VPX {l} isn't in this library. Settings › Library shows the VPX it has."));
                }
                // the newest 10.8.1 build it's chosen over, which a newer one tries it again after
                if let Some((_, build)) = st.layout.as_ref().and_then(newer_vpx::newest_10_8_1) {
                    st.user.older_tried.insert(key.clone(), build);
                }
                st.user.newer_plays.remove(&key);
                st.user.play_with.insert(key, l);
            }
            None => {
                st.user.play_with.remove(&key);
                st.user.older_tried.remove(&key);
                st.user.newer_plays.remove(&key);
            }
        }
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// Cabinet mode opened on the cabinet's screens. Its windows are made off the window's own thread,
/// as every command making windows is: made from a command on it, Windows' web view waits on that
/// thread for good and the app stops answering.
#[tauri::command]
async fn cabinet_open(app: AppHandle, preset: Option<String>) -> Result<Vec<&'static str>, String> {
    cabinet::open(&app, preset.as_deref())
}

/// Cabinet mode closed, the app's window as it was (off the window's thread too).
#[tauri::command]
async fn cabinet_close(app: AppHandle) -> bool {
    cabinet::close(&app)
}

/// What the cabinet's other screens show: the table chosen's backglass, score display and topper.
#[tauri::command]
fn cabinet_show(app: AppHandle, what: serde_json::Value) {
    cabinet::show(&app, what);
}

/// What the cabinet's other screens show now, for one just opened.
#[tauri::command]
fn cabinet_showing(state: State<'_, cabinet::Showing>) -> serde_json::Value {
    state.0.lock().unwrap().clone()
}

/// The cabinet's other screens shown, or put away while a table plays.
#[tauri::command]
async fn cabinet_screens(app: AppHandle, shown: bool) {
    cabinet::screens_shown(&app, shown);
}

/// Whether the app starts with Windows.
#[tauri::command]
fn starts_with_windows() -> bool {
    cabinet::starts_with_windows()
}

/// The app started with Windows, or no longer.
#[tauri::command]
fn set_start_with_windows(on: bool) -> Result<(), String> {
    cabinet::start_with_windows(on)
}

/// The PC shut down, from cabinet mode's menu, once asked.
#[tauri::command]
fn shut_down() -> Result<(), String> {
    let mut cmd = std::process::Command::new("shutdown.exe");
    cmd.args(["/s", "/t", "0"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Every PinUP pack, for Settings › PinUP packs: its tables, layouts and check.
#[tauri::command]
async fn pup_packs(app: AppHandle) -> Result<Vec<pup_packs::Pack>, String> {
    // each pack's option files read and its layouts' files compared: off the window's thread
    tauri::async_runtime::spawn_blocking(move || pup_packs::all(&app)).await.map_err(|e| e.to_string())
}

/// One PinUP pack, for its Layout window.
#[tauri::command]
async fn pup_pack(app: AppHandle, path: String) -> Result<pup_packs::Pack, String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::one(&app, &path)).await.map_err(|e| e.to_string())?
}

/// One of a PinUP pack's layouts applied, the app making its option file's copies itself.
#[tauri::command]
async fn pup_use_layout(app: AppHandle, path: String, file: String) -> Result<pup_packs::Used, String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::use_layout(&app, &path, &file)).await.map_err(|e| e.to_string())?
}

/// What fitting every PinUP pack to the screens would change, asked about first.
#[tauri::command]
async fn pup_fit_plan(app: AppHandle) -> Result<pup_packs::FitPlan, String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::fit_plan(&app)).await.map_err(|e| e.to_string())
}

/// The PinUP packs the user ticked fitted to the screens.
#[tauri::command]
async fn pup_fit_apply(app: AppHandle, paths: Vec<String>) -> Result<Vec<pup_packs::Used>, String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::fit_apply(&app, paths)).await.map_err(|e| e.to_string())?
}

/// A table started with one of its PinUP pack's layouts tried, the pack left as it is.
#[tauri::command]
fn try_layout(app: AppHandle, id: String, path: String, file: String) -> Result<(), String> {
    let trying = pup_packs::trying(&app, &path, &file)?;
    play::try_layout(&app, &id, trying)
}

/// A PinUP pack's folder shown in Explorer, or one of its option files there.
#[tauri::command]
fn pup_pack_show(app: AppHandle, path: String, file: Option<String>) -> Result<(), String> {
    pup_packs::show(&app, &path, file.as_deref())
}

/// A PinUP pack no table plays renamed to the name a table's script asks for.
#[tauri::command]
async fn pup_pack_rename(app: AppHandle, path: String, to: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::rename(&app, &path, &to)).await.map_err(|e| e.to_string())?
}

/// A PinUP pack renamed here put back to its name before.
#[tauri::command]
async fn pup_pack_undo_rename(app: AppHandle, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::undo_rename(&app, &path)).await.map_err(|e| e.to_string())?
}

/// A PinUP pack put in the Recycle Bin.
#[tauri::command]
async fn pup_pack_remove(app: AppHandle, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pup_packs::remove(&app, &path)).await.map_err(|e| e.to_string())?
}

/// Whether a table's PinUP pack plays for it, and whether packs play for every table.
#[tauri::command]
fn table_pup(shared: State<'_, Shared>, id: String) -> Result<(bool, bool), String> {
    let st = shared.0.lock().unwrap();
    let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
    Ok(table_settings::pup_of(&t.path))
}

/// A table's PinUP pack on or off for it alone, in its own settings.
#[tauri::command]
fn set_table_pup(shared: State<'_, Shared>, id: String, on: bool) -> Result<(), String> {
    let path = shared.0.lock().unwrap().tables.iter().find(|t| t.id == id).map(|t| t.path.clone()).ok_or("That table isn't in the library any more.")?;
    table_settings::set_pup(&path, on)
}

/// A table hidden from the library, or shown again.
#[tauri::command]
fn set_hidden(shared: State<'_, Shared>, id: String, on: bool) -> Result<(), String> {
    let mut st = shared.0.lock().unwrap();
    let key = library::key(&st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?.path);
    if on {
        st.user.hidden_tables.insert(key);
    } else {
        st.user.hidden_tables.remove(&key);
    }
    st.user.save()
}

/// A table's details as the user set them ("Edit its details"), or VPS's again for none.
#[tauri::command]
fn set_details(app: AppHandle, shared: State<'_, Shared>, id: String, details: library::Details) -> Result<(), String> {
    library::set_details(&mut shared.0.lock().unwrap(), &id, details)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The user's word on a guessed VPS match: confirmed, or not on VPS.
#[tauri::command]
fn choose_vps(app: AppHandle, shared: State<'_, Shared>, id: String, confirm: bool) -> Result<(), String> {
    library::choose_vps(&mut shared.0.lock().unwrap(), &id, confirm)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// A table's ROM choices, for its Change window.
#[tauri::command]
async fn rom_choices(app: AppHandle, id: String) -> Result<library::RomChoices, String> {
    // PinMAME is asked each set's name: off the window's thread
    tauri::async_runtime::spawn_blocking(move || library::rom_choices(&app.state::<Shared>(), &id)).await.map_err(|e| e.to_string())?
}

/// What changing a table's ROM would change, in words.
#[tauri::command]
fn rom_effects(shared: State<'_, Shared>, id: String, to: String) -> Result<Vec<String>, String> {
    library::rom_effects(&shared.0.lock().unwrap(), &id, &to)
}

/// A table's ROM changed, or put back (`to` none), then the library read again.
#[tauri::command]
async fn change_rom(app: AppHandle, id: String, to: Option<String>) -> Result<(), String> {
    {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            match to {
                Some(to) => library::change_rom(&mut st, &id, &to),
                None => library::undo_rom(&mut st, &id),
            }
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    library::start(app);
    Ok(())
}

/// A table's screenshots, the newest first.
#[tauri::command]
fn screenshots(shared: State<'_, Shared>, id: String) -> Vec<screenshots::Shot> {
    let st = shared.0.lock().unwrap();
    st.tables.iter().find(|t| t.id == id).map(|t| screenshots::list(&t.stem, &t.id)).unwrap_or_default()
}

/// A table's VPS match chosen by hand, kept as VPI's own.
#[tauri::command]
fn set_vps(app: AppHandle, shared: State<'_, Shared>, id: String, game: String, file: Option<String>) -> Result<(), String> {
    library::set_vps(&mut shared.0.lock().unwrap(), &id, game, file)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// What "Overwrite for all players" would rename, for the screens to show first: each file's
/// place now and after.
#[tauri::command]
fn vps_names(shared: State<'_, Shared>, id: String, game: String) -> Result<library::Renames, String> {
    let st = shared.0.lock().unwrap();
    library::vps_names(&st, &id, &game)
}

/// A picture or video on a table's page deleted (to the Recycle Bin), or one of VPS's hidden from
/// it: `deleted` or `hidden`.
#[tauri::command]
async fn delete_media(app: AppHandle, id: String, url: String) -> Result<String, String> {
    let done = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || library::delete_media(&mut app.state::<Shared>().0.lock().unwrap(), &id, &url)).await.map_err(|e| e.to_string())??
    };
    let _ = app.emit("library-changed", ());
    Ok(done.to_string())
}

/// VPS's pictures hidden from a table's page shown on it again.
#[tauri::command]
fn unhide_media(app: AppHandle, shared: State<'_, Shared>, id: String) -> Result<(), String> {
    library::unhide_media(&mut shared.0.lock().unwrap(), &id)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// "Overwrite for all players": the table matched to VPS and renamed to VPS's name for it, for
/// every program, then the library read again. Its new ID, for its page.
#[tauri::command]
async fn overwrite_vps(app: AppHandle, id: String, game: String, file: Option<String>) -> Result<String, String> {
    let handle = app.clone();
    let new_id = tauri::async_runtime::spawn_blocking(move || library::overwrite_vps(&mut handle.state::<Shared>().0.lock().unwrap(), &id, game, file))
        .await
        .map_err(|e| e.to_string())??;
    library::start(app);
    Ok(new_id)
}

/// What removing a table could take, each ticked or not to start with.
#[tauri::command]
async fn remove_plan(app: AppHandle, id: String) -> Result<Vec<::library::remove::Item>, String> {
    tauri::async_runtime::spawn_blocking(move || library::remove_plan(&app.state::<Shared>().0.lock().unwrap(), &id)).await.map_err(|e| e.to_string())?
}

/// The ticked of what removing a table could take (a whole table, or one file from its page) moved
/// to the Recycle Bin or taken out, then the library read again; what was done.
#[tauri::command]
async fn remove(app: AppHandle, id: String, keys: Vec<String>) -> Result<::library::remove::Done, String> {
    let handle = app.clone();
    let keys: std::collections::BTreeSet<String> = keys.into_iter().collect();
    let done = tauri::async_runtime::spawn_blocking(move || library::remove(&mut handle.state::<Shared>().0.lock().unwrap(), &id, &keys))
        .await
        .map_err(|e| e.to_string())??;
    library::start(app);
    Ok(done)
}

/// A table renamed so given its names back, then the library read again. Its ID then.
#[tauri::command]
async fn put_names_back(app: AppHandle, id: String) -> Result<String, String> {
    let handle = app.clone();
    let back = tauri::async_runtime::spawn_blocking(move || library::put_names_back(&mut handle.state::<Shared>().0.lock().unwrap(), &id))
        .await
        .map_err(|e| e.to_string())??;
    library::start(app);
    Ok(back)
}

/// The picture or video of a kind used for a table, where it has several (the blue check).
#[tauri::command]
fn choose_media(app: AppHandle, shared: State<'_, Shared>, id: String, kind: String, pick: String) -> Result<(), String> {
    library::choose_media(&mut shared.0.lock().unwrap(), &id, &kind, &pick)?;
    let _ = app.emit("library-changed", ());
    // and put where PinUP Popper shows it, when that's on
    popper_media::after(&app, &id, Some(&kind), false);
    Ok(())
}

/// A front end's playfield picture or video kept on its side turned the other way, on the user's
/// word (its window's Turn it the other way).
#[tauri::command]
fn turn_media(app: AppHandle, shared: State<'_, Shared>, id: String, pick: String, turn: u16) -> Result<(), String> {
    library::turn_media(&mut shared.0.lock().unwrap(), &id, &pick, turn)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// One kind of a table's media put where PinUP Popper shows it, on the user's word (its window's
/// Put it in Popper's folder), the setting on or not. How many moved.
#[tauri::command]
async fn popper_media_put(app: AppHandle, id: String, kind: String) -> Result<usize, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || popper_media::after(&handle, &id, Some(&kind), true).join().map_err(|_| "It stopped.".to_string())?.said())
        .await
        .map_err(|e| e.to_string())?
}

/// What putting every table's media in PinUP Popper's folders would do: how many of each kind.
#[tauri::command]
fn popper_media_plan(shared: State<'_, Shared>) -> Vec<(String, &'static str, usize)> {
    popper_media::plan(&shared.0.lock().unwrap())
}

/// Every table's chosen media put where PinUP Popper shows them, and PinballX and PinballY where
/// that's on (Tools › Media, on a word), then the library read again. How many moved.
#[tauri::command]
async fn popper_media_all(app: AppHandle) -> Result<usize, String> {
    let of = app.state::<Shared>().0.lock().unwrap().tables.len() as u32;
    let task = tasks::begin(&app, "Putting the chosen media into the front ends' folders", of);
    let handle = app.clone();
    let moved = tauri::async_runtime::spawn_blocking(move || {
        let per_table: Vec<Vec<popper_media::Job>> = {
            let shared = handle.state::<Shared>();
            let st = shared.0.lock().unwrap();
            st.tables.iter().map(|t| popper_media::jobs(&st, t, None, false)).collect()
        };
        let mut done = popper_media::Done::default();
        for (n, jobs) in per_table.into_iter().enumerate() {
            task.step(n as u32, None);
            popper_media::run(&handle, jobs, &mut done);
        }
        done.said()
    })
    .await
    .map_err(|e| e.to_string())?;
    library::start(app);
    moved
}

/// The user's own playlists, as the screens have them now (made, renamed, reordered, tables added or
/// taken off), kept.
#[tauri::command]
fn save_playlists(shared: State<'_, Shared>, playlists: Vec<library::Playlist>) -> Result<(), String> {
    let mut st = shared.0.lock().unwrap();
    st.user.playlists = playlists;
    st.user.save()
}

#[tauri::command]
fn prefs(shared: State<'_, Shared>) -> serde_json::Value {
    shared.0.lock().unwrap().user.prefs.clone()
}

#[tauri::command]
fn set_prefs(shared: State<'_, Shared>, prefs: serde_json::Value) -> Result<(), String> {
    let mut st = shared.0.lock().unwrap();
    // the front end a drop's media go in, as the user chose
    let front = library::media_front(&prefs);
    if let Some(layout) = st.layout.as_mut() {
        layout.media_front = front;
    }
    st.user.prefs = prefs;
    st.user.save()
}

/// A front end there for the library, for Settings › Media: its key, its name, its media folder.
#[derive(Serialize)]
struct FrontEnd {
    key: &'static str,
    name: &'static str,
    folder: String,
}

/// The front ends there for the library (PinUP Popper's media folder, PinballX and PinballY where
/// either plays its tables), and the one a drop's media go in.
#[tauri::command]
async fn front_ends(shared: State<'_, Shared>) -> Result<(Vec<FrontEnd>, Option<&'static str>), String> {
    let layout = shared.0.lock().unwrap().layout.clone().ok_or("The library isn't read yet.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let there = ::library::frontends::there(&layout).into_iter().map(|(f, folder)| FrontEnd { key: f.key(), name: f.name(), folder: folder.display().to_string() }).collect();
        (there, ::library::frontends::media_target(&layout).map(|t| t.front().key()))
    })
    .await
    .map_err(|e| e.to_string())
}

/// PLAY; `mode`, `hardcore` (Play Hardcore), `softcore` (Play Softcore) or `vr` (Play in VR), else as
/// it stands.
#[tauri::command]
fn play(app: AppHandle, id: String, preset: Option<String>, stay: Option<bool>, mode: Option<String>, own_tab: Option<bool>) -> Result<(), String> {
    let own_tab = own_tab.unwrap_or(false);
    // in a VR headset, this game alone
    if mode.as_deref() == Some("vr") {
        return play::play_vr(&app, &id, stay.unwrap_or(false), own_tab);
    }
    let asked = match mode.as_deref() {
        Some("hardcore") => achievements::Asked::Hardcore,
        Some("softcore") => achievements::Asked::Softcore,
        _ => achievements::Asked::AsItStands,
    };
    play::play(&app, &id, preset.as_deref(), stay.unwrap_or(false), asked, own_tab)
}

#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    shell::open_link(&url)
}

/// Windows' Optional features page, for a PC without Windows' VBScript.
#[tauri::command]
fn open_optional_features() -> Result<(), String> {
    shell::open_optional_features()
}

/// One of a table's files shown in Explorer, by what it is — never a path the screens give.
#[tauri::command]
fn show_file(shared: State<'_, Shared>, id: String, what: String) -> Result<(), String> {
    let path = {
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let h = &t.holds;
        let found = match what.as_str() {
            "table" => Some(t.path.clone()),
            "backglass" => h.backglass.clone(),
            "backglassPro" => h.backglass_pro.clone(),
            "rom" => h.rom.clone(),
            "pupPack" => h.pup_pack.clone(),
            "altSound" => h.altsound.clone(),
            "colour" => h.colour.as_ref().map(|c| c.folder.clone()),
            "pov" => h.pov.clone(),
            "physics" => h.physics.clone(),
            "settings" => h.settings.clone(),
            "script" => h.script.clone(),
            // a Future Pinball table's BAM settings and saved games
            "bamSettings" => h.bam_settings.clone(),
            "saved" => h.saved.clone(),
            // a picture our player made of it: `own:playfield`, `own:video` …
            m if m.starts_with("own:") => own_pictures::made(&t.id, &m[4..]).map(|(p, _)| p),
            m => {
                // one of a list: `media:2`, `music:0`, `helper:1`, `folder:0`, `beside:0`, `other:3`
                let (list, n) = m.split_once(':').and_then(|(l, n)| Some((l, n.parse::<usize>().ok()?))).ok_or("It isn't there.")?;
                match list {
                    "media" => h.media.get(n).map(|m| m.path.clone()),
                    "music" => h.music.get(n).cloned(),
                    "helper" => h.helpers.get(n).and_then(|x| x.path.clone()),
                    "folder" => h.folders.get(n).cloned(),
                    "beside" => h.beside.get(n).cloned(),
                    "backglasses" => h.backglasses.get(n).cloned(),
                    "pictures" => h.pictures.get(n).cloned(),
                    // its own media, kept in `<table> media`
                    "tablemedia" => h.own_media.get(n).cloned(),
                    "other" => t.other.get(n).map(|f| f.path.clone()),
                    _ => None,
                }
            }
        };
        found.ok_or("It isn't there.")?
    };
    shell::show(&path)
}

/// Where each kind of file lives, for Settings › Library's folders (Folders
/// a part of the Library page): the layout the app reads and adds to today, VPX's own, and the
/// player's data folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    key: &'static str,
    label: &'static str,
    path: String,
    there: bool,
}

fn folder_list(layout: &::library::plan::Layout) -> Vec<(&'static str, &'static str, std::path::PathBuf)> {
    let visual = layout.tables.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let ours = library::data_folder().unwrap_or_default();
    let mut list = vec![
        ("tables", "Tables, with their backglasses, POV, physics and settings files", layout.tables.clone()),
        ("scripts", "VPX’s scripts", layout.scripts.clone()),
        ("music", "Music the tables play", visual.join("Music")),
        ("roms", "ROMs", layout.vpinmame.join("roms")),
        ("altsound", "AltSound packs", layout.vpinmame.join("altsound")),
        ("colour", "Colorings", layout.vpinmame.join("altcolor")),
        ("pup", "PinUP packs", layout.pup_videos.clone()),
        ("popper", if ::library::frontends::own_media(layout) { "The tables’ media you add, by screen" } else { "PinUP Popper’s media" }, layout.pup_videos.parent().map(|p| p.join("POPMedia").join("Visual Pinball X")).unwrap_or_default()),
        ("memory", "The machines’ memory, the app’s copy", ours.join("PinMAME").join("nvram")),
        ("pictures", "Pictures and videos the app made", ours.join("Pictures")),
        ("screenshots", "Screenshots", ours.join("Screenshots")),
    ];
    // PinballX's and PinballY's media, where either plays the library's tables
    for f in ::library::frontends::find(layout) {
        let (key, label) = match f.front {
            ::library::frontends::Front::PinballX => ("pinballx", "PinballX’s media"),
            _ => ("pinbally", "PinballY’s media"),
        };
        list.push((key, label, f.media));
    }
    list
}

#[tauri::command]
fn folders(shared: State<'_, Shared>) -> Vec<Folder> {
    let st = shared.0.lock().unwrap();
    let Some(layout) = st.layout.as_ref() else { return Vec::new() };
    folder_list(layout).into_iter().map(|(key, label, path)| Folder { key, label, there: path.is_dir(), path: path.display().to_string() }).collect()
}

/// One of those folders opened in Explorer, by its key — never a path the screens give.
#[tauri::command]
fn show_folder(shared: State<'_, Shared>, key: String) -> Result<(), String> {
    let path = {
        let st = shared.0.lock().unwrap();
        let layout = st.layout.as_ref().ok_or("The library isn't read yet.")?;
        folder_list(layout).into_iter().find(|(k, _, _)| *k == key).map(|(_, _, p)| p).ok_or("It isn't there.")?
    };
    shell::show(&path)
}

/// A settings page made of plain settings (Picture, General): its settings as the file has them;
/// `table`, a table's ID: its own settings file's beside them.
#[tauri::command]
async fn ini_values(app: AppHandle, keys: Vec<ini_page::Key>, table: Option<String>) -> Result<ini_page::View, String> {
    match table {
        Some(id) => ini_page::load_for_table(&keys, &table_path(&app, &id)?),
        None => ini_page::load(&keys),
    }
}

/// A settings page's changes saved, only those: `table`, a table's ID, into its own settings file.
#[tauri::command]
async fn save_ini_values(app: AppHandle, sets: Vec<ini_page::Set>, table: Option<String>) -> Result<(), String> {
    match table {
        Some(id) => ini_page::save_for_table(&sets, &table_path(&app, &id)?),
        None => ini_page::save(&sets),
    }
}

/// The Advanced page: every setting the settings file holds.
#[tauri::command]
async fn all_settings() -> Result<Vec<(String, String, String)>, String> {
    ini_page::all()
}

/// The Advanced page's changes saved: any setting but the PIN2DMD key.
#[tauri::command]
async fn save_any_settings(sets: Vec<ini_page::Set>) -> Result<(), String> {
    ini_page::save_any(&sets)
}

/// The player's log of its last run, shown in Explorer.
#[tauri::command]
fn show_player_log(app: AppHandle) -> Result<(), String> {
    // the log of the VPX that plays the tables, where it keeps one
    let layout = app.state::<library::Shared>().0.lock().unwrap().layout.clone();
    let log = match layout.as_ref().and_then(::library::vpx::to_play) {
        Some(vpx) => ::library::vpx::log_file(&vpx, ::library::vpx::prefs_override().as_deref()),
        None => vpi_settings::vpx_prefs_folder().map(|f| f.join("vpinball.log")),
    };
    let log = log.ok_or("no APPDATA folder")?;
    if !log.is_file() {
        return Err("VPX hasn't kept a log yet. VPX 10.8.0 keeps one only where its settings switch it on (its editor's Preferences).".into());
    }
    shell::show(&log)
}

/// The Screens page: the screens, and where the settings file puts the player's windows. Async,
/// as everything the player is asked runs off the window's own thread.
#[tauri::command]
async fn screens_view(app: AppHandle, table: Option<String>) -> Result<screens::ScreensView, String> {
    match table {
        // one table's own screens (its settings' View, Custom)
        Some(id) => screens::load_for_table(&table_path(&app, &id)?),
        None => screens::load(),
    }
}

/// The screen presets kept, by name.
#[tauri::command]
fn screen_presets() -> Vec<String> {
    screens::presets()
}

/// The Screens page's settings kept as a preset.
#[tauri::command]
fn save_screen_preset(name: String, settings: screens::ScreenSettings) -> Result<(), String> {
    screens::save_preset(&name, &settings)
}

/// A preset as the Screens page shows it.
#[tauri::command]
fn screen_preset(name: String) -> Result<screens::ScreenSettings, String> {
    screens::load_preset(&name)
}

/// A preset renamed, or deleted (`to` none).
#[tauri::command]
fn change_screen_preset(name: String, to: Option<String>) -> Result<(), String> {
    screens::change_preset(&name, to.as_deref())
}

/// A table's own settings: the options its script offers, its own choices over the usual, and the
/// machine's for its game.
#[tauri::command]
async fn table_settings(app: AppHandle, id: String) -> Result<table_settings::View, String> {
    let (path, game, layout) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        (t.path.clone(), t.read.game_name.clone().filter(|_| t.read.pinmame), library::layout_for(&st, &t.path))
    };
    library::vpx_table(&path, "A table's own settings file")?;
    tauri::async_runtime::spawn_blocking(move || {
        let classic = layout.as_ref().is_some_and(table_settings::classic_pinmame);
        let vpinmame = layout.as_ref().map(|l| l.vpinmame.clone()).unwrap_or_default();
        table_settings::load(&app.state::<table_settings::Asked>(), &path, game, classic, &vpinmame)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_table_settings(
    app: AppHandle,
    id: String,
    options: std::collections::BTreeMap<String, Option<f32>>,
    for_table: table_settings::ForTable,
    machine: Option<(String, table_settings::MachineChoices)>,
) -> Result<(), String> {
    table_settings::save(&table_path(&app, &id)?, &options, &for_table, machine.as_ref().map(|(game, m)| (game.as_str(), m)))?;
    // its settings file shown on its page, made if it wasn't there
    library::start(app);
    Ok(())
}

/// What a table's high scores are read from: its file, its ROM set, the names its script saves
/// values under, and the folders.
fn scores_of(app: &AppHandle, id: &str) -> Result<(std::path::PathBuf, Option<String>, Vec<String>, ::library::plan::Layout), String> {
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
    let layout = st.layout.clone().ok_or("The library isn't read yet.")?;
    Ok((t.path.clone(), t.holds.rom_set.clone(), t.read.saved_under.clone(), layout))
}

/// A table's high scores, as our player keeps them and as VPX does.
#[tauri::command]
async fn high_scores(app: AppHandle, id: String) -> Result<::library::scores::HighScores, String> {
    let (path, rom, saved_under, layout) = scores_of(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || ::library::scores::for_table(&layout, Some(&path), rom.as_deref(), &saved_under)).await.map_err(|e| e.to_string())
}

/// Every table's high scores at once, for the player hub, read off the window's thread.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TableScores {
    id: String,
    scores: ::library::scores::HighScores,
}

#[tauri::command]
async fn high_scores_all(app: AppHandle) -> Result<Vec<TableScores>, String> {
    let (layout, wanted) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let layout = st.layout.clone().ok_or("The library isn't read yet.")?;
        let wanted: Vec<(String, std::path::PathBuf, Option<String>, Vec<String>)> = st.tables.iter().map(|t| (t.id.clone(), t.path.clone(), t.holds.rom_set.clone(), t.read.saved_under.clone())).collect();
        (layout, wanted)
    };
    tauri::async_runtime::spawn_blocking(move || wanted.into_iter().map(|(id, path, rom, saved)| TableScores { id, scores: ::library::scores::for_table(&layout, Some(&path), rom.as_deref(), &saved) }).collect())
        .await
        .map_err(|e| e.to_string())
}

/// A table's ROM checked file by file against what PinMAME expects, for its health check: how it
/// looks (good, warn, bad) and what it says.
#[tauri::command]
async fn rom_check(app: AppHandle, id: String) -> Result<(String, String), String> {
    let (path, rom, _, layout) = scores_of(&app, &id)?;
    let rom = rom.ok_or("It drives no machine.")?;
    // where the table keeps it: its own `pinmame\roms`, else VPinMAME's
    let own = path.parent().map(|d| d.join("pinmame").join("roms")).filter(|d| d.join(format!("{rom}.zip")).is_file());
    let roms = own.unwrap_or_else(|| layout.vpinmame.join("roms"));
    tauri::async_runtime::spawn_blocking(move || ::library::roms::check_installed(&roms, &rom).map(|(look, text)| (look.to_string(), text)))
        .await
        .map_err(|e| e.to_string())?
}

/// A table's pictures made by our player, with no window, those wanted (the make-media window's
/// ticks): shown where VPS and PinUP Popper have none. The wheel the screens draw themselves.
#[tauri::command]
async fn make_pictures(app: AppHandle, id: String, wanted: own_pictures::Wanted) -> Result<(), String> {
    let path = table_path(&app, &id)?;
    if !wanted.kinds.iter().any(|k| k != "wheel") {
        return Ok(());
    }
    // the screens draw a wheel for any table; the rest our player draws from a VPX table
    library::vpx_table(&path, "Drawing its playfield, backglass, score display and video")?;
    let name = table_name(&app, &id);
    // a page made for its game before its table file, or a table file gone: nothing to draw from
    if !path.is_file() {
        let waiting = app.state::<Shared>().0.lock().unwrap().tables.iter().any(|t| t.id == id && t.waiting);
        let why = if waiting { format!("{name} has no table file yet: its media are made once its table is added.") } else { format!("{name}'s table file isn't there any more: {}", path.display()) };
        eprintln!("{name}'s media not made: {why}");
        return Err(why);
    }
    // one table's made at a time (`own_pictures::turn`), the others said as waiting
    let task = tasks::waiting(&app, format!("Waiting to make {name}'s media"));
    let handle = app.clone();
    let made = id.clone();
    let remade = wanted.kinds.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = own_pictures::turn();
        // VPX's memory of its machine taken first, as PLAY takes it; a machine never run here
        // started once before it's drawn (decided in its turn: one before it may have run it)
        let warm_up = library::before_a_run(&handle, &id);
        let steps = own_pictures::steps(&wanted, warm_up);
        task.start(format!("Making {name}'s media"), steps.iter().map(|(_, label)| (*label).to_string()).collect());
        own_pictures::make(&path, &id, &wanted, warm_up, &|kind| {
            if let Some(n) = steps.iter().position(|(k, _)| *k == kind) {
                task.done(n);
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .inspect_err(|e| eprintln!("{}'s media not made: {e}", table_name(&app, &made)))?;
    // what was put in PinUP Popper's folders before is the old one now
    library::forget_popper_copies(&app, &made, &remade);
    let _ = app.emit("library-changed", ());
    // what it made that's used, put where PinUP Popper shows it, when that's on (the wheel once drawn)
    popper_media::after(&app, &made, None, false);
    Ok(())
}

/// What fetching media from VPinMediaDB came to: the tables something came for, how many files
/// came, how many of them took the place of the app's own, and what couldn't be fetched, each with
/// its table's name.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MdbGot {
    tables: usize,
    files: usize,
    replaced: usize,
    problems: Vec<String>,
}

/// VPinMediaDB's media fetched for tables, each table's kinds as asked (those VPinMediaDB has of
/// them), in the background, the tasks bar told how far it's got; with `replace`, each kind a table
/// had only the app's own of (`TableView::mdb_made`) then uses VPinMediaDB's, the app's own kept
/// beside it; then put where the front ends show them, where that's on, and the library read again
/// (a table's music among them).
#[tauri::command]
async fn mediadb_get(app: AppHandle, items: Vec<(String, Vec<String>)>, replace: Option<bool>) -> Result<MdbGot, String> {
    let replace = replace.unwrap_or(false);
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app = handle;
        let task = tasks::begin(&app, "Getting media from VPinMediaDB", items.len() as u32);
        let mut out = MdbGot { tables: 0, files: 0, replaced: 0, problems: Vec::new() };
        let mut came = Vec::new();
        // the choices made for the app's own replaced, kept once at the end
        let mut chosen: Vec<(String, &'static str, String)> = Vec::new();
        for (n, (id, kinds)) in items.iter().enumerate() {
            let found = {
                let shared = app.state::<Shared>();
                let st = shared.0.lock().unwrap();
                st.tables.iter().find(|t| t.id == *id).map(|t| {
                    let made = if replace { library::view(&st, t).mdb_made } else { Vec::new() };
                    (t.stem.clone(), t.on_vps.game.clone().filter(|_| t.on_vps.sure), made)
                })
            };
            let Some((name, game, made)) = found else { continue };
            task.step(n as u32, Some(format!("Getting {name}'s media from VPinMediaDB")));
            let Some(game) = game else {
                out.problems.push(format!("{name}: it isn't matched to VPS for sure, which VPinMediaDB's media are named by"));
                continue;
            };
            let got = mediadb::get(&game, kinds);
            if !got.kinds.is_empty() {
                out.tables += 1;
                out.files += got.kinds.len();
                came.push(id.clone());
            }
            for &kind in got.kinds.iter().filter(|k| made.contains(*k)) {
                if let Some(pick) = mediadb::pick_of(kind) {
                    chosen.push((id.clone(), kind, pick));
                }
                out.replaced += 1;
            }
            for p in got.problems {
                eprintln!("{name}'s media from VPinMediaDB: {p}");
                out.problems.push(format!("{name}: {p}"));
            }
        }
        task.step(items.len() as u32, None);
        drop(task);
        if !chosen.is_empty() {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            for (id, kind, pick) in &chosen {
                let key = st.tables.iter().find(|t| t.id == *id).map(|t| library::key(&t.path));
                if let Some(key) = key {
                    st.user.chosen.entry(key).or_default().insert(kind.to_string(), pick.clone());
                }
            }
            if let Err(e) = st.user.save() {
                out.problems.push(e);
            }
        }
        let _ = app.emit("library-changed", ());
        if !came.is_empty() {
            // put where the front ends show them, where that's on; the library read again after
            let _ = popper_media::after_many(&app, &came).join();
        }
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// A Future Pinball table's media recorded from Future Pinball itself, on the user's screens: its
/// playfield's picture and video, its backglass's and score display's pictures where it shows them
/// (`future_pinball::record_media`); the screens told once it's done (`media-recorded`).
#[tauri::command]
fn record_media(app: AppHandle, id: String) -> Result<(), String> {
    let path = table_path(&app, &id)?;
    if !::library::future_pinball::is_table(&path) {
        return Err("Recording a table's media is for Future Pinball's tables: the app draws VPX's itself, with no window.".into());
    }
    future_pinball::record_media(&app, &id, &path)
}

/// A picture our player made of a table, by its kind, addressed with when it was made; None where
/// it has none (the table editor's look of the table from above).
#[tauri::command]
fn own_picture(id: String, kind: String) -> Option<String> {
    own_pictures::made(&id, &kind).map(|(_, when)| format!("{}o/{id}/{kind}?v={when}", pictures::base()))
}

/// Whether a table may reach outside its own files, its own word (None: as every table), kept in
/// the main settings file.
#[tauri::command]
fn save_reach_outside(app: AppHandle, id: String, value: Option<bool>) -> Result<(), String> {
    let path = table_path(&app, &id)?;
    table_settings::save_reach_outside(&path, value)
}

/// The screens, as the player lists them, for first setup.
#[tauri::command]
async fn screens_now() -> Result<Vec<screens::Screen>, String> {
    tauri::async_runtime::spawn_blocking(screens::screens).await.map_err(|e| e.to_string())?
}

/// Whether this build sends reports (Report a problem's Send), or only makes them to attach to a post.
#[tauri::command]
fn report_can_send() -> bool {
    report::can_send()
}

/// A report made here sent to the team, on the user's word (Report a problem's Send), and kept for
/// the team's replies; the reports sent, the newest first.
#[tauri::command]
async fn send_report(path: String, note: String, table: Option<String>) -> Result<Vec<replies::Sent>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let sent = report::send(std::path::Path::new(&path), &note, table.as_deref())?;
        // sent whether or not it's kept: a failure here is the app's alone
        if let Err(e) = replies::remember(sent) {
            eprintln!("A sent report couldn't be kept for its replies: {e}");
        }
        Ok(replies::list())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The reports sent from here, the newest first, as kept (Report a problem's Your reports).
#[tauri::command]
fn reports_list() -> Vec<replies::Sent> {
    replies::list()
}

/// The team's replies asked for and taken in; the reports sent, the newest first.
#[tauri::command]
async fn reports_check() -> Result<Vec<replies::Sent>, String> {
    tauri::async_runtime::spawn_blocking(replies::check).await.map_err(|e| e.to_string())?
}

/// The user's own reply to a report, passed on into its post; the report as it stands.
#[tauri::command]
async fn report_reply(key: String, text: String) -> Result<replies::Sent, String> {
    tauri::async_runtime::spawn_blocking(move || replies::reply(&key, &text)).await.map_err(|e| e.to_string())?
}

/// A report's replies opened; the reports sent.
#[tauri::command]
fn report_read(key: String) -> Result<Vec<replies::Sent>, String> {
    replies::mark_read(&key)
}

/// The notices to everyone this app hasn't shown yet, kept as shown.
#[tauri::command]
async fn notices_new() -> Result<Vec<replies::Notice>, String> {
    tauri::async_runtime::spawn_blocking(replies::new_notices).await.map_err(|e| e.to_string())?
}

/// A newer version on the releases, if there is one (the one-click updater).
#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<updates::Found>, String> {
    updates::check(&app).await
}

/// The newer version installed, on the user's word.
#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    updates::install(&app).await
}

/// This PC's place from Windows' location service, on the user's click (General › Where you are).
#[tauri::command]
async fn this_pc_location() -> Result<(f64, f64), String> {
    tauri::async_runtime::spawn_blocking(location::this_pc).await.map_err(|e| e.to_string())?
}

/// What first setup offers: the VPX setup found here, a new library's folder, what's set now.
#[tauri::command]
async fn setup_offer() -> Result<setup::Offer, String> {
    tauri::async_runtime::spawn_blocking(setup::offer).await.map_err(|e| e.to_string())
}

/// A VPX setup in the folder the user chose (first setup): its tables, ROMs, scripts, PinUP packs.
#[tauri::command]
async fn setup_look(folder: String) -> Result<setup::Folders, String> {
    tauri::async_runtime::spawn_blocking(move || setup::look_in(std::path::Path::new(&folder))).await.map_err(|e| e.to_string())
}

/// A folder chosen in Windows' own folder picker over the app's window; none when cancelled.
#[tauri::command]
async fn pick_folder(window: tauri::Window, title: String, start: Option<String>) -> Result<Option<String>, String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let picked = tauri::async_runtime::spawn_blocking(move || pick::folder(owner, &title, start.as_deref().map(std::path::Path::new))).await.map_err(|e| e.to_string())??;
    Ok(picked.map(|p| p.display().to_string()))
}

/// Where the cabinet's toys' configuration (DOF's) is — VPX's, which its DOF add-on reads, else
/// one to bring over — and DOF's own folder, to bring in.
#[tauri::command]
fn dof_found() -> dof_config::Where {
    dof_config::look()
}

/// A DOF configuration brought in and copied into ours: from `from` (DOF's own folder), else
/// picked in Windows' file picker over the app — the DOF Config Tool's download, or a file of a
/// set. None when the picker's cancelled, else how many files came in.
#[tauri::command]
async fn import_dof(window: tauri::Window, from: Option<String>) -> Result<Option<usize>, String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<usize>, String> {
        let picked = match from {
            Some(folder) => std::path::PathBuf::from(folder),
            None => {
                let kinds = [("The DOF Config Tool's download, or a file of a set", "*.zip;*.ini;*.xml")];
                let Some(picked) = pick::file(owner, "Bring in a DOF configuration", &kinds)? else {
                    return Ok(None);
                };
                picked
            }
        };
        dof_config::import(&picked).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The app's window full screen, or not (F11, the top bar's button).
#[tauri::command]
fn set_fullscreen(window: tauri::Window, on: bool) -> Result<(), String> {
    window.set_fullscreen(on).map_err(|e| e.to_string())
}

/// Whether the app's window is full screen, as Windows has it.
#[tauri::command]
fn is_fullscreen(window: tauri::Window) -> bool {
    window.is_fullscreen().unwrap_or(false)
}

/// The app closed: its window's close button hides with the rest of its frame in full screen.
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Whether the achievements editor holds changes not saved: the window's close asks first.
static UNSAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
fn set_unsaved(on: bool) {
    UNSAVED.store(on, std::sync::atomic::Ordering::Release);
}

/// The library's folders kept in the settings — VPX's found, or a new library's made under `root`
/// — and the library read from them.
#[tauri::command]
async fn setup_keep(app: AppHandle, folders: Option<setup::Folders>, root: Option<String>, per_game: Option<bool>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        // a VPX setup as it's laid out; a new library as the user chose
        let (folders, per_game) = match (folders, root) {
            (Some(f), _) => {
                let per = setup::looks_per_game(std::path::Path::new(f.tables.trim()));
                (f, per)
            }
            (None, Some(root)) => (setup::fresh(&root)?, per_game.unwrap_or(false)),
            (None, None) => return Err("No library was chosen.".to_string()),
        };
        setup::keep(&app, &folders, per_game)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A problem report made of what the user asked for (logs, settings, this PC, the table): one zip
/// in `Logs\Reports`, its path; nothing sent.
#[tauri::command]
async fn make_report(app: AppHandle, asked: report::Asked) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || report::make(&app, &asked).map(|p| p.display().to_string())).await.map_err(|e| e.to_string())?
}

/// A report shown in Explorer.
#[tauri::command]
fn show_report(path: String) -> Result<(), String> {
    report::show(std::path::Path::new(&path))
}

/// The wheel the screens drew for a table, from its pictures (a PNG).
#[tauri::command]
fn save_wheel(app: AppHandle, id: String, png: Vec<u8>) -> Result<(), String> {
    table_path(&app, &id)?;
    own_pictures::save_wheel(&id, &png)?;
    library::forget_popper_copies(&app, &id, &["wheel".to_string()]);
    let _ = app.emit("library-changed", ());
    // and put where PinUP Popper shows it, when that's on and it's the wheel used
    popper_media::after(&app, &id, Some("wheel"), false);
    Ok(())
}

/// A table's script for the script editor: the one that plays, its option values as its own script
/// has them, its ROM.
#[tauri::command]
async fn script_open(app: AppHandle, id: String) -> Result<script_editor::Doc, String> {
    let (path, rom) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        (t.path.clone(), t.read.game_name.clone())
    };
    library::vpx_table(&path, "The script editor")?;
    tauri::async_runtime::spawn_blocking(move || script_editor::open(&path, rom)).await.map_err(|e| e.to_string())?
}

/// The option lines of a script as the editor has it.
#[tauri::command]
fn script_options(text: String) -> Vec<::library::script_edit::ScriptOption> {
    script_editor::options(&text)
}

/// The script with option lines changed.
#[tauri::command]
fn script_with_options(text: String, changes: Vec<(String, String)>) -> Result<String, String> {
    script_editor::with_options(&text, &changes)
}

/// The script saved beside the table, which then plays in its own's place; the library read again.
/// A table's backglasses to choose from: the one that plays, B2S Pro's that plays (`n` -1), then
/// those kept beside it, each with its file's name, size and kind (`b2spro` for B2S Pro's own) and
/// the address of a small picture of it (`pictures`' `b/<id>/<n>`, `p` for B2S Pro's playing).
#[tauri::command]
fn backglass_choices(shared: State<'_, Shared>, id: String) -> Result<serde_json::Value, String> {
    let st = shared.0.lock().unwrap();
    let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
    let one = |n: i64, p: &std::path::Path| {
        let bytes = std::fs::metadata(p).map_or(0, |m| m.len());
        let at = if n < 0 { "p".to_string() } else { n.to_string() };
        serde_json::json!({
            "n": n,
            "name": p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            "bytes": bytes,
            "kind": ::library::backglass::kind_of(p).unwrap_or("directb2s"),
            // the file as it is in the address too: the picture at a place changes when another is chosen
            "picture": format!("{}b/{}/{at}?v={}", pictures::base(), t.id, media_facts::address_stamp(p)),
        })
    };
    let playing = t.holds.backglass.iter().map(|p| one(0, p));
    let pro = t.holds.backglass_pro.iter().map(|p| one(-1, p));
    let kept = t.holds.backglasses.iter().enumerate().map(|(i, p)| one(i as i64 + 1, p));
    Ok(serde_json::Value::Array(playing.chain(pro).chain(kept).collect()))
}

/// The backglass that plays for a table: one of those kept beside it (`version`, its place among
/// them), or none (`::library::backglass`); the library read again after.
#[tauri::command]
async fn backglass_play(app: AppHandle, id: String, version: Option<usize>) -> Result<(), String> {
    {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let shared = app.state::<Shared>();
            let st = shared.0.lock().unwrap();
            let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
            match version {
                Some(n) => ::library::backglass::play(&t.path, t.holds.backglasses.get(n).ok_or("That backglass isn't there any more.")?),
                None => ::library::backglass::play_none(&t.path).map(|_| ()),
            }
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    library::start(app);
    Ok(())
}

/// Whether the VPX that plays keeps a backglass's score display's place in the backglass file, so
/// a table page offers Score display… to place it by hand.
#[tauri::command]
fn dmd_placeable() -> bool {
    screens::overlay_by_hand()
}

/// A table's backglass, the one that plays, for placing its score display by hand: its picture, its
/// size, the place in it now, the DMD's shape.
#[tauri::command]
async fn dmd_place_open(app: AppHandle, id: String) -> Result<backglass_dmd::ByHand, String> {
    let (path, rom, _, _) = scores_of(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || backglass_dmd::by_hand(&path, &id, rom.as_deref())).await.map_err(|e| e.to_string())?
}

/// Where the score display fits a table's backglass picture, as the app places it by itself, else as
/// VPX's "Detect position" finds it; None where neither finds a place.
#[tauri::command]
async fn dmd_place_find(app: AppHandle, id: String) -> Result<Option<::library::backglass_dmd::Place>, String> {
    let (path, rom, _, _) = scores_of(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || backglass_dmd::find_for(&path, rom.as_deref())).await.map_err(|e| e.to_string())?
}

/// Whether the VPX that plays has the PinUP add-on that draws the score display where a pack's
/// displays file places it, so a table page's PinUP pack offers Score display….
#[tauri::command]
fn pup_placeable() -> bool {
    screens::pup_places()
}

/// A table's PinUP pack's backglass, drawn at the backglass window's size, for placing the score
/// display over it by hand: its picture, its size, the place in it now, the DMD's shape.
#[tauri::command]
async fn pup_place_open(app: AppHandle, id: String) -> Result<pup_displays::ByHand, String> {
    tauri::async_runtime::spawn_blocking(move || pup_displays::by_hand(&app, &id)).await.map_err(|e| e.to_string())?
}

/// Where the score display fits a table's PinUP pack's backglass: the box the pack names for it,
/// else as VPX's "Detect position" finds a place; None where neither does.
#[tauri::command]
async fn pup_place_find(app: AppHandle, id: String) -> Result<Option<::library::backglass_dmd::Place>, String> {
    tauri::async_runtime::spawn_blocking(move || pup_displays::find_for(&app, &id)).await.map_err(|e| e.to_string())?
}

/// A place for the score display set by hand, written into the table's PinUP pack's displays file
/// (left, top, width and height in the backglass window's pixels).
#[tauri::command]
async fn pup_place_save(app: AppHandle, id: String, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pup_displays::save(&app, &id, x, y, w, h)).await.map_err(|e| e.to_string())?
}

/// The score display taken off a table's PinUP pack's backglass.
#[tauri::command]
async fn pup_place_remove(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || pup_displays::remove(&app, &id)).await.map_err(|e| e.to_string())?
}

/// A place for the score display set by hand, written into the table's backglass file as VPX's menu
/// writes one (left, top, width and height in the picture's own pixels).
#[tauri::command]
async fn dmd_place_save(app: AppHandle, id: String, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
    let (path, _, _, layout) = scores_of(&app, &id)?;
    let place = ::library::backglass_dmd::Place { target: ::library::backglass_dmd::Target::Backglass, x, y, w, h };
    tauri::async_runtime::spawn_blocking(move || backglass_dmd::save_by_hand(&layout, &path, place)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn script_save(app: AppHandle, id: String, text: String, crlf: bool) -> Result<(), String> {
    {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            library::save_script(&mut st, &id, &text, crlf)
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    library::start(app);
    Ok(())
}

/// The script as the editor has it played with no window for a few seconds: its errors.
#[tauri::command]
async fn script_check(app: AppHandle, id: String, text: String, crlf: bool) -> Result<script_editor::Checked, String> {
    let path = table_path(&app, &id)?;
    let layout = app.state::<library::Shared>().0.lock().unwrap().layout.clone();
    let vpx = layout.as_ref().and_then(::library::vpx::find).filter(|v| v.has_addons()).ok_or("Scripts are checked in VPX 10.8.1 or newer, which runs them out of sight; none was found for this library: Settings › Library gets one.")?;
    tauri::async_runtime::spawn_blocking(move || script_editor::check(&vpx, &path, &text, crlf)).await.map_err(|e| e.to_string())?
}

/// The table inspector: a table's parts, each with its outline seen from above, what achievements
/// can count of it and its settings.
#[tauri::command]
async fn inspect_table(app: AppHandle, id: String) -> Result<inspector::Inspected, String> {
    let path = table_path(&app, &id)?;
    library::vpx_table(&path, "The table inspector")?;
    tauri::async_runtime::spawn_blocking(move || inspector::open(&path)).await.map_err(|e| e.to_string())?
}

/// The script beside the table opened in Notepad, made from the one that plays where there's none.
#[tauri::command]
fn script_notepad(app: AppHandle, id: String) -> Result<(), String> {
    script_editor::notepad(&table_path(&app, &id)?)
}

/// The table's own script put back, the one beside it to the Recycle Bin; the library read again.
#[tauri::command]
async fn script_put_back(app: AppHandle, id: String) -> Result<(), String> {
    {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            library::put_back_script(&mut st, &id)
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    library::start(app);
    Ok(())
}

/// A table updated since its script was edited here: its changes carried over, or its new script
/// played as it is. What was done, in words; the library read again.
#[tauri::command]
async fn script_update(app: AppHandle, id: String, carry: bool) -> Result<String, String> {
    let said = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let shared = app.state::<Shared>();
            let mut st = shared.0.lock().unwrap();
            library::resolve_script_update(&mut st, &id, carry)
        })
        .await
        .map_err(|e| e.to_string())??
    };
    library::start(app);
    Ok(said)
}

/// Whether an AltSound pack can be made from a table's ROM here, and if not, why.
#[tauri::command]
async fn altsound_offer(app: AppHandle, id: String) -> Result<altsound_make::Offer, String> {
    let (rom, zip) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        (t.holds.rom_set.clone(), t.holds.rom.clone())
    };
    tauri::async_runtime::spawn_blocking(move || altsound_make::offer(rom.as_deref(), zip.as_deref())).await.map_err(|e| e.to_string())
}

/// An AltSound pack made from a table's ROM in the background, told in the tasks bar, put in
/// VPinMAME's `altsound` folder; the library read again after, for its row.
#[tauri::command]
async fn make_altsound(app: AppHandle, id: String) -> Result<(), String> {
    let (rom, zip, altsound) = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let layout = st.layout.as_ref().ok_or("The library's folders aren't known.")?;
        (t.holds.rom_set.clone().ok_or("Its script names no ROM.")?, t.holds.rom.clone().ok_or("Its ROM isn't there yet.")?, layout.vpinmame.join("altsound"))
    };
    let roms = zip.parent().map(std::path::Path::to_path_buf).ok_or("Its ROM's folder isn't known.")?;
    let name = table_name(&app, &id);
    let task = tasks::waiting(&app, format!("Waiting to make {name}'s AltSound pack"));
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = altsound_make::turn();
        task.start(format!("Making {name}'s AltSound pack"), Vec::new());
        altsound_make::make(&rom, &roms, &altsound, &|p| match p {
            altsound_make::Progress::Starting => task.step(0, Some(format!("{name}'s AltSound pack: starting its machine"))),
            altsound_make::Progress::Recording(done, of) => task.count(done, of, format!("{name}'s AltSound pack: sound {done} of {of}")),
            altsound_make::Progress::Checking => task.step(0, Some(format!("{name}'s AltSound pack: checking its sounds"))),
            altsound_make::Progress::Writing => task.step(0, Some(format!("{name}'s AltSound pack: writing it"))),
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    library::start(app);
    Ok(())
}

/// The page of a pack's sounds that rom2altsound writes beside them, in the user's browser.
#[tauri::command]
fn altsound_listen(app: AppHandle, id: String) -> Result<(), String> {
    let pack = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        st.tables.iter().find(|t| t.id == id).and_then(|t| t.holds.altsound.clone()).ok_or("This table has no AltSound pack.")?
    };
    shell::open_page(&pack.join("index.html"))
}

/// A table's name for the background tasks: its file's.
fn table_name(app: &AppHandle, id: &str) -> String {
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    st.tables.iter().find(|t| t.id == id).map(|t| t.stem.clone()).unwrap_or_default()
}

fn table_path(app: &AppHandle, id: &str) -> Result<std::path::PathBuf, String> {
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    st.tables.iter().find(|t| t.id == id).map(|t| t.path.clone()).ok_or_else(|| "That table isn't in the library any more.".to_string())
}

/// The Controls page: the player's input test while it shows.
#[tauri::command]
async fn controls_start(app: AppHandle) -> Result<(), String> {
    controls::start(&app)
}

#[tauri::command]
fn controls_stop(app: AppHandle) {
    controls::stop(&app);
}

#[tauri::command]
async fn save_controls(mappings: std::collections::BTreeMap<String, String>, defaults: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    controls::save(&mappings, &defaults)
}

/// The Sound page: the sound outputs, and what plays where.
#[tauri::command]
async fn sound_view() -> Result<sound::SoundView, String> {
    sound::load()
}

#[tauri::command]
async fn save_sound(settings: sound::SoundSettings) -> Result<(), String> {
    sound::save(&settings)
}

/// A tone on each speaker of a sound output in turn (None: Windows' default), each speaker told to
/// the page as it plays (`sound-test`).
#[tauri::command]
async fn sound_test(app: AppHandle, output: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sound::test(output.as_deref(), &|v| {
        let _ = app.emit("sound-test", v);
    }))
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_screens(app: AppHandle, settings: screens::ScreenSettings, table: Option<String>) -> Result<(), String> {
    match table {
        Some(id) => screens::save_for_table(&table_path(&app, &id)?, &settings),
        None => {
            screens::save(&settings)?;
            // the backglasses' score displays placed or taken out as the page now asks
            backglass_dmd::start(&app);
            // B2S Server's own screen file the same, where B2S Server shows the backglasses
            let tables = app.state::<Shared>().0.lock().unwrap().layout.as_ref().map(|l| l.tables.clone());
            b2s_screen::after_save(tables.as_deref())?;
            Ok(())
        }
    }
}

/// VPX's settings file shown in Explorer, where its settings and its add-ons' are kept (before a
/// newer VPX's first start, the one it brings in); the app's own where VPX hasn't one yet.
#[tauri::command]
fn show_settings_file() -> Result<(), String> {
    let vpx = vpi_settings::vpx_settings_path().filter(|p| p.is_file()).or_else(vpi_settings::vpx_settings_source);
    shell::show(&vpx.or_else(vpi_settings::settings_path).ok_or("no APPDATA folder")?)
}

/// Each screen's number and name shown on it. Windows are made from an async command, as Tauri
/// asks on Windows.
#[tauri::command]
async fn identify_screens(app: AppHandle, jobs: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    screens::identify(&app, &jobs)
}

#[tauri::command]
async fn arrange_windows(app: AppHandle, windows: Vec<screens::WindowPlace>, keep: std::collections::BTreeMap<String, f64>) -> Result<(), String> {
    screens::arrange(&app, &windows, &keep)
}

#[tauri::command]
async fn arranged_windows(app: AppHandle, windows: Vec<screens::WindowPlace>) -> Result<Vec<screens::WindowPlace>, String> {
    screens::arranged(&app, &windows)
}

#[tauri::command]
async fn cancel_arranging(app: AppHandle) {
    screens::finish_arranging(&app);
}

/// A drop sorted out for the drop window: its downloads, each file's place. Off the window's
/// thread: reading a table out of an archive takes a moment.
#[tauri::command]
async fn inspect_drop(app: AppHandle, paths: Vec<String>, table_id: Option<String>, join: bool) -> Result<serde_json::Value, String> {
    let paths = paths.into_iter().map(std::path::PathBuf::from).collect();
    tauri::async_runtime::spawn_blocking(move || drop::inspect(&app, paths, table_id, join)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn choose_drop_table(app: AppHandle, index: usize, table_id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || drop::choose_table(&app, index, table_id)).await.map_err(|e| e.to_string())?
}

/// One download taken out of the drop window before Add; the file itself left where it is.
#[tauri::command]
async fn remove_from_drop(app: AppHandle, index: usize) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || drop::take_out(&app, index)).await.map_err(|e| e.to_string())?
}

/// A download locked with a password opened with the one typed in the drop window.
#[tauri::command]
async fn unlock_drop(app: AppHandle, index: usize, password: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || drop::unlock(&app, index, password)).await.map_err(|e| e.to_string())?
}

/// One of the page's own errors, written to the app's log, where a problem's cause is looked for.
#[tauri::command]
fn page_problem(text: String) {
    eprintln!("the page: {}", text.chars().take(4000).collect::<String>());
}

#[tauri::command]
async fn add_drop(app: AppHandle, choices: Vec<drop::Choice>, already: ::library::install::Already, test: bool) -> Result<Vec<drop::Result_>, String> {
    let _task = tasks::begin(&app, "Adding files", 0);
    tauri::async_runtime::spawn_blocking(move || drop::add(&app, choices, already, test)).await.map_err(|e| e.to_string())?
}

/// "Test it" on a table's page: the table run with no window, as the compatibility dashboard runs
/// it, its findings kept.
#[tauri::command]
async fn test_table(app: AppHandle, id: String) -> Result<library::Tested, String> {
    let _task = tasks::begin(&app, format!("Testing {}", table_name(&app, &id)), 0);
    tauri::async_runtime::spawn_blocking(move || library::test_table(&app, &id)).await.map_err(|e| e.to_string())?
}

/// The background tasks running now.
#[tauri::command]
fn tasks_now(app: AppHandle) -> Vec<tasks::Task> {
    tasks::now(&app)
}

/// PinUP packs named so the player won't find them renamed to what their tables' scripts hand
/// PinUP (a table page's Fix, Needs attention's Rename all), then the library read again. How many.
#[tauri::command]
async fn rename_packs(app: AppHandle, ids: Vec<String>) -> Result<usize, String> {
    let wanted: Vec<(std::path::PathBuf, String)> = {
        let shared = app.state::<Shared>();
        let st = shared.0.lock().unwrap();
        st.tables.iter().filter(|t| ids.contains(&t.id)).filter_map(|t| Some((t.holds.pup_misnamed.clone()?, t.read.pup_names.first()?.clone()))).collect()
    };
    let app_for_renames = app.clone();
    let renamed = tauri::async_runtime::spawn_blocking(move || -> Result<usize, String> {
        let mut done = 0;
        let mut problems = Vec::new();
        for (from, name) in &wanted {
            // two tables may want the same pack: the first one's name wins
            if !from.exists() {
                continue;
            }
            match ::library::install::rename_pack(from, name) {
                Ok(now) => {
                    done += 1;
                    let before = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    pup_packs::kept_rename(&app_for_renames, from, &now, &before);
                }
                Err(e) => problems.push(e),
            }
        }
        if done == 0 && !problems.is_empty() { Err(problems.join("; ")) } else { Ok(done) }
    })
    .await
    .map_err(|e| e.to_string())??;
    library::start(app.clone());
    Ok(renamed)
}

#[tauri::command]
fn forget_drop(app: AppHandle) {
    drop::forget(&app);
}

/// In the test mode, the page the screens are to show; None otherwise.
#[tauri::command]
fn test_mode(shot: State<'_, Option<Shot>>) -> Option<Shot> {
    shot.inner().clone()
}

/// The screens' word that everything on the page has loaded: in the test mode, its picture taken.
#[tauri::command]
fn settled(app: AppHandle, shot: State<'_, Option<Shot>>) -> Result<(), String> {
    match shot.inner() {
        Some(s) => shot::take(&app, s),
        None => Ok(()),
    }
}

fn main() {
    // the start's moment, for the log's start-up times
    started();
    let shot = shot::from_args();
    // the app's own log, beside the player's; not for the test mode's runs, which would push the
    // user's last log aside
    if shot.is_none() {
        report::log_to_file();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Shared::default())
        .manage(shot.clone())
        .manage(screens::Arranging::default())
        .manage(cabinet::Before::default())
        .manage(cabinet::Showing::default())
        .manage(controls::Testing::default())
        .manage(table_settings::Asked::default())
        .manage(drop::Dropped::default())
        .manage(pause_menu::PauseLink::default())
        .manage(tasks::Tasks::default())
        .register_asynchronous_uri_scheme_protocol("pic", pictures::handle)
        .invoke_handler(tauri::generate_handler![
            page_problem,
            page_moment,
            future_pinball::fp_state,
            future_pinball::fp_set_folder,
            future_pinball::bam_settings,
            future_pinball::bam_set,
            pinball_fx::fx_state,
            pinball_fx::fx_on_vps,
            pinball_fx::fx_add,
            pinball_fx::fx_set_mode,
            pinball_fx::fx_remove,
            future_pinball::fp_set_no_optimizations,
            future_pinball::fp_set_dmd,
            spike2::spike2_state,
            spike2::spike2_open,
            spike2::spike2_through,
            vpmu::vpmu_state,
            vpmu::vpmu_latest,
            vpmu::vpmu_get,
            vpmu::vpmu_build,
            vpmu::vpmu_open,
            spike2::spike2_prepare,
            spike2::spike2_card_tables,
            spike2::spike2_set_screen,
            record_media,
            vr::vr_state,
            vr::vr_set_program,
            vr::vr_check,
            library,
            vps_files,
            vps_game,
            vps_browser,
            set_favourite,
            set_rating,
            ratings_to_fronts,
            set_hidden,
            pup_packs,
            pup_pack,
            pup_use_layout,
            pup_fit_plan,
            pup_fit_apply,
            pup_pack_remove,
            pup_pack_show,
            pup_pack_rename,
            pup_pack_undo_rename,
            try_layout,
            table_pup,
            set_table_pup,
            cabinet_open,
            cabinet_close,
            is_fullscreen,
            quit,
            cabinet_show,
            cabinet_showing,
            cabinet_screens,
            starts_with_windows,
            set_start_with_windows,
            shut_down,
            set_details,
            choose_vps,
            delete_media,
            unhide_media,
            choose_media,
            overwrite_vps,
            put_names_back,
            remove_plan,
            remove,
            popper_media_all,
            popper_media_plan,
            save_reach_outside,
            make_report,
            show_report,
            setup_offer,
            this_pc_location,
            update_check,
            report_can_send,
            send_report,
            reports_list,
            reports_check,
            report_reply,
            report_read,
            notices_new,
            update_install,
            setup_keep,
            setup_look,
            pick_folder,
            turn_media,
            altsound_offer,
            make_altsound,
            altsound_listen,
            script_open,
            script_options,
            script_with_options,
            script_save,
            backglass_play,
            backglass_choices,
            dmd_placeable,
            dmd_place_open,
            dmd_place_find,
            dmd_place_save,
            pup_placeable,
            pup_place_open,
            pup_place_find,
            pup_place_save,
            pup_place_remove,
            physics::physics_view,
            roms_page::rom_list,
            roms_page::rom_names,
            high_scores_all,
            achievements::achievements_for,
            addons::addons,
            addons::addon_set,
            vpx_setup::vpx_status,
            vpx_setup::vpx_set_folder,
            vpx_setup::vpx_get,
            vpx_setup::vpx_put_back,
            vpx_setup::vpx_settings_to_bring,
            vpx_setup::vpx_bring_settings,
            vpx_setup::vpx_play_with,
            set_play_with,
            newer_vpx::newer_vpx_answer,
            builds::build_main,
            builds::build_vr,
            versions::versions_list,
            versions::version_play,
            versions::version_remove,
            builds::build_apart,
            builds::build_add,
            builds::build_duplicate,
            builds::builds_keep_both,
            alt_pictures::alt_pictures_copy,
            pause_menu::pause_menu_state,
            pause_menu::pause_menu_do,
            pause_menu::pause_menu_guide,
            pause_menu::pause_menu_guide_show,
            web_view::web_show,
            web_view::web_place,
            web_view::web_hide,
            web_view::web_go,
            web_view::web_outside,
            web_view::web_sign_out,
            web_view::inbox_list,
            web_view::inbox_remove,
            web_view::inbox_cancel,
            web_view::inbox_show,
            pause_menu::pause_menu_guide_scroll,
            pause_menu::pause_menu_guide_hide,
            pause_menu::pause_menu_guide_browse,
            own_screens::own_screens,
            own_screens::own_screens_use_mine,
            own_screens::own_screens_keep,
            game_notes::supersampling_off,
            game_notes::vr_off,
            game_notes::use_direct3d11,
            achievements::play_mode,
            achievements::achievements_all,
            achievements::achievements_add,
            achievements::achievements_remove,
            achievements::achievements_drop,
            achievements_editor::ach_edit_open,
            achievements_editor::ach_edit_picture,
            achievements_editor::ach_edit_save,
            achievements_editor::ach_edit_try,
            achievements_editor::ach_edit_tried,
            achievements_editor::ach_edit_show,
            achievements_editor::ach_edit_draft_save,
            achievements_editor::ach_edit_draft_drop,
            achievements_editor::ach_edit_sound,
            roms_page::rom_files,
            roms_page::rom_show,
            roms_page::rom_fix,
            layout_switch::layout_state,
            layout_switch::layout_plan,
            layout_switch::layout_switch,
            layout_switch::layout_put_back,
            colouring::colour_record,
            colouring::colour_by_itself,
            colouring::colour_by_itself_now,
            colouring::colour_recordings,
            colouring::colour_show,
            colouring::colour_use,
            colouring::colour_unpack,
            colouring::colour_recordings_all,
            colouring::colour_for_colorizingdmd,
            colouring::colour_programs,
            colouring::colour_program_install,
            colouring::colour_program_open,
            physics::physics_save,
            physics::physics_back,
            physics::physics_preset_save,
            physics::physics_preset_import,
            script_check,
            script_notepad,
            inspect_table,
            script_put_back,
            script_update,
            dof_found,
            import_dof,
            set_fullscreen,
            screens_now,
            popper_media_put,
            folders,
            show_folder,
            ini_values,
            save_ini_values,
            all_settings,
            save_any_settings,
            set_vps,
            vps_names,
            save_playlists,
            screenshots,
            screen_presets,
            save_screen_preset,
            screen_preset,
            change_screen_preset,
            rom_choices,
            rom_effects,
            change_rom,
            tasks_now,
            tasks::task_stop,
            mediadb_get,
            sound_test,
            dmd_panels::dmd_panels,
            downloads_watch::downloads_set_aside,
            tasks::task_begin,
            tasks::task_count,
            tasks::task_end,
            rename_packs,
            save_wheel,
            prefs,
            set_prefs,
            front_ends,
            play,
            open_link,
            open_optional_features,
            classic_vpinmame::vpinmame_setup,
            show_file,
            show_player_log,
            screens_view,
            save_screens,
            sound_view,
            controls_start,
            table_settings,
            save_table_settings,
            controls_stop,
            save_controls,
            save_sound,
            show_settings_file,
            identify_screens,
            arrange_windows,
            arranged_windows,
            cancel_arranging,
            inspect_drop,
            choose_drop_table,
            remove_from_drop,
            unlock_drop,
            add_drop,
            forget_drop,
            test_table,
            high_scores,
            rom_check,
            make_pictures,
            own_picture,
            set_unsaved,
            test_mode,
            settled
        ])
        // the helper windows go with the app's own
        .on_window_event(|window, event| {
            // closed with an achievement pack's changes not saved: asked first, on the page
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
                && UNSAVED.load(std::sync::atomic::Ordering::Acquire)
            {
                api.prevent_close();
                let _ = window.emit("close-asked", ());
            }
            // where the user leaves it, followed for the next start
            if window.label() == "main" {
                placement::follow(window, event);
            }
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                placement::keep();
                // the Controls page's input test with it
                controls::stop(window.app_handle());
                window.app_handle().exit(0);
            }
        })
        .setup(move |app| {
            let mut window = WebviewWindowBuilder::new(app, main_window::LABEL, WebviewUrl::App("index.html".into()))
                .title("Visual Pinball Infinite")
                .min_inner_size(1024.0, 640.0)
                .background_color(Color(13, 16, 22, 255));
            window = match &shot {
                // off every screen, out of the taskbar and the user's way
                Some(s) => {
                    placement::off();
                    window.inner_size(s.size.0, s.size.1).position(-30000.0, -30000.0).focused(false).skip_taskbar(true)
                }
                // made out of sight, then put where it was left, full screen when it was left so
                None => window.inner_size(1600.0, 1000.0).center().visible(false),
            };
            let made = window.build()?;
            if shot.is_none() {
                placement::put_back(&made);
                if library::starts_fullscreen() {
                    let _ = made.set_fullscreen(true);
                }
                let _ = made.show();
            }
            // a PinUP pack's own files put back, where a layout tried was in its place when the app
            // last stopped
            if let Err(e) = pup_packs::put_back() {
                eprintln!("{e}");
            }
            // and a table's script, where one was being checked
            if let Err(e) = script_editor::put_back_checked() {
                eprintln!("{e}");
            }
            // and what a game played hardcore set aside
            if let Err(e) = hardcore::put_back() {
                eprintln!("{e}");
            }
            // and VPX 10.8.0's shared scripts, where they were lent for a game, a machine's volume
            // lowered for one, VPinMAME's folders written for one, Meta's made-up frames turned off
            // for one, and Future Pinball's screens set for one
            scripts_1080::take_back();
            machines::put_volume_back();
            vpm_folders::put_back();
            std::thread::spawn(vr::asw_back_at_start);
            future_pinball::put_screens_back();
            future_pinball::put_scaling_back();
            // the passing copies of archives inside downloads a drop window showed when the app ended
            ::library::drop::clear_passing();
            // the passwords that opened locked downloads, tried on the next ones
            archive_passwords::load();
            library::start(app.handle().clone());
            // the player's Downloads folder looked at for what tables need, offered under "to import"
            if shot.is_none() {
                downloads_watch::start(app.handle().clone());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app's window");
}
