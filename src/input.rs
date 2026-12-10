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

/// The shortest gap between two accepted presses of one button: a human tap
/// is never quicker, and anything that reports the same press twice is.
const DEBOUNCE: f64 = 0.09;

/// The controls for one frame.
pub struct Controls {
    input: Input,
    frame: gizlet_device_input::Frame,
    held: [f32; 4],
    repeat: [bool; 4],
    stick: (f32, f32),
    /// Buttons whose press this frame was accepted, after the debounce.
    pressed: [bool; 14],
    /// Whether each button was active at the previous poll, so an edge is the
    /// moment it became active.
    previous: [bool; 14],
    /// When each button's press was last accepted, in seconds.
    accepted: [f64; 14],
    /// Whether each button has been released since that press. A switch that
    /// bounces, or a driver that reports one press more than once, otherwise
    /// steps a menu several rows for a single tap.
    armed: [bool; 14],
    /// Presses dropped as duplicates, shown in the settings.
    dupes: Cell<u32>,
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
            accepted: [-1.0; 14],
            armed: [true; 14],
            dupes: Cell::new(0),
            keyboard_only: true,
            edges: Cell::new(true),
        }
    }

    /// Reads this frame's controls. `dt` drives the menu auto-repeat.
    pub fn poll(&mut self, time: f64, dt: f32) {
        // A fresh poll starts a new frame, and the first slice of it owns the
        // frame's button edges.
        self.edges.set(true);
        let frame = self.input.read(time, false);
        self.ingest(time, dt, frame);
    }

    /// Turns one frame of device state into presses, repeats and a direction.
    /// It is the whole of `poll` but the reading, so a test can feed it.
    fn ingest(&mut self, time: f64, dt: f32, frame: gizlet_device_input::Frame) {
        self.frame = frame;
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
        for (i, pad) in all.iter().enumerate() {
            // `active` also counts a tap released between two frames, so a
            // quick press is never lost.
            let now = self.frame.active(pad.button());
            let edge = now && !self.previous[i];
            self.previous[i] = now;
            if !now {
                self.armed[i] = true;
            }
            // One press, one step: a second edge for the same button within
            // the gap -- bounce, a driver reporting the press twice, or the
            // repeat of a switch that never quite released -- is dropped.
            let fresh = fresh(edge, self.armed[i], self.accepted[i], time);
            if edge && !fresh {
                self.dupes.set(self.dupes.get() + 1);
            }
            if fresh {
                self.accepted[i] = time;
                self.armed[i] = false;
            }
            self.pressed[i] = fresh;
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

    /// Presses the debounce dropped as duplicates, since the game started.
    pub fn dupes(&self) -> u32 {
        self.dupes.get()
    }

    /// The test-only entry to the frame's junction: a press with no device.
    #[cfg(test)]
    pub fn fake_press(&mut self, b: Pad) {
        self.pressed[b as usize] = true;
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

/// Whether an edge is a press to act on, rather than the same press arriving
/// again: it must be a real rising edge, the button must have been released
/// since, and enough time must have passed.
fn fresh(edge: bool, armed: bool, since: f64, time: f64) -> bool {
    edge && armed && time - since >= DEBOUNCE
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
    use super::{fresh, repeat, Controls, Pad};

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

    /// One physical press that a switch or a driver reports more than once is
    /// one press. A real second tap, after the button came up, still counts.
    #[test]
    fn a_press_reported_twice_is_one_press() {
        assert!(fresh(true, true, -1.0, 10.0), "the first press is taken");
        // Reported again 16 ms later, without ever being released.
        assert!(!fresh(true, false, 10.0, 10.016));
        assert!(!fresh(true, false, 10.0, 10.080));
        // Released, then pressed again a fifth of a second later.
        assert!(fresh(true, true, 10.0, 10.200));
    }

    /// The whole path: one tap arrives as one press, and a switch that
    /// bounces -- down, up, down again within a few milliseconds -- still
    /// steps the menu once.
    #[test]
    fn a_tap_reported_four_times_is_one_press() {
        use gizlet_device_input::{Button, Frame};
        // A driver that reports the tap on four frames in a row: not four
        // edges at all, since the button never came up.
        let mut c = Controls::new();
        let mut hits = 0;
        for i in 0..4 {
            let mut f = Frame::default();
            f.presses[Button::Down as usize] = true;
            c.ingest(10.0 + i as f64 * 0.033, 0.033, f);
            hits += c.pressed(Pad::Down) as usize;
        }
        assert_eq!(hits, 1, "one tap, reported on four frames");

        // A switch that bounces: four down/up cycles 10 ms apart.
        let mut c = Controls::new();
        let mut hits = 0;
        for i in 0..4 {
            let mut down = Frame::default();
            down.mapped.buttons[Button::Down as usize] = true;
            c.ingest(10.0 + i as f64 * 0.010, 0.010, down);
            hits += c.pressed(Pad::Down) as usize;
            c.ingest(10.005 + i as f64 * 0.010, 0.005, Frame::default());
        }
        assert_eq!(hits, 1, "a bouncing switch is one press");
        assert_eq!(c.dupes(), 3, "the bounces are counted, not acted on");

        // Once it has settled, the next real tap is a real tap.
        c.ingest(10.30, 0.033, Frame::default());
        let mut f = Frame::default();
        f.mapped.buttons[Button::Down as usize] = true;
        c.ingest(10.50, 0.033, f);
        assert!(c.pressed(Pad::Down), "a later tap still counts");
    }
}
