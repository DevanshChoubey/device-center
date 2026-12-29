//! Typing for an action: a text, or keys one after the other, into the program in front; and a click, the wheel or a move of the pointer.
//!
//! - Linux on Wayland: the desktop's `RemoteDesktop` portal (`portal`). The desktop asks the person once, in its own window.
//! - Linux on X11: the `XTest` extension (`x11`).
//! - Windows: `SendInput`. A program that runs as administrator does not get it, and Windows does not say so.
//! - macOS: `CGEvent`, once the person has allowed it under Accessibility.
//!
//! [`play`] keeps the rules for all of them (they are [`Hands`]): nothing starts while the person holds Shift, Ctrl, Alt or
//! the logo key, which would change what is typed; every key is let go, also when it is stopped or fails; what takes
//! longer than [`LONGEST`] is not begun, and what has begun is finished unless it hangs; and a text is typed only when every letter of it can be.
//! They hold for the pointer, too: a click with Ctrl held is another one, and a button is let go like a key. Nothing of what is typed is ever logged.

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{PointerStep, PointerWork};

use crate::DesktopError;

#[cfg(target_os = "linux")]
mod layout;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(all(test, target_os = "linux"))]
pub(crate) use layout::tests::TWO as TWO_LAYOUTS;
#[cfg(target_os = "linux")]
pub(crate) use layout::{Layout, MAX_LAYOUT, code_of};

/// The longest that one action may take, as worked out from its waits.
pub const LONGEST: Duration = Duration::from_secs(30);
/// One key that takes so much longer than it should is a hang.
const HANG: Duration = Duration::from_secs(10);
/// The end in any case: ten times what an action may take.
const HARD_END: Duration = Duration::from_secs(300);
/// How long it waits for the person to let go of Shift and the like.
const LET_GO: Duration = Duration::from_secs(5);
/// How long a key is down, and the rest after a letter of a text.
const DOWN: Duration = Duration::from_millis(10);
const BETWEEN: Duration = Duration::from_millis(4);
/// The rest after a click or a step of the wheel: two clicks are a double click, and every program sees both.
const AFTER_CLICK: Duration = Duration::from_millis(60);
/// How often a wait looks whether it is to stop.
const LOOK: Duration = Duration::from_millis(10);

/// What to type.
#[derive(Clone, PartialEq, Eq)]
pub enum Job {
    /// A text; a new line presses Enter and a tab Tab.
    Text(String),
    /// Keys, each with the wait after it, all of it so many times.
    Keys(Vec<(KeyStroke, Duration)>, u8),
    /// Something with the pointer.
    Pointer(PointerWork),
}

#[cfg(target_os = "linux")]
impl Job {
    /// How many letters or keys it has.
    fn len(&self) -> usize {
        match self {
            Self::Text(text) => text.chars().count(),
            Self::Keys(keys, times) => keys.len().saturating_mul((*times).into()),
            Self::Pointer(work) => work.steps().map_or(0, |(_, times)| times.into()),
        }
    }
}

impl fmt::Debug for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "<a text>",
            Self::Keys(..) => "<keys>",
            Self::Pointer(_) => "<the pointer>",
        })
    }
}

/// Ends what plays, from any thread.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// Asks it to end. Every key is let go first.
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether it was asked.
    #[must_use]
    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// How far it came. The system took the keys; no system says what the program in front made of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Played {
    /// How many letters or keys were handed to the system.
    pub done: usize,
    /// Of how many.
    pub of: usize,
}

