//! Which way the player is holding.
//!
//! Some terminals report key releases. Apple Terminal only repeats a held key,
//! so there a key counts as held until its repeats stop coming.

use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

type Dir = (i8, i8);

/// The shortest run a tap gives, so it is never lost between two server ticks.
const TAP: Duration = Duration::from_millis(80);

struct Held {
    dir: Dir,
    last: Instant,
    /// When to let go; `None` waits for the release.
    until: Option<Instant>,
    /// Fast events in a row, for terminals without releases.
    quick: u8,
}

pub struct Pad {
    held: Vec<Held>,
    sent: Dir,
    /// When it was sent.
    at: Instant,
    releases: bool,
    /// The system's key repeat: time before the first repeat, and between the rest.
    first: Duration,
    again: Duration,
}

/// The number at the end of what a command prints.
fn ask(command: &str, args: &[&str]) -> Option<u64> {
    let out = Command::new(command).args(args).stdin(Stdio::null()).output().ok()?;
    String::from_utf8(out.stdout).ok()?.split_whitespace().last()?.parse().ok()
}

/// How long the system waits before repeating a held key, and between repeats.
fn repeats() -> (Duration, Duration) {
    let (first, again) = if cfg!(target_os = "macos") {
        // In sixtieths of a second.
        let ms = |name, default| ask("defaults", &["read", "-g", name]).unwrap_or(default) * 1000 / 60;
        (ms("InitialKeyRepeat", 25), ms("KeyRepeat", 6))
    } else {
        let ms = |name, default| {
            ask("gsettings", &["get", "org.gnome.desktop.peripherals.keyboard", name]).unwrap_or(default)
        };
        (ms("delay", 500), ms("repeat-interval", 33))
    };
    (Duration::from_millis(first.clamp(16, 1000)), Duration::from_millis(again.clamp(16, 1000)))
}

fn direction(code: KeyCode) -> Option<Dir> {
    Some(match code {
        KeyCode::Up | KeyCode::Char('w' | 'W') => (0, -1),
        KeyCode::Down | KeyCode::Char('s' | 'S') => (0, 1),
        KeyCode::Left | KeyCode::Char('a' | 'A') => (-1, 0),
        KeyCode::Right | KeyCode::Char('d' | 'D') => (1, 0),
        _ => return None,
    })
}

impl Pad {
    pub fn new(releases: bool) -> Self {
        let (first, again) = if releases { (Duration::ZERO, Duration::ZERO) } else { repeats() };
        Self { held: vec![], sent: (0, 0), at: Instant::now(), releases, first, again }
    }

    /// Another key stops the repeats of the one held, so keep running for a moment.
    pub fn interrupted(&mut self, now: Instant) {
        if !self.releases {
            for h in &mut self.held {
                h.until = h.until.map(|t| t.max(now + self.first));
            }
        }
    }

    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// Takes a key event; false if it is not a direction.
    pub fn key(&mut self, key: KeyEvent, now: Instant) -> bool {
        let Some(dir) = direction(key.code) else { return false };
        let old = self.held.iter().position(|h| h.dir == dir);
        if !self.releases {
            let slack = Duration::from_millis(60);
            let old = old.map(|i| self.held.swap_remove(i)).filter(|h| h.until.is_none_or(|t| now <= t));
            let gap = old.as_ref().map(|h| now - h.last);
            let quick = match (gap, &old) {
                (Some(gap), Some(h)) if gap <= self.again + slack => h.quick.saturating_add(1),
                // About the system's first delay after a press: the key is held.
                (Some(gap), _) if gap >= self.first * 4 / 5 => 2,
                _ => 0,
            };
            let wait = if quick >= 2 { self.again } else { self.first };
            // Only the newest key repeats, so an older one says nothing more.
            self.held = vec![Held { dir, last: now, until: Some(now + wait + slack), quick }];
        } else if key.kind == KeyEventKind::Release {
            if let Some(i) = old {
                self.held[i].until = Some(self.held[i].last + TAP);
            }
        } else if key.kind == KeyEventKind::Press || old.is_none() {
            self.held.retain(|h| h.dir != dir);
            self.held.push(Held { dir, last: now, until: None, quick: 0 });
        }
        true
    }

