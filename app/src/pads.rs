//! The controllers Windows' XInput lists, and the others through SDL (a PlayStation controller, a
//! Switch Pro, a USB pad), read by the app itself while a window of its own needs them: the pause
//! menu over VPX. And one controller as VPX names and reads it through SDL's joysticks (`Joystick`),
//! for a game the app passes its presses to as keys (Future Pinball's), SDL started and stopped by
//! each reader in turn (`SdlUse`), so neither stops it for the other. A web page sees a controller only once it's been pressed while the page has the
//! focus, and Windows doesn't always give the menu the focus, while VPX, whose menu this one stands
//! in for, reads the same controllers through SDL. Each controller's state goes to the window as the
//! web's standard layout has it, whenever it changes, until the window is gone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// One controller as the web's standard layout has it: its buttons (A, B, X, Y, the shoulders, the
/// triggers, Back, Start, the sticks' clicks, the pad's up, down, left and right) and its sticks
/// (left x and y, right x and y, down and right positive).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pad {
    pub buttons: Vec<bool>,
    pub axes: Vec<f32>,
}

/// `XINPUT_GAMEPAD`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

/// `XINPUT_STATE`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XState {
    packet: u32,
    pad: Gamepad,
}

/// XInput's own threshold for a trigger pulled (`XINPUT_GAMEPAD_TRIGGER_THRESHOLD`).
const TRIGGER_PULLED: u8 = 30;

/// A stick's travel as the page takes it: none inside XInput's dead zone for the left stick
/// (`XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE`, 7849, about a quarter), else in twentieths, so a stick
/// left alone doesn't keep telling of itself.
fn axis(v: i16) -> f32 {
    let f = (f32::from(v) / 32767.0).clamp(-1.0, 1.0);
    if f.abs() < 0.25 {
        return 0.0;
    }
    let q = (f * 20.0).round() / 20.0;
    if q == 0.0 { 0.0 } else { q }
}

/// An XInput controller in the web's standard layout.
pub fn standard(g: &Gamepad) -> Pad {
    let b = |bit: u16| g.buttons & bit != 0;
    let flip = |v: f32| if v == 0.0 { 0.0 } else { -v };
    Pad {
        buttons: vec![
            b(0x1000),                          // A
            b(0x2000),                          // B
            b(0x4000),                          // X
            b(0x8000),                          // Y
            b(0x0100),                          // left shoulder
            b(0x0200),                          // right shoulder
            g.left_trigger > TRIGGER_PULLED,    // left trigger
            g.right_trigger > TRIGGER_PULLED,   // right trigger
            b(0x0020),                          // Back
            b(0x0010),                          // Start
            b(0x0040),                          // left stick's click
            b(0x0080),                          // right stick's click
            b(0x0001),                          // up
            b(0x0002),                          // down
            b(0x0004),                          // left
            b(0x0008),                          // right
        ],
        // XInput's sticks count up as positive, the web's down
        axes: vec![axis(g.thumb_lx), flip(axis(g.thumb_ly)), axis(g.thumb_rx), flip(axis(g.thumb_ry))],
    }
}

#[cfg(windows)]
pub(crate) fn read(slot: u32) -> Option<Gamepad> {
    #[link(name = "xinput")]
    unsafe extern "system" {
        fn XInputGetState(user: u32, state: *mut XState) -> u32;
    }
    let mut s = XState::default();
    // SAFETY: one of XInput's four slots and a state for it to fill
    (unsafe { XInputGetState(slot, &mut s) } == 0).then_some(s.pad)
}

#[cfg(not(windows))]
pub(crate) fn read(_slot: u32) -> Option<Gamepad> {
    None
}

/// The controllers XInput doesn't list, through SDL as VPX reads them: a PlayStation controller, a
/// Switch Pro, a USB pad whose layout SDL knows. Xbox controllers are left to XInput (`read`). SDL
/// runs only while the menu shows, on the thread reading for it, its controllers heard whatever
/// window has the focus.
/// SDL's controllers in use on a thread, started where they weren't and let go after: the pause
/// menu's controllers and a game's controller (`Joystick`) can be read at once, on threads of their
/// own, so SDL is stopped whole only once the last of them lets go.
#[cfg(windows)]
mod sdl_use {
    use std::sync::Mutex;

    use sdl3_sys::everything::*;

    /// How many readers use SDL now; held while one starts or stops it.
    static USERS: Mutex<usize> = Mutex::new(0);

