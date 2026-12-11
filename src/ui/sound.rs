//! Chiptune sounds, synthesized at startup and played by the system's player.

use std::{collections::HashMap, f32::consts::TAU, fs, path::PathBuf, sync::Arc};

use self::player::Player;
use crate::game::{Game, Phase};

const RATE: f32 = 22_050.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Fx {
    Pick,
    Deliver,
    Bump,
    Boom,
    Event,
    Power,
    Freeze,
    Gold,
    Beep,
    Go,
    End,
    Music,
    /// The music for the end of a round.
    Fast,
}

pub struct Sound {
    pub muted: bool,
    dir: PathBuf,
    files: HashMap<Fx, PathBuf>,
    player: Player,
    /// The music now playing.
    music: Option<Fx>,
    last: Option<Arc<Game>>,
}

impl Sound {
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("pakkekaos-{}", std::process::id()));
        let mut files = HashMap::new();
        // Without a temp folder the game is just silent.
        if fs::create_dir_all(&dir).is_ok() {
            for (fx, name, samples) in all() {
                let (volume, speed) = match fx {
                    Fx::Music => (0.35, 1.0),
                    Fx::Fast => (0.35, 1.35),
                    _ => (0.8, 1.0),
                };
                let path = dir.join(name);
                if fs::write(&path, wav(&samples, volume, speed)).is_ok() {
                    files.insert(fx, path);
                }
            }
        }
        Self { muted: false, dir, files, player: Player::default(), music: None, last: None }
    }

    /// Plays what changed since the last call. Players hear only themselves; the big screen hears all.
    pub fn hear(&mut self, game: Option<Arc<Game>>, me: Option<u8>) {
        let Some(new) = game else {
            self.last = None;
            self.keep_music(None);
            return;
        };
        for fx in self.last.as_ref().map(|old| changes(old, &new, me)).unwrap_or_default() {
            if let (false, Some(file)) = (self.muted, self.files.get(&fx)) {
                self.player.play(file);
            }
        }
        let on = me.is_none() && new.phase == Phase::Play && !new.still() && !self.muted;
        self.keep_music(on.then_some(if new.left < 20.0 { Fx::Fast } else { Fx::Music }));
        self.last = Some(new);
    }

    fn keep_music(&mut self, want: Option<Fx>) {
        if self.music != want {
            self.player.stop_music();
            self.music = want;
        }
        if let Some(file) = want.and_then(|fx| self.files.get(&fx)) {
            self.player.keep_music(file);
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // Windows cannot delete files that are still open.
        self.player = Player::default();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Runs the system's own command-line player.
#[cfg(not(windows))]
mod player {
    use std::{
        path::Path,
        process::{Child, Command, Stdio},
    };

    const PLAYERS: &[&[&str]] =
        if cfg!(target_os = "macos") { &[&["afplay"]] } else { &[&["pw-play"], &["paplay"], &["aplay", "-q"]] };

    #[derive(Default)]
    pub struct Player {
        playing: Vec<Child>,
        music: Option<Child>,
    }

    fn spawn(file: &Path) -> Option<Child> {
        // The first one that is installed.
        PLAYERS.iter().find_map(|p| {
            let mut c = Command::new(p[0]);
            c.args(&p[1..]).arg(file);
            c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
        })
    }

    fn kill(mut c: Child) {
        let _ = c.kill();
        let _ = c.wait();
    }

    impl Player {
        pub fn play(&mut self, file: &Path) {
            self.playing.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
            if self.playing.len() < 6 {
                self.playing.extend(spawn(file));
            }
        }

        /// Starts the music again whenever it ends.
        pub fn keep_music(&mut self, file: &Path) {
            let on = self.music.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
            if !on {
                self.music = spawn(file);
            }
        }

        pub fn stop_music(&mut self) {
            if let Some(c) = self.music.take() {
                kill(c);
            }
        }
    }

    impl Drop for Player {
        fn drop(&mut self) {
            self.stop_music();
            self.playing.drain(..).for_each(kill);
        }
    }
}

/// Plays through the Media Control Interface, which mixes sounds and needs no other program.
#[cfg(windows)]
mod player {
    use std::{
        ffi::c_void,
        os::windows::ffi::OsStrExt,
        path::{Path, PathBuf},
        ptr::null_mut,
        time::{Duration, Instant},
    };

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn mciSendStringW(command: *const u16, reply: *mut u16, size: u32, window: *mut c_void) -> u32;
    }

    fn mci(command: &str) -> bool {
        let wide: Vec<u16> = std::ffi::OsStr::new(command).encode_wide().chain([0]).collect();
        // SAFETY: the command is a NUL-terminated string that outlives the call, and no reply is asked for.
        unsafe { mciSendStringW(wide.as_ptr(), null_mut(), 0, null_mut()) == 0 }
    }

    /// Every sound opened so far, named by its place in the list.
    #[derive(Default)]
    pub struct Player {
        open: Vec<PathBuf>,
        /// The music playing, and when it ends.
        music: Option<(usize, Instant)>,
    }

    impl Player {
        fn start(&mut self, file: &Path) -> usize {
            let n = self.open.iter().position(|p| p == file).unwrap_or_else(|| {
                mci(&format!("open \"{}\" type waveaudio alias pk{}", file.display(), self.open.len()));
                self.open.push(file.into());
                self.open.len() - 1
            });
            mci(&format!("play pk{n} from 0"));
            n
        }

        pub fn play(&mut self, file: &Path) {
            self.start(file);
        }

        /// Starts the music again whenever it ends.
        pub fn keep_music(&mut self, file: &Path) {
            if self.music.is_some_and(|(_, end)| Instant::now() < end) {
                return;
            }
            // A WAV says how many bytes a second it takes, in its header.
            let secs = std::fs::read(file).ok().filter(|b| b.len() > 44).map_or(30.0, |b| {
                let rate = u32::from_le_bytes([b[28], b[29], b[30], b[31]]).max(1);
                (b.len() - 44) as f32 / rate as f32
            });
            let n = self.start(file);
            self.music = Some((n, Instant::now() + Duration::from_secs_f32(secs)));
        }

        pub fn stop_music(&mut self) {
            if let Some((n, _)) = self.music.take() {
                mci(&format!("stop pk{n}"));
            }
        }
    }

    impl Drop for Player {
        fn drop(&mut self) {
            for n in 0..self.open.len() {
                mci(&format!("close pk{n}"));
            }
        }
    }
}

fn changes(old: &Game, new: &Game, me: Option<u8>) -> Vec<Fx> {
    let mut out = vec![];
    let host = me.is_none();
    if host {
        if old.phase != new.phase {
            match new.phase {
                Phase::Play => out.push(Fx::Go),
                Phase::RoundEnd | Phase::Podium => out.push(Fx::End),
                _ => {}
            }
        }
        let counting =
            (new.phase == Phase::Countdown && new.left <= 3.0) || (new.phase == Phase::Play && new.left <= 5.0);
        if counting && (old.phase != new.phase || old.left.ceil() > new.left.ceil()) && new.left > 0.0 {
            out.push(Fx::Beep);
        }
        if new.events.iter().any(|e| !old.has(e.0)) {
            out.push(Fx::Event);
        }
        if new.shout.is_some_and(|s| old.shout.is_none_or(|o| s.2 > o.2)) {
            out.push(Fx::Power);
        }
        if new.booms.len() > old.booms.len() {
            out.push(Fx::Boom);
        }
        let gold = |g: &Game| g.items.iter().filter(|i| i.value > 1).count();
        if gold(new) > gold(old) && new.phase == Phase::Play {
            out.push(Fx::Gold);
        }
    }
    let holder = |g: &Game| g.potato.map(|b| b.0);
    if holder(new).is_some_and(|id| host || me == Some(id)) && holder(new) != holder(old) {
        out.push(Fx::Beep);
    }
    for p in new.players.iter().filter(|p| host || me == Some(p.id)) {
        let Some(o) = old.players.iter().find(|o| o.id == p.id) else { continue };
        if p.score > o.score {
            out.push(Fx::Deliver);
        }
        if p.stun > o.stun {
            out.push(Fx::Bump);
        }
        if p.frozen > o.frozen {
            out.push(Fx::Freeze);
        }
        if p.power.is_some() && p.power != o.power {
            out.push(Fx::Power);
        }
        if !host && p.carry.len() > o.carry.len() {
            out.push(Fx::Pick);
        }
    }
    let mut seen = vec![];
    out.retain(|fx| {
        !seen.contains(fx) && {
            seen.push(*fx);
            true
        }
    });
    out
}

/// Square-wave notes: (MIDI note, seconds). Note 0 is a rest.
fn tune(notes: &[(u8, f32)]) -> Vec<f32> {
    let mut out = vec![];
    for &(note, secs) in notes {
        let hz = 440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0);
        let len = (secs * RATE) as usize;
        for i in 0..len {
            let t = i as f32 / RATE;
            let wave = if (t * hz).fract() < 0.25 { 0.6 } else { -0.2 };
            let fade = (1.0 - i as f32 / len as f32) * (i as f32 / 60.0).min(1.0);
            out.push(if note == 0 { 0.0 } else { wave * fade });
        }
    }
    out
}

