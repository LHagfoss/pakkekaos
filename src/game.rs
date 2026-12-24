//! Rules and simulation. No IO, so a whole match can be stepped in a test.

pub mod demo;

use serde::{Deserialize, Serialize};

use crate::level::{self, LEVELS, Level};

pub const W: f32 = 156.0;
pub const H: f32 = 84.0;
/// Where the sleigh parks.
pub const SLEIGH: (f32, f32) = (W / 2.0, H / 2.0);
pub const MAX_PLAYERS: usize = 12;
const EVENT_SECS: f32 = 10.0;
/// How long everyone must stand still, and the warning before it.
const STILL: f32 = 3.5;
const STILL_WARNING: f32 = 3.0;
/// The points it takes to be king.
const KING: u16 = 5;
/// How many rounds the host can choose.
const ROUNDS: [u8; 4] = [3, 5, 7, 10];
const ROUND_SECS: [u16; 5] = [60, 90, 120, 180, 240];
/// Zero waits for the host.
const PAUSES: [u16; 4] = [20, 45, 90, 0];
/// Seconds between events, how many come at once, and mystery boxes, for each chaos level.
const KAOS: [(f32, usize, usize); 4] = [(24.0, 1, 1), (15.0, 1, 2), (11.0, 2, 3), (4.0, 1, 4)];
/// The level where events overlap, and come twice as fast at the end.
const FULL: u8 = 3;
/// Events that belong together, once a round at full chaos.
pub const COMBOS: [[Event; 3]; 5] = [
    [Event::Deer, Event::Bombs, Event::Snowballs],
    [Event::Glogg, Event::Potato, Event::Double],
    [Event::Dark, Event::Grinch, Event::Bombs],
    [Event::Storm, Event::Ice, Event::Snowballs],
    [Event::Rain, Event::Double, Event::Runaway],
];
const BOT_NAMES: [&str; 12] =
    ["Nils", "Berit", "Odd", "Gunn", "Kåre", "Turid", "Roar", "Liv", "Arne", "Solveig", "Pål", "Randi"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Countdown,
    Play,
    RoundEnd,
    Podium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Ice,
    Dark,
    Rain,
    Grinch,
    Storm,
    /// Everyone's controls are reversed.
    Glogg,
    Double,
    /// The sleigh drives around.
    Runaway,
    Deer,
    Bombs,
    /// Somebody holds a bomb, and touching passes it on.
    Potato,
    /// Whoever moves when the music stops turns to ice.
    Stop,
    /// Snowballs from every side.
    Snowballs,
}

const EVENTS: [Event; 13] = [
    Event::Ice,
    Event::Dark,
    Event::Rain,
    Event::Grinch,
    Event::Storm,
    Event::Glogg,
    Event::Double,
    Event::Runaway,
    Event::Deer,
    Event::Bombs,
    Event::Potato,
    Event::Stop,
    Event::Snowballs,
];

/// What a mystery box gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    Rocket,
    /// Nothing hurts, and touching others bumps them.
    Star,
    /// Dash throws freezing snowballs.
    Snow,
    /// Everybody changes places.
    Swap,
    /// Everyone else turns to ice.
    Freeze,
    /// Big enough to flatten everyone.
    Giant,
    /// Presents fly to you.
    Magnet,
    /// Takes what everyone else carries.
    Rob,
    /// Lightning strikes the three leaders.
    Thunder,
}

const POWERS: [Power; 9] = [
    Power::Rocket,
    Power::Star,
    Power::Snow,
    Power::Swap,
    Power::Freeze,
    Power::Giant,
    Power::Magnet,
    Power::Rob,
    Power::Thunder,
];

/// Picked between rounds; lasts the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Upgrade {
    Shoes,
    Sack,
    Dash,
    Spikes,
    Magnet,
    Helmet,
    Thief,
}

const UPGRADES: [Upgrade; 7] =
    [Upgrade::Shoes, Upgrade::Sack, Upgrade::Dash, Upgrade::Spikes, Upgrade::Magnet, Upgrade::Helmet, Upgrade::Thief];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub rounds: u8,
    pub secs: u16,
    pub kaos: u8,
    pub pause: u16,
    pub upgrades: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self { rounds: 5, secs: 120, kaos: 1, pause: 45, upgrades: true }
    }
}

/// What a player did, for the results.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Tally {
    pub points: u16,
    pub parcels: u16,
    pub bumps: u16,
    pub bumped: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub x: f32,
    pub y: f32,
    pub value: u8,
    /// Seconds until it can be picked up.
    #[serde(skip)]
    cold: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snowball {
    pub x: f32,
    pub y: f32,
    #[serde(skip)]
    v: (f32, f32),
    #[serde(skip)]
    by: u8,
    #[serde(skip)]
    left: f32,
}

/// A giant snowball.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Roller {
    pub x: f32,
    pub y: f32,
    pub v: (f32, f32),
    #[serde(skip)]
    left: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Player {
    pub id: u8,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub carry: Vec<u8>,
    pub score: u16,
    pub online: bool,
    pub dash: f32,
    pub stun: f32,
    /// Time left as a block of ice.
    pub frozen: f32,
    /// Time left to show the last delivery, and how much it was worth.
    pub cheer: f32,
    pub cheered: u16,
    pub power: Option<Power>,
    pub power_left: f32,
    /// Time left with reversed controls.
    pub drunk: f32,
    pub upgrades: Vec<Upgrade>,
    /// Upgrades to choose between.
    pub offer: Vec<Upgrade>,
    /// This round, and the whole match up to the last finished round.
    pub tally: Tally,
    pub total: Tally,
    #[serde(skip)]
    ammo: u8,
    /// Time before a chimney works again.
    #[serde(skip)]
    warp: f32,
    #[serde(skip)]
    dir: (f32, f32),
    /// The last way they ran, for dashing while standing still.
    #[serde(skip)]
    face: (f32, f32),
    /// A dash pressed a little early still happens.
    #[serde(skip)]
    want: f32,
    #[serde(skip)]
    cooldown: f32,
    #[serde(skip)]
    immune: f32,
    #[serde(skip)]
    bot: bool,
    #[serde(skip)]
    think: f32,
}

/// What clients draw; also the whole simulation state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub phase: Phase,
    /// Seconds left of the current phase.
    pub left: f32,
    pub round: u8,
    pub rules: Rules,
    /// The map, and the ones still to come.
    pub level: u8,
    #[serde(skip)]
    maps: Vec<u8>,
    /// Active events and their time left, newest last.
    pub events: Vec<(Event, f32)>,
    /// Which of `COMBOS` is on, and its time left.
    pub combo: Option<(u8, f32)>,
    pub players: Vec<Player>,
    pub items: Vec<Item>,
    /// Mystery boxes.
    pub boxes: Vec<(f32, f32)>,
    pub sleigh: (f32, f32),
    pub grinch: Option<(f32, f32)>,
    pub deer: Vec<(f32, f32)>,
    /// Which way deer run and the storm blows.
    pub wind: f32,
    /// Bombs and explosions: position and time left.
    pub bombs: Vec<(f32, f32, f32)>,
    pub booms: Vec<(f32, f32, f32)>,
    pub snowballs: Vec<Snowball>,
    pub rollers: Vec<Roller>,
    /// Falling icicles, and the ones that just landed: position and time left.
    pub icicles: Vec<(f32, f32, f32)>,
    pub shards: Vec<(f32, f32, f32)>,
    /// Lightning.
    pub bolts: Vec<(f32, f32, f32)>,
    /// The box just opened, by whom, and how long to show it.
    pub shout: Option<(Power, u8, f32)>,
    /// Who has the bomb, seconds until it blows, and until it can be passed on.
    pub potato: Option<(u8, f32, f32)>,
    /// The leader, whom everyone wants to knock over.
    pub king: Option<u8>,
    pub news: String,
    #[serde(skip)]
    news_left: f32,
    #[serde(skip)]
    deck: Vec<Event>,
    #[serde(skip)]
    next_event: f32,
    /// When this round's combo comes, if it has not.
    #[serde(skip)]
    combo_at: Option<f32>,
    #[serde(skip)]
    combos: Vec<usize>,
    #[serde(skip)]
    ball_in: f32,
    #[serde(skip)]
    sleigh_to: (f32, f32),
    #[serde(skip)]
    spawn: f32,
    #[serde(skip)]
    box_in: f32,
    #[serde(skip)]
    bomb_in: f32,
    #[serde(skip)]
    roll_in: f32,
    #[serde(skip)]
    icicle_in: f32,
    #[serde(skip)]
    golden: u8,
    /// Somebody already got the bonus for delivering at the last moment.
    #[serde(skip)]
    photo: bool,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            phase: Phase::Lobby,
            left: 0.0,
            round: 0,
            rules: Rules::default(),
            level: 0,
            maps: vec![],
            events: vec![],
            combo: None,
            players: vec![],
            items: vec![],
            boxes: vec![],
            sleigh: SLEIGH,
            grinch: None,
            deer: vec![],
            wind: 1.0,
            bombs: vec![],
            booms: vec![],
            snowballs: vec![],
            rollers: vec![],
            icicles: vec![],
            shards: vec![],
            bolts: vec![],
            shout: None,
            potato: None,
            king: None,
            news: String::new(),
            news_left: 0.0,
            deck: vec![],
            next_event: 0.0,
            combo_at: None,
            combos: vec![],
            ball_in: 0.0,
            sleigh_to: SLEIGH,
            spawn: 0.0,
            box_in: 0.0,
            bomb_in: 0.0,
            roll_in: 0.0,
            icicle_in: 0.0,
            golden: 0,
            photo: false,
        }
    }
}

