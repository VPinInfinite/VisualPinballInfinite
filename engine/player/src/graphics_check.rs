//! The graphics chip Windows gives a program, and how far its Direct3D 12 goes: the highest shader
//! model it takes, up to 6.0 (`native/graphics_check.cpp`). VPX's BGFX builds draw with Direct3D 12
//! where Windows has it, with shaders made for shader model 6.0 (`shaders.cmake`'s `s_6_0`; its
//! Direct3D 11 ones `s_5_0`), so on a chip that stops at 5.1 Direct3D refuses the first drawing step
//! and VPX ends itself. Asked by a program of its own, as an old graphics driver can stop the one
//! that asks. `vpi-player --graphics-check [--preference power-saving|high-performance]` prints one
//! line of JSON: `name`, and `shaderModel` (`60` for 6.0, `51` for 5.1; null with no Direct3D 12).
//! Ours.

/// A graphics chip's name and its Direct3D 12's highest shader model, up to 6.0 (`60`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chip {
    pub name: String,
    pub shader_model: Option<u32>,
}

/// A shader model as Direct3D numbers it (`0x60`), as this program says it (`60`): none for 0.
fn said(model: i32) -> Option<u32> {
    let model = u32::try_from(model).ok().filter(|&m| m > 0)?;
    Some((model >> 4) * 10 + (model & 0xF))
}

/// Windows' number for a graphics preference: 0 where none is named.
fn preference_of(args: &[String]) -> Result<i32, String> {
    let Some(at) = args.iter().position(|a| a == "--preference") else { return Ok(0) };
    match args.get(at + 1).map(String::as_str) {
        Some("power-saving") => Ok(1),
        Some("high-performance") => Ok(2),
        _ => Err("--preference takes power-saving or high-performance".into()),
    }
}

/// The chip Windows gives a program of that graphics preference; none where it lists none.
#[cfg(windows)]
pub fn chip(preference: i32) -> Option<Chip> {
    unsafe extern "C" {
        fn vpi_graphics_check(preference: i32, name: *mut u16, name_len: i32, shader_model: *mut i32) -> i32;
    }
    let mut name = [0u16; 128];
    let mut model = 0i32;
    // SAFETY: a buffer for the name and its length, a number to fill
    if unsafe { vpi_graphics_check(preference, name.as_mut_ptr(), name.len() as i32, &mut model) } == 0 {
        return None;
    }
    let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    Some(Chip { name: String::from_utf16_lossy(&name[..end]).trim().to_string(), shader_model: said(model) })
}

#[cfg(not(windows))]
pub fn chip(_preference: i32) -> Option<Chip> {
    None
}

/// `vpi-player --graphics-check [--preference <which>]`: the chip's line of JSON.
pub fn run(args: &[String]) -> Result<(), String> {
    let chip = chip(preference_of(args)?).ok_or("Windows lists no graphics chip")?;
    println!("{}", serde_json::json!({ "name": chip.name, "shaderModel": chip.shader_model }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shader_model_said_in_tens() {
        assert_eq!(said(0x60), Some(60));
        assert_eq!(said(0x51), Some(51));
        assert_eq!(said(0), None);
    }

    #[test]
    fn the_preference_named_or_none() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(preference_of(&args(&["--graphics-check"])), Ok(0));
        assert_eq!(preference_of(&args(&["--graphics-check", "--preference", "high-performance"])), Ok(2));
        assert_eq!(preference_of(&args(&["--graphics-check", "--preference", "power-saving"])), Ok(1));
        assert!(preference_of(&args(&["--graphics-check", "--preference"])).is_err());
        assert!(preference_of(&args(&["--graphics-check", "--preference", "fast"])).is_err());
    }
}
