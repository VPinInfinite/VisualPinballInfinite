//! The cabinet's toys' configuration, where VPX 10.8.1's own DOF add-on reads it: a set of the DOF
//! Config Tool's files — `directoutputconfig*.ini`, one per output board, or DOF's own global
//! configuration — in the `directoutputconfig` folder of VPX's settings folder (libdof's base path
//! is VPX's preferences folder, `DOFPlugin.cpp`). A set kept where our own player read it (our
//! settings folder) or where VPX 10.8.0's settings were is found to offer bringing it over, as is
//! DOF's own folder where DOF itself is installed (the classic DOF, run by B2S Server, reads that
//! one); and a set brought in, from the Config Tool's download (its zip) or the folder of a set
//! (DOF's own, or its `Config` folder), is copied into VPX's, a file it replaces going to the
//! Recycle Bin.

use std::io::Read;
use std::path::{Path, PathBuf};

/// Where the configuration is found.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The folder it's in.
    pub folder: String,
    /// Whose folder that is: `VPX` (VPX 10.8.1's, which its DOF add-on reads), `ours` (where our
    /// own player read it) or `VPX 10.8.0`.
    pub whose: &'static str,
    /// The configuration's files in it.
    pub files: usize,
}

/// What's known of the configuration.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Where {
    /// Where it's found: VPX's own folder first; else one VPX doesn't read, to bring over.
    pub found: Option<Found>,
    /// DOF's own configuration folder, where DOF itself is installed, when it holds a set: to
    /// bring in.
    pub dof_own: Option<String>,
}

/// Where the configuration is, and DOF's own.
pub fn look() -> Where {
    Where { found: found(), dof_own: dof_own().map(|p| p.display().to_string()) }
}

/// The folder VPX 10.8.1's DOF add-on reads the configuration from.
fn vpx_dir() -> Option<PathBuf> {
    Some(vpi_settings::vpx_prefs_folder()?.join("directoutputconfig"))
}

/// DOF's own configuration folder at the places DOF is installed (`C:\DirectOutput`, or beside
/// VPX in `C:\vPinball`), when it holds a set.
fn dof_own() -> Option<PathBuf> {
    [r"C:\DirectOutput\Config", r"C:\vPinball\DirectOutput\Config"].into_iter().map(PathBuf::from).find(|d| holds_set(d))
}

fn appdata() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

/// The Config Tool's file for an output board.
fn is_board_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("directoutputconfig") && n.ends_with(".ini")
}

/// A file of a set: the Config Tool's, or DOF's own beside them (its global configuration, the
/// cabinet's, the table mappings, an LED matrix's shapes and their picture).
fn is_config(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    is_board_file(&n) || n.ends_with(".xml") || n == "directoutputshapes.png"
}

/// Whether `dir` holds a set, as libdof finds one: DOF's global configuration, or a board's file.
fn holds_set(dir: &Path) -> bool {
    dir.join("GlobalConfig_B2SServer.xml").is_file() || std::fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|e| is_board_file(&e.file_name().to_string_lossy())))
}

/// Whether `dir` holds a board's file or LedControl's, as libdof lists them
/// (`GlobalConfig::GetIniFilesDictionary`: `directoutputconfig*.ini`, `ledcontrol*.ini`).
fn holds_boards(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            (n.starts_with("directoutputconfig") || n.starts_with("ledcontrol")) && n.ends_with(".ini") && e.file_type().is_ok_and(|t| !t.is_dir())
        })
    })
}