/// A falling thump with noise.
fn thump(hz: f32, secs: f32, noise: f32) -> Vec<f32> {
    let mut rng = fastrand::Rng::with_seed(7);
    let (len, mut phase, mut low) = ((secs * RATE) as usize, 0.0, 0.0);
    (0..len)
        .map(|i| {
            let k = 1.0 - i as f32 / len as f32;
            phase += hz * k / RATE;
            low += (rng.f32() * 2.0 - 1.0 - low) * 0.3;
            ((phase * TAU).sin() * (1.0 - noise) + low * 1.6 * noise) * k * k
        })
        .collect()
}

/// The chorus of Jingle Bells (1857), with a bass line.
fn jingle() -> Vec<f32> {
    const Q: f32 = 0.27;
    let m = |n: u8, beats: f32| (n, Q * beats);
    let lead = [
        m(76, 1.0),
        m(76, 1.0),
        m(76, 2.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 2.0),
        m(76, 1.0),
        m(79, 1.0),
        m(72, 1.5),
        m(74, 0.5),
        m(76, 4.0),
        m(77, 1.0),
        m(77, 1.0),
        m(77, 1.5),
        m(77, 0.5),
        m(77, 1.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 1.0),
        m(74, 1.0),
        m(74, 1.0),
        m(76, 1.0),
        m(74, 2.0),
        m(79, 2.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 2.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 2.0),
        m(76, 1.0),
        m(79, 1.0),
        m(72, 1.5),
        m(74, 0.5),
        m(76, 4.0),
        m(77, 1.0),
        m(77, 1.0),
        m(77, 1.5),
        m(77, 0.5),
        m(77, 1.0),
        m(76, 1.0),
        m(76, 1.0),
        m(76, 1.0),
        m(79, 1.0),
        m(79, 1.0),
        m(77, 1.0),
        m(74, 1.0),
        m(72, 4.0),
    ];
    let roots = [48, 48, 48, 48, 53, 48, 50, 55, 48, 48, 48, 48, 53, 48, 55, 48];
    let bass: Vec<_> = roots.iter().flat_map(|r| [m(*r, 1.0), m(r + 7, 1.0), m(*r, 1.0), m(r + 7, 1.0)]).collect();
    let bass = tune(&bass);
    let mut out = tune(&lead);
    for (o, b) in out.iter_mut().zip(bass) {
        *o = *o * 0.7 + b * 0.5;
    }
    out
}

