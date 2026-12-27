//! A table's builds: the table files of one table, which the library can show as one tile with
//! the table files as tabs on its page (Settings › Library). Table files are one table's where VPS
//! matches them to the same machine, surely or by the user's word; one VPS doesn't know stays on
//! its own. The user takes one out ("Not this table", `User::builds_apart`), puts one in by hand
//! ("Add a build", `User::builds_with`), and chooses the one the tile shows and plays whichever was
//! played last (`User::main_builds`), and the one it plays in VR (`User::vr_builds`, else one made
//! for VR alone where the main build is for the screens alone). Two table files that look like one
//! saved twice (a copy's name, the same ROM) are told on their pages, until the user keeps both
//! (`User::twins_kept`).

use tauri::{AppHandle, Emitter, State as TauriState};

use crate::library::{Shared, State, Table, User, key};

/// The group of the table file `k` among the library's: the group of the table file it was put
/// with by hand, else its own where it's kept apart, else its machine's on VPS (`game`), else its
/// own.
pub fn group_in(user: &User, k: &str, game: &dyn Fn(&str) -> Option<String>) -> String {
    let mut k = k.to_string();
    // put with another, which may itself be put with another (never round in a ring)
    for _ in 0..8 {
        match user.builds_with.get(&k) {
            Some(to) if *to != k => k = to.clone(),
            _ => break,
        }
    }
    if user.builds_apart.contains(&k) {
        return format!("file:{k}");
    }
    match game(&k) {
        Some(g) => format!("vps:{g}"),
        None => format!("file:{k}"),
    }
}

/// A table's machine on VPS, where it's matched surely (a guess, confirmed by none, groups nothing).
fn sure_game(t: &Table) -> Option<String> {
    // a page made for its game before its table file is no build of anything: its table joins it;
    // nor is one of Pinball FX's tables, which no table file plays
    if t.waiting || t.fx.is_some() {
        return None;
    }
    // a Future Pinball table a build of its own game's Future Pinball tables alone, apart from VPX's
    let fp = if ::library::future_pinball::is_table(&t.path) { ":fp" } else { "" };
    t.on_vps.game.clone().filter(|_| t.on_vps.sure).map(|g| format!("{g}{fp}"))
}

/// The group of the table `t`, as the library holds it.
pub fn group_of(st: &State, t: &Table) -> String {
    let game = |k: &str| st.tables.iter().find(|x| key(&x.path) == k).and_then(sure_game);
    group_in(&st.user, &key(&t.path), &game)
}

/// What a table file is made for, as VPS tags it (its table file's features) or, where VPS doesn't
/// say, its name: a VR edition (VR, no Hybrid; or "VR" a word of its name), a hybrid playing in VR
/// and on the screens alike (Hybrid), or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    VrEdition,
    Hybrid,
    Screens,
}

impl Made {
    /// As the screens name it: `vr`, `hybrid`, `screens`.
    pub fn key(self) -> &'static str {
        match self {
            Made::VrEdition => "vr",
            Made::Hybrid => "hybrid",
            Made::Screens => "screens",
        }
    }
}

pub fn made_for(st: &State, t: &Table) -> Made {
    let features: Vec<String> = st
        .db
        .as_deref()
        .and_then(|db| ::library::installed::of(db, &t.on_vps).1.filter(|_| t.on_vps.sure).map(|f| f.features.iter().map(|x| x.to_lowercase()).collect()))
        .unwrap_or_default();
    // a VR room VPX shows by itself in VR: made for both, whatever else says
    if t.read.vr_by_itself && t.read.vr_room == Some(true) {
        return Made::Hybrid;
    }
    made_by(&features, &t.stem)
}

fn made_by(features: &[String], stem: &str) -> Made {
    let has = |f: &str| features.iter().any(|x| x == f);
    let named_vr = stem.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == "vr");
    if has("hybrid") {
        Made::Hybrid
    } else if has("vr") || named_vr {
        Made::VrEdition
    } else {
        Made::Screens
    }
}