    /// The direction to send, when it is not the one sent last.
    /// Repeated every second, so the server knows we are still here.
    pub fn changed(&mut self, now: Instant) -> Option<Dir> {
        self.held.retain(|h| h.until.is_none_or(|t| now < t));
        // The newest key wins when two point opposite ways.
        let newest = |f: fn(Dir) -> i8| self.held.iter().rev().map(|h| f(h.dir)).find(|v| *v != 0).unwrap_or(0);
        let dir = (newest(|d| d.0), newest(|d| d.1));
        (dir != self.sent || now.saturating_duration_since(self.at) >= Duration::from_secs(1)).then(|| {
            (self.sent, self.at) = (dir, now);
            dir
        })
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyModifiers;

    use super::*;

    fn pad(releases: bool) -> Pad {
        let ms = Duration::from_millis;
        let at = Instant::now() + Duration::from_secs(60);
        Pad { held: vec![], sent: (0, 0), at, releases, first: ms(400), again: ms(90) }
    }

    fn key(c: char, kind: KeyEventKind) -> KeyEvent {
        KeyEvent::new_with_kind(KeyCode::Char(c), KeyModifiers::NONE, kind)
    }

    #[test]
    fn releases_give_diagonals_and_fall_back_to_the_key_still_down() {
        let (mut p, t) = (pad(true), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        p.key(key('w', KeyEventKind::Press), at(0));
        assert_eq!(p.changed(at(0)), Some((0, -1)));
        p.key(key('d', KeyEventKind::Press), at(200));
        assert_eq!(p.changed(at(200)), Some((1, -1)));
        p.key(key('w', KeyEventKind::Release), at(400));
        assert_eq!(p.changed(at(400)), Some((1, 0)));
        p.key(key('d', KeyEventKind::Release), at(500));
        assert_eq!(p.changed(at(500)), Some((0, 0)));
    }

    #[test]
    fn a_short_tap_still_moves() {
        let (mut p, t) = (pad(true), Instant::now());
        p.key(key('w', KeyEventKind::Press), t);
        p.key(key('w', KeyEventKind::Release), t + Duration::from_millis(5));
        assert_eq!(p.changed(t + Duration::from_millis(6)), Some((0, -1)));
        assert_eq!(p.changed(t + TAP), Some((0, 0)));
    }

    #[test]
    fn without_releases_holding_never_stutters_and_stops_soon_after_the_last_repeat() {
        let (mut p, t) = (pad(false), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        p.key(key('w', KeyEventKind::Press), at(0));
        assert_eq!(p.changed(at(0)), Some((0, -1)));
        // Leave the every-second repeat out of this.
        p.at = at(60_000);
        for ms in (0..20).map(|n| 400 + n * 90) {
            assert_eq!(p.changed(at(ms)), None, "stopped at {ms}");
            p.key(key('w', KeyEventKind::Press), at(ms));
        }
        let last = 400 + 19 * 90;
        assert_eq!(p.changed(at(last + 140)), None);
        assert_eq!(p.changed(at(last + 151)), Some((0, 0)));
    }

    #[test]
    fn the_direction_is_repeated_every_second() {
        let (mut p, t) = (pad(true), Instant::now());
        p.at = t;
        assert_eq!(p.changed(t + Duration::from_millis(900)), None);
        assert_eq!(p.changed(t + Duration::from_millis(1000)), Some((0, 0)));
        assert_eq!(p.changed(t + Duration::from_millis(1100)), None);
    }

    #[test]
    fn without_releases_the_newest_key_turns_at_once() {
        let (mut p, t) = (pad(false), Instant::now());
        p.key(key('w', KeyEventKind::Press), t);
        p.changed(t);
        p.key(key('d', KeyEventKind::Press), t + Duration::from_millis(50));
        assert_eq!(p.changed(t + Duration::from_millis(50)), Some((1, 0)));
    }
}