fn all() -> Vec<(Fx, &'static str, Vec<f32>)> {
    vec![
        (Fx::Pick, "pick.wav", tune(&[(84, 0.05), (91, 0.07)])),
        (Fx::Deliver, "deliver.wav", tune(&[(72, 0.06), (76, 0.06), (79, 0.06), (84, 0.16)])),
        (Fx::Bump, "bump.wav", thump(220.0, 0.25, 0.5)),
        (Fx::Boom, "boom.wav", thump(90.0, 0.6, 0.6)),
        (Fx::Event, "event.wav", tune(&[(81, 0.12), (75, 0.12), (81, 0.12), (75, 0.12), (81, 0.2)])),
        (Fx::Power, "power.wav", tune(&[(60, 0.05), (67, 0.05), (72, 0.05), (79, 0.05), (84, 0.05), (91, 0.12)])),
        (Fx::Freeze, "freeze.wav", tune(&[(103, 0.04), (98, 0.04), (101, 0.04), (95, 0.04), (98, 0.04), (91, 0.2)])),
        (Fx::Gold, "gold.wav", tune(&[(88, 0.07), (91, 0.07), (95, 0.07), (100, 0.3)])),
        (Fx::Beep, "beep.wav", tune(&[(72, 0.15)])),
        (Fx::Go, "go.wav", tune(&[(84, 0.45)])),
        (Fx::End, "end.wav", tune(&[(67, 0.13), (72, 0.13), (76, 0.13), (79, 0.22), (76, 0.1), (79, 0.5)])),
        (Fx::Music, "music.wav", jingle()),
        (Fx::Fast, "fast.wav", jingle()),
    ]
}

/// 16-bit mono PCM.
fn wav(samples: &[f32], volume: f32, speed: f32) -> Vec<u8> {
    let (rate, size) = ((RATE * speed) as u32, samples.len() as u32 * 2);
    let mut out = b"RIFF".to_vec();
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * volume * 24_000.0) as i16).to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_big_screen_hears_everyone_and_players_only_themselves() {
        let mut old = Game::default();
        old.join("A", false).unwrap();
        old.join("B", false).unwrap();
        let mut new = old.clone();
        new.players[1].score = 3;
        assert!(changes(&old, &new, None) == [Fx::Deliver]);
        assert!(changes(&old, &new, Some(1)) == [Fx::Deliver]);
        assert!(changes(&old, &new, Some(0)).is_empty());
    }
}