    pub(crate) struct SdlUse(SDL_InitFlags);

    impl SdlUse {
        /// SDL's `flags` started for a reader, its controllers heard whatever window has the focus;
        /// none where SDL can't start (said, for `who`).
        pub(crate) fn start(flags: SDL_InitFlags, who: &str) -> Option<SdlUse> {
            let mut users = USERS.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: SDL's controllers started, one reader at a time
            unsafe {
                SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
                if !SDL_InitSubSystem(flags) {
                    eprintln!("{who}: SDL didn't start ({})", std::ffi::CStr::from_ptr(SDL_GetError()).to_string_lossy());
                    return None;
                }
                // the controllers read as they stand, their events left unqueued
                SDL_SetGamepadEventsEnabled(false);
                SDL_SetJoystickEventsEnabled(false);
            }
            *users += 1;
            Some(SdlUse(flags))
        }
    }

    impl Drop for SdlUse {
        fn drop(&mut self) {
            let mut users = USERS.lock().unwrap_or_else(|e| e.into_inner());
            *users = users.saturating_sub(1);
            // SAFETY: the subsystems this reader started; SDL itself let go by the last reader
            unsafe {
                SDL_QuitSubSystem(self.0);
                if *users == 0 {
                    SDL_Quit();
                }
            }
        }
    }
}

#[cfg(windows)]
mod others {
    use sdl3_sys::everything::*;

    use super::sdl_use::SdlUse;
    use super::{Pad, axis};

    /// XInput's threshold for a trigger pulled (`TRIGGER_PULLED`, of 255), on SDL's scale of 32767.
    const TRIGGER_PULLED: i16 = 3855;

    pub(crate) struct Others {
        open: Vec<(SDL_JoystickID, *mut SDL_Gamepad)>,
        // dropped after the controllers are closed
        _sdl: SdlUse,
    }

    impl Others {
        /// None where SDL can't start: the Xbox controllers are read all the same.
        pub(crate) fn start() -> Option<Others> {
            let sdl = SdlUse::start(SDL_INIT_GAMEPAD, "the menu's controllers (Xbox controllers alone)")?;
            Some(Others { open: Vec::new(), _sdl: sdl })
        }

        /// Each controller SDL has now but the Xbox ones, as the web's standard layout has it.
        pub(crate) fn read(&mut self) -> Vec<Pad> {
            // SAFETY: SDL's controllers, on the thread that started it; its list of them freed
            unsafe {
                SDL_UpdateGamepads();
                let mut count = 0;
                let ids = SDL_GetGamepads(&mut count);
                let mut there = Vec::new();
                if !ids.is_null() {
                    for k in 0..usize::try_from(count).unwrap_or(0) {
                        there.push(*ids.add(k));
                    }
                    SDL_free(ids.cast());
                }
                self.open.retain(|&(id, pad)| {
                    let kept = there.contains(&id);
                    if !kept {
                        SDL_CloseGamepad(pad);
                    }
                    kept
                });
                for id in there {
                    if self.open.iter().any(|&(o, _)| o == id) {
                        continue;
                    }
                    let kind = SDL_GetGamepadTypeForID(id);
                    if kind == SDL_GAMEPAD_TYPE_XBOX360 || kind == SDL_GAMEPAD_TYPE_XBOXONE {
                        continue;
                    }
                    let pad = SDL_OpenGamepad(id);
                    if !pad.is_null() {
                        self.open.push((id, pad));
                    }
                }
                self.open.iter().map(|&(_, pad)| standard(pad)).collect()
            }
        }
    }

    impl Drop for Others {
        fn drop(&mut self) {
            // SAFETY: the controllers this opened, on the thread that opened them; SDL let go after
            // (`SdlUse`)
            unsafe {
                for &(_, pad) in &self.open {
                    SDL_CloseGamepad(pad);
                }
            }
        }
    }