/// The table file to play in VR in the place of the table file `id`, where another plays: the one
/// chosen for its table on its page (`User::vr_builds`), else, where `id` is made for the screens
/// alone, the first by name of its builds made for VR alone — one made for VR, or for VR and the
/// screens, plays itself. A table file picked on its own tab of its table's page (`own_tab`), not
/// the one its tile plays, always plays itself.
pub fn vr_build_for(st: &State, id: &str, own_tab: bool) -> Option<String> {
    if own_tab {
        return None;
    }
    let t = st.tables.iter().find(|t| t.id == id)?;
    let group = group_of(st, t);
    let builds: Vec<&Table> = st.tables.iter().filter(|o| group_of(st, o) == group).collect();
    if let Some(chosen) = st.user.vr_builds.get(&group).and_then(|k| builds.iter().find(|o| key(&o.path) == *k)) {
        return (chosen.id != t.id).then(|| chosen.id.clone());
    }
    if made_for(st, t) != Made::Screens {
        return None;
    }
    let mut editions: Vec<&&Table> = builds.iter().filter(|o| o.id != t.id && made_for(st, o) == Made::VrEdition).collect();
    editions.sort_by_key(|o| o.stem.to_lowercase());
    editions.first().map(|o| o.id.clone())
}

/// A table file's name without a copy's mark: ` (1)`, ` - Copy`, ` - Copy (2)`, ` copy`, `Copy of `,
/// in lower case.
pub fn copy_free(stem: &str) -> String {
    let mut s = stem.trim().to_lowercase();
    loop {
        let before = s.clone();
        if let Some(rest) = s.strip_prefix("copy of ") {
            s = rest.trim().to_string();
        }
        // a small number in brackets at its end (a year in brackets is the name's own)
        if s.ends_with(')')
            && let Some(open) = s.rfind('(')
            && open > 0
            && (1..=3).contains(&(s.len() - open - 2))
            && s[open + 1..s.len() - 1].chars().all(|c| c.is_ascii_digit())
        {
            s = s[..open].trim_end().to_string();
        }
        for mark in [" - copy", " copy"] {
            if let Some(rest) = s.strip_suffix(mark) {
                s = rest.trim_end().to_string();
            }
        }
        if s == before {
            return s;
        }
    }
}

/// Another table file of the library that looks like the table file `t` saved twice — its name
/// the same but for a copy's mark, the same ROM (or none) — unless the user kept both as builds:
/// its ID.
pub fn twin_of<'a>(st: &'a State, t: &Table) -> Option<&'a str> {
    if st.user.twins_kept.contains(&key(&t.path)) {
        return None;
    }
    let me = copy_free(&t.stem);
    st.tables
        .iter()
        .find(|o| o.id != t.id && copy_free(&o.stem) == me && o.holds.rom_set == t.holds.rom_set && !st.user.twins_kept.contains(&key(&o.path)))
        .map(|o| o.id.as_str())
}

fn table_key(st: &State, id: &str) -> Result<String, String> {
    st.tables.iter().find(|t| t.id == id).map(|t| key(&t.path)).ok_or_else(|| "That table isn't in the library any more.".to_string())
}

/// A table file just put in place (`new`, not read into the library yet), another build of the
/// library's table `of` (by ID): the build that table's tile shows and plays from now, as `build_main`
/// makes one, kept for when the library is read again.
pub fn play_from_now(st: &mut State, of: &str, new: &std::path::Path) -> Result<(), String> {
    let t = st.tables.iter().find(|t| t.id == of).ok_or("That table isn't in the library any more.")?;
    let group = group_of(st, t);
    st.user.main_builds.insert(group, key(new));
    st.user.save()
}

