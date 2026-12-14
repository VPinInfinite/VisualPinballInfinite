// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026, the Visual Pinball Infinite contributors

//! Serum's coloring files, as VPX's own Serum add-on reads them. A coloring comes as a `.cROMc`,
//! the form libserum plays from, or as the `.cRZ` (a `.cROM` zipped) its author's editor saved
//! before that form was theirs to export. VPX read either up to build 7323, writing the `.cROMc`
//! beside a `.cRZ` as it did; from build 7324 on (10.9.0 beta 2, libserum 3) it reads a `.cROMc`
//! alone, those of Serum's newest editor among them, which no VPX before reads, and plays no
//! coloring in Serum's first format (64 colors a frame), in any file.
//!
//! So a coloring that's only a `.cRZ` is made into its `.cROMc` by `vpi-colour`, beside this
//! program, through the libserum that comes with it, which reads the one and writes the other
//! (`make`), and one that a VPX doesn't play is told (`look`, `reads`).

use std::io::Read;
use std::path::{Path, PathBuf};

/// The first VPX build whose Serum add-on reads a `.cROMc` alone.
pub const CROMC_ALONE_FROM: u16 = 7324;

/// What a VPX's own Serum add-on reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reads {
    /// A `.cROMc` of its time, else a `.cRZ` or `.cROM`, in either of Serum's formats (libserum 2).
    Either,
    /// A `.cROMc` alone, in Serum's second format (libserum 3).
    CromcAlone,
}

/// What that VPX's own Serum add-on reads; none for a VPX without add-ons.
pub fn reads(vpx: &crate::vpx::Vpx) -> Option<Reads> {
    vpx.has_addons().then(|| if vpx.version[3] >= CROMC_ALONE_FROM { Reads::CromcAlone } else { Reads::Either })
}

/// What a game's Serum coloring is, for the VPX that plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// It plays in either.
    Plays,
    /// Made with Serum's newest editor, with no older file beside it: a VPX reading a `.cROMc` alone
    /// plays it, none before.
    Newer,
    /// There's only a `.cRZ` or `.cROM`, in Serum's second format: a VPX reading a `.cROMc` alone
    /// plays it once that's made (`make`).
    ToMake,
    /// It's in Serum's first format, which a VPX reading a `.cROMc` alone plays no more.
    FirstFormat,
    /// Its `.cROMc` is of a version a VPX reading that alone refuses, with nothing beside it to make
    /// one from.
    Unread,
    /// Its `.cROMc` couldn't be made (`make`), as the caller found: never `look`'s own answer.
    NotMade,
}

/// The versions of a `.cROMc` libserum 3.0 reads: those libserum 2 wrote for release, and its own.
const READ: [u16; 5] = [5, 7, 8, 9, NEWER];
const NEWER: u16 = 23;

/// From this length of its header on, a `.cROM` is in Serum's second format.
const SECOND_FORMAT_HEADER: u32 = 14 * 4;

/// What `rom`'s Serum coloring in `folder` is (`altcolor\<rom>`, or the table's own
/// `serum\<rom>`); none where it holds no Serum file for it.
pub fn look(folder: &Path, rom: &str) -> Option<Look> {
    let made = file(folder, rom, "cromc").map(|f| cromc(&f));
    let raw = raw(folder, rom);
    match made {
        Some(Look::Plays) => return made,
        // an older VPX plays the older file beside it
        Some(Look::Newer) => return Some(if raw.is_some() { Look::Plays } else { Look::Newer }),
        _ => {}
    }
    match raw.map(|f| is_first_format(&f)) {
        // one that can't be read is left for `make` to say why
        Some(first) => Some(if first == Some(true) { Look::FirstFormat } else { Look::ToMake }),
        None => made,
    }
}

/// The file libserum looks for in a game's folder: `<rom>.<ending>`, whatever its case.
fn file(folder: &Path, rom: &str, ending: &str) -> Option<PathBuf> {
    let name = format!("{rom}.{ending}");
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&name)))
}

/// The coloring as its author's editor saved it, as libserum takes it: the `.cROM`, else the `.cRZ`.
fn raw(folder: &Path, rom: &str) -> Option<PathBuf> {
    file(folder, rom, "crom").or_else(|| file(folder, rom, "crz"))
}