    /// One of SDL's controllers in the web's standard layout: its buttons by where they sit (the
    /// bottom face button first, as A on an Xbox controller), its sticks down and right positive,
    /// as SDL counts them too.
    ///
    /// # Safety
    /// `pad` is a controller SDL opened, on its thread.
    unsafe fn standard(pad: *mut SDL_Gamepad) -> Pad {
        // SAFETY: as the caller promises
        let b = |button: SDL_GamepadButton| unsafe { SDL_GetGamepadButton(pad, button) };
        // SAFETY: as the caller promises
        let a = |which: SDL_GamepadAxis| unsafe { SDL_GetGamepadAxis(pad, which) };
        Pad {
            buttons: vec![
                b(SDL_GAMEPAD_BUTTON_SOUTH),
                b(SDL_GAMEPAD_BUTTON_EAST),
                b(SDL_GAMEPAD_BUTTON_WEST),
                b(SDL_GAMEPAD_BUTTON_NORTH),
                b(SDL_GAMEPAD_BUTTON_LEFT_SHOULDER),
                b(SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER),
                a(SDL_GAMEPAD_AXIS_LEFT_TRIGGER) > TRIGGER_PULLED,
                a(SDL_GAMEPAD_AXIS_RIGHT_TRIGGER) > TRIGGER_PULLED,
                b(SDL_GAMEPAD_BUTTON_BACK),
                b(SDL_GAMEPAD_BUTTON_START),
                b(SDL_GAMEPAD_BUTTON_LEFT_STICK),
                b(SDL_GAMEPAD_BUTTON_RIGHT_STICK),
                b(SDL_GAMEPAD_BUTTON_DPAD_UP),
                b(SDL_GAMEPAD_BUTTON_DPAD_DOWN),
                b(SDL_GAMEPAD_BUTTON_DPAD_LEFT),
                b(SDL_GAMEPAD_BUTTON_DPAD_RIGHT),
            ],
            axes: vec![axis(a(SDL_GAMEPAD_AXIS_LEFTX)), axis(a(SDL_GAMEPAD_AXIS_LEFTY)), axis(a(SDL_GAMEPAD_AXIS_RIGHTX)), axis(a(SDL_GAMEPAD_AXIS_RIGHTY))],
        }
    }
}

#[cfg(not(windows))]
mod others {
    pub(crate) struct Others;

    impl Others {
        pub(crate) fn start() -> Option<Others> {
            None
        }

        pub(crate) fn read(&mut self) -> Vec<super::Pad> {
            Vec::new()
        }
    }
}

/// One controller as VPX names it in its settings (`SDLJoy_<SDL's GUID>_<n>`, the n-th of that GUID
/// in SDL's order), read as VPX reads it through SDL's joysticks (its `SDLInputHandler`): a button by
/// its number, a hat's left, right, up or down from 0x100 (four to a hat), an axis from 0x200, its
/// value over 32768. Its GUID compared without the two bytes SDL makes from the controller's name,
/// which another SDL may name otherwise. Looked for again each second while it isn't there (switched
/// off, or not paired yet).
#[cfg(windows)]
pub(crate) mod joystick {
    use std::time::{Duration, Instant};

    use sdl3_sys::everything::*;

    use super::sdl_use::SdlUse;

    pub(crate) struct Joystick {
        /// Its GUID as SDL writes it, the name's two bytes left out, and which of that GUID it is.
        guid: String,
        index: usize,
        open: *mut SDL_Joystick,
        looked: Option<Instant>,
        /// When it was opened: until SDL has had its first report of it, its axes read as their
        /// middle, which a trigger mapped from a point below it would read as pressed.
        opened: Option<Instant>,
        // dropped after the controller is closed
        sdl: Option<SdlUse>,
    }

    /// A GUID as SDL writes it, its bytes 2 and 3 (made from the controller's name) left out.
    fn without_name(guid: &str) -> String {
        guid.char_indices().filter(|(i, _)| !(4..8).contains(i)).map(|(_, c)| c.to_ascii_lowercase()).collect()
    }

    /// VPX's name for a controller taken apart: its GUID, the name's bytes left out, and its number.
    pub(crate) fn parts(name: &str) -> Option<(String, usize)> {
        let rest = name.strip_prefix("SDLJoy_")?;
        let (guid, n) = rest.rsplit_once('_')?;
        (guid.len() == 32).then(|| (without_name(guid), n.parse().unwrap_or(1)))
    }

    impl Joystick {
        /// The controller VPX names `name`, read on this thread; none where the name isn't one of
        /// SDL's controllers or SDL can't start.
        pub(crate) fn new(name: &str) -> Option<Joystick> {
            let (guid, index) = parts(name)?;
            let sdl = SdlUse::start(SDL_INIT_JOYSTICK | SDL_INIT_GAMEPAD, "the game's controller")?;
            Some(Joystick { guid, index, open: std::ptr::null_mut(), looked: None, opened: None, sdl: Some(sdl) })
        }

        /// Whether the controller is there.
        pub(crate) fn found(&self) -> bool {
            !self.open.is_null()
        }