fn rnd(a: f32, b: f32) -> f32 {
    a + fastrand::f32() * (b - a)
}

/// The next option up or down, stopping at the ends.
fn step_in(all: &[u16], now: u16, up: bool) -> u16 {
    let i = all.iter().position(|v| *v == now).unwrap_or(0);
    all[if up { (i + 1).min(all.len() - 1) } else { i.saturating_sub(1) }]
}

impl Player {
    pub fn has(&self, u: Upgrade) -> bool {
        self.upgrades.contains(&u)
    }

    pub fn room(&self) -> usize {
        match self.power {
            Some(Power::Magnet) => 8,
            _ if self.has(Upgrade::Sack) => 5,
            _ => 3,
        }
    }

    fn safe(&self) -> bool {
        !self.online || self.immune > 0.0 || matches!(self.power, Some(Power::Star | Power::Giant))
    }

    /// Knocked over or frozen.
    pub fn helpless(&self) -> bool {
        self.stun > 0.0 || self.frozen > 0.0
    }

    /// Back to the start of a round.
    fn reset(&mut self) {
        (self.vx, self.vy) = (0.0, 0.0);
        // Players may be holding a key already, and only send changes.
        if self.bot {
            self.dir = (0.0, 0.0);
        }
        (self.stun, self.immune, self.dash, self.cooldown, self.drunk) = (0.0, 0.0, 0.0, 0.0, 0.0);
        (self.frozen, self.warp) = (0.0, 0.0);
        self.power = None;
        self.carry.clear();
        self.tally = Tally::default();
    }

    fn scatter(&mut self, items: &mut Vec<Item>, level: &Level) {
        let keep = if self.has(Upgrade::Helmet) && self.online { self.carry.len().div_ceil(2) } else { 0 };
        for value in self.carry.drain(keep..) {
            let (x, y) = ((self.x + rnd(-7.0, 7.0)).clamp(3.0, W - 3.0), (self.y + rnd(-5.0, 5.0)).clamp(7.0, H - 3.0));
            let (x, y) = if level.solid(x, y) { (self.x, self.y) } else { (x, y) };
            items.push(Item { x, y, value, cold: 0.5 });
        }
        self.frozen = 0.0;
        self.stun = 0.6;
        self.immune = 2.1;
        self.dash = 0.0;
    }

    fn steer(
        &mut self,
        (dt, level, chase): (f32, u8, Option<(f32, f32)>),
        items: &[Item],
        prey: &[(u8, f32, f32)],
        sleigh: (f32, f32),
        boxes: &[(f32, f32)],
        hurry: bool,
    ) {
        self.think -= dt;
        if self.think > 0.0 {
            return;
        }
        self.think = rnd(0.12, 0.28);
        let blocked = self.vx.abs() + self.vy.abs() < 1.0 && self.dir != (0.0, 0.0);
        if blocked && !self.helpless() {
            let side = if fastrand::bool() { 1.0 } else { -1.0 };
            self.dir = (self.dir.1 * side, self.dir.0 * side);
            self.think = 0.4;
            return;
        }
        let full = self.room() - usize::from(self.id.is_multiple_of(2));
        let home = self.carry.len() >= full || (hurry && !self.carry.is_empty());
        let gift = boxes.iter().find(|b| self.power.is_none() && (b.0 - self.x).abs() + (b.1 - self.y).abs() < 22.0);
        let goal = if let Some(at) = chase {
            at
        } else if let Some(b) = gift {
            *b
        } else if home {
            sleigh
        } else {
            let dist = |i: &Item| (i.x - self.x).abs() + (i.y - self.y).abs() - 12.0 * f32::from(i.value);
            match items.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))) {
                Some(i) => (i.x, i.y),
                None => sleigh,
            }
        };
        let (dx, dy) = (goal.0 - self.x, goal.1 - self.y);
        let straight = if dx.abs() > dy.abs() { (dx.signum(), 0.0) } else { (0.0, dy.signum()) };
        self.dir = level::way(level, (self.x, self.y), goal).unwrap_or(straight);
        let ahead = |p: &(u8, f32, f32)| {
            let (px, py) = (p.1 - self.x, p.2 - self.y);
            let along = px * self.dir.0 + py * self.dir.1;
            let across = (px * self.dir.1).abs() + (py * self.dir.0).abs();
            p.0 != self.id && (1.0..12.0).contains(&along) && across < 4.0
        };
        if self.cooldown <= 0.0 && prey.iter().any(ahead) && fastrand::f32() < 0.5 {
            self.start_dash();
        }
    }

    fn start_dash(&mut self) {
        self.want = 0.25;
        self.try_dash();
    }

    fn try_dash(&mut self) {
        if self.want > 0.0 && self.cooldown <= 0.0 && !self.helpless() {
            self.want = 0.0;
            self.dash = 0.2;
            self.cooldown = if self.has(Upgrade::Dash) { 0.7 } else { 1.5 };
        }
    }

    fn run(&mut self, dt: f32, level: &Level, ice: bool, wind: f32, boost: f32) {
        let solid = self.frozen > 0.0;
        for t in [
            &mut self.dash,
            &mut self.stun,
            &mut self.frozen,
            &mut self.cooldown,
            &mut self.immune,
            &mut self.cheer,
            &mut self.want,
            &mut self.drunk,
            &mut self.warp,
            &mut self.power_left,
        ] {
            *t = (*t - dt).max(0.0);
        }
        if solid && self.frozen <= 0.0 {
            self.immune = self.immune.max(1.2);
        }
        if self.power_left <= 0.0 {
            self.power = None;
        }
        self.try_dash();
        let way = if self.drunk > 0.0 && !self.bot { (-self.dir.0, -self.dir.1) } else { self.dir };
        if way != (0.0, 0.0) {
            self.face = way;
        }
        let dir = if self.dash > 0.0 { self.face } else { way };
        let spikes = self.has(Upgrade::Spikes);
        let ice = !spikes && (ice || level.slippery(self.x, self.y));
        let wind = if spikes { 0.0 } else { wind };
        let belt = level.belt(self.x, self.y).map_or((0.0, 0.0), |b| b.v);
        let speed = if self.helpless() {
            0.0
        } else if self.dash > 0.0 {
            58.0
        } else {
            let shoes = if self.has(Upgrade::Shoes) { 5.0 } else { 0.0 };
            let rocket = if self.power == Some(Power::Rocket) { 22.0 } else { 0.0 };
            28.0 + boost + shoes + rocket - 12.0 * (self.carry.len() as f32 / self.room() as f32).min(1.0)
        };
        let grip = match (self.dash > 0.0, ice) {
            (true, _) => 40.0,
            (_, true) => 1.8,
            // Ice blocks slide.
            _ if self.frozen > 0.0 => 2.5,
            // Letting go slides about one nisse.
            _ if dir == (0.0, 0.0) => 8.0,
            _ => 18.0,
        };
        let k = (grip * dt).min(1.0);
        self.vx += (dir.0 * speed + wind + belt.0 - self.vx) * k;
        self.vy += (dir.1 * speed + belt.1 - self.vy) * k;
        let x = (self.x + self.vx * dt).clamp(2.0, W - 2.0);
        if level.solid(x, self.y) && !level.solid(self.x, self.y) {
            self.vx = 0.0;
        } else {
            self.vx = (x - self.x) / dt;
            self.x = x;
        }
        let y = (self.y + self.vy * dt).clamp(7.0, H - 3.0);
        if level.solid(self.x, y) && !level.solid(self.x, self.y) {
            self.vy = 0.0;
        } else {
            self.vy = (y - self.y) / dt;
            self.y = y;
        }
    }
}