/// The file a coloring is made ready from, with its size and date, which tell it from another of the
/// same name put in its place.
pub fn source(folder: &Path, rom: &str) -> Option<(PathBuf, u64, Option<std::time::SystemTime>)> {
    let file = raw(folder, rom)?;
    let facts = std::fs::metadata(&file).ok()?;
    Some((file, facts.len(), facts.modified().ok()))
}

/// Whether a `.cROM` or `.cRZ` is in Serum's first format, by the length of its header, after the
/// 64 bytes of its name; none where it can't be read.
fn is_first_format(file: &Path) -> Option<bool> {
    let mut head = [0u8; 68];
    let opened = std::fs::File::open(file).ok()?;
    if file.extension().is_some_and(|x| x.eq_ignore_ascii_case("crz")) {
        let mut zip = zip::ZipArchive::new(opened).ok()?;
        zip.by_index(0).ok()?.read_exact(&mut head).ok()?;
    } else {
        let mut opened = opened;
        opened.read_exact(&mut head).ok()?;
    }
    Some(u32::from_le_bytes([head[64], head[65], head[66], head[67]]) < SECOND_FORMAT_HEADER)
}

/// What a `.cROMc` alone is: its version, after `CROM`, and the format of the coloring in it, which
/// follows the name at the start of what it holds (zlib in libserum 2's versions; the newer one
/// holds the second format only).
fn cromc(file: &Path) -> Look {
    let read = || -> Option<Look> {
        let mut f = std::fs::File::open(file).ok()?;
        let mut head = [0u8; 6];
        f.read_exact(&mut head).ok()?;
        let version = u16::from_le_bytes([head[4], head[5]]);
        if &head[..4] != b"CROM" || !READ.contains(&version) {
            return Some(Look::Unread);
        }
        if version == NEWER {
            return Some(Look::Newer);
        }
        // the length of what it holds, then that, compressed: a byte for the order of its bytes,
        // the name's 64, the format
        let mut length = [0u8; 4];
        f.read_exact(&mut length).ok()?;
        let mut start = [0u8; 66];
        flate2::read::ZlibDecoder::new(f).read_exact(&mut start).ok()?;
        Some(if start[65] == 1 { Look::FirstFormat } else { Look::Plays })
    };
    read().unwrap_or(Look::Unread)
}

/// Whether a `.cROMc` libserum 2 wrote is there to its end: it says nothing of a write that failed (a
/// full drive), and the length of what the file holds is in its header, before that, compressed.
fn whole(file: &Path) -> bool {
    let read = || -> std::io::Result<bool> {
        let mut f = std::io::BufReader::new(std::fs::File::open(file)?);
        let mut head = [0u8; 10];
        f.read_exact(&mut head)?;
        let length = u64::from(u32::from_le_bytes([head[6], head[7], head[8], head[9]]));
        Ok(std::io::copy(&mut flate2::bufread::ZlibDecoder::new(f), &mut std::io::sink())? == length)
    };
    read().unwrap_or(false)
}

/// `vpi-colour`, which comes beside this program; in the repository, its release build.
pub fn program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let beside = exe.with_file_name("vpi-colour.exe");
    if beside.is_file() {
        return Some(beside);
    }
    if option_env!("VPI_RELEASE_BUILD").is_some() {
        return None;
    }
    exe.ancestors().map(|d| d.join("target").join("release").join("vpi-colour.exe")).find(|p| p.is_file())
}

/// How long `vpi-colour` is given: the largest colorings take a few seconds.
const AT_MOST: std::time::Duration = std::time::Duration::from_secs(120);

