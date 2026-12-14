//! Pinball FX (Zen Studios), played through Steam, the app its front end for the tables a player
//! adds: Steam's libraries, from its own list of them (`steamapps\libraryfolders.vdf`); Pinball FX's
//! install there, from Steam's record of it (`appmanifest_2328760.acf`, its `installdir` under
//! `steamapps\common`); a table's number, from VPS's file for it (`Table 75`, its `gameFileName`, or
//! `Table_167` in its words); and the command a table is started with, Zen's own (`-Table <number>
//! -GameMode <mode>`) handed to the game by Steam (`steam.exe -applaunch 2328760 …`), as front ends
//! start it, so the player plays signed in. Its game ends with its program
//! (`PinballFX-Win64-Shipping.exe`), which Steam's own returns before. Which tables a player owns
//! isn't kept on the PC: Steam's download holds every table, and one not owned doesn't start. Ours.

use std::path::{Path, PathBuf};

/// Pinball FX's app on Steam.
pub const APP_ID: &str = "2328760";

/// VPS's word for Pinball FX's table files (`tableFormat`).
pub const FORMAT: &str = "FX";

/// The program a game of Pinball FX runs in, started by its own (`PinballFX.exe`): its end is the
/// game's.
pub const GAME_PROGRAM: &str = "PinballFX-Win64-Shipping.exe";

/// The game modes Zen's command line takes (`-GameMode`; its Arcade can't be started so); a table
/// without the one asked for starts in its own.
pub const MODES: [&str; 10] = [
    "Classic",
    "Pro",
    "Practice",
    "Hotseat_2",
    "Hotseat_3",
    "Hotseat_4",
    "Challenge_BallLimited",
    "Challenge_TimeLimited",
    "Challenge_DistanceLimited",
    "Challenge_FlipLimited",
];

/// Pinball FX installed through Steam.
#[derive(Clone, Debug, PartialEq)]
pub struct Install {
    /// Steam's own program, which starts the game.
    pub steam: PathBuf,
    /// The game's folder, under one of Steam's libraries.
    pub folder: PathBuf,
}

/// Pinball FX where Steam (`steam`, its own program) has it installed: its install record in one of
/// Steam's libraries. None where Steam or the game isn't there.
pub fn install_with(steam: &Path) -> Option<Install> {
    let steam_folder = steam.parent()?;
    let list = std::fs::read_to_string(steam_folder.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut libraries = library_folders(&list);
    if !libraries.iter().any(|l| same_folder(l, steam_folder)) {
        libraries.insert(0, steam_folder.to_path_buf());
    }
    libraries.into_iter().find_map(|library| {
        let record = std::fs::read_to_string(library.join("steamapps").join(format!("appmanifest_{APP_ID}.acf"))).ok()?;
        let folder = library.join("steamapps").join("common").join(acf_value(&record, "installdir")?);
        folder.join("PinballFX.exe").is_file().then(|| Install { steam: steam.to_path_buf(), folder })
    })
}

/// Where the pictures, videos and sounds of Pinball FX's tables are kept, the only files the library
/// keeps for them: laid out as PinUP Popper lays out a system's (`<folder>\Wheel\<name>.png`), in
/// the folder Popper's own list names for Pinball FX where it's there, else in
/// `POPMedia\Pinball FX` beside the library's PinUP packs, made as the first goes in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaHome {
    pub folder: PathBuf,
    /// Whether that's PinUP Popper's own folder, the one its list names: Popper shows what's there.
    pub popper: bool,
    /// PinUP Popper's own names for its Pinball FX games, by their tables' numbers: the names it
    /// looks for their media under.
    pub popper_names: std::collections::HashMap<u32, String>,
}

impl MediaHome {
    pub fn of(layout: &crate::plan::Layout) -> Option<MediaHome> {
        let (popper, popper_names) = crate::popper::database(layout).map(|db| crate::popper::pinball_fx(&db)).unwrap_or_default();
        let theirs = popper.filter(|d| d.is_dir());
        let popper = theirs.is_some();
        let folder = theirs.or_else(|| Some(layout.pup_videos.parent()?.join("POPMedia").join("Pinball FX")))?;
        Some(MediaHome { folder, popper, popper_names })
    }

    /// The name a table's files go under: Popper's own for it, else `name`, the table's in the
    /// library, without what Windows won't have in a file's name.
    pub fn name_for(&self, number: u32, name: &str) -> String {
        self.popper_names.get(&number).cloned().unwrap_or_else(|| crate::rename::vps_name(name, None, None))
    }
}

/// Whether two folders are the same, as Windows compares their names.
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

/// The libraries Steam's list of them names (`libraryfolders.vdf`, Valve's text format: each
/// library's `"path"`, its backslashes doubled).
pub fn library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut parts = quoted(line);
            (parts.next()?.eq_ignore_ascii_case("path")).then(|| parts.next()).flatten()
        })
        .map(|p| PathBuf::from(p.replace("\\\\", "\\")))
        .collect()
}

/// A value of Steam's install record for an app (`.acf`, the same text format), by its key.
pub fn acf_value(acf: &str, key: &str) -> Option<String> {
    acf.lines().find_map(|line| {
        let mut parts = quoted(line);
        (parts.next()?.eq_ignore_ascii_case(key)).then(|| parts.next().map(|v| v.replace("\\\\", "\\"))).flatten()
    })
}

/// The quoted words of a line of Valve's text format, in order.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

/// A Pinball FX table's number, as VPS names its file (`Table 75`, its `gameFileName`) or writes it
/// in its words (`Table_167`): the number after "table".
pub fn number_of(text: &str) -> Option<u32> {
    let lower = text.to_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("table") {
        let rest = &lower[from + at + 5..];
        let rest = rest.trim_start_matches([' ', '_', '-', '#']);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = digits.parse::<u32>()
            && n > 0
        {
            return Some(n);
        }
        from += at + 5;
    }
    None
}