/// The table file `id` chosen as its table's main build (`on`), or not any more: the table's tile
/// shows and plays it, whichever was played last.
#[tauri::command]
pub fn build_main(app: AppHandle, shared: TauriState<'_, Shared>, id: String, on: bool) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let (k, group) = (key(&t.path), group_of(&st, t));
        if on {
            st.user.main_builds.insert(group, k);
        } else if st.user.main_builds.get(&group) == Some(&k) {
            st.user.main_builds.remove(&group);
        }
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The table file `id` chosen as the one its table plays in VR (`on`), or none chosen any more:
/// in VR its table plays as `vr_build_for` decides by itself.
#[tauri::command]
pub fn build_vr(app: AppHandle, shared: TauriState<'_, Shared>, id: String, on: bool) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let (k, group) = (key(&t.path), group_of(&st, t));
        if on {
            st.user.vr_builds.insert(group, k);
        } else {
            st.user.vr_builds.remove(&group);
        }
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The table file `id` taken out of its table's builds ("Not this table": a table of its own), or
/// let join them again.
#[tauri::command]
pub fn build_apart(app: AppHandle, shared: TauriState<'_, Shared>, id: String, apart: bool) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let (k, group) = (key(&t.path), group_of(&st, t));
        if apart {
            // put with none by hand any more, nor its table's main build
            st.user.builds_with.remove(&k);
            if st.user.main_builds.get(&group) == Some(&k) {
                st.user.main_builds.remove(&group);
            }
            if st.user.vr_builds.get(&group) == Some(&k) {
                st.user.vr_builds.remove(&group);
            }
            // those put with it by hand stay with its table's other builds: they're put with
            // one of those instead, else left on their own with it
            let others: Vec<String> = st.tables.iter().filter(|x| x.id != id && group_of(&st, x) == group).map(|x| key(&x.path)).collect();
            let joined: Vec<String> = st.user.builds_with.iter().filter(|(_, to)| **to == k).map(|(from, _)| from.clone()).collect();
            for from in joined {
                match others.iter().find(|o| **o != from) {
                    Some(o) => {
                        st.user.builds_with.insert(from, o.clone());
                    }
                    None => {
                        st.user.builds_with.remove(&from);
                    }
                }
            }
            st.user.builds_apart.insert(k);
        } else {
            st.user.builds_apart.remove(&k);
        }
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The table file `id` put with the table file `to`'s builds by hand ("Add a build").
#[tauri::command]
pub fn build_add(app: AppHandle, shared: TauriState<'_, Shared>, id: String, to: String) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let (k, to_key) = (table_key(&st, &id)?, table_key(&st, &to)?);
        if k == to_key {
            return Ok(());
        }
        // one of Pinball FX's tables, which no table file plays, is a build of nothing
        if st.tables.iter().any(|t| (t.id == id || t.id == to) && t.fx.is_some()) {
            return Err("One of Pinball FX's tables can't be a build of another table.".into());
        }
        st.user.builds_apart.remove(&k);
        // not round in a ring: the one it joins put with it is taken off it first
        if st.user.builds_with.get(&to_key) == Some(&k) {
            st.user.builds_with.remove(&to_key);
        }
        st.user.builds_with.insert(k, to_key);
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The files of a table's own beside it that a copy of it takes along, named for it as VPX and B2S
/// find them: its settings, POV, script, physics, backglass and the backglass's screen file.
const OWN_FILES: [&str; 7] = ["ini", "pov", "vbs", "vpp", "directb2s", "res", "nix"];

/// A name for a copy of the table file `stem` in `dir`: `<stem> (copy)`, else `(copy 2)` and on,
/// none of its files there already.
fn copy_name(dir: &std::path::Path, stem: &str) -> String {
    (1..)
        .map(|n| if n == 1 { format!("{stem} (copy)") } else { format!("{stem} (copy {n})") })
        .find(|name| !std::iter::once("vpx").chain(OWN_FILES).any(|ext| dir.join(format!("{name}.{ext}")).exists()))
        .unwrap_or_default()
}

/// The table file `id` copied, with its own files beside it, as another build of its table — to be
/// played with another VPX than the first, say. The copy is named for it with `(copy)`, put with
/// it, and the library read again; its path.
#[tauri::command]
pub async fn build_duplicate(app: AppHandle, id: String) -> Result<String, String> {
    let (path, of, spike2) = {
        let shared = tauri::Manager::state::<Shared>(&app);
        let st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        (t.path.clone(), key(&t.path), t.read.spike2)
    };
    if ::library::future_pinball::is_table(&path) {
        return Err("A Future Pinball table plays in Future Pinball alone: there's nothing to play its copy with.".into());
    }
    if spike2 {
        return Err("SPIKE 2 VPX made this build and pairs it with its card: duplicate the build it was made from.".into());
    }
    let copied = tauri::async_runtime::spawn_blocking(move || -> Result<std::path::PathBuf, String> {
        let dir = path.parent().ok_or("That table file has no folder.")?;
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).ok_or("That table file has no name.")?;
        let name = copy_name(dir, &stem);
        let to = dir.join(format!("{name}.vpx"));
        let mut made = Vec::new();
        for ext in std::iter::once("vpx").chain(OWN_FILES) {
            let from = dir.join(format!("{stem}.{ext}"));
            if !from.is_file() {
                continue;
            }
            let into = dir.join(format!("{name}.{ext}"));
            if let Err(e) = std::fs::copy(&from, &into) {
                // nothing left half made
                for m in &made {
                    let _ = std::fs::remove_file(m);
                }
                return Err(format!("{}: {e}", into.display()));
            }
            made.push(into);
        }
        Ok(to)
    })
    .await
    .map_err(|e| e.to_string())??;
    {
        let shared = tauri::Manager::state::<Shared>(&app);
        let mut st = shared.0.lock().unwrap();
        st.user.builds_with.insert(key(&copied), of);
        st.user.save()?;
    }
    crate::library::start(app);
    Ok(copied.display().to_string())
}

/// The table file `id` and the one that looks like it saved twice kept as builds of their own:
/// neither asked about again.
#[tauri::command]
pub fn builds_keep_both(app: AppHandle, shared: TauriState<'_, Shared>, id: String) -> Result<(), String> {
    {
        let mut st = shared.0.lock().unwrap();
        let t = st.tables.iter().find(|t| t.id == id).ok_or("That table isn't in the library any more.")?;
        let mut keys = vec![key(&t.path)];
        if let Some(twin) = twin_of(&st, t).and_then(|tw| st.tables.iter().find(|x| x.id == tw)) {
            keys.push(key(&twin.path));
        }
        st.user.twins_kept.extend(keys);
        st.user.save()?;
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}

/// The groups' keys of every table, by table key: for the tests, the rules alone.
#[cfg(test)]
fn groups(user: &User, games: &std::collections::BTreeMap<String, Option<String>>) -> std::collections::BTreeMap<String, String> {
    let game = |k: &str| games.get(k).cloned().flatten();
    games.keys().map(|k| (k.clone(), group_in(user, k, &game))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn what_a_table_file_is_made_for() {
        let tags = |t: &[&str]| t.iter().map(|s| s.to_lowercase()).collect::<Vec<_>>();
        // VPS's tags first: a hybrid plays in VR itself, whatever its name
        assert_eq!(made_by(&tags(&["Hybrid", "VR"]), "Apollo 13 (Sega 1995) w VR Room v2.1.4"), Made::Hybrid);
        assert_eq!(made_by(&tags(&["VR"]), "Star Trek LE (Stern 2013) v1.09"), Made::VrEdition);
        // where VPS doesn't say, the word VR in its name
        assert_eq!(made_by(&[], "Aerosmith (Original 2021) 1.02 with VR"), Made::VrEdition);
        assert_eq!(made_by(&[], "WWF Royal Rumble (Data East 1994) 2.0.3 VR"), Made::VrEdition);
        // VR inside another word isn't
        assert_eq!(made_by(&[], "Vrooom (Original 2020)"), Made::Screens);
        assert_eq!(made_by(&tags(&["nFozzy", "FlexDMD"]), "Taxi (Williams 1988)"), Made::Screens);
    }

    #[test]
    fn the_build_a_table_plays_in_vr() {
        use ::library::installed::{Holds, OnVps, Read};
        let table = |file: &str| Table {
            id: file.into(),
            path: std::path::Path::new(r"C:\Pinball\Tables").join(file),
            stem: std::path::Path::new(file).file_stem().unwrap().to_string_lossy().into_owned(),
            read: Read::default(),
            on_vps: OnVps { game: Some("star-trek".into()), table_file: None, found: None, sure: true },
            holds: Holds::default(),
            added: 0,
            other: Vec::new(),
            kept: Default::default(),
            waiting: false,
            fx: None,
        };
        let mut st = State::default();
        st.tables = vec![table("Star Trek LE v7.vpx"), table("Star Trek LE v1.09 VR.vpx"), table("Star Trek LE v1.10 VR.vpx")];
        let main = "Star Trek LE v7.vpx";
        // by itself: the first made for VR alone, by name, in the screens' build's place
        assert_eq!(vr_build_for(&st, main, false).as_deref(), Some("Star Trek LE v1.09 VR.vpx"));
        // a VR edition plays itself, and one opened on its own tab
        assert_eq!(vr_build_for(&st, "Star Trek LE v1.10 VR.vpx", false), None);
        assert_eq!(vr_build_for(&st, main, true), None);
        // the user's choice, whichever the tile plays
        let group = group_of(&st, &st.tables[0]);
        st.user.vr_builds.insert(group.clone(), key(&st.tables[2].path));
        assert_eq!(vr_build_for(&st, main, false).as_deref(), Some("Star Trek LE v1.10 VR.vpx"));
        assert_eq!(vr_build_for(&st, "Star Trek LE v1.09 VR.vpx", false).as_deref(), Some("Star Trek LE v1.10 VR.vpx"));
        // the main build chosen for VR too: it plays itself
        st.user.vr_builds.insert(group, key(&st.tables[0].path));
        assert_eq!(vr_build_for(&st, main, false), None);
        // a table with no VR edition plays itself
        st.user.vr_builds.clear();
        st.tables.truncate(1);
        assert_eq!(vr_build_for(&st, main, false), None);
    }

    #[test]
    fn a_copys_mark_taken_off() {
        assert_eq!(copy_free("Batman (Data East 1991) VPW v1.1 (1)"), "batman (data east 1991) vpw v1.1");
        assert_eq!(copy_free("The Addams Family (Bally 1992) 2.4.41 - Copy"), "the addams family (bally 1992) 2.4.41");
        assert_eq!(copy_free("Copy of Jaws - Copy (2)"), "jaws");
        // a year or a maker in brackets is the name's own
        assert_eq!(copy_free("Twilight Zone (Bally 1993)"), "twilight zone (bally 1993)");
        assert_eq!(copy_free("Time Lord (1993)"), "time lord (1993)");
        assert_eq!(copy_free("Time Lord 4.2"), "time lord 4.2");
    }

    #[test]
    fn table_files_grouped_by_their_machine_and_the_users_word() {
        let games: BTreeMap<String, Option<String>> = [
            ("tz vpw.vpx", Some("tz")),
            ("tz bigus.vpx", Some("tz")),
            ("tz other.vpx", Some("tz")),
            ("time lord 4.2.vpx", Some("tl")),
            ("mine.vpx", None),
            ("mine 2.vpx", None),
        ]
        .into_iter()
        .map(|(k, g)| (k.to_string(), g.map(str::to_string)))
        .collect();
        let mut user = User::default();
        let g = groups(&user, &games);
        assert_eq!(g["tz vpw.vpx"], "vps:tz");
        assert_eq!(g["tz bigus.vpx"], "vps:tz");
        // one VPS doesn't know stays on its own
        assert_eq!(g["mine.vpx"], "file:mine.vpx");
        assert_ne!(g["mine.vpx"], g["mine 2.vpx"]);

        // "Not this table" takes one out; "Add a build" puts one in, a table VPS doesn't know too
        user.builds_apart.insert("tz other.vpx".into());
        user.builds_with.insert("mine.vpx".into(), "time lord 4.2.vpx".into());
        user.builds_with.insert("mine 2.vpx".into(), "mine.vpx".into());
        let g = groups(&user, &games);
        assert_eq!(g["tz other.vpx"], "file:tz other.vpx");
        assert_eq!(g["tz bigus.vpx"], "vps:tz");
        assert_eq!(g["mine.vpx"], "vps:tl");
        assert_eq!(g["mine 2.vpx"], "vps:tl");

        // put with each other in a ring: each settles, nothing loops
        user.builds_with.insert("time lord 4.2.vpx".into(), "mine 2.vpx".into());
        let g = groups(&user, &games);
        assert!(g.values().all(|v| v.starts_with("vps:") || v.starts_with("file:")));
    }
}