/// The `.cROMc` of `rom`'s coloring made from its `.cRZ` or `.cROM` in `folder` by `program`
/// (`vpi-colour`), in a passing folder, then put beside it: the `.cRZ` stays, and a `.cROMc` there
/// that VPX can't read is kept as `<name>.before`. The file made.
pub fn make(program: &Path, folder: &Path, rom: &str) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    let raw = raw(folder, rom).ok_or("there's no .cRZ or .cROM to make it from")?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let work = std::env::temp_dir().join(format!("vpi-serum-{}-{nanos}", std::process::id()));
    let _gone = Gone(work.clone());
    let game = work.join(rom);
    let fail = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(&game).map_err(fail)?;
    // with what the older library reads beside it: its scenes' list and its scaling settings
    let beside = |e: &PathBuf| e.extension().is_some_and(|x| ["csv", "txt"].iter().any(|w| x.eq_ignore_ascii_case(w))) && std::fs::metadata(e).is_ok_and(|m| m.is_file() && m.len() < 4 << 20);
    let others: Vec<PathBuf> = std::fs::read_dir(folder).map_err(fail)?.flatten().map(|e| e.path()).filter(beside).collect();
    for from in std::iter::once(&raw).chain(&others) {
        if let Some(name) = from.file_name() {
            std::fs::copy(from, game.join(name)).map_err(fail)?;
        }
    }
    // started in the passing folder, which libserum is then told as `.`: it takes paths in Windows'
    // code page alone, and the user's name in this one may not be in it
    let mut child = std::process::Command::new(program)
        .args(["--convert", ".", "--rom", rom])
        .current_dir(&work)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .spawn()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    let started = std::time::Instant::now();
    let ended = loop {
        if let Some(status) = child.try_wait().map_err(fail)? {
            break status;
        }
        if started.elapsed() > AT_MOST {
            let _ = child.kill();
            let _ = child.wait();
            return Err("it took too long".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let made = file(&game, rom, "cromc").ok_or_else(|| format!("libserum made none from it ({ended})"))?;
    match cromc(&made) {
        Look::Plays => {}
        Look::FirstFormat => return Err("it's in Serum's first format".into()),
        _ => return Err("what came of it isn't a file VPX reads".into()),
    }
    if !whole(&made) {
        return Err("what came of it was cut short (a full drive?)".into());
    }
    let to = folder.join(format!("{rom}.cROMc"));
    let part = folder.join(format!("{rom}.cROMc.part"));
    let placed = std::fs::copy(&made, &part).and_then(|_| {
        if let Some(old) = file(folder, rom, "cromc") {
            std::fs::rename(&old, folder.join(format!("{rom}.cROMc.before")))?;
        }
        std::fs::rename(&part, &to)
    });
    if let Err(e) = placed {
        let _ = std::fs::remove_file(&part);
        return Err(fail(e));
    }
    Ok(to)
}

/// The passing folder, taken away with what's in it.
struct Gone(PathBuf);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vpi-serum-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The start of a `.cROM`: the name it was made for, and its header's length.
    fn crom(header: u32) -> Vec<u8> {
        let mut b = vec![0u8; 64];
        b[..5].copy_from_slice(b"rom_1");
        b.extend(header.to_le_bytes());
        b.extend([7u8; 40]);
        b
    }

    fn crz(path: &Path, header: u32) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        z.start_file("rom_1.cRom", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&crom(header)).unwrap();
        z.finish().unwrap();
    }

    /// A `.cROMc` of a version, holding a coloring in Serum's first or second format.
    fn cromc_file(path: &Path, version: u16, format: u8) {
        let mut held = vec![1u8];
        held.extend([0u8; 64]);
        held.push(format);
        // its frames: bytes zlib finds nothing to shorten in
        held.extend((0..4000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8));
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(&held).unwrap();
        let mut b = b"CROM".to_vec();
        b.extend(version.to_le_bytes());
        b.extend((held.len() as u32).to_le_bytes());
        b.extend(z.finish().unwrap());
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn what_a_coloring_is_for_the_vpx_that_plays_it() {
        let d = scratch("look");
        let game = |name: &str| {
            let g = d.join(name);
            std::fs::create_dir_all(&g).unwrap();
            g
        };
        // none for the game: nothing to say
        assert_eq!(look(&game("none"), "rom_1"), None);
        // the author's own file alone, in either format, named in any case
        let second = game("second");
        crz(&second.join("ROM_1.cRZ"), 64);
        assert_eq!(look(&second, "rom_1"), Some(Look::ToMake));
        let first = game("first");
        crz(&first.join("rom_1.crz"), 52);
        assert_eq!(look(&first, "rom_1"), Some(Look::FirstFormat));
        let bare = game("bare");
        std::fs::write(bare.join("rom_1.cROM"), crom(76)).unwrap();
        assert_eq!(look(&bare, "rom_1"), Some(Look::ToMake));
        // a `.cROMc`, by its version: played where it's read, the newest editor's in a VPX reading
        // these alone, or anywhere with an older file beside it; another's made again where there's
        // one to make it from
        for (version, plays) in [(4, None), (5, Some(Look::Plays)), (6, None), (7, Some(Look::Plays)), (9, Some(Look::Plays)), (12, None), (22, None), (23, Some(Look::Newer)), (24, None)] {
            let g = game(&format!("version {version}"));
            cromc_file(&g.join("rom_1.cROMc"), version, 2);
            assert_eq!(look(&g, "rom_1"), Some(plays.unwrap_or(Look::Unread)), "{version}");
            crz(&g.join("rom_1.cRZ"), 64);
            assert_eq!(look(&g, "rom_1"), Some(if plays.is_some() { Look::Plays } else { Look::ToMake }), "{version} with its .cRZ");
        }
        // made by an earlier VPX from a coloring in the first format: not played either
        let made = game("made");
        cromc_file(&made.join("rom_1.cROMc"), 9, 1);
        assert_eq!(look(&made, "rom_1"), Some(Look::FirstFormat));
        crz(&made.join("rom_1.cRZ"), 52);
        assert_eq!(look(&made, "rom_1"), Some(Look::FirstFormat));
        // another game's in the folder is none of its own
        assert_eq!(look(&second, "rom_2"), None);
        // not such a file at all
        let odd = game("odd");
        std::fs::write(odd.join("rom_1.cROMc"), b"CRO").unwrap();
        assert_eq!(look(&odd, "rom_1"), Some(Look::Unread));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_coloring_cut_short_isnt_whole() {
        let d = scratch("whole");
        let f = d.join("rom_1.cROMc");
        cromc_file(&f, 7, 2);
        assert!(whole(&f));
        let all = std::fs::read(&f).unwrap();
        std::fs::write(&f, &all[..all.len() - 12]).unwrap();
        assert!(!whole(&f), "its end missing");
        // its start still reads as one that plays
        assert_eq!(cromc(&f), Look::Plays);
        std::fs::write(&f, b"CROM").unwrap();
        assert!(!whole(&f));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_each_vpx_reads() {
        let vpx = |version| crate::vpx::Vpx { program: "VPinballX_BGFX64.exe".into(), version };
        assert_eq!(reads(&vpx([10, 9, 0, 7267])), Some(Reads::Either));
        assert_eq!(reads(&vpx([10, 8, 1, 5436])), Some(Reads::Either));
        assert_eq!(reads(&vpx([10, 9, 0, 7324])), Some(Reads::CromcAlone));
        assert_eq!(reads(&vpx(crate::vpx::MADE_FOR_VERSION)), Some(Reads::CromcAlone));
        assert_eq!(reads(&vpx([10, 8, 0, 2051])), None);
    }

    /// A real coloring made ready as before a game, in a copy of its folder (`VPI_SERUM_FOLDER`,
    /// `altcolor\<rom>`), by the release build's `vpi-colour`:
    /// `VPI_SERUM_FOLDER=<folder> cargo test -p library --lib serum::tests::a_real_coloring_made -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_real_coloring_made() {
        let from = PathBuf::from(std::env::var_os("VPI_SERUM_FOLDER").expect("VPI_SERUM_FOLDER"));
        let rom = from.file_name().unwrap().to_string_lossy().into_owned();
        let d = scratch("real").join(&rom);
        std::fs::create_dir_all(&d).unwrap();
        for f in std::fs::read_dir(&from).unwrap().flatten().filter(|f| f.path().is_file()) {
            std::fs::copy(f.path(), d.join(f.file_name())).unwrap();
        }
        println!("{rom}: {:?}", look(&d, &rom));
        let started = std::time::Instant::now();
        let made = make(&program().expect("vpi-colour's release build"), &d, &rom);
        println!("  made: {:?} in {:?}; then {:?}", made.as_ref().map(|p| std::fs::metadata(p).map(|m| m.len())), started.elapsed(), look(&d, &rom));
        println!("  its folder: {:?}", std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
