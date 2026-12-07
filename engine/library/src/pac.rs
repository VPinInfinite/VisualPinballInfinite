//! PIN2DMD's locked colourings (`pin2dmd.pac`) unpacked with the player's own key into the two
//! files they hold, beside them under their name — the palette (`.pal`) and, where the colouring
//! has animations, those (`.vni`) — as VPX's VNI add-on reads only those two, in the same folders a
//! `.pac` is kept in (the table's `pinmame\altcolor\<rom>` or `vni\<rom>`, VPinMAME's `altcolor`).
//! The format, as DMD Extensions reads it (its `VniLoader`): `PAC ` and a version byte, then a
//! chunk for each file — a type (1 the `.pal`, 2 the `.vni`, 16 bits) and a length (32 bits), big
//! endian, then that many bytes: the file gzipped, then encrypted with AES-128 in CBC mode, the key
//! its IV too, zero padded. The key is the player's own, kept in the settings where they enter it
//! (`[Plugin.VNI]` `PacKey`): never shipped nor made here.

use std::ffi::c_void;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The two files a `.pac` holds, as their own files would hold them.
pub struct Unpacked {
    pub pal: Vec<u8>,
    pub vni: Option<Vec<u8>>,
}

/// A key as DMD Extensions takes it (`vni.key`): 32 hex digits.
pub fn parse_key(hex: &str) -> Result<[u8; 16], String> {
    let hex = hex.trim();
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("A PIN2DMD key is 32 letters and digits (0–9, A–F); the one saved isn't.".into());
    }
    let mut key = [0u8; 16];
    for (i, k) in key.iter_mut().enumerate() {
        *k = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(key)
}

/// A `.pac` file's two files, opened with the key.
pub fn unpack(file: &[u8], key: &[u8; 16]) -> Result<Unpacked, String> {
    if file.len() < 5 || &file[..4] != b"PAC " {
        return Err("This isn't a PIN2DMD .pac file.".into());
    }
    let mut at = 5;
    let (mut pal, mut vni) = (None, None);
    while at < file.len() {
        if file.len() - at < 6 {
            return Err("The .pac file is cut short.".into());
        }
        let kind = u16::from_be_bytes([file[at], file[at + 1]]);
        let len = u32::from_be_bytes([file[at + 2], file[at + 3], file[at + 4], file[at + 5]]) as usize;
        at += 6;
        let data = file.get(at..at + len).ok_or("The .pac file is cut short.")?;
        at += len;
        let mut plain = Vec::new();
        flate2::read::GzDecoder::new(&decrypt(data, key)?[..]).read_to_end(&mut plain).map_err(|_| "Your PIN2DMD key doesn't open this .pac file.".to_string())?;
        match kind {
            1 => pal = Some(plain),
            2 => vni = Some(plain),
            other => return Err(format!("The .pac file holds a part of a kind it shouldn't ({other}).")),
        }
    }
    Ok(Unpacked { pal: pal.ok_or("The .pac file holds no palette.")?, vni })
}

/// The locked colourings in a game's colouring folder.
pub fn in_folder(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut pacs: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pac"))).collect();
    pacs.sort();
    pacs
}

/// The two files a `.pac` unpacks to, beside it under its name: `<name>.pal`, `<name>.vni`.
pub fn beside(pac: &Path) -> (PathBuf, PathBuf) {
    (pac.with_extension("pal"), pac.with_extension("vni"))
}

/// Whether a `.pac` is unpacked: its palette beside it, no older than it.
pub fn is_unpacked(pac: &Path) -> bool {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (modified(pac), modified(&beside(pac).0)) {
        (Some(pac), Some(pal)) => pal >= pac,
        (None, Some(_)) => true,
        _ => false,
    }
}