impl Game {
    pub fn map(&self) -> &'static Level {
        level::get(self.level)
    }

    /// A state from the network that is safe to draw.
    pub fn sane(&self) -> bool {
        let near = |x: f32, y: f32| x.abs() < 1000.0 && y.abs() < 1000.0;
        let spots = [&self.bombs, &self.booms, &self.icicles, &self.shards, &self.bolts];
        let word = |s: &str| s.len() < 200 && !s.chars().any(char::is_control);
        usize::from(self.level) < LEVELS.len()
            && usize::from(self.rules.kaos) < KAOS.len()
            && self.combo.is_none_or(|c| usize::from(c.0) < COMBOS.len())
            && (1..=ROUNDS[ROUNDS.len() - 1]).contains(&self.rules.rounds)
            && self.players.len() <= MAX_PLAYERS
            && self.items.len() + self.snowballs.len() + self.rollers.len() + self.deer.len() < 1000
            && self.boxes.len() + self.events.len() + spots.iter().map(|v| v.len()).sum::<usize>() < 1000
            && self.players.iter().all(|p| near(p.x, p.y) && near(p.vx, p.vy) && word(&p.name) && p.carry.len() < 50)
            && self.items.iter().all(|i| near(i.x, i.y))
            && self.rollers.iter().all(|r| near(r.x, r.y))
            && spots.into_iter().flatten().all(|s| near(s.0, s.1))
            && near(self.sleigh.0, self.sleigh.1)
            && word(&self.news)
    }

    pub fn join(&mut self, name: &str, bot: bool) -> Result<u8, &'static str> {
        let name: String = name.trim().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(10).collect();
        if name.is_empty() {
            return Err("Skriv et navn.");
        }
        let same = |p: &&mut Player| p.name.to_lowercase() == name.to_lowercase();
        if let Some(p) = self.players.iter_mut().find(same) {
            if p.online {
                return Err("Navnet er opptatt.");
            }
            p.online = true;
            return Ok(p.id);
        }
        let free = (0..MAX_PLAYERS as u8).find(|id| self.players.iter().all(|p| p.id != *id));
        let Some(id) = free else {
            // People come before bots, and before those who have left.
            let seat = self.players.iter().position(|p| p.bot);
            let seat = seat.or_else(|| self.players.iter().position(|p| !p.online)).filter(|_| !bot);
            let p = &mut self.players[seat.ok_or("Spillet er fullt.")?];
            if !p.bot {
                p.reset();
                (p.score, p.total) = (0, Tally::default());
                p.upgrades.clear();
                p.offer.clear();
            }
            (p.name, p.bot, p.online, p.dir) = (name, false, true, (0.0, 0.0));
            return Ok(p.id);
        };
        let a = f32::from(id) / MAX_PLAYERS as f32 * std::f32::consts::TAU;
        self.players.push(Player {
            id,
            name,
            x: SLEIGH.0 + 26.0 * a.cos(),
            y: SLEIGH.1 + 14.0 * a.sin(),
            online: true,
            face: (0.0, 1.0),
            bot,
            ..Player::default()
        });
        Ok(id)
    }

    pub fn add_bot(&mut self) {
        if self.phase == Phase::Lobby {
            let _ = BOT_NAMES.iter().find(|n| self.join(n, true).is_ok());
        }
    }

    pub fn leave(&mut self, id: u8) {
        let map = self.map();
        if self.phase == Phase::Lobby {
            self.players.retain(|p| p.id != id);
        } else if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            p.online = false;
            p.dir = (0.0, 0.0);
            p.scatter(&mut self.items, map);
        }
    }

    /// Run this way until told otherwise; (0, 0) stops.
    pub fn turn(&mut self, id: u8, dx: i8, dy: i8) {
        let (x, y) = (f32::from(dx.signum()), f32::from(dy.signum()));
        let len = x.hypot(y).max(1.0);
        if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            p.dir = (x / len, y / len);
        }
    }

    pub fn dash(&mut self, id: u8) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == id) else { return };
        if p.power == Some(Power::Snow) && self.phase == Phase::Play {
            if p.helpless() {
                return;
            }
            let v = (p.face.0 * 75.0, p.face.1 * 75.0);
            self.snowballs.push(Snowball { x: p.x, y: p.y, v, by: id, left: 0.8 });
            p.ammo = p.ammo.saturating_sub(1);
            if p.ammo == 0 {
                p.power = None;
            }
        } else {
            p.start_dash();
        }
    }

    /// Chooses one of the offered upgrades.
    pub fn pick(&mut self, id: u8, n: u8) {
        if let Some(p) = self.players.iter_mut().find(|p| p.id == id)
            && let Some(u) = p.offer.get(usize::from(n)).copied()
        {
            p.upgrades.push(u);
            p.offer.clear();
        }
    }

    pub fn adjustable(&self) -> bool {
        matches!(self.phase, Phase::Lobby | Phase::RoundEnd)
    }

    /// Changes one of the host's settings, in the order the host sees them.
    pub fn adjust(&mut self, setting: usize, up: bool) {
        if !self.adjustable() {
            return;
        }
        let last = self.round >= self.rules.rounds;
        let r = &mut self.rules;
        match setting {
            0 => {
                let next = if up {
                    ROUNDS.iter().find(|n| **n > r.rounds)
                } else {
                    ROUNDS.iter().rev().find(|n| **n < r.rounds && **n >= self.round)
                };
                r.rounds = *next.unwrap_or(&r.rounds);
            }
            1 => r.secs = step_in(&ROUND_SECS, r.secs, up),
            2 => r.kaos = if up { (r.kaos + 1).min(FULL) } else { r.kaos.saturating_sub(1) },
            3 => r.pause = step_in(&PAUSES, r.pause, up),
            _ => r.upgrades = up,
        }
        if self.phase == Phase::RoundEnd {
            let now_last = self.round >= self.rules.rounds;
            if last != now_last || (setting == 3 && !now_last) {
                self.left = if now_last { 10.0 } else { f32::from(self.rules.pause) };
            }
            if setting == 4 || last != now_last {
                self.offer_upgrades();
            }
        }
    }

    /// Enter: start from the lobby, skip the break, or go back to the lobby from the podium.
    pub fn start(&mut self) {
        match self.phase {
            Phase::Lobby if !self.players.is_empty() => {
                self.round = 0;
                // The forest first, then the others in any order.
                self.maps = (1..LEVELS.len() as u8).collect();
                fastrand::shuffle(&mut self.maps);
                self.maps.push(0);
                self.next_round();
            }
            Phase::RoundEnd => self.after_break(),
            Phase::Podium => {
                self.phase = Phase::Lobby;
                self.level = 0;
                self.round = 0;
                self.players.retain(|p| p.online);
                for p in &mut self.players {
                    p.reset();
                    p.score = 0;
                    p.total = Tally::default();
                    p.upgrades.clear();
                    p.offer.clear();
                }
                self.items.clear();
                self.boxes.clear();
                self.king = None;
            }
            _ => {}
        }
    }

    pub fn ranking(&self) -> Vec<&Player> {
        let mut v: Vec<_> = self.players.iter().collect();
        v.sort_by_key(|p| std::cmp::Reverse(p.score));
        v
    }

    pub fn has(&self, e: Event) -> bool {
        self.events.iter().any(|(x, _)| *x == e)
    }

    /// Seconds until everyone must stand still, or until they may move again.
    pub fn stop_warning(&self) -> Option<f32> {
        let left = self.events.iter().find(|e| e.0 == Event::Stop)?.1 - STILL;
        (left > 0.0).then_some(left)
    }

    /// Everyone must stand still.
    pub fn still(&self) -> bool {
        self.events.iter().any(|e| e.0 == Event::Stop && e.1 <= STILL)
    }

    /// Moves up to `n` of this round's points from one player to another, or to nobody.
    fn take_points(&mut self, from: usize, to: Option<usize>, n: u16) -> u16 {
        let p = &mut self.players[from];
        let n = n.min(p.tally.points);
        p.score -= n;
        p.tally.points -= n;
        if let Some(to) = to {
            self.players[to].score += n;
            self.players[to].tally.points += n;
        }
        n
    }

    /// Whoever leads alone is king.
    fn crown(&mut self) {
        let top = self.players.iter().map(|p| p.score).max().unwrap_or(0);
        let mut lead = self.players.iter().filter(|p| p.score == top);
        let king = lead.next().filter(|p| lead.next().is_none() && top >= KING && p.online);
        let now = king.map(|p| p.id);
        if now != self.king {
            self.king = now;
            if let Some(name) = king.map(|p| p.name.clone()) {
                self.say(format!("{name} er konge! Dunk kongen og ta 2 poeng!"));
            }
        }
    }

    /// The bomb that is passed on by touch.
    fn pass_bomb(&mut self, dt: f32) {
        let Some((id, left, wait)) = self.potato else { return };
        let (left, wait) = (left - dt, (wait - dt).max(0.0));
        let Some(i) = self.players.iter().position(|p| p.id == id && p.online) else {
            let online: Vec<_> = self.players.iter().filter(|p| p.online).map(|p| p.id).collect();
            self.potato = fastrand::choice(online).map(|id| (id, left, 1.0));
            return;
        };
        let (x, y) = (self.players[i].x, self.players[i].y);
        self.potato = Some((id, left, wait));
        if left <= 0.0 {
            self.potato = None;
            self.booms.push((x, y, 0.5));
            // Nothing saves whoever is left with it.
            self.players[i].power = None;
            self.players[i].immune = 0.0;
            self.hit(i, None, (0.0, 0.0), "sprengt");
            self.hit_near((x, y), (12.0, 11.0), Some(i), 60.0, "sprengte");
            let n = self.take_points(i, None, 3);
            let name = self.players[i].name.clone();
            let cost = if n > 0 { format!(" -{n} poeng") } else { String::new() };
            self.say(format!("{name} satt igjen med bomba!{cost}"));
        } else if wait <= 0.0 {
            let touches = |p: &&Player| p.online && p.id != id && (p.x - x).abs() < 4.5 && (p.y - y).abs() < 5.5;
            if let Some(next) = self.players.iter().find(touches) {
                let news = format!("{} ga bomba til {}!", self.players[i].name, next.name);
                self.potato = Some((next.id, left, 0.8));
                self.say(news);
            }
        }
    }

    /// Ends every event.
    fn clear_events(&mut self) {
        self.events.clear();
        self.combo = None;
        self.grinch = None;
        self.deer.clear();
        self.bombs.clear();
        self.snowballs.clear();
        self.potato = None;
        for p in &mut self.players {
            p.drunk = 0.0;
        }
    }

    fn calm(&mut self) {
        self.clear_events();
        self.booms.clear();
        self.rollers.clear();
        self.icicles.clear();
        self.shards.clear();
        self.bolts.clear();
        self.shout = None;
        self.sleigh = SLEIGH;
    }

    fn after_break(&mut self) {
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if !p.offer.is_empty() {
                self.pick(p.id, fastrand::u8(0..p.offer.len() as u8));
            }
        }
        if self.round < self.rules.rounds {
            self.next_round();
        } else {
            self.phase = Phase::Podium;
        }
    }

    fn next_round(&mut self) {
        self.round += 1;
        self.phase = Phase::Countdown;
        self.left = 5.0;
        if self.maps.is_empty() {
            self.maps = (0..LEVELS.len() as u8).filter(|l| *l != self.level).collect();
            fastrand::shuffle(&mut self.maps);
        }
        self.level = self.maps.pop().unwrap_or(0);
        self.calm();
        self.items.clear();
        self.boxes.clear();
        self.golden = 0;
        self.photo = false;
        self.box_in = 6.0;
        (self.roll_in, self.icicle_in) = (8.0, 5.0);
        let (secs, full) = (f32::from(self.rules.secs), self.rules.kaos == FULL);
        self.next_event = secs - if full { 4.0 } else { 10.0 };
        self.combo_at = full.then(|| secs * rnd(0.5, 0.65));
        let n = self.players.len() as f32;
        for (i, p) in self.players.iter_mut().enumerate() {
            let a = i as f32 / n * std::f32::consts::TAU;
            (p.x, p.y) = (SLEIGH.0 + 26.0 * a.cos(), SLEIGH.1 + 14.0 * a.sin());
            p.reset();
        }
        for _ in 0..self.players.len() * 2 + 16 {
            self.spawn_item(1);
        }
    }

    fn end_round(&mut self) {
        self.phase = Phase::RoundEnd;
        let last = self.round >= self.rules.rounds;
        self.left = if last { 10.0 } else { f32::from(self.rules.pause) };
        self.calm();
        for p in &mut self.players {
            let (t, r) = (&mut p.total, p.tally);
            t.points += r.points;
            t.parcels += r.parcels;
            t.bumps += r.bumps;
            t.bumped += r.bumped;
            p.frozen = 0.0;
            p.power = None;
        }
        self.offer_upgrades();
    }

    fn offer_upgrades(&mut self) {
        let on = self.rules.upgrades && self.round < self.rules.rounds;
        let round = usize::from(self.round);
        for p in &mut self.players {
            p.offer.clear();
            // One for each round played, so the host cannot hand out two.
            if on && p.upgrades.len() < round {
                let mut all: Vec<_> = UPGRADES.into_iter().filter(|u| !p.has(*u)).collect();
                fastrand::shuffle(&mut all);
                all.truncate(3);
                p.offer = all;
            }
        }
        for i in 0..self.players.len() {
            if self.players[i].bot {
                self.pick(self.players[i].id, 0);
            }
        }
    }

    fn free_spot(&self) -> Option<(f32, f32)> {
        let map = self.map();
        (0..50).map(|_| (rnd(4.0, W - 4.0), rnd(6.0, H - 4.0))).find(|&(x, y)| {
            let near = (x - SLEIGH.0).abs() < 14.0 && (y - SLEIGH.1).abs() < 9.0;
            let pipe = map.chimneys.iter().any(|c| (x - c.0).abs() < 5.0 && (y - c.1).abs() < 6.0);
            !near && !pipe && !map.solid(x, y) && map.hole(x, y) > 1.5
        })
    }

    fn spawn_item(&mut self, value: u8) {
        if let Some((x, y)) = self.free_spot() {
            self.items.push(Item { x, y, value, cold: 0.0 });
        }
    }

    fn say(&mut self, text: String) {
        self.news = text;
        self.news_left = 3.0;
    }

    pub fn step(&mut self, dt: f32) {
        self.news_left -= dt;
        if self.news_left <= 0.0 {
            self.news.clear();
        }
        self.left = (self.left - dt).max(0.0);
        match self.phase {
            Phase::Lobby => self.move_players(dt),
            Phase::Countdown if self.left <= 0.0 => {
                self.phase = Phase::Play;
                self.left = f32::from(self.rules.secs);
            }
            Phase::Play => {
                self.play(dt);
                if self.left <= 0.0 {
                    self.end_round();
                }
            }
            // A pause of zero waits for the host, except before the podium.
            Phase::RoundEnd if self.left <= 0.0 && (self.rules.pause > 0 || self.round >= self.rules.rounds) => {
                self.after_break();
            }
            _ => {}
        }
    }

    fn move_players(&mut self, dt: f32) {
        let map = self.map();
        let ice = self.has(Event::Ice);
        let wind = if self.has(Event::Storm) { 13.0 * self.wind } else { 0.0 };
        let playing = self.phase == Phase::Play;
        let hurry = playing && self.left < 8.0;
        let still = playing && self.still();
        // A bot with the bomb runs at whoever is nearest.
        let chase = self.potato.and_then(|(id, ..)| {
            let me = self.players.iter().find(|p| p.id == id)?;
            let far = |p: &&Player| (p.x - me.x).hypot(p.y - me.y);
            let others = self.players.iter().filter(|p| p.online && p.id != id);
            others.min_by(|a, b| far(a).total_cmp(&far(b))).map(|p| (id, (p.x, p.y)))
        });
        let ripe = |p: &&Player| !p.carry.is_empty() && !p.safe();
        let prey: Vec<_> = self.players.iter().filter(ripe).map(|p| (p.id, p.x, p.y)).collect();
        for p in self.players.iter_mut().filter(|p| p.online) {
            if p.bot && still && !p.id.is_multiple_of(4) {
                p.dir = (0.0, 0.0);
            } else if p.bot && playing {
                let chase = chase.filter(|c| c.0 == p.id).map(|c| c.1);
                p.steer((dt, self.level, chase), &self.items, &prey, self.sleigh, &self.boxes, hurry);
            }
            p.run(dt, map, ice, wind, if self.potato.is_some_and(|b| b.0 == p.id) { 6.0 } else { 0.0 });
            if playing && map.hole(p.x, p.y) < 1.0 && !p.safe() {
                p.scatter(&mut self.items, map);
                p.tally.bumped += 1;
                // Time to climb out.
                (p.frozen, p.immune) = (1.5, 3.0);
            }
            let pipe = map.chimneys.iter().position(|c| (p.x - c.0).abs() < 3.0 && (p.y - c.1).abs() < 3.5);
            if let Some(i) = pipe {
                // Step off before it works again.
                if p.warp <= 0.0 {
                    let all = map.chimneys;
                    (p.x, p.y) = all[(i + fastrand::usize(1..all.len())) % all.len()];
                }
                p.warp = 0.4;
            }
        }
        // Found first and hit after, so two who dash into each other both fall.
        let mut hits = vec![];
        for (a, by) in self.players.iter().enumerate().filter(|(_, p)| p.online) {
            let giant = by.power == Some(Power::Giant);
            let ramming = !by.helpless() && (by.dash > 0.0 || giant || by.power == Some(Power::Star));
            // Somebody sent flying takes others along.
            let bowling = by.stun > 0.0 && by.vx.hypot(by.vy) > 15.0;
            if !ramming && !bowling {
                continue;
            }
            let (rx, ry, force) = if giant { (8.0, 9.0, 60.0) } else { (4.0, 5.0, 35.0) };
            let push = if ramming { (by.face.0 * force, by.face.1 * force) } else { (by.vx * 0.85, by.vy * 0.85) };
            for (b, hit) in self.players.iter().enumerate() {
                if a != b && (hit.x - by.x).abs() < rx && (hit.y - by.y).abs() < ry {
                    hits.push((b, ramming.then_some(a), push));
                }
            }
        }
        for (b, by, push) in hits {
            self.hit(b, by, push, if by.is_some() { "dunket" } else { "bowlet ned" });
        }
    }

    /// Turns a player to ice. A dash from anyone breaks it.
    fn freeze(&mut self, i: usize, secs: f32) {
        let p = &mut self.players[i];
        if !p.safe() {
            (p.frozen, p.dash) = (secs, 0.0);
        }
    }

    /// Knocks a player over; false if nothing hurts them now.
    fn hit(&mut self, i: usize, by: Option<usize>, push: (f32, f32), how: &str) -> bool {
        let map = self.map();
        let p = &self.players[i];
        if p.safe() {
            return false;
        }
        let lost = p.carry.len();
        let dethroned = by.is_some() && self.king == Some(p.id);
        let stolen = by.filter(|b| {
            let thief = &self.players[*b];
            thief.has(Upgrade::Thief) && thief.carry.len() < thief.room()
        });
        let p = &mut self.players[i];
        let loot = stolen.and_then(|_| p.carry.pop());
        p.scatter(&mut self.items, map);
        (p.vx, p.vy) = push;
        p.tally.bumped += 1;
        let name = p.name.clone();
        if let Some(at) = by {
            let taken = if dethroned { self.take_points(i, by, 2) } else { 0 };
            let b = &mut self.players[at];
            b.carry.extend(loot);
            b.tally.bumps += 1;
            if taken > 0 {
                let news = format!("{} tok {taken} poeng fra kong {name}!", b.name);
                self.say(news);
            } else if lost > 0 {
                let news = format!("{} {how} {name}!", b.name);
                self.say(news);
            }
        } else if lost > 0 {
            self.say(format!("{name} ble {how}!"));
        }
        true
    }

    /// Hits everyone this close, pushing them away.
    fn hit_near(&mut self, (x, y): (f32, f32), (rx, ry): (f32, f32), by: Option<usize>, push: f32, how: &str) {
        for i in 0..self.players.len() {
            let (dx, dy) = (self.players[i].x - x, self.players[i].y - y);
            if by != Some(i) && (dx / rx).hypot(dy / ry) < 1.0 {
                let d = dx.hypot(dy).max(0.01);
                self.hit(i, by, (dx / d * push, dy / d * push), how);
            }
        }
    }

    fn play(&mut self, dt: f32) {
        self.move_players(dt);
        self.run_events(dt);
        self.fly(dt);
        self.roll(dt);
        self.open_boxes(dt);

        let map = self.map();
        let pulls = |p: &&Player| p.online && p.power == Some(Power::Magnet) && p.carry.len() < p.room();
        let magnets: Vec<_> = self.players.iter().filter(pulls).map(|p| (p.x, p.y)).collect();
        for i in &mut self.items {
            i.cold = (i.cold - dt).max(0.0);
            let pull = magnets.iter().map(|m| (m.0 - i.x, m.1 - i.y)).find(|d| d.0.hypot(d.1) < 28.0);
            let v = match (pull, map.belt(i.x, i.y)) {
                (Some((dx, dy)), _) => {
                    let d = dx.hypot(dy).max(0.5);
                    (dx / d * 55.0, dy / d * 55.0)
                }
                (_, Some(b)) => b.v,
                _ => continue,
            };
            // Never into a wall, where nobody could reach it.
            let x = (i.x + v.0 * dt).clamp(3.0, W - 3.0);
            if !map.solid(x, i.y) {
                i.x = x;
            }
            let y = (i.y + v.1 * dt).clamp(7.0, H - 3.0);
            if !map.solid(i.x, y) {
                i.y = y;
            }
        }
        let mut news = None;
        let double = if self.has(Event::Double) { 2 } else { 1 };
        let sleigh = self.sleigh;
        for p in self.players.iter_mut().filter(|p| p.online && !p.helpless()) {
            let reach = if p.has(Upgrade::Magnet) { 4.0 } else { 0.0 };
            self.items.retain(|i| {
                let close = (i.x - p.x).abs() < 3.0 + reach && (i.y - p.y).abs() < 4.0 + reach;
                let take = close && i.cold <= 0.0 && p.carry.len() < p.room();
                if take {
                    p.carry.push(i.value);
                }
                !take
            });
            let home = (p.x - sleigh.0).abs() < 8.5 && (p.y - sleigh.1).abs() < 5.5;
            if home && !p.carry.is_empty() {
                p.tally.parcels += p.carry.len() as u16;
                p.cheered = p.carry.drain(..).map(u16::from).sum::<u16>() * double;
                p.cheer = 1.2;
                let photo = self.left <= 5.0 && !self.photo;
                if photo {
                    self.photo = true;
                    p.cheered += 3;
                }
                p.score += p.cheered;
                p.tally.points += p.cheered;
                if photo {
                    news = Some(format!("På streken! {} fikk 3 ekstra!", p.name));
                } else if p.cheered >= 3 {
                    news = Some(format!("{} fikk {} poeng!", p.name, p.cheered));
                }
            }
        }
        if let Some(n) = news {
            self.say(n);
        }
        self.crown();

        self.spawn -= dt;
        let rain = self.has(Event::Rain);
        let cap = if rain { 80 } else { self.players.len() * 2 + 16 };
        if self.spawn <= 0.0 && self.items.len() < cap {
            self.spawn = if rain { 0.12 } else { 0.3 };
            self.spawn_item(1);
        }
        let gold = [f32::from(self.rules.secs) / 2.0, 20.0];
        if gold.get(usize::from(self.golden)).is_some_and(|t| self.left <= *t) {
            self.golden += 1;
            self.spawn_item(5);
            self.say("Gullpakken er ute! 5 poeng!".into());
        }
    }

    /// Snowballs, bombs, deer and the sleigh.
    fn fly(&mut self, dt: f32) {
        let map = self.map();
        let mut balls = std::mem::take(&mut self.snowballs);
        balls.retain_mut(|b| {
            b.x += b.v.0 * dt;
            b.y += b.v.1 * dt;
            b.left -= dt;
            let struck = self
                .players
                .iter()
                .position(|p| p.id != b.by && p.online && (p.x - b.x).abs() < 3.5 && (p.y - b.y).abs() < 4.5);
            if let Some(i) = struck {
                let by = self.players.iter().position(|p| p.id == b.by);
                if self.hit(
                    i,
                    by,
                    (b.v.0 * 0.5, b.v.1 * 0.5),
                    if by.is_some() { "frøs" } else { "truffet av en snøball" },
                ) {
                    // Those from nobody are many.
                    self.players[i].frozen = if by.is_some() { 1.8 } else { 0.9 };
                }
            }
            struck.is_none() && b.left > 0.0 && !map.solid(b.x, b.y)
        });
        self.snowballs = balls;

        self.booms.retain_mut(|b| {
            b.2 -= dt;
            b.2 > 0.0
        });
        for b in &mut self.bombs {
            b.2 -= dt;
        }
        while let Some(i) = self.bombs.iter().position(|b| b.2 <= 0.0) {
            let (x, y, _) = self.bombs.swap_remove(i);
            self.booms.push((x, y, 0.5));
            self.hit_near((x, y), (10.0, 9.0), None, 55.0, "sprengt");
        }

        let way = self.wind;
        for d in &mut self.deer {
            d.0 += way * 42.0 * dt;
        }
        self.deer.retain(|d| if way > 0.0 { d.0 < W + 5.0 } else { d.0 > -5.0 });
        for d in self.deer.clone() {
            self.hit_near(d, (6.0, 5.5), None, 45.0, "meid ned av reinsdyr");
        }

        let runs = self.has(Event::Runaway);
        let goal = if runs { self.sleigh_to } else { SLEIGH };
        let (dx, dy) = (goal.0 - self.sleigh.0, goal.1 - self.sleigh.1);
        let d = dx.hypot(dy);
        if d > 0.5 {
            let reach = (21.0 * dt).min(d);
            self.sleigh = (self.sleigh.0 + dx / d * reach, self.sleigh.1 + dy / d * reach);
        } else if runs {
            self.sleigh_to = (rnd(15.0, W - 15.0), rnd(12.0, H - 12.0));
        }
    }

    fn open_boxes(&mut self, dt: f32) {
        if let Some((_, _, left)) = &mut self.shout {
            *left -= dt;
            if *left <= 0.0 {
                self.shout = None;
            }
        }
        // The next one only starts coming once there is room for it.
        if self.boxes.len() < KAOS[usize::from(self.rules.kaos)].2 {
            self.box_in -= dt;
        }
        if self.box_in <= 0.0 {
            self.box_in = if self.rules.kaos == FULL { 5.0 } else { 10.0 };
            self.boxes.extend(self.free_spot());
        }
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let touches = |b: &(f32, f32)| (b.0 - p.x).abs() < 3.5 && (b.1 - p.y).abs() < 4.5;
            if !p.online || p.helpless() || p.power.is_some() {
                continue;
            }
            let Some(b) = self.boxes.iter().position(touches) else { continue };
            self.boxes.swap_remove(b);
            self.give(i, POWERS[fastrand::usize(..POWERS.len())]);
        }
    }

    fn give(&mut self, i: usize, power: Power) {
        let (name, id) = (self.players[i].name.clone(), self.players[i].id);
        let mut others: Vec<_> = (0..self.players.len()).filter(|j| *j != i && self.players[*j].online).collect();
        let (secs, news) = match power {
            Power::Rocket => (7.0, "fikk rakett!"),
            Power::Star => (7.0, "fikk stjerne! Løp!"),
            Power::Snow => (15.0, "fikk snøballer som fryser folk!"),
            Power::Giant => (9.0, "ble en kjempe!"),
            Power::Magnet => (9.0, "fikk magnet!"),
            Power::Freeze => {
                for j in others {
                    self.freeze(j, 3.0);
                }
                (0.0, "frøs alle andre til is!")
            }
            Power::Swap => {
                others.push(i);
                let spots: Vec<_> = others.iter().map(|j| (self.players[*j].x, self.players[*j].y)).collect();
                // Everyone moves one step round a random ring, so nobody stays.
                let mut ring: Vec<_> = (0..others.len()).collect();
                fastrand::shuffle(&mut ring);
                for (n, from) in ring.iter().enumerate() {
                    let p = &mut self.players[others[*from]];
                    (p.x, p.y) = spots[ring[(n + 1) % ring.len()]];
                    p.warp = 0.4;
                }
                (0.0, "byttet plass på alle!")
            }
            Power::Rob => {
                for j in others {
                    let room = 12usize.saturating_sub(self.players[i].carry.len());
                    let carry = &mut self.players[j].carry;
                    let loot = carry.split_off(carry.len().saturating_sub(room));
                    self.players[i].carry.extend(loot);
                }
                (0.0, "ranet alle pakkene!")
            }
            Power::Thunder => {
                others.sort_by_key(|j| std::cmp::Reverse(self.players[*j].score));
                for j in others.into_iter().take(3) {
                    let (x, y) = (self.players[j].x, self.players[j].y);
                    self.bolts.push((x, y, 0.6));
                    self.booms.push((x, y, 0.5));
                    self.hit(j, Some(i), (0.0, 0.0), "lynte ned");
                }
                (0.0, "kalte på torden!")
            }
        };
        if secs > 0.0 {
            let p = &mut self.players[i];
            (p.power, p.power_left, p.ammo) = (Some(power), secs, 5);
        }
        self.shout = Some((power, id, 2.0));
        self.say(format!("{name} {news}"));
    }

    /// Giant snowballs and icicles, more of them each round.
    fn roll(&mut self, dt: f32) {
        let map = self.map();
        let pace = 1.0 + 0.15 * f32::from(self.round.saturating_sub(1)) + 0.2 * f32::from(self.rules.kaos);
        self.roll_in -= dt * pace;
        if map.rolls > 0.0 && self.roll_in <= 0.0 {
            self.roll_in = map.rolls;
            let side = if fastrand::bool() { 1.0 } else { -1.0 };
            let (from, speed, drift) = (1.0 - 2.0 * f32::from(u8::from(side > 0.0)), 30.0, rnd(-5.0, 5.0));
            self.rollers.push(if fastrand::bool() {
                let x = W / 2.0 + from * (W / 2.0 + 8.0);
                Roller { x, y: rnd(12.0, H - 12.0), v: (side * speed, drift), left: (W + 16.0) / speed }
            } else {
                let y = H / 2.0 + from * (H / 2.0 + 8.0);
                Roller { x: rnd(15.0, W - 15.0), y, v: (drift, side * speed), left: (H + 16.0) / speed }
            });
        }
        self.rollers.retain_mut(|b| {
            (b.x, b.y) = (b.x + b.v.0 * dt, b.y + b.v.1 * dt);
            b.left -= dt;
            b.left > 0.0
        });
        for n in 0..self.rollers.len() {
            let (at, v) = ((self.rollers[n].x, self.rollers[n].y), self.rollers[n].v);
            for i in 0..self.players.len() {
                let p = &self.players[i];
                if (p.x - at.0).hypot(p.y - at.1) < 7.0 {
                    self.hit(i, None, (v.0 * 1.8, v.1 * 1.8), "rullet ned av en kjempesnøball");
                }
            }
        }

        self.icicle_in -= dt * pace;
        if map.icicles > 0.0 && self.icicle_in <= 0.0 {
            self.icicle_in = map.icicles;
            let online: Vec<_> = self.players.iter().filter(|p| p.online).collect();
            // Aimed where somebody is now, so standing still is a bad idea.
            if let Some(p) = fastrand::choice(online) {
                self.icicles.push((p.x + rnd(-4.0, 4.0), p.y + rnd(-3.0, 3.0), 1.4));
            }
        }
        for b in self.icicles.iter_mut().chain(&mut self.shards).chain(&mut self.bolts) {
            b.2 -= dt;
        }
        self.shards.retain(|b| b.2 > 0.0);
        self.bolts.retain(|b| b.2 > 0.0);
        while let Some(n) = self.icicles.iter().position(|b| b.2 <= 0.0) {
            let (x, y, _) = self.icicles.swap_remove(n);
            self.shards.push((x, y, 0.4));
            for i in 0..self.players.len() {
                let p = &self.players[i];
                if ((p.x - x) / 5.0).hypot((p.y - y) / 5.0) < 1.0 {
                    self.freeze(i, 2.0);
                }
            }
        }
    }

    /// Whether an event can start now.
    fn fits(&self, e: Event) -> bool {
        !self.has(e)
            && match e {
                // Standing still is no fun with deer coming. Full chaos stops everything else instead.
                Event::Stop => self.events.is_empty() || (self.rules.kaos == FULL && self.combo.is_none()),
                // Blind and the wrong way round is too much.
                Event::Dark => !self.has(Event::Glogg),
                Event::Glogg => !self.has(Event::Dark),
                _ => true,
            }
    }

    fn draw_event(&mut self) -> Option<Event> {
        for _ in 0..2 {
            if let Some(i) = self.deck.iter().rposition(|e| self.fits(*e)) {
                return Some(self.deck.remove(i));
            }
            self.deck = EVENTS.to_vec();
            fastrand::shuffle(&mut self.deck);
        }
        None
    }

    fn start_event(&mut self) {
        if self.has(Event::Stop) || self.combo.is_some() {
            return;
        }
        let Some(e) = self.draw_event() else { return };
        if e == Event::Stop {
            self.clear_events();
        }
        self.begin(e);
    }

    fn start_combo(&mut self, n: usize) {
        self.clear_events();
        for e in COMBOS[n] {
            self.begin(e);
        }
        self.combo = Some((n as u8, EVENT_SECS));
    }

    fn begin(&mut self, e: Event) {
        let online: Vec<_> = self.players.iter().filter(|p| p.online).map(|p| p.id).collect();
        if e == Event::Potato && online.len() < 2 {
            return;
        }
        self.events.push((e, if e == Event::Stop { STILL + STILL_WARNING } else { EVENT_SECS }));
        match e {
            Event::Potato => self.potato = fastrand::choice(online).map(|id| (id, EVENT_SECS, 1.0)),
            Event::Grinch => self.grinch = Some((3.0, 7.0)),
            Event::Deer | Event::Storm => {
                // Deer already running keep their way.
                if self.deer.is_empty() {
                    self.wind = if fastrand::bool() { 1.0 } else { -1.0 };
                }
                if e == Event::Deer {
                    let from = if self.wind > 0.0 { -10.0 } else { W + 10.0 };
                    let herd = (0..10).map(|n| {
                        (from - self.wind * rnd(0.0, 70.0), 8.0 + (n as f32 + fastrand::f32()) * (H - 16.0) / 10.0)
                    });
                    // Off the map on the near side is fine; they only leave on the far side.
                    self.deer.extend(herd);
                }
            }
            Event::Glogg => {
                for p in &mut self.players {
                    p.drunk = EVENT_SECS - 2.0;
                }
            }
            Event::Runaway => self.sleigh_to = (rnd(15.0, W - 15.0), rnd(12.0, H - 12.0)),
            _ => {}
        }
    }

    /// Turns everyone who moves when they must not to ice.
    fn catch_movers(&mut self) {
        // A moment's grace for slow fingers.
        if !self.events.iter().any(|e| e.0 == Event::Stop && e.1 <= STILL - 0.4) {
            return;
        }
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if (p.dir != (0.0, 0.0) || p.dash > 0.0)
                && !p.helpless()
                && self.hit(i, None, (0.0, 0.0), "tatt i å bevege seg")
            {
                self.players[i].frozen = 2.0;
            }
        }
    }

    fn run_events(&mut self, dt: f32) {
        self.events.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        if let Some((_, left)) = &mut self.combo {
            *left -= dt;
            if *left <= 0.0 {
                self.combo = None;
            }
        }
        if self.combo_at.is_some_and(|t| self.left <= t) && !self.has(Event::Stop) {
            self.combo_at = None;
            if self.combos.is_empty() {
                self.combos = (0..COMBOS.len()).collect();
                fastrand::shuffle(&mut self.combos);
            }
            if let Some(n) = self.combos.pop() {
                self.start_combo(n);
            }
        }
        if self.left <= self.next_event && self.left > 5.0 {
            let (wait, count, _) = KAOS[usize::from(self.rules.kaos)];
            let rush = self.rules.kaos == FULL && self.left <= 20.0;
            self.next_event -= if rush { wait / 2.0 } else { wait };
            for _ in 0..count {
                self.start_event();
            }
        }
        if self.has(Event::Bombs) {
            self.bomb_in -= dt;
            if self.bomb_in <= 0.0 {
                self.bomb_in = 0.3;
                let online: Vec<_> = self.players.iter().filter(|p| p.online).collect();
                // Half of them land near somebody.
                let at = match fastrand::choice(online) {
                    Some(p) if fastrand::bool() => (p.x + rnd(-12.0, 12.0), p.y + rnd(-9.0, 9.0)),
                    _ => (rnd(4.0, W - 4.0), rnd(7.0, H - 4.0)),
                };
                self.bombs.push((at.0.clamp(3.0, W - 3.0), at.1.clamp(7.0, H - 3.0), 1.8));
            }
        }
        if self.has(Event::Snowballs) {
            self.ball_in -= dt;
            if self.ball_in <= 0.0 {
                self.ball_in = 0.07;
                let (x, y, vx, vy) = match fastrand::u8(..4) {
                    0 => (3.0, rnd(7.0, H - 3.0), 42.0, rnd(-18.0, 18.0)),
                    1 => (W - 3.0, rnd(7.0, H - 3.0), -42.0, rnd(-18.0, 18.0)),
                    2 => (rnd(3.0, W - 3.0), 7.0, rnd(-18.0, 18.0), 34.0),
                    _ => (rnd(3.0, W - 3.0), H - 3.0, rnd(-18.0, 18.0), -34.0),
                };
                // Thrown by nobody.
                self.snowballs.push(Snowball { x, y, v: (vx, vy), by: u8::MAX, left: 3.5 });
            }
        }
        if !self.has(Event::Grinch) {
            self.grinch = None;
        }
        self.pass_bomb(dt);
        self.catch_movers();
        let Some((gx, gy)) = self.grinch else { return };
        let players = self.players.iter().enumerate().filter(|(_, p)| p.online);
        let Some((i, p)) = players.max_by_key(|(_, p)| p.score) else { return };
        let (dx, dy) = (p.x - gx, p.y - gy);
        let d = dx.hypot(dy).max(0.01);
        let reach = (25.0 * dt).min(d);
        self.grinch = Some((gx + dx / d * reach, gy + dy / d * reach));
        if d < 4.0 {
            self.hit(i, None, (0.0, 0.0), "tatt av Grinchen");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn playing(names: &[&str]) -> Game {
        let mut g = Game::default();
        for n in names {
            g.join(n, false).unwrap();
        }
        g.start();
        while g.phase != Phase::Play {
            g.step(DT);
        }
        g.items.clear();
        g
    }

    #[test]
    fn delivering_scores_the_value_carried() {
        let mut g = playing(&["A"]);
        g.players[0].carry = vec![1, 5];
        (g.players[0].x, g.players[0].y) = SLEIGH;
        g.step(DT);
        assert_eq!(g.players[0].score, 6);
        assert!(g.players[0].carry.is_empty());
    }

    #[test]
    fn dashing_into_someone_makes_them_drop_everything() {
        let mut g = playing(&["A", "B"]);
        (g.players[0].x, g.players[0].y) = (30.0, 20.0);
        (g.players[1].x, g.players[1].y) = (36.0, 20.0);
        g.players[1].carry = vec![1, 1];
        g.turn(0, 1, 0);
        g.dash(0);
        for _ in 0..6 {
            g.step(DT);
        }
        assert!(g.players[1].carry.is_empty());
        assert!(g.players[1].stun > 0.0);
    }

    #[test]
    fn letting_go_stops_after_a_short_slide() {
        let mut g = playing(&["A"]);
        (g.players[0].x, g.players[0].y) = (40.0, 20.0);
        g.turn(0, 1, 0);
        for _ in 0..15 {
            g.step(DT);
        }
        let from = g.players[0].x;
        g.turn(0, 0, 0);
        for _ in 0..30 {
            g.step(DT);
        }
        let slid = g.players[0].x - from;
        assert!((1.0..4.0).contains(&slid), "slid {slid}");
        assert!(g.players[0].vx.abs() < 0.1);
    }

    #[test]
    fn rejoining_keeps_the_score() {
        let mut g = playing(&["Kari", "B"]);
        g.players[0].score = 7;
        g.leave(0);
        assert!(g.join("b", false).is_err());
        assert_eq!(g.join("kari", false), Ok(0));
        assert_eq!(g.players[0].score, 7);
    }

    #[test]
    fn a_full_match_of_bots_reaches_the_podium() {
        let rules = Rules { rounds: 6, secs: 60, kaos: FULL, pause: 20, upgrades: true };
        let mut g = Game { rules, ..Game::default() };
        for _ in 0..20 {
            g.add_bot();
        }
        assert_eq!(g.players.len(), MAX_PLAYERS);
        g.start();
        for _ in 0..(30 * 510) {
            g.step(DT);
            assert!(g.players.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        }
        assert_eq!(g.phase, Phase::Podium);
        assert!(g.ranking()[0].score > 10);
        assert!(g.players.iter().all(|p| p.upgrades.len() == 5 && p.total.points == p.score));
    }

    #[test]
    fn the_host_can_extend_the_match_in_the_last_break() {
        let mut g = playing(&["A"]);
        g.adjust(0, true);
        assert_eq!(g.rules.rounds, 5, "not during play");
        g.rules.rounds = 1;
        g.left = 0.0;
        g.step(DT);
        assert_eq!(g.phase, Phase::RoundEnd);
        assert!(g.players[0].offer.is_empty());
        g.adjust(0, false);
        assert_eq!(g.rules.rounds, 1);
        g.adjust(0, true);
        assert_eq!(g.players[0].offer.len(), 3);
        g.pick(0, 9);
        g.pick(0, 1);
        g.pick(0, 1);
        assert_eq!(g.players[0].upgrades.len(), 1);
        g.start();
        assert_eq!((g.phase, g.round), (Phase::Countdown, 2));
    }

    #[test]
    fn a_manual_break_waits_for_the_host() {
        let mut g = playing(&["A"]);
        g.rules.pause = 0;
        g.left = 0.0;
        for _ in 0..3000 {
            g.step(DT);
        }
        assert_eq!(g.phase, Phase::RoundEnd);
    }

    #[test]
    fn snowballs_and_bombs_knock_people_over_but_not_stars() {
        let mut g = playing(&["A", "B"]);
        (g.players[0].x, g.players[0].y) = (40.0, 20.0);
        (g.players[1].x, g.players[1].y) = (50.0, 20.0);
        g.give(0, Power::Snow);
        g.turn(0, 1, 0);
        g.step(DT);
        g.dash(0);
        for _ in 0..8 {
            g.step(DT);
        }
        assert_eq!((g.players[0].tally.bumps, g.players[1].tally.bumped), (1, 1));
        g.players[1].immune = 0.0;
        g.give(1, Power::Star);
        g.bombs.push((g.players[1].x, g.players[1].y, 0.0));
        g.step(DT);
        assert_eq!(g.players[1].tally.bumped, 1);
    }

    #[test]
    fn chimneys_move_you_once() {
        let mut g = playing(&["A"]);
        (g.players[0].x, g.players[0].y) = LEVELS[0].chimneys[0];
        g.step(DT);
        let at = (g.players[0].x, g.players[0].y);
        let all = LEVELS[0].chimneys;
        assert!(at != all[0] && all.contains(&at));
        for _ in 0..60 {
            g.step(DT);
        }
        assert_eq!((g.players[0].x, g.players[0].y), at);
    }

    #[test]
    fn every_round_has_a_new_level() {
        let mut g = playing(&["A"]);
        let mut seen = vec![g.level];
        for _ in 0..4 {
            g.end_round();
            g.start();
            assert!(!seen.contains(&g.level));
            seen.push(g.level);
        }
        assert_eq!(seen[0], 0);
    }

    #[test]
    fn ice_holds_until_a_dash_breaks_it() {
        let mut g = playing(&["A", "B"]);
        (g.players[0].x, g.players[0].y) = (60.0, 42.0);
        (g.players[1].x, g.players[1].y) = (66.0, 42.0);
        g.give(0, Power::Freeze);
        g.turn(1, 1, 0);
        for _ in 0..15 {
            g.step(DT);
        }
        assert_eq!(g.players[0].frozen, 0.0);
        assert!(g.players[1].frozen > 2.0 && (g.players[1].x - 66.0).abs() < 0.1);
        g.turn(0, 1, 0);
        g.dash(0);
        for _ in 0..6 {
            g.step(DT);
        }
        assert_eq!(g.players[1].frozen, 0.0);
        assert_eq!(g.players[0].tally.bumps, 1);
    }

    #[test]
    fn robbing_takes_everything_and_delivers_it() {
        let mut g = playing(&["A", "B", "C"]);
        for p in &mut g.players[1..] {
            (p.x, p.y, p.carry) = (20.0, 20.0, vec![5, 5, 5]);
        }
        g.give(0, Power::Rob);
        assert_eq!(g.players[0].carry.len(), 6);
        assert!(g.players[1].carry.is_empty());
        (g.players[0].x, g.players[0].y) = SLEIGH;
        g.step(DT);
        assert_eq!(g.players[0].score, 30);
    }

    #[test]
    fn swapping_moves_everyone() {
        let mut g = playing(&["A", "B", "C"]);
        let spot = |g: &Game| g.players.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>();
        let old = spot(&g);
        g.give(0, Power::Swap);
        let new = spot(&g);
        assert!(old.iter().zip(&new).all(|(a, b)| a != b));
        assert!(old.iter().all(|a| new.contains(a)));
    }

    #[test]
    fn knocking_over_the_king_takes_points() {
        let mut g = playing(&["A", "B"]);
        g.players[1].score = 6;
        g.players[1].tally.points = 6;
        g.step(DT);
        assert_eq!(g.king, Some(1));
        g.hit(1, Some(0), (0.0, 0.0), "dunket");
        assert_eq!((g.players[0].score, g.players[1].score), (2, 4));
    }

    #[test]
    fn the_bomb_passes_by_touch_and_blows_up_on_the_last_holder() {
        let mut g = playing(&["A", "B"]);
        (g.players[0].x, g.players[0].y) = (60.0, 42.0);
        (g.players[1].x, g.players[1].y) = (63.0, 42.0);
        (g.players[1].score, g.players[1].tally.points) = (4, 4);
        g.potato = Some((0, 0.5, 0.0));
        g.step(DT);
        assert_eq!(g.potato.map(|b| b.0), Some(1));
        for _ in 0..20 {
            g.step(DT);
        }
        assert!(g.potato.is_none());
        assert_eq!(g.players[1].score, 1);
        assert!(g.players[0].tally.bumped == 1 && g.players[1].tally.bumped == 1);
    }

    #[test]
    fn moving_when_the_music_stops_turns_you_to_ice() {
        let mut g = playing(&["A", "B"]);
        g.turn(0, 1, 0);
        g.events.push((Event::Stop, STILL + 1.0));
        g.step(DT);
        assert!(g.stop_warning().is_some() && g.players[0].frozen == 0.0);
        for _ in 0..50 {
            g.step(DT);
        }
        assert!(g.still());
        assert!(g.players[0].frozen > 0.0 && g.players[1].frozen == 0.0);
    }

    #[test]
    fn full_chaos_overlaps_events_and_has_one_combo_a_round() {
        for _ in 0..20 {
            let mut g = playing(&["A", "B"]);
            g.rules.kaos = FULL;
            g.end_round();
            g.start();
            let (mut busy, mut all, mut combos, mut had) = (0, 0, 0, false);
            while g.phase != Phase::RoundEnd {
                g.step(DT);
                if g.phase == Phase::Play && g.left < g.rules.secs as f32 - 12.0 {
                    all += 1;
                    busy += usize::from(g.events.len() >= 2);
                }
                combos += usize::from(g.combo.is_some() && !had);
                had = g.combo.is_some();
                assert!(!(g.has(Event::Dark) && g.has(Event::Glogg)));
                assert!(!g.has(Event::Stop) || g.events.len() == 1);
                assert!(g.sane());
            }
            assert_eq!(combos, 1);
            assert!(busy * 3 > all, "{busy} of {all}");
        }
    }

    #[test]
    fn snowballs_come_from_nobody_and_freeze() {
        let mut g = playing(&["A"]);
        let (x, y) = (g.players[0].x, g.players[0].y);
        g.snowballs.push(Snowball { x, y, v: (1.0, 0.0), by: u8::MAX, left: 1.0 });
        g.step(DT);
        assert!(g.players[0].frozen > 0.5 && g.snowballs.is_empty());
        g.begin(Event::Snowballs);
        fastrand::seed(1234);
        g.step(DT);
        assert!(!g.snowballs.is_empty());
        assert_eq!(g.snowballs[0].by, u8::MAX);
    }

    #[test]
    fn two_who_dash_into_each_other_both_fall() {
        let mut g = playing(&["A", "B"]);
        (g.players[0].x, g.players[0].y) = (60.0, 42.0);
        (g.players[1].x, g.players[1].y) = (63.0, 42.0);
        (g.players[0].dash, g.players[1].dash) = (0.2, 0.2);
        g.step(DT);
        assert!(g.players.iter().all(|p| p.stun > 0.0));
    }

    #[test]
    fn people_take_the_place_of_bots_when_it_is_full() {
        let mut g = Game::default();
        for _ in 0..MAX_PLAYERS {
            g.add_bot();
        }
        assert!(g.join("Kari", false).is_ok());
        assert_eq!(g.players.len(), MAX_PLAYERS);
        assert!(g.players.iter().any(|p| p.name == "Kari" && !p.bot));
    }

    #[test]
    fn a_state_survives_the_wire_and_a_broken_one_is_refused() {
        let g = playing(&["A", "B"]);
        let mut g: Game = postcard::from_bytes(&postcard::to_allocvec(&g).unwrap()).unwrap();
        assert!(g.sane());
        g.bolts.push((0.0, f32::INFINITY, 1.0));
        assert!(!g.sane());
    }

    #[test]
    fn holes_freeze_and_snowballs_flatten() {
        let mut g = playing(&["A"]);
        g.level = 1;
        (g.players[0].x, g.players[0].y) = LEVELS[1].holes[0];
        g.players[0].carry = vec![1];
        g.step(DT);
        assert!(g.players[0].frozen > 1.0 && g.players[0].carry.is_empty());

        let mut g = playing(&["A"]);
        let (x, y) = (g.players[0].x, g.players[0].y);
        g.rollers.push(Roller { x, y, v: (30.0, 0.0), left: 1.0 });
        g.step(DT);
        assert!(g.players[0].stun > 0.0);
    }
}