/// A Pinball FX table file's number on VPS: its game file's name (`Table 75`), else its words or
/// its edition (`Table_167`).
pub fn number_in(file: &crate::vps::TableFile) -> Option<u32> {
    [&file.game_file_name, &file.comment, &file.edition].into_iter().flatten().find_map(|s| number_of(s))
}

/// The command starting table `number` in game mode `mode` (`MODES`; any other, Classic): Steam
/// handing Zen's own command line to the game, as front ends start it.
pub fn play_command(install: &Install, number: u32, mode: &str) -> std::process::Command {
    let mode = MODES.iter().find(|m| m.eq_ignore_ascii_case(mode)).copied().unwrap_or("Classic");
    let mut command = std::process::Command::new(&install.steam);
    command.arg("-applaunch").arg(APP_ID).arg("-Table").arg(number.to_string()).arg("-GameMode").arg(mode);
    if let Some(folder) = install.steam.parent() {
        command.current_dir(folder);
    }
    command
}

/// Whether a game of Pinball FX is running: Steam would bring it back rather than start a table.
pub fn running() -> bool {
    crate::processes::running().iter().any(|p| p.eq_ignore_ascii_case(GAME_PROGRAM) || p.eq_ignore_ascii_case("PinballFX.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_media_where_popper_keeps_them_under_poppers_names() {
        let top = std::env::temp_dir().join(format!("vpi-fx-media-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let layout = crate::plan::Layout::under(&top);
        let beside = layout.pup_videos.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&beside).unwrap();
        // no PinUP Popper: the library's own folder, the table's name as a file's
        let own = MediaHome::of(&layout).unwrap();
        assert_eq!(own.folder, beside.join("POPMedia").join("Pinball FX"));
        assert!(!own.popper);
        assert_eq!(own.name_for(22, "Marvel: Deadpool (Zen Studios 2014)"), "Marvel Deadpool (Zen Studios 2014)");
        // Popper's list: its folder for Pinball FX, once that's there, and its names for its games
        let theirs = beside.join("POPMedia").join("PinballFX");
        let c = rusqlite::Connection::open(beside.join("PUPDatabase.db")).unwrap();
        c.execute_batch("CREATE TABLE Emulators (EMUID INTEGER, EmuName TEXT, EmuDisplay TEXT, DirGames TEXT, DirMedia TEXT); CREATE TABLE Games (GameID INTEGER, EMUID INTEGER, GameName TEXT, GameFileName TEXT, GameDisplay TEXT);").unwrap();
        c.execute("INSERT INTO Emulators VALUES (3, 'Pinball FX3', 'Pinball FX Classic', NULL, 'C:\\elsewhere')", []).unwrap();
        c.execute("INSERT INTO Emulators VALUES (6, 'PinballFX', 'Pinball FX', NULL, ?1)", [theirs.to_string_lossy()]).unwrap();
        c.execute("INSERT INTO Games VALUES (1, 6, 'Deadpool FX', 'Table 22', 'Deadpool'), (2, 3, 'Not this one', 'Table 31', 'Rome')", []).unwrap();
        drop(c);
        assert_eq!(MediaHome::of(&layout).unwrap().folder, own.folder);
        std::fs::create_dir_all(&theirs).unwrap();
        let home = MediaHome::of(&layout).unwrap();
        assert_eq!(home.folder, theirs);
        assert!(home.popper);
        assert_eq!(home.name_for(22, "Marvel: Deadpool (Zen Studios 2014)"), "Deadpool FX");
        assert_eq!(home.name_for(31, "Rome (Zen Studios 2010)"), "Rome (Zen Studios 2010)");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn steams_libraries_and_an_apps_record_read() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t}\n}\n";
        assert_eq!(library_folders(vdf), vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\Games\Steam")]);
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"2328760\"\n\t\"name\"\t\t\"Pinball FX\"\n\t\"installdir\"\t\t\"Pinball FX\"\n}\n";
        assert_eq!(acf_value(acf, "installdir").as_deref(), Some("Pinball FX"));
        assert_eq!(acf_value(acf, "nothing"), None);
    }

    #[test]
    fn a_tables_number_read_as_vps_writes_it() {
        assert_eq!(number_of("Table 75"), Some(75));
        assert_eq!(number_of("table_167"), Some(167));
        assert_eq!(number_of("Williams Pinball: Table 202 (Judge Dredd)"), Some(202));
        assert_eq!(number_of("WMS_Medieval_Madness"), None);
        assert_eq!(number_of("Tables of 3"), None);
    }

    #[test]
    fn a_table_started_through_steam_with_zens_command_line() {
        let install = Install { steam: PathBuf::from(r"C:\Steam\steam.exe"), folder: PathBuf::from(r"D:\Games\Steam\steamapps\common\Pinball FX") };
        let command = play_command(&install, 75, "pro");
        let args: Vec<String> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-applaunch", APP_ID, "-Table", "75", "-GameMode", "Pro"]);
        let args: Vec<String> = play_command(&install, 75, "nonsense").get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args.last().map(String::as_str), Some("Classic"));
    }

    /// This PC's Steam and Pinball FX, as the app finds them (`VPI_STEAM` names Steam's program;
    /// nothing started).
    #[test]
    #[ignore]
    fn pinball_fx_on_this_pc() {
        let steam = PathBuf::from(std::env::var_os("VPI_STEAM").unwrap_or_else(|| r"C:\Program Files (x86)\Steam\steam.exe".into()));
        println!("{:?}", install_with(&steam));
        println!("running: {}", running());
    }
}
