//! Short staged scenes that show the rules.

use super::*;

/// Seconds for each scene.
const SECS: [f32; SCENES] = [12.0, 10.0, 14.0, 10.0, 18.0, 9.0, 12.0, 17.5, 8.0, 15.0];
pub const SCENES: usize = 10;
/// Whom the rules are shown on.
pub const STAR: u8 = 0;

pub struct Demo {
    pub scene: usize,
    pub game: Game,
    pub paused: bool,
    time: f32,
    /// How many cues the scene has had.
    cue: usize,
}

impl Demo {
    pub fn new() -> Self {
        let mut d = Self { scene: 0, game: Game::default(), paused: false, time: 0.0, cue: 0 };
        d.go(0);
        d
    }

    /// Shows a scene from its start.
    pub fn go(&mut self, scene: usize) {
        (self.scene, self.time, self.cue) = (scene % SCENES, 0.0, 0);
        self.game = stage();
        self.cues();
    }

    pub fn next(&mut self) {
        self.go(self.scene + 1);
    }

    pub fn back(&mut self) {
        self.go(self.scene + SCENES - 1);
    }

    /// True when another scene began.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.paused {
            return false;
        }
        self.time += dt;
        if self.time >= SECS[self.scene] {
            self.next();
            return true;
        }
        self.cues();
        self.game.step(dt);
        self.act();
        false
    }

    /// Runs what is due. The first cue sets the scene.
    fn cues(&mut self) {
        // Seconds between cues.
        let every = match self.scene {
            1 | 3 => 5.0,
            2 => 2.8,
            4 => 3.0,
            7 => 3.5,
            _ => f32::MAX,
        };
        if self.time < self.cue as f32 * every {
            return;
        }
        let n = self.cue;
        self.cue += 1;
        let g = &mut self.game;
        match self.scene {
            0 => {
                g.players.truncate(2);
                (g.players[0].x, g.players[0].y) = (SLEIGH.0 - 34.0, SLEIGH.1 + 12.0);
                for (x, y, value) in [(-28.0, 12.0, 1), (-24.0, 16.0, 1), (-19.0, 12.0, 5), (-14.0, 15.0, 1)] {
                    g.items.push(Item { x: SLEIGH.0 + x, y: SLEIGH.1 + y, value, cold: 0.0 });
                }
            }
            1 | 3 => {
                *g = stage();
                g.items.clear();
                // Nobody else to get in the way.
                g.players.truncate(2);
                let y = SLEIGH.1 + 12.0;
                for (i, x, dx) in [(0, -22.0, 1.0), (1, 12.0, -1.0)] {
                    let p = &mut g.players[i];
                    (p.x, p.y, p.dir, p.bot) = (SLEIGH.0 + x, y, (dx, 0.0), false);
                }
                g.players[1].carry = vec![1; 3];
                if self.scene == 3 {
                    for (p, score) in g.players.iter_mut().zip([4, 12, 3, 2, 1, 1]) {
                        (p.score, p.tally.points) = (score, score);
                    }
                }
            }
            2 => {
                let powers = [Power::Giant, Power::Freeze, Power::Thunder, Power::Rob, Power::Star];
                if n == 0 {
                    g.boxes = (0..3).filter_map(|_| g.free_spot()).collect();
                }
                g.players[0].power = None;
                g.give(0, powers[n % powers.len()]);
            }
            4 => {
                let events = [Event::Deer, Event::Bombs, Event::Runaway, Event::Snowballs, Event::Dark, Event::Rain];
                g.clear_events();
                g.begin(events[n % events.len()]);
            }
            5 => g.begin(Event::Stop),
            6 => {
                g.begin(Event::Potato);
                g.potato = Some((STAR, EVENT_SECS, 2.0));
                for (p, score) in g.players.iter_mut().zip(4..) {
                    (p.score, p.tally.points) = (score, score);
                }
            }
            7 => {
                g.maps = vec![(n % LEVELS.len()) as u8];
                g.next_round();
                calm_stage(g);
                (g.roll_in, g.icicle_in) = (0.3, 0.3);
            }
            8 => {
                for (p, points) in g.players.iter_mut().zip([9, 14, 7, 11, 5, 3]) {
                    (p.score, p.tally.points, p.tally.parcels) = (points, points, points - 2);
                    (p.tally.bumps, p.tally.bumped) = (points / 3, (16 - points) / 2);
                    p.bot = p.id != STAR;
                }
                g.round = 1;
                g.end_round();
            }
            _ => {}
        }
    }

    /// The star and the one they run into act as told; everyone else is a bot.
    fn act(&mut self) {
        if !matches!(self.scene, 1 | 3) || self.game.players[0].bot {
            return;
        }
        let g = &mut self.game;
        if g.players[1].x - g.players[0].x < 11.0 && g.players[0].dash <= 0.0 && g.players[1].stun <= 0.0 {
            g.dash(STAR);
        }
        if g.players[1].stun > 0.0 {
            // Picks up the loot and brings it home.
            g.players[0].bot = true;
            g.players[1].dir = (0.0, 0.0);
        }
    }
}

/// A round with bots where nothing happens by itself.
fn stage() -> Game {
    let mut g = Game::default();
    let _ = g.join("Deg", true);
    for name in &BOT_NAMES[..5] {
        let _ = g.join(name, true);
    }
    for _ in 0..20 {
        g.spawn_item(1);
    }
    g.round = 1;
    calm_stage(&mut g);
    g
}

fn calm_stage(g: &mut Game) {
    g.phase = Phase::Play;
    g.left = 80.0;
    (g.golden, g.next_event, g.combo_at, g.box_in) = (2, 0.0, None, f32::MAX);
    g.roll_in = f32::MAX;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_plays() {
        let mut d = Demo::new();
        let mut seen = vec![];
        let (mut bumped, mut dethroned, mut froze, mut blew, mut delivered) = (0, 0, 0, 0, 0);
        for _ in 0..6000 {
            let king = d.game.players[1].score;
            let bomb = d.game.potato.is_some();
            let fell = d.game.players[1].stun > 0.0;
            if d.step(0.033) {
                seen.push(d.scene);
                continue;
            }
            assert!(d.game.sane());
            match d.scene {
                0 => delivered += u32::from(d.game.players[0].cheer > 1.1),
                1 => bumped += u32::from(!fell && d.game.players[1].stun > 0.0),
                3 => dethroned += u32::from(d.game.players[1].score + 2 == king),
                5 => froze += u32::from(d.game.players.iter().any(|p| p.frozen > 0.0)),
                6 => blew += u32::from(bomb && d.game.potato.is_none()),
                _ => {}
            }
        }
        assert!(seen.starts_with(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 0]), "{seen:?}");
        let all = [delivered, bumped, dethroned, froze, blew];
        assert!(all.iter().all(|n| *n > 0), "{all:?}");
    }
}