/// Why nothing, or not all, was typed. Never what.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TypeError {
    /// This desktop does not let apps type.
    #[error("this desktop does not let apps type")]
    NotOffered,
    /// The person has not allowed it, or not yet.
    #[error("typing is not allowed yet")]
    NotAllowed,
    /// The keyboard layout in use lacks a letter or key. Nothing was typed.
    #[error("the keyboard layout in use does not have every letter")]
    Layout,
    /// The desktop showed its window first. The person was elsewhere for a moment, so another program can be in front. Nothing was
    /// typed.
    #[error("the desktop asked first")]
    Asked,
    /// It takes longer than [`LONGEST`]. Nothing was typed.
    #[error("it takes longer than 30 seconds")]
    TooLong,
    /// Caps Lock is on, and what it does to a letter of the text is not certain. Nothing was typed.
    #[error("Caps Lock is on")]
    CapsLock,
    /// Shift, Ctrl, Alt or the logo key was held all the time. Nothing was typed.
    #[error("Shift, Ctrl, Alt or the logo key was held down")]
    Held,
    /// The computer hung or slept in the middle, so the rest was left out: another window can be in front by then.
    #[error("it took much too long")]
    Hung(Played),
    /// The system failed. Keys may have been typed before that.
    #[error(transparent)]
    Desktop(#[from] DesktopError),
}

/// The keys of one system, for one action. Dropping it lets everything go.
pub trait Hands {
    /// A letter or key as the system wants it.
    type Stroke;

    /// The strokes for a text.
    ///
    /// # Errors
    /// [`TypeError::Layout`] when one letter cannot be typed.
    fn letters(&mut self, text: &str) -> Result<Vec<Self::Stroke>, TypeError>;

    /// The stroke for a key with what is held.
    ///
    /// # Errors
    /// [`TypeError::Layout`] when there is no such key.
    fn key(&mut self, key: KeyStroke) -> Result<Self::Stroke, TypeError>;

    /// The stroke for one step of the pointer. A step of the wheel and a move are done by [`Self::down`] alone.
    ///
    /// # Errors
    /// When the system does not say what it needs.
    fn pointer(&mut self, step: PointerStep) -> Result<Self::Stroke, TypeError>;

    /// Whether the person holds Shift, Ctrl, Alt or the logo key now.
    ///
    /// # Errors
    /// When the system does not say.
    fn held(&mut self) -> Result<bool, TypeError>;

    /// Presses it, with what is held.
    ///
    /// # Errors
    /// When the system does not take it.
    fn down(&mut self, stroke: &Self::Stroke) -> Result<(), TypeError>;

    /// Lets it go, with what was held.
    ///
    /// # Errors
    /// When the system does not take it.
    fn up(&mut self, stroke: &Self::Stroke) -> Result<(), TypeError>;
}

/// What the player tells while it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The person holds a key that would change what is typed.
    LetGo,
    /// It types.
    Typing,
}

/// The time and resting, which the tests have of their own: a busy computer rests much longer than it is asked to.
trait Clock {
    /// The time since some start.
    fn now(&self) -> Duration;

    /// Rests for at least `wait`.
    fn sleep(&self, wait: Duration);
}

struct Real(Instant);

