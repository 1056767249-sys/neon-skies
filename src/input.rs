//! The buttons the game reads, through gizlet/device-input: the player's own
//! mapping everywhere, Gizlet OS's A/B setting, and the gizlet.io player's
//! state in a browser. The game never reads a key itself.

use gizlet_device_input::{Button, Input};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pad {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
}

impl Pad {
    fn button(self) -> Button {
        match self {
            Pad::Up => Button::Up,
            Pad::Down => Button::Down,
            Pad::Left => Button::Left,
            Pad::Right => Button::Right,
            Pad::A => Button::A,
            Pad::B => Button::B,
            Pad::X => Button::X,
            Pad::Y => Button::Y,
            Pad::L1 => Button::L1,
            Pad::R1 => Button::R1,
            Pad::L2 => Button::L2,
            Pad::R2 => Button::R2,
            Pad::Select => Button::Select,
            Pad::Start => Button::Start,
        }
    }
}

const DIRS: [Pad; 4] = [Pad::Up, Pad::Down, Pad::Left, Pad::Right];

/// The controls for one frame.
pub struct Controls {
    input: Input,
    frame: gizlet_device_input::Frame,
    held: [f32; 4],
    repeat: [bool; 4],
    stick: (f32, f32),
    /// Buttons pressed this frame, computed from the previous frame's state.
    pressed: [bool; 14],
    previous: [bool; 14],
    /// True when no real controller has ever been seen, so on-screen hints
    /// name the keyboard keys.
    keyboard_only: bool,
    /// Whether this slice of the frame may act on a button edge. A slow frame
    /// is caught up in several simulation slices, but a press happens once:
    /// letting every slice see it turns one tap into three or four menu steps.
    edges: Cell<bool>,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            input: Input::default(),
            frame: gizlet_device_input::Frame::default(),
            held: [0.0; 4],
            repeat: [false; 4],
            stick: (0.0, 0.0),
            pressed: [false; 14],
            previous: [false; 14],
            keyboard_only: true,
            edges: Cell::new(true),
        }
    }

    /// Reads this frame's controls. `dt` drives the menu auto-repeat.
    pub fn poll(&mut self, time: f64, dt: f32) {
        // A fresh poll starts a new frame, and the first slice of it owns the
        // frame's button edges.
        self.edges.set(true);
        self.frame = self.input.read(time, false);
        let all = [
            Pad::Up,
            Pad::Down,
            Pad::Left,
            Pad::Right,
            Pad::A,
            Pad::B,
            Pad::X,
            Pad::Y,
            Pad::L1,
            Pad::R1,
            Pad::L2,
            Pad::R2,
            Pad::Select,
            Pad::Start,
        ];
        self.previous = self.pressed;
        for (i, pad) in all.iter().enumerate() {
            // `active` also counts a tap released between two frames, so a
            // quick press is never lost.
            let now = self.frame.active(pad.button());
            self.pressed[i] = now && !self.previous[i];
        }
        if !self.frame.controllers.is_empty() {
            self.keyboard_only = false;
        }
        for (i, d) in DIRS.iter().enumerate() {
            let down = self.down(*d);
            let (held, fires) = repeat(self.held[i], down, dt);
            self.held[i] = held;
            self.repeat[i] = fires;
        }
        let (x, y) = self.frame.mapped.sticks[0];
        self.stick = if x.hypot(y) > 0.0 { (x, y) } else { (0.0, 0.0) };
    }

    /// Opens a simulation slice of the frame being processed. Only the first
    /// slice of a poll sees presses and auto-repeats; the rest get the held
    /// state only, which is what flight and firing need. Returns whether this
    /// slice is the first.
    pub fn slice(&self, first: bool) -> bool {
        self.edges.set(first);
        first
    }

    pub fn down(&self, b: Pad) -> bool {
        self.frame.mapped.down(b.button())
    }

    pub fn pressed(&self, b: Pad) -> bool {
        self.edges.get() && self.pressed[b as usize]
    }

    /// Pressed, or repeating while held: for menu directions. Both are edge
    /// events, so only the first slice of a frame sees them.
    pub fn nav(&self, b: Pad) -> bool {
        if !self.edges.get() {
            return false;
        }
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    /// The flying direction: the stick when it is pushed, else the D-pad.
    pub fn movement(&self) -> (f32, f32) {
        if self.stick != (0.0, 0.0) {
            return self.stick;
        }
        let mut x: f32 = 0.0;
        let mut y: f32 = 0.0;
        if self.down(Pad::Left) {
            x -= 1.0;
        }
        if self.down(Pad::Right) {
            x += 1.0;
        }
        if self.down(Pad::Up) {
            y -= 1.0;
        }
        if self.down(Pad::Down) {
            y += 1.0;
        }
        let l = x.hypot(y);
        if l > 0.0 {
            (x / l, y / l)
        } else {
            (0.0, 0.0)
        }
    }

    /// The key name to show for a button when only a keyboard is in use.
    pub fn key_label(&self, b: Pad) -> &'static str {
        let target = b.button() as usize;
        let keys = self.input.config.keys_for(target);
        match keys.first().copied() {
            Some("ArrowUp") => "↑",
            Some("ArrowDown") => "↓",
            Some("ArrowLeft") => "←",
            Some("ArrowRight") => "→",
            Some("Space") => "Space",
            Some("Enter") => "Enter",
            Some("Backspace") => "Bksp",
            Some("KeyP") => "P",
            Some("KeyO") => "O",
            Some("KeyK") => "K",
            Some("KeyJ") => "J",
            Some("KeyI") => "I",
            Some("KeyU") => "U",
            Some("KeyQ") => "Q",
            Some("KeyE") => "E",
            Some("KeyZ") => "Z",
            Some("KeyC") => "C",
            Some(other) => other,
            None => "",
        }
    }

    pub fn keyboard_only(&self) -> bool {
        self.keyboard_only
    }
}

