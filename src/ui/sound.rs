//! Chiptune sounds, synthesized at startup and played by the system's player.

use std::{
    collections::HashMap,
    f32::consts::TAU,
    fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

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
    Gold,
    Beep,
    Go,
    End,
    Music,
}

pub struct Sound {
    pub muted: bool,
    dir: PathBuf,
    files: HashMap<Fx, PathBuf>,
    playing: Vec<Child>,
    /// The music now playing and whether it is the fast version.
    music: Option<(Child, bool)>,
    last: Option<Game>,
}

impl Sound {
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("pakkekaos-{}", std::process::id()));
        let mut files = HashMap::new();
        // Without a temp folder the game is just silent.
        if fs::create_dir_all(&dir).is_ok() {
            for (fx, name, samples) in all() {
                let path = dir.join(name);
                if fs::write(&path, wav(&samples)).is_ok() {
                    files.insert(fx, path);
                }
            }
        }
        Self { muted: false, dir, files, playing: vec![], music: None, last: None }
    }

    /// Plays what changed since the last call. Players hear only themselves; the big screen hears all.
    pub fn hear(&mut self, game: Option<Game>, me: Option<u8>) {
        self.playing.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
        let Some(new) = game else {
            self.last = None;
            self.stop_music();
            return;
        };
        for fx in self.last.as_ref().map(|old| changes(old, &new, me)).unwrap_or_default() {
            self.play(fx);
        }
        if me.is_none() && new.phase == Phase::Play && !self.muted {
            self.keep_music(new.left < 20.0);
        } else {
            self.stop_music();
        }
        self.last = Some(new);
    }

    fn play(&mut self, fx: Fx) {
        if !self.muted && self.playing.len() < 6 {
            self.playing.extend(self.spawn(fx, 0.8, 1.0));
        }
    }

    fn spawn(&self, fx: Fx, volume: f32, speed: f32) -> Option<Child> {
        let file = self.files.get(&fx)?;
        let mut c = if cfg!(target_os = "macos") {
            let mut c = Command::new("afplay");
            c.args(["-v", &volume.to_string(), "-r", &speed.to_string()]);
            c
        } else {
            let mut c = Command::new("aplay");
            c.arg("-q");
            c
        };
        c.arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
    }

    fn keep_music(&mut self, fast: bool) {
        if let Some((child, was)) = &mut self.music
            && *was == fast
            && matches!(child.try_wait(), Ok(None))
        {
            return;
        }
        self.stop_music();
        self.music = self.spawn(Fx::Music, 0.35, if fast { 1.35 } else { 1.0 }).map(|c| (c, fast));
    }

    fn stop_music(&mut self) {
        if let Some((mut child, _)) = self.music.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop_music();
        for c in &mut self.playing {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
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
        let counting = new.phase == Phase::Countdown || (new.phase == Phase::Play && new.left <= 5.0);
        if counting && (old.phase != new.phase || old.left.ceil() > new.left.ceil()) && new.left > 0.0 {
            out.push(Fx::Beep);
        }
        if new.events.iter().any(|e| !old.has(e.0)) {
            out.push(Fx::Event);
        }
        if new.booms.len() > old.booms.len() {
            out.push(Fx::Boom);
        }
        let gold = |g: &Game| g.items.iter().filter(|i| i.value > 1).count();
        if gold(new) > gold(old) && new.phase == Phase::Play {
            out.push(Fx::Gold);
        }
    }
    for p in new.players.iter().filter(|p| host || me == Some(p.id)) {
        let Some(o) = old.players.iter().find(|o| o.id == p.id) else { continue };
        if p.score > o.score {
            out.push(Fx::Deliver);
        }
        if p.stun > o.stun {
            out.push(Fx::Bump);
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
        (Fx::Gold, "gold.wav", tune(&[(88, 0.07), (91, 0.07), (95, 0.07), (100, 0.3)])),
        (Fx::Beep, "beep.wav", tune(&[(72, 0.15)])),
        (Fx::Go, "go.wav", tune(&[(84, 0.45)])),
        (Fx::End, "end.wav", tune(&[(67, 0.13), (72, 0.13), (76, 0.13), (79, 0.22), (76, 0.1), (79, 0.5)])),
        (Fx::Music, "music.wav", jingle()),
    ]
}

/// 16-bit mono PCM.
fn wav(samples: &[f32]) -> Vec<u8> {
    let (rate, size) = (RATE as u32, samples.len() as u32 * 2);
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
    out.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 24_000.0) as i16).to_le_bytes()));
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