        /// The controller's state read afresh; it opened where it's come, closed where it's gone.
        pub(crate) fn update(&mut self) {
            // SAFETY: SDL's joysticks on the thread that started them for this reader
            unsafe {
                SDL_UpdateJoysticks();
                if !self.open.is_null() && !SDL_JoystickConnected(self.open) {
                    SDL_CloseJoystick(self.open);
                    self.open = std::ptr::null_mut();
                }
                if self.open.is_null() && self.looked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
                    self.looked = Some(Instant::now());
                    self.open = self.find();
                    self.opened = (!self.open.is_null()).then(Instant::now);
                }
            }
        }

        /// The controller among SDL's, opened: the `index`-th of its GUID in SDL's order, as VPX
        /// counts them.
        ///
        /// # Safety
        /// On the thread that started SDL for this reader.
        unsafe fn find(&self) -> *mut SDL_Joystick {
            let mut count = 0;
            // SAFETY: as the caller promises; SDL's list freed below
            let ids = unsafe { SDL_GetJoysticks(&mut count) };
            if ids.is_null() {
                return std::ptr::null_mut();
            }
            let mut seen = 0;
            let mut found = std::ptr::null_mut();
            for k in 0..usize::try_from(count).unwrap_or(0) {
                // SAFETY: an ID of SDL's list, its count as SDL gave it
                let id = unsafe { *ids.add(k) };
                let mut text = [0 as std::ffi::c_char; 33];
                // SAFETY: SDL writes a GUID's 32 characters and their end
                unsafe { SDL_GUIDToString(SDL_GetJoystickGUIDForID(id), text.as_mut_ptr(), 33) };
                // SAFETY: the text SDL wrote, ended
                let guid = unsafe { std::ffi::CStr::from_ptr(text.as_ptr()) }.to_string_lossy();
                if without_name(&guid) != self.guid {
                    continue;
                }
                seen += 1;
                if seen == self.index {
                    // SAFETY: one of SDL's controllers, closed by `update` or on drop
                    found = unsafe { SDL_OpenJoystick(id) };
                    break;
                }
            }
            // SAFETY: SDL's list, given back
            unsafe { SDL_free(ids.cast()) };
            found
        }