impl Clock for Real {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

/// Rests for `wait`, unless it is to stop. Whether to go on.
fn rest(clock: &dyn Clock, wait: Duration, stop: &Stop) -> bool {
    let until = clock.now().saturating_add(wait);
    loop {
        if stop.is_asked() {
            return false;
        }
        let left = until.saturating_sub(clock.now());
        if left.is_zero() {
            return true;
        }
        clock.sleep(left.min(LOOK));
    }
}

#[cfg(target_os = "linux")]
fn after(wait: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(wait).unwrap_or(now)
}

/// Plays `job` with `hands`. When `stop` is asked, it ends early, and what is returned says how far it came.
///
/// # Errors
/// [`TypeError`]. Every key is let go then, as far as the system still takes it.
pub fn play<H: Hands>(
    hands: &mut H,
    job: &Job,
    stop: &Stop,
    tell: &dyn Fn(Stage),
) -> Result<Played, TypeError> {
    play_by(&Real(Instant::now()), hands, job, stop, tell)
}

fn play_by<H: Hands>(
    clock: &dyn Clock,
    hands: &mut H,
    job: &Job,
    stop: &Stop,
    tell: &dyn Fn(Stage),
) -> Result<Played, TypeError> {
    // All of it is looked up first, so that nothing is typed when one letter is missing.
    let (strokes, times) = match job {
        Job::Text(text) => {
            let letters = hands.letters(text)?.into_iter();
            (letters.map(|s| (s, BETWEEN)).collect::<Vec<_>>(), 1)
        }
        Job::Keys(keys, times) => {
            let mut all = Vec::with_capacity(keys.len());
            for (key, wait) in keys {
                all.push((hands.key(*key)?, *wait));
            }
            (all, *times)
        }
        Job::Pointer(work) => {
            // The library keeps none that is too much.
            let (part, times) = work.steps().ok_or(TypeError::TooLong)?;
            (vec![(hands.pointer(part)?, AFTER_CLICK)], times)
        }
    };
    let of = strokes.len().saturating_mul(times.into());
    let mut played = Played { done: 0, of };
    let once: Duration = strokes
        .iter()
        .map(|(_, wait)| DOWN.saturating_add(*wait))
        .sum();
    if once.saturating_mul(times.into()) > LONGEST {
        return Err(TypeError::TooLong);
    }
    if !let_go(clock, hands, stop, tell)? {
        return Ok(played);
    }
    tell(Stage::Typing);
    // It fits, so once it has begun it is finished, also by a computer that rests much longer than it is asked to: half a text is
    // worse than a slow one. What ends it is a hang.
    let began = clock.now();
    for _ in 0..times {
        for (stroke, wait) in &strokes {
            if stop.is_asked() {
                return Ok(played);
            }
            let at = clock.now();
            if at.saturating_sub(began) >= HARD_END {
                return Err(TypeError::Hung(played));
            }
            // A stop waits these few milliseconds: the key goes up in any case.
            Pressed::press(hands, stroke, clock)?;
            played.done = played.done.saturating_add(1);
            if !rest(clock, *wait, stop) {
                return Ok(played);
            }
            let took = clock.now().saturating_sub(at);
            let over = took.saturating_sub(DOWN).saturating_sub(*wait);
            if over >= HANG && played.done < of {
                // As when the computer slept: another window can be in front now.
                return Err(TypeError::Hung(played));
            }
        }
    }
    Ok(played)
}

/// A key or button that is down. It goes up when this ends, also when the thread breaks in between.
struct Pressed<'a, H: Hands> {
    hands: &'a mut H,
    stroke: &'a H::Stroke,
    down: bool,
}

impl<'a, H: Hands> Pressed<'a, H> {
    /// Presses `stroke`, and lets it go after a moment.
    fn press(hands: &'a mut H, stroke: &'a H::Stroke, clock: &dyn Clock) -> Result<(), TypeError> {
        // Before it is pressed: what the system did with one that failed is not known.
        let mut pressed = Self {
            hands,
            stroke,
            down: true,
        };
        let down = pressed.hands.down(stroke);
        if down.is_ok() {
            clock.sleep(DOWN);
        }
        down.and(pressed.let_go())
    }

    fn let_go(&mut self) -> Result<(), TypeError> {
        self.down = false;
        self.hands.up(self.stroke)
    }
}

impl<H: Hands> Drop for Pressed<'_, H> {
    fn drop(&mut self) {
        if self.down {
            // The thread breaks: nobody is there to hear how this went.
            let _up = self.let_go();
        }
    }
}

/// Waits until the person holds nothing that would change the keys. Whether to go on.
fn let_go<H: Hands>(
    clock: &dyn Clock,
    hands: &mut H,
    stop: &Stop,
    tell: &dyn Fn(Stage),
) -> Result<bool, TypeError> {
    let until = clock.now().saturating_add(LET_GO);
    let mut told = false;
    while hands.held()? {
        if !told {
            tell(Stage::LetGo);
            told = true;
        }
        if clock.now() >= until {
            return Err(TypeError::Held);
        }
        if !rest(clock, LOOK, stop) {
            return Ok(false);
        }
    }
    Ok(!stop.is_asked())
}