/// Whether VPX's DOF add-on finds a configuration of toys, wherever libdof looks for one (VPX's
/// `DOFPlugin.cpp`, libdof's `DOF::Init`, `GetGlobalConfigPath` and
/// `GlobalConfig::GetIniFilesDictionary`): DOF's global configuration in the `directoutputconfig`
/// folder of the folder the add-on's own setting names (`[Plugin.DOF]` `DOFPath`), else of VPX's
/// settings folder (`prefs`) — and in VPX from build 7339, whose libdof looks where DOF's own
/// installer puts it, in that folder's `Config` or in the folder itself — or in `directoutputconfig`
/// of the folder VPX runs in — the table's own, as VPX makes it the working folder of a game; else a
/// board's file or LedControl's in that first `directoutputconfig` folder, beside the table, or in
/// the folder VPX runs in. VPX's own folder (`vpx_folder`), where VPX starts, counted the same. Without
/// one it has no toy to fire.
pub fn vpx_finds_one(main: &[(String, String, String)], prefs: Option<PathBuf>, table: &Path, vpx_folder: Option<&Path>, version: [u16; 4]) -> bool {
    let own = vpi_settings::get(main, "Plugin.DOF", "DOFPath").map(vpi_settings::vpx_trim).filter(|p| !p.trim().is_empty()).map(PathBuf::from);
    let Some(base) = own.or(prefs) else {
        // nowhere to look: left as it is
        return true;
    };
    let config = base.join("directoutputconfig");
    let runs_in: Vec<&Path> = table.parent().into_iter().chain(vpx_folder).collect();
    let global = |dir: &Path| dir.join("GlobalConfig_B2SServer.xml").is_file();
    let installed = version >= LOOKS_WHERE_DOF_INSTALLS_FROM && (global(&base.join("Config")) || global(&base));
    global(&config) || installed || runs_in.iter().any(|dir| global(&dir.join("directoutputconfig"))) || holds_boards(&config) || runs_in.iter().any(|dir| holds_boards(dir))
}

/// The first VPX whose libdof also looks for DOF's global configuration in the add-on's folder's
/// `Config` and in the folder itself, as DOF's own installer lays it out (libdof's `c4db107af`).
const LOOKS_WHERE_DOF_INSTALLS_FROM: [u16; 4] = [10, 9, 0, 7339];

/// Where the configuration is: VPX 10.8.1's folder, which its DOF add-on reads; else where our own
/// player read it, else VPX 10.8.0's, to bring over; none when none holds a set.
pub fn found() -> Option<Found> {
    let appdata = appdata()?;
    let places = [(vpx_dir(), "VPX"), (Some(appdata.join("Visual Pinball Infinite").join("directoutputconfig")), "ours"), (Some(appdata.join("VPinballX").join("directoutputconfig")), "VPX 10.8.0")];
    places.into_iter().find_map(|(dir, whose)| {
        let dir = dir?;
        holds_set(&dir).then(|| Found {
            files: std::fs::read_dir(&dir).map(|e| e.flatten().filter(|e| is_config(&e.file_name().to_string_lossy())).count()).unwrap_or(0),
            folder: dir.display().to_string(),
            whose,
        })
    })
}