        /// Whether an element is pressed now: a button or a hat's direction held, an axis past its
        /// point (`axis`: the point, and whether it's pressed up to it).
        pub(crate) fn pressed(&self, element: u32, axis: Option<(f32, bool)>) -> bool {
            if self.open.is_null() || self.opened.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) {
                return false;
            }
            // SAFETY: the controller this opened, on its thread
            unsafe {
                match (element & 0xFF00, axis) {
                    (0x200, Some((point, reversed))) => {
                        let at = f32::from(SDL_GetJoystickAxis(self.open, (element & 0xFF) as i32)) / 32768.0;
                        if reversed { at <= point } else { at >= point }
                    }
                    (0x100, None) => {
                        let low = element & 0xFF;
                        let mask = [SDL_HAT_LEFT, SDL_HAT_RIGHT, SDL_HAT_UP, SDL_HAT_DOWN][(low % 4) as usize];
                        SDL_GetJoystickHat(self.open, (low / 4) as i32) & mask != 0
                    }
                    (0, None) => SDL_GetJoystickButton(self.open, element as i32),
                    _ => false,
                }
            }
        }

        /// Every controller SDL has now, by its own name and as VPX would name it, for the app's
        /// log where the one asked for isn't among them.
        pub(crate) fn there(&self) -> Vec<String> {
            let mut out = Vec::new();
            let mut count = 0;
            // SAFETY: SDL started for this reader, on its thread; its list freed below
            let ids = unsafe { SDL_GetJoysticks(&mut count) };
            if ids.is_null() {
                return out;
            }
            let mut guids: Vec<String> = Vec::new();
            for k in 0..usize::try_from(count).unwrap_or(0) {
                // SAFETY: an ID of SDL's list, its count as SDL gave it
                let id = unsafe { *ids.add(k) };
                let mut text = [0 as std::ffi::c_char; 33];
                // SAFETY: SDL writes a GUID's 32 characters and their end
                unsafe { SDL_GUIDToString(SDL_GetJoystickGUIDForID(id), text.as_mut_ptr(), 33) };
                // SAFETY: the text SDL wrote, ended
                let guid = unsafe { std::ffi::CStr::from_ptr(text.as_ptr()) }.to_string_lossy().into_owned();
                let n = 1 + guids.iter().filter(|g| **g == guid).count();
                // SAFETY: SDL's own text for the controller, or none
                let name = unsafe { SDL_GetJoystickNameForID(id) };
                // SAFETY: SDL's own text, ended
                let name = if name.is_null() { String::from("a controller") } else { unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned() };
                out.push(format!("{name} (SDLJoy_{guid}_{n})"));
                guids.push(guid);
            }
            // SAFETY: SDL's list, given back
            unsafe { SDL_free(ids.cast()) };
            out
        }

        /// SDL's name for the controller, where it's there.
        pub(crate) fn name(&self) -> Option<String> {
            if self.open.is_null() {
                return None;
            }
            // SAFETY: the controller this opened; its name SDL's own text, or none
            let name = unsafe { SDL_GetJoystickName(self.open) };
            // SAFETY: SDL's own text, ended
            (!name.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned())
        }
    }

    impl Drop for Joystick {
        fn drop(&mut self) {
            if !self.open.is_null() {
                // SAFETY: the controller this opened, on its thread
                unsafe { SDL_CloseJoystick(self.open) };
            }
            self.sdl.take();
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod joystick {
    pub(crate) struct Joystick;

    impl Joystick {
        pub(crate) fn new(_name: &str) -> Option<Joystick> {
            None
        }

        pub(crate) fn found(&self) -> bool {
            false
        }

        pub(crate) fn update(&mut self) {}

        pub(crate) fn pressed(&self, _element: u32, _axis: Option<(f32, bool)>) -> bool {
            false
        }

        pub(crate) fn name(&self) -> Option<String> {
            None
        }

        pub(crate) fn there(&self) -> Vec<String> {
            Vec::new()
        }
    }
}

/// Whether the controllers are being read now.
static READING: AtomicBool = AtomicBool::new(false);

/// Every controller XInput has, read as they come and go: a slot read each time while a controller
/// is in it, an empty one looked at again once a second, as XInput is slow to say a slot is empty.
/// Every one counts — a PC may have several paired, and a VR program's own emulated pad among them
/// — so the one in the player's hands is read whichever slot it's in.
pub(crate) struct AllPads {
    connected: [bool; 4],
    looked: [Option<Instant>; 4],
}

impl AllPads {
    pub(crate) fn new() -> AllPads {
        AllPads { connected: [false; 4], looked: [None; 4] }
    }

    /// The state of each controller there now.
    pub(crate) fn read(&mut self) -> Vec<Gamepad> {
        let now = Instant::now();
        let mut pads = Vec::new();
        for slot in 0..4 {
            let at = slot as usize;
            if !self.connected[at] && self.looked[at].is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
                continue;
            }
            self.looked[at] = Some(now);
            match read(slot) {
                Some(g) => {
                    self.connected[at] = true;
                    pads.push(g);
                }
                None => self.connected[at] = false,
            }
        }
        pads
    }
}

/// The controllers read for the window `label` while it shows, on a thread of their own, every
/// 8 ms, each change sent to it as `pads`: every controller connected, in the web's standard layout.
/// A window hidden, to show again, is sent nothing meanwhile.
pub fn read_for(app: &AppHandle, label: &'static str) {
    if READING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("vpi-pads".into()).spawn(move || {
        let shows = |app: &AppHandle| app.get_webview_window(label).is_some_and(|w| w.is_visible().unwrap_or(false));
        let mut all = AllPads::new();
        // SDL, for the controllers XInput doesn't list: started once the Xbox controllers are told,
        // so its start holds none of theirs up (`None` not yet started, `Some(None)` it couldn't)
        let mut others: Option<Option<others::Others>> = None;
        let mut last: Option<Vec<Pad>> = None;
        loop {
            while shows(&app) {
                let mut pads: Vec<Pad> = all.read().iter().map(standard).collect();
                if let Some(Some(o)) = others.as_mut() {
                    pads.extend(o.read());
                }
                if last.as_ref() != Some(&pads) {
                    let _ = app.emit_to(label, "pads", &pads);
                    last = Some(pads);
                }
                if others.is_none() {
                    others = Some(others::Others::start());
                    continue;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
            // SDL let go before another reader can start it: it starts and stops on one thread at a
            // time
            others = None;
            READING.store(false, Ordering::Release);
            // shown again just after the last look, before another reader was asked for: read on,
            // the page told the controllers afresh
            if !shows(&app) || READING.swap(true, Ordering::AcqRel) {
                break;
            }
            last = None;
        }
    });
    if spawned.is_err() {
        READING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_controller_in_the_webs_standard_layout() {
        // the pad pressed down, A held, the left stick pushed up and right, the right trigger pulled
        let g = Gamepad { buttons: 0x0002 | 0x1000, left_trigger: 0, right_trigger: 200, thumb_lx: 32767, thumb_ly: 32767, thumb_rx: 0, thumb_ry: -32768 };
        let p = standard(&g);
        let held: Vec<usize> = p.buttons.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i).collect();
        assert_eq!(held, [0, 7, 13]);
        assert_eq!(p.axes, [1.0, -1.0, 0.0, 1.0]);
    }

    /// The controllers XInput lists on this PC now, as the menu's page would get them:
    /// `cargo test -p app xinput_on_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn xinput_on_this_pc() {
        for slot in 0..4 {
            println!("slot {slot}: {:?}", read(slot).map(|g| standard(&g)));
        }
    }

    /// The controllers SDL reads for the menu beside XInput's on this PC, for a few seconds: press
    /// a PlayStation controller's buttons meanwhile. `cargo test -p app sdl_controllers_on_this_pc
    /// -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's controllers"]
    fn sdl_controllers_on_this_pc() {
        let Some(mut others) = super::others::Others::start() else {
            println!("SDL didn't start");
            return;
        };
        let mut last = None;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while std::time::Instant::now() < until {
            let pads = others.read();
            if last.as_ref() != Some(&pads) {
                println!("{} controller(s): {pads:?}", pads.len());
                last = Some(pads);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// VPX's name for a controller taken apart as `Joystick` finds it: the GUID without the two bytes
    /// SDL makes from the controller's name, and which of that GUID it is.
    #[cfg(windows)]
    #[test]
    fn a_controller_found_by_vpxs_name_for_it() {
        let (guid, n) = super::joystick::parts("SDLJoy_050057564c050000e60c000000006800_1").unwrap();
        assert_eq!((guid.as_str(), n), ("05004c050000e60c000000006800", 1));
        // another SDL naming it otherwise: the same controller
        assert_eq!(super::joystick::parts("SDLJoy_05001a2b4c050000e60c000000006800_2").unwrap(), (guid, 2));
        assert!(super::joystick::parts("Key").is_none() && super::joystick::parts("SDLJoy_short_1").is_none());
    }

    /// The controller VPX's settings name for a game (`VPI_JOYSTICK`, as `[Input]` `Devices` names it),
    /// read as a game is given it, for a few seconds: press its buttons meanwhile. `VPI_JOYSTICK=SDLJoy_
    /// <GUID>_1 cargo test -p app a_vpx_controller_on_this_pc -- --ignored --nocapture`
    #[cfg(windows)]
    #[test]
    #[ignore = "reads this PC's controllers"]
    fn a_vpx_controller_on_this_pc() {
        let name = std::env::var("VPI_JOYSTICK").expect("VPI_JOYSTICK");
        let Some(mut j) = super::joystick::Joystick::new(&name) else {
            println!("not one of SDL's controllers, or SDL didn't start");
            return;
        };
        j.update();
        println!("SDL has: {:?}", j.there());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut last = Vec::new();
        while std::time::Instant::now() < until {
            j.update();
            let mut held: Vec<String> = (0..32).filter(|&b| j.pressed(b, None)).map(|b| format!("button {b}")).collect();
            held.extend((0x100..0x110).filter(|&h| j.pressed(h, None)).map(|h| format!("hat {h:#x}")));
            held.extend((0x200..0x206).filter(|&a| j.pressed(a, Some((0.5, false))) || j.pressed(a, Some((-0.5, true)))).map(|a| format!("axis {a:#x}")));
            if held != last {
                println!("{:?}: {held:?}", j.name());
                last = held;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        println!("found: {}", j.found());
    }

    #[test]
    fn a_stick_left_alone_says_nothing() {
        let g = Gamepad { thumb_lx: 7000, thumb_ly: -7000, thumb_rx: 3000, thumb_ry: 0, ..Gamepad::default() };
        let p = standard(&g);
        assert_eq!(p.axes, [0.0, 0.0, 0.0, 0.0]);
        assert!(p.axes.iter().all(|a| a.is_sign_positive()));
        // pushed halfway: in twentieths
        assert_eq!(axis(16384), 0.5);
        assert_eq!(axis(-16384), -0.5);
    }
}