/// How typing stands on this system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// It can type at once.
    Given,
    /// The person has to allow it first.
    ToAsk,
    /// This desktop does not let apps type.
    NotOffered,
}

/// For what the person's leave is. A Linux desktop on Wayland is asked for each by itself; for the other systems it is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Typing.
    Keys,
    /// The pointer.
    Pointer,
}

impl Job {
    /// What it uses.
    #[must_use]
    pub fn uses(&self) -> Use {
        match self {
            Self::Text(_) | Self::Keys(..) => Use::Keys,
            Self::Pointer(_) => Use::Pointer,
        }
    }
}

/// Whether an X11 desktop is in use: one on Wayland also has an X server, which only reaches old programs.
#[cfg(target_os = "linux")]
pub(crate) fn on_x11() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    !set("WAYLAND_DISPLAY") && set("DISPLAY")
}

/// How typing stands here. `dir` is the app's data folder, where the leave of a Linux desktop is kept. It can wait for the
/// desktop: not for the UI thread.
#[must_use]
pub fn leave(dir: &Path, of: Use) -> Leave {
    #[cfg(target_os = "linux")]
    {
        if on_x11() {
            return x11::Server::connect().map_or(Leave::NotOffered, |_| Leave::Given);
        }
        portal::leave(dir, of)
    }
    #[cfg(windows)]
    {
        let _ = (dir, of);
        Leave::Given
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (dir, of);
        macos::Posted::new().map_or(Leave::ToAsk, |_| Leave::Given)
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = (dir, of);
        Leave::NotOffered
    }
}

/// Has the system ask the person for leave: a Linux desktop in its own window, for as long as they take. A Mac opens its
/// settings, where the person allows it; [`leave`] then says so.
///
/// # Errors
/// [`TypeError::NotAllowed`] when it is not given.
pub fn ask(dir: &Path, of: Use) -> Result<(), TypeError> {
    #[cfg(target_os = "linux")]
    if !on_x11() {
        return portal::ask(dir, of);
    }
    #[cfg(target_os = "macos")]
    dc_desktop_macos::typing::ask();
    match leave(dir, of) {
        Leave::Given => Ok(()),
        Leave::ToAsk => Err(TypeError::NotAllowed),
        Leave::NotOffered => Err(TypeError::NotOffered),
    }
}

/// Whether the leave to type is one this app keeps, so that the person can take it back here.
#[must_use]
pub fn can_forget() -> bool {
    #[cfg(target_os = "linux")]
    return !on_x11();
    #[cfg(not(target_os = "linux"))]
    false
}

/// Forgets the leaves of a Linux desktop, for typing and for the pointer: without them the desktop asks the person again.
pub fn forget(dir: &Path) {
    #[cfg(target_os = "linux")]
    portal::forget(dir);
    #[cfg(not(target_os = "linux"))]
    let _ = dir;
}

/// Types `job` into the program in front, with this system's keys. It takes as long as that takes: on a thread of its own.
///
/// # Errors
/// [`TypeError`], as of [`play`].
pub fn run(dir: &Path, job: &Job, stop: &Stop, tell: &dyn Fn(Stage)) -> Result<Played, TypeError> {
    #[cfg(target_os = "linux")]
    {
        if on_x11() {
            return play(&mut x11::Server::connect()?, job, stop, tell);
        }
        let patience = crate::xdp::Patience::until(after(LONGEST), stop.clone());
        match portal::Lent::take(dir, job.uses(), &patience) {
            Ok(mut lent) => play(&mut lent, job, stop, tell),
            // Asked to stop while the desktop showed its window.
            Err(_) if stop.is_asked() => Ok(Played {
                done: 0,
                of: job.len(),
            }),
            Err(error) => Err(error),
        }
    }
    #[cfg(windows)]
    {
        let _ = dir;
        play(&mut windows::Injected::default(), job, stop, tell)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = dir;
        play(&mut macos::Posted::new()?, job, stop, tell)
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = (dir, job, stop, tell);
        Err(TypeError::NotOffered)
    }
}

#[cfg(test)]
mod tests;