/// A set brought in from `picked` — the Config Tool's download (a zip), or a file of a set, its
/// whole folder then (DOF's own folder holds its set in `Config`) — and copied into VPX's folder,
/// which its DOF add-on reads. Returns how many files came in.
pub fn import(picked: &Path) -> Result<usize, String> {
    let ours = vpx_dir().ok_or("No APPDATA folder.")?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if picked.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", picked.display());
        let mut zip = zip::ZipArchive::new(std::fs::File::open(picked).map_err(|e| fail(&e))?).map_err(|e| fail(&e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| fail(&e))?;
            let name = ::library::archive::zip_name(&entry).rsplit('/').next().unwrap_or_default().to_string();
            if entry.is_dir() || !is_config(&name) {
                continue;
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| fail(&e))?;
            files.push((name, bytes));
        }
    } else {
        let folder = if picked.is_dir() { picked.to_path_buf() } else { picked.parent().ok_or("That file has no folder.")?.to_path_buf() };
        let folder = [folder.join("Config"), folder.join("directoutputconfig")].into_iter().find(|d| holds_set(d)).unwrap_or(folder);
        for entry in std::fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && is_config(&name) {
                files.push((name.clone(), std::fs::read(entry.path()).map_err(|e| format!("{name}: {e}"))?));
            }
        }
    }
    if !files.iter().any(|(n, _)| is_board_file(n) || n.eq_ignore_ascii_case("GlobalConfig_B2SServer.xml")) {
        return Err("There's no DOF configuration in it: the DOF Config Tool's download holds a file for each output board (directoutputconfig30.ini and the like).".into());
    }
    // VPX's preferences folder made as its first start makes it, where it isn't there yet
    vpi_settings::vpx_prefs_ready()?;
    std::fs::create_dir_all(&ours).map_err(|e| format!("{}: {e}", ours.display()))?;
    for (name, bytes) in &files {
        let to = ours.join(name);
        if to.is_file() {
            if std::fs::read(&to).is_ok_and(|old| &old == bytes) {
                continue;
            }
            ::library::install::to_recycle_bin(&to)?;
        }
        std::fs::write(&to, bytes).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::vpx_finds_one;

    #[test]
    fn a_configuration_found_where_vpxs_dof_add_on_reads_it() {
        let base = std::env::temp_dir().join(format!("vpi-dof-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (prefs, own, tables, vpx) = (base.join("prefs"), base.join("own"), base.join("Tables"), base.join("VPX"));
        for dir in [prefs.join("directoutputconfig"), own.join("directoutputconfig"), tables.clone(), vpx.clone()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let table = tables.join("A Table (Maker 1990).vpx");
        let none: Vec<(String, String, String)> = Vec::new();
        const NEWER: [u16; 4] = [10, 9, 0, 7482];
        let finds = |main: &[(String, String, String)], prefs: Option<std::path::PathBuf>| vpx_finds_one(main, prefs, &table, Some(&vpx), NEWER);
        // an empty folder, and no folder at all: none
        assert!(!finds(&none, Some(prefs.clone())));
        assert!(!finds(&none, Some(base.join("nowhere"))));
        // a board's file, or LedControl's, in VPX's settings folder
        std::fs::write(prefs.join("directoutputconfig").join("directoutputconfig30.ini"), "").unwrap();
        assert!(finds(&none, Some(prefs.clone())));
        std::fs::remove_file(prefs.join("directoutputconfig").join("directoutputconfig30.ini")).unwrap();
        std::fs::write(prefs.join("directoutputconfig").join("LedControl.ini"), "").unwrap();
        assert!(finds(&none, Some(prefs.clone())));
        std::fs::remove_file(prefs.join("directoutputconfig").join("LedControl.ini")).unwrap();
        // the folder its own setting names, in VPX's settings folder's place
        let named = vec![("Plugin.DOF".to_string(), "DOFPath".to_string(), own.display().to_string())];
        assert!(!finds(&named, Some(prefs.clone())));
        // DOF's global configuration where DOF's own installer puts it, in the named folder's Config
        // or in the folder itself: read from build 7339, not before
        std::fs::create_dir_all(own.join("Config")).unwrap();
        std::fs::write(own.join("Config").join("GlobalConfig_B2SServer.xml"), "").unwrap();
        assert!(finds(&named, Some(prefs.clone())));
        assert!(!vpx_finds_one(&named, Some(prefs.clone()), &table, Some(&vpx), [10, 9, 0, 7328]));
        std::fs::remove_file(own.join("Config").join("GlobalConfig_B2SServer.xml")).unwrap();
        std::fs::write(own.join("GlobalConfig_B2SServer.xml"), "").unwrap();
        assert!(finds(&named, Some(prefs.clone())));
        std::fs::remove_file(own.join("GlobalConfig_B2SServer.xml")).unwrap();
        assert!(!finds(&named, Some(prefs.clone())));
        std::fs::write(own.join("directoutputconfig").join("GlobalConfig_B2SServer.xml"), "").unwrap();
        assert!(finds(&named, Some(prefs.clone())));
        // a board's file beside the table, or in VPX's own folder, as libdof reads its working folder
        std::fs::write(tables.join("directoutputconfig30.ini"), "").unwrap();
        assert!(finds(&none, Some(prefs.clone())));
        std::fs::remove_file(tables.join("directoutputconfig30.ini")).unwrap();
        std::fs::write(vpx.join("ledcontrol.ini"), "").unwrap();
        assert!(finds(&none, Some(prefs.clone())));
        std::fs::remove_file(vpx.join("ledcontrol.ini")).unwrap();
        // a folder of that name is no board's file
        std::fs::create_dir_all(tables.join("directoutputconfig")).unwrap();
        assert!(!finds(&none, Some(prefs.clone())));
        // DOF's global configuration in the working folder's directoutputconfig
        std::fs::write(tables.join("directoutputconfig").join("GlobalConfig_B2SServer.xml"), "").unwrap();
        assert!(finds(&none, Some(prefs)));
        // nowhere to look: left as it is
        assert!(vpx_finds_one(&none, None, &table, None, NEWER));
        let _ = std::fs::remove_dir_all(&base);
    }
}