/// Menu auto-repeat for one direction: how long it has now been held, and
/// whether it repeats this frame. It repeats only while still held, first
/// after 0.38 s and then every 0.11 s.
fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.38;
    const EVERY: f32 = 0.11;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

#[cfg(test)]
mod tests {
    use super::{repeat, Controls, Pad};

    /// Counts repeats over `frames` held frames, then one released frame.
    fn run(frames: usize) -> (usize, bool) {
        let (mut held, mut n) = (0.0, 0);
        for _ in 0..frames {
            let (h, fires) = repeat(held, true, 1.0 / 60.0);
            held = h;
            n += fires as usize;
        }
        (n, repeat(held, false, 1.0 / 60.0).1)
    }

    #[test]
    fn repeats_while_held_only() {
        assert_eq!(run(20).0, 0, "no repeat before 0.38 s");
        let (n, on_release) = run(60);
        assert!((5..=6).contains(&n), "about one repeat per 0.11 s after 0.38 s, got {n}");
        assert!(!on_release, "releasing a held direction must not step the menu");
    }

    #[test]
    fn a_short_tap_does_not_repeat() {
        let (n, _) = run(3);
        assert_eq!(n, 0);
    }

    /// A slow frame is caught up in several slices. The tap that opened it
    /// belongs to the first slice only, or the focus jumps that many rows.
    #[test]
    fn a_tap_is_seen_by_one_slice_only() {
        let mut c = Controls::new();
        c.pressed[Pad::A as usize] = true;
        let seen = (0..4)
            .filter(|i| {
                c.slice(*i == 0);
                c.pressed(Pad::A)
            })
            .count();
        assert_eq!(seen, 1);
    }

    /// Holding a direction still flies the ship on every slice, since that is
    /// held state rather than an edge.
    #[test]
    fn holding_is_not_an_edge() {
        let c = Controls::new();
        c.slice(false);
        assert!(!c.pressed(Pad::A));
        assert!(!c.nav(Pad::Down));
        assert_eq!(c.movement(), (0.0, 0.0));
    }
}
