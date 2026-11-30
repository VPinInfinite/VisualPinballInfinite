//! A table's packs and files kept in several versions, the one that plays chosen on its page
//! (`library::versions`): its PinUP pack, AltSound pack, coloring, POV, settings and physics — the
//! versions listed, one played in place of the other, one sent to the Recycle Bin.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ::library::plan::Layout;
use ::library::versions::{self, Of, Version};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::library::{Shared, Table};

/// Where what plays of kind `of` is for a table, there or not: its own where it has one, else where
/// it would go (the name its script asks PinUP for, its ROM's folders, the file named as the table).
pub fn place(t: &Table, layout: &Layout, of: Of) -> Option<PathBuf> {
    let h = &t.holds;
    match of {
        Of::PupPack => h.pup_pack.clone().or_else(|| t.read.pup_names.first().map(|n| layout.pup_videos.join(n))),
        Of::AltSound => h.altsound.clone().or_else(|| h.rom_set.as_ref().map(|r| layout.vpinmame.join("altsound").join(r))),
        Of::Colour => h.colour.as_ref().map(|c| c.folder.clone()).or_else(|| h.rom_set.as_ref().map(|r| layout.vpinmame.join("altcolor").join(r))),
        Of::Pov => Some(h.pov.clone().unwrap_or_else(|| t.path.with_extension("pov"))),
        Of::Settings => Some(h.settings.clone().unwrap_or_else(|| t.path.with_extension("ini"))),
        // its own, never the folder's `autovpp.vpp`, which every table beside it reads
        Of::Physics => Some(h.physics.clone().filter(|p| !p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("autovpp.vpp"))).unwrap_or_else(|| t.path.with_extension("vpp"))),
    }
}

/// How many versions of each kind are kept for a table beside the one that plays, by kind: only the
/// kinds it has some of.
pub fn kept_of(t: &Table, layout: &Layout) -> BTreeMap<&'static str, usize> {
    Of::ALL
        .into_iter()
        .filter_map(|of| {
            let n = versions::kept_count(&place(t, layout, of)?);
            (n > 0).then_some((of.key(), n))
        })
        .collect()
}

/// A table's versions of one kind, for its page's window.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    /// The name what plays reads it under: the pack's folder, the file's.
    pub name: String,
    pub versions: Vec<Version>,
}

fn lookup(app: &AppHandle, id: &str, kind: &str) -> Result<(PathBuf, Of), String> {
    let of = Of::from_key(kind).ok_or("That kind of file isn't kept in versions.")?;
    let shared = app.state::<Shared>();
    let st = shared.0.lock().unwrap();
    let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
    let layout = st.layout.clone().unwrap_or_else(Layout::reference);
    Ok((place(t, &layout, of).ok_or("There's nowhere it plays from for this table.")?, of))
}

/// The programs that may be holding a version's files, running: VPX, PinUP's, a front end.
fn holders_running() -> Vec<String> {
    let running = ::library::processes::running();
    let names = [("vpinballx", "VPX"), ("pinupmenu", "PinUP Popper"), ("pinupdisplay", "PinUP Popper"), ("pinupplayer", "PinUP Player"), ("pinballx", "PinballX"), ("pinbally", "PinballY")];
    let mut out: Vec<String> = Vec::new();
    for (exe, name) in names {
        if running.iter().any(|r| r.to_lowercase().starts_with(exe)) && !out.iter().any(|o| o == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// A table's versions of a kind (`versions::Of::key`): the one that plays first.
#[tauri::command]
pub async fn versions_list(app: AppHandle, id: String, kind: String) -> Result<Versions, String> {
    let (place, of) = lookup(&app, &id, &kind)?;
    tauri::async_runtime::spawn_blocking(move || Versions { name: place.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), versions: versions::list(&place, of) })
        .await
        .map_err(|e| e.to_string())
}

/// A kept version plays in place of the one playing, which is kept in its place; the library read
/// again after.
#[tauri::command]
pub async fn version_play(app: AppHandle, id: String, kind: String, version: u32) -> Result<(), String> {
    let (place, of) = lookup(&app, &id, &kind)?;
    let running = holders_running();
    if !running.is_empty() {
        return Err(format!("Close {} first: {} the files being switched.", running.join(" and "), if running.len() == 1 { "it may hold" } else { "they may hold" }));
    }
    tauri::async_runtime::spawn_blocking(move || versions::play(&place, of, version)).await.map_err(|e| e.to_string())??;
    crate::library::start(app);
    Ok(())
}

/// A kept version to the Recycle Bin; the library read again after.
#[tauri::command]
pub async fn version_remove(app: AppHandle, id: String, kind: String, version: u32) -> Result<(), String> {
    let (place, _) = lookup(&app, &id, &kind)?;
    tauri::async_runtime::spawn_blocking(move || versions::remove(&place, version, &::library::install::to_recycle_bin)).await.map_err(|e| e.to_string())??;
    crate::library::start(app);
    Ok(())
}