/// A `.pac` unpacked beside it with the key (32 hex digits): its palette, and its animations where
/// it holds them, written under its name, each through a passing name moved into place. A file
/// there by that name that isn't the same goes to the Recycle Bin first — a `.vni` too where the
/// `.pac` holds none, as VPX would play it with the new palette. The files written.
pub fn unpack_beside(pac: &Path, key: &str) -> Result<Vec<PathBuf>, String> {
    let key = parse_key(key)?;
    let bytes = std::fs::read(pac).map_err(|e| format!("{}: {e}", pac.display()))?;
    let files = unpack(&bytes, &key)?;
    let (pal, vni) = beside(pac);
    if files.vni.is_none() && vni.is_file() {
        crate::install::to_recycle_bin(&vni)?;
    }
    let mut written = Vec::new();
    for (path, data) in [(pal, Some(files.pal)), (vni, files.vni)] {
        let Some(data) = data else { continue };
        if path.is_file() && std::fs::read(&path).map_or(true, |there| there != data) {
            crate::install::to_recycle_bin(&path)?;
        }
        let passing = path.with_extension(format!("{}.vpi-part", path.extension().and_then(|e| e.to_str()).unwrap_or_default()));
        std::fs::write(&passing, &data).map_err(|e| format!("{}: {e}", passing.display()))?;
        std::fs::rename(&passing, &path).map_err(|e| {
            let _ = std::fs::remove_file(&passing);
            format!("{}: {e}", path.display())
        })?;
        written.push(path);
    }
    Ok(written)
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptOpenAlgorithmProvider(algorithm: *mut *mut c_void, id: *const u16, implementation: *const u16, flags: u32) -> i32;
    fn BCryptSetProperty(object: *mut c_void, property: *const u16, input: *const u8, input_len: u32, flags: u32) -> i32;
    fn BCryptGenerateSymmetricKey(algorithm: *mut c_void, key: *mut *mut c_void, object: *mut u8, object_len: u32, secret: *const u8, secret_len: u32, flags: u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn BCryptDecrypt(key: *mut c_void, input: *const u8, input_len: u32, padding: *const c_void, iv: *mut u8, iv_len: u32, output: *mut u8, output_len: u32, result: *mut u32, flags: u32) -> i32;
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn BCryptEncrypt(key: *mut c_void, input: *const u8, input_len: u32, padding: *const c_void, iv: *mut u8, iv_len: u32, output: *mut u8, output_len: u32, result: *mut u32, flags: u32) -> i32;
    fn BCryptDestroyKey(key: *mut c_void) -> i32;
    fn BCryptCloseAlgorithmProvider(algorithm: *mut c_void, flags: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// AES-128 in CBC mode, the key its IV too, no padding taken off (the zero padding leaves the gzip
/// stream's end as it is), through Windows' own cryptography (CNG); `encrypt` the other way, for
/// the tests.
fn crypt(data: &[u8], key: &[u8; 16], encrypt: bool) -> Result<Vec<u8>, String> {
    if data.len() % 16 != 0 {
        return Err("The .pac file's parts aren't whole blocks: it's damaged.".into());
    }
    let mut out = vec![0u8; data.len()];
    // SAFETY: CNG's calls with buffers of the lengths given; the key and the algorithm are
    // released on every path
    unsafe {
        let mut algorithm = std::ptr::null_mut();
        if BCryptOpenAlgorithmProvider(&mut algorithm, wide("AES").as_ptr(), std::ptr::null(), 0) != 0 {
            return Err("Windows' AES is unavailable".into());
        }
        let mode = wide("ChainingModeCBC");
        let mut handle = std::ptr::null_mut();
        let mut written = 0u32;
        let mut iv = *key;
        let ready = BCryptSetProperty(algorithm, wide("ChainingMode").as_ptr(), mode.as_ptr().cast(), (mode.len() * 2) as u32, 0) == 0
            && BCryptGenerateSymmetricKey(algorithm, &mut handle, std::ptr::null_mut(), 0, key.as_ptr(), 16, 0) == 0;
        #[cfg(test)]
        let ok = ready
            && if encrypt {
                BCryptEncrypt(handle, data.as_ptr(), data.len() as u32, std::ptr::null(), iv.as_mut_ptr(), 16, out.as_mut_ptr(), out.len() as u32, &mut written, 0) == 0
            } else {
                BCryptDecrypt(handle, data.as_ptr(), data.len() as u32, std::ptr::null(), iv.as_mut_ptr(), 16, out.as_mut_ptr(), out.len() as u32, &mut written, 0) == 0
            };
        #[cfg(not(test))]
        let ok = !encrypt && ready && BCryptDecrypt(handle, data.as_ptr(), data.len() as u32, std::ptr::null(), iv.as_mut_ptr(), 16, out.as_mut_ptr(), out.len() as u32, &mut written, 0) == 0;
        if !handle.is_null() {
            BCryptDestroyKey(handle);
        }
        BCryptCloseAlgorithmProvider(algorithm, 0);
        if !ok {
            return Err("AES decryption failed".into());
        }
        out.truncate(written as usize);
    }
    Ok(out)
}

fn decrypt(data: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, String> {
    crypt(data, key, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_key_is_32_hex_digits() {
        assert_eq!(parse_key("000102030405060708090a0b0c0d0e0F").unwrap()[15], 15);
        assert!(parse_key("0001").is_err());
        assert!(parse_key("zz0102030405060708090a0b0c0d0e0f").is_err());
    }

    #[test]
    fn a_file_that_isnt_a_pac_is_refused() {
        assert!(unpack(b"PAL 1", &[0; 16]).is_err());
        // the magic, a version, then nothing: no palette
        assert!(unpack(b"PAC \x01", &[0; 16]).is_err());
    }

    #[test]
    fn decryption_runs_through_windows_aes() {
        // AES-128-CBC of one zero block under a zero key and IV is the well-known 66e94bd4…;
        // decrypting it gives the zero block back
        let cipher = [0x66, 0xe9, 0x4b, 0xd4, 0xef, 0x8a, 0x2c, 0x3b, 0x88, 0x4c, 0xfa, 0x59, 0xca, 0x34, 0x2b, 0x2e];
        assert_eq!(decrypt(&cipher, &[0; 16]).unwrap(), vec![0u8; 16]);
    }

    /// A file as a `.pac` chunk holds it: gzipped, zero padded, encrypted with the key.
    fn chunk(kind: u16, plain: &[u8], key: &[u8; 16]) -> Vec<u8> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(plain).unwrap();
        let mut data = gz.finish().unwrap();
        data.resize(data.len().div_ceil(16) * 16, 0);
        let sealed = crypt(&data, key, true).unwrap();
        let mut out = kind.to_be_bytes().to_vec();
        out.extend((sealed.len() as u32).to_be_bytes());
        out.extend(sealed);
        out
    }

    /// A made-up colouring locked with a made-up key, unpacked beside it under its name: a wrong key
    /// refused, a second unpacking finding the same files there.
    #[test]
    fn a_pac_unpacked_beside_it() {
        let key = [7u8; 16];
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("vpi-pac-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pac = dir.join("pin2dmd.pac");
        let mut file = b"PAC \x01".to_vec();
        file.extend(chunk(1, b"a palette", &key));
        file.extend(chunk(2, b"some animations", &key));
        std::fs::write(&pac, &file).unwrap();
        assert!(!is_unpacked(&pac));
        assert!(unpack_beside(&pac, &"00".repeat(16)).is_err());
        assert_eq!(unpack_beside(&pac, &hex).unwrap(), [dir.join("pin2dmd.pal"), dir.join("pin2dmd.vni")]);
        assert_eq!(std::fs::read(dir.join("pin2dmd.pal")).unwrap(), b"a palette");
        assert_eq!(std::fs::read(dir.join("pin2dmd.vni")).unwrap(), b"some animations");
        assert!(is_unpacked(&pac));
        assert_eq!(unpack_beside(&pac, &hex).unwrap().len(), 2);
        assert_eq!(in_folder(&dir), [pac.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
