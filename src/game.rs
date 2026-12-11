//! Rules and simulation. No IO, so a whole match can be stepped in a test.

use serde::{Deserialize, Serialize};

pub const W: f32 = 156.0;
pub const H: f32 = 84.0;
/// Where the sleigh parks.
pub const SLEIGH: (f32, f32) = (W / 2.0, H / 2.0);
pub const TREES: [(f32, f32); 18] = [
    (16.0, 13.0),
    (45.0, 10.0),
    (84.0, 13.0),
    (118.0, 11.0),
    (142.0, 16.0),
    (30.0, 27.0),
    (62.0, 24.0),
    (106.0, 28.0),
    (134.0, 38.0),
    (14.0, 44.0),
    (40.0, 48.0),
    (114.0, 50.0),
    (146.0, 58.0),
    (22.0, 66.0),
    (54.0, 64.0),
    (80.0, 71.0),
    (106.0, 70.0),
    (130.0, 74.0),
];
/// Frozen ponds, always slippery: centre and radii.
pub const PONDS: [(f32, f32, f32, f32); 3] =
    [(124.0, 23.0, 11.0, 5.0), (30.0, 37.0, 12.0, 5.0), (94.0, 60.0, 10.0, 5.0)];
/// Run into one and come out of another.
pub const CHIMNEYS: [(f32, f32); 4] = [(64.0, 11.0), (148.0, 32.0), (94.0, 76.0), (8.0, 58.0)];
pub const MAX_PLAYERS: usize = 12;
const EVENT_SECS: f32 = 10.0;
const ROUND_SECS: [u16; 5] = [60, 90, 120, 180, 240];
/// Zero waits for the host.
const PAUSES: [u16; 4] = [20, 45, 90, 0];
/// Seconds between events, how many come at once, and mystery boxes, for each chaos level.
const KAOS: [(f32, usize, usize); 3] = [(24.0, 1, 3), (15.0, 1, 5), (11.0, 2, 8)];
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
}

const EVENTS: [Event; 10] = [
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
];

/// What a mystery box gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    Rocket,
    /// Nothing hurts, and touching others bumps them.
    Star,
    /// Dash throws snowballs.
    Snow,
    /// Reverses everyone else's controls.
    Glogg,
    Swap,
}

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
    cold: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snowball {
    pub x: f32,
    pub y: f32,
    v: (f32, f32),
    by: u8,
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
    /// Time left to show the last delivery, and how much it was worth.
    pub cheer: f32,
    pub cheered: u8,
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
    ammo: u8,
    /// Time before a chimney works again.
    warp: f32,
    dir: (f32, f32),
    /// The last way they ran, for dashing while standing still.
    face: (f32, f32),
    /// A dash pressed a little early still happens.
    want: f32,
    cooldown: f32,
    immune: f32,
    bot: bool,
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
    /// Active events and their time left, newest last.
    pub events: Vec<(Event, f32)>,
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
    pub news: String,
    news_left: f32,
    deck: Vec<Event>,
    next_event: f32,
    sleigh_to: (f32, f32),
    spawn: f32,
    box_in: f32,
    bomb_in: f32,
    golden: u8,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            phase: Phase::Lobby,
            left: 0.0,
            round: 0,
            rules: Rules::default(),
            events: vec![],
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
            news: String::new(),
            news_left: 0.0,
            deck: vec![],
            next_event: 0.0,
            sleigh_to: SLEIGH,
            spawn: 0.0,
            box_in: 0.0,
            bomb_in: 0.0,
            golden: 0,
        }
    }
}

fn rnd(a: f32, b: f32) -> f32 {
    a + fastrand::f32() * (b - a)
}

fn in_tree(x: f32, y: f32) -> bool {
    TREES.iter().any(|t| (x - t.0).abs() < 3.5 && (y - t.1).abs() < 4.5)
}

pub fn on_pond(x: f32, y: f32) -> bool {
    PONDS.iter().any(|(px, py, rx, ry)| ((x - px) / rx).powi(2) + ((y - py) / ry).powi(2) < 1.0)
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
        if self.has(Upgrade::Sack) { 5 } else { 3 }
    }

    fn safe(&self) -> bool {
        !self.online || self.immune > 0.0 || self.power == Some(Power::Star)
    }

    /// Back to the start of a round.
    fn reset(&mut self) {
        (self.vx, self.vy) = (0.0, 0.0);
        // Players may be holding a key already, and only send changes.
        if self.bot {
            self.dir = (0.0, 0.0);
        }
        (self.stun, self.immune, self.dash, self.cooldown, self.drunk) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.power = None;
        self.carry.clear();
        self.tally = Tally::default();
    }

    fn scatter(&mut self, items: &mut Vec<Item>) {
        let keep = if self.has(Upgrade::Helmet) && self.online { self.carry.len().div_ceil(2) } else { 0 };
        for value in self.carry.drain(keep..) {
            items.push(Item {
                x: (self.x + rnd(-7.0, 7.0)).clamp(3.0, W - 3.0),
                y: (self.y + rnd(-5.0, 5.0)).clamp(3.0, H - 3.0),
                value,
                cold: 0.5,
            });
        }
        self.stun = 0.6;
        self.immune = 2.1;
        self.dash = 0.0;
    }

    fn steer(
        &mut self,
        dt: f32,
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
        if blocked && self.stun <= 0.0 {
            let side = if fastrand::bool() { 1.0 } else { -1.0 };
            self.dir = (self.dir.1 * side, self.dir.0 * side);
            self.think = 0.4;
            return;
        }
        let full = self.room() - usize::from(self.id.is_multiple_of(2));
        let home = self.carry.len() >= full || (hurry && !self.carry.is_empty());
        let gift = boxes.iter().find(|b| self.power.is_none() && (b.0 - self.x).abs() + (b.1 - self.y).abs() < 22.0);
        let goal = if let Some(b) = gift {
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
        self.dir = if dx.abs() > dy.abs() { (dx.signum(), 0.0) } else { (0.0, dy.signum()) };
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
        if self.want > 0.0 && self.cooldown <= 0.0 && self.stun <= 0.0 {
            self.want = 0.0;
            self.dash = 0.2;
            self.cooldown = if self.has(Upgrade::Dash) { 0.7 } else { 1.5 };
        }
    }

    fn run(&mut self, dt: f32, ice: bool, wind: f32) {
        for t in [
            &mut self.dash,
            &mut self.stun,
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
        let ice = !spikes && (ice || on_pond(self.x, self.y));
        let wind = if spikes { 0.0 } else { wind };
        let speed = if self.stun > 0.0 {
            0.0
        } else if self.dash > 0.0 {
            58.0
        } else {
            let shoes = if self.has(Upgrade::Shoes) { 5.0 } else { 0.0 };
            let rocket = if self.power == Some(Power::Rocket) { 22.0 } else { 0.0 };
            28.0 + shoes + rocket - 12.0 * self.carry.len() as f32 / self.room() as f32
        };
        let grip = match (self.dash > 0.0, ice) {
            (true, _) => 40.0,
            (_, true) => 1.8,
            // Letting go slides about one nisse.
            _ if dir == (0.0, 0.0) => 8.0,
            _ => 18.0,
        };
        let k = (grip * dt).min(1.0);
        self.vx += (dir.0 * speed + wind - self.vx) * k;
        self.vy += (dir.1 * speed - self.vy) * k;
        let x = (self.x + self.vx * dt).clamp(2.0, W - 2.0);
        if in_tree(x, self.y) && !in_tree(self.x, self.y) {
            self.vx = 0.0;
        } else {
            self.vx = (x - self.x) / dt;
            self.x = x;
        }
        let y = (self.y + self.vy * dt).clamp(7.0, H - 3.0);
        if in_tree(self.x, y) && !in_tree(self.x, self.y) {
            self.vy = 0.0;
        } else {
            self.vy = (y - self.y) / dt;
            self.y = y;
        }
    }
}

impl Game {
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
        let id = free.ok_or("Spillet er fullt.")?;
        let a = f32::from(id) / MAX_PLAYERS as f32 * std::f32::consts::TAU;
        self.players.push(Player {
            id,
            name,
            x: SLEIGH.0 + 30.0 * a.cos(),
            y: SLEIGH.1 + 16.0 * a.sin(),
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
        if self.phase == Phase::Lobby {
            self.players.retain(|p| p.id != id);
        } else if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            p.online = false;
            p.dir = (0.0, 0.0);
            p.scatter(&mut self.items);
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
            if p.stun > 0.0 {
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
            0 => r.rounds = if up { r.rounds + 1 } else { r.rounds - 1 }.clamp(self.round.max(1), 10),
            1 => r.secs = step_in(&ROUND_SECS, r.secs, up),
            2 => r.kaos = if up { (r.kaos + 1).min(2) } else { r.kaos.saturating_sub(1) },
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
                self.next_round();
            }
            Phase::RoundEnd => self.after_break(),
            Phase::Podium => {
                self.phase = Phase::Lobby;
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

    fn calm(&mut self) {
        self.events.clear();
        self.grinch = None;
        self.deer.clear();
        self.bombs.clear();
        self.booms.clear();
        self.snowballs.clear();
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
        self.left = 3.0;
        self.calm();
        self.items.clear();
        self.boxes.clear();
        self.golden = 0;
        self.box_in = 4.0;
        self.next_event = f32::from(self.rules.secs) - 10.0;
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
            p.drunk = 0.0;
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
        (0..50).map(|_| (rnd(4.0, W - 4.0), rnd(6.0, H - 4.0))).find(|&(x, y)| {
            let near = (x - SLEIGH.0).abs() < 14.0 && (y - SLEIGH.1).abs() < 9.0;
            let pipe = CHIMNEYS.iter().any(|c| (x - c.0).abs() < 5.0 && (y - c.1).abs() < 6.0);
            !near && !pipe && !in_tree(x, y)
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
        let ice = self.has(Event::Ice);
        let wind = if self.has(Event::Storm) { 13.0 * self.wind } else { 0.0 };
        let playing = self.phase == Phase::Play;
        let hurry = playing && self.left < 8.0;
        let ripe = |p: &&Player| !p.carry.is_empty() && !p.safe();
        let prey: Vec<_> = self.players.iter().filter(ripe).map(|p| (p.id, p.x, p.y)).collect();
        for p in self.players.iter_mut().filter(|p| p.online) {
            if p.bot && playing {
                p.steer(dt, &self.items, &prey, self.sleigh, &self.boxes, hurry);
            }
            p.run(dt, ice, wind);
            let pipe = CHIMNEYS.iter().position(|c| (p.x - c.0).abs() < 3.0 && (p.y - c.1).abs() < 3.5);
            if let Some(i) = pipe {
                // Step off before it works again.
                if p.warp <= 0.0 {
                    (p.x, p.y) = CHIMNEYS[(i + fastrand::usize(1..CHIMNEYS.len())) % CHIMNEYS.len()];
                }
                p.warp = 0.4;
            }
        }
        for a in 0..self.players.len() {
            for b in 0..self.players.len() {
                let (hit, by) = (&self.players[b], &self.players[a]);
                let ramming = by.online && (by.dash > 0.0 || by.power == Some(Power::Star));
                if a != b && ramming && (hit.x - by.x).abs() < 4.0 && (hit.y - by.y).abs() < 5.0 {
                    let push = (by.face.0 * 35.0, by.face.1 * 35.0);
                    self.hit(b, Some(a), push, "dunket");
                }
            }
        }
    }

    /// Knocks a player over.
    fn hit(&mut self, i: usize, by: Option<usize>, push: (f32, f32), how: &str) {
        let p = &mut self.players[i];
        if p.safe() {
            return;
        }
        let lost = p.carry.len();
        let stolen = by.filter(|b| {
            let thief = &self.players[*b];
            thief.has(Upgrade::Thief) && thief.carry.len() < thief.room()
        });
        let p = &mut self.players[i];
        let loot = stolen.and_then(|_| p.carry.pop());
        p.scatter(&mut self.items);
        (p.vx, p.vy) = push;
        p.tally.bumped += 1;
        let name = p.name.clone();
        if let Some(b) = by {
            let b = &mut self.players[b];
            b.carry.extend(loot);
            b.tally.bumps += 1;
            if lost > 0 {
                let news = format!("{} {how} {name}!", b.name);
                self.say(news);
            }
        } else if lost > 0 {
            self.say(format!("{name} ble {how}!"));
        }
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
        self.open_boxes(dt);

        for i in &mut self.items {
            i.cold = (i.cold - dt).max(0.0);
        }
        let mut news = None;
        let double = if self.has(Event::Double) { 2 } else { 1 };
        let sleigh = self.sleigh;
        for p in self.players.iter_mut().filter(|p| p.online && p.stun <= 0.0) {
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
                p.cheered = p.carry.drain(..).sum::<u8>() * double;
                p.cheer = 1.2;
                p.score += u16::from(p.cheered);
                p.tally.points += u16::from(p.cheered);
                if p.cheered >= 3 {
                    news = Some(format!("{} fikk {} poeng!", p.name, p.cheered));
                }
            }
        }
        if let Some(n) = news {
            self.say(n);
        }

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
                self.hit(i, by, (b.v.0 * 0.5, b.v.1 * 0.5), "traff");
            }
            struck.is_none() && b.left > 0.0 && !in_tree(b.x, b.y)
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
        self.box_in -= dt;
        if self.box_in <= 0.0 && self.boxes.len() < KAOS[usize::from(self.rules.kaos)].2 {
            self.box_in = 3.0;
            self.boxes.extend(self.free_spot());
        }
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let touches = |b: &(f32, f32)| (b.0 - p.x).abs() < 3.5 && (b.1 - p.y).abs() < 4.5;
            if !p.online || p.stun > 0.0 || p.power.is_some() {
                continue;
            }
            let Some(b) = self.boxes.iter().position(touches) else { continue };
            self.boxes.swap_remove(b);
            let all = [Power::Rocket, Power::Star, Power::Snow, Power::Glogg, Power::Swap];
            self.give(i, all[fastrand::usize(..all.len())]);
        }
    }

    fn give(&mut self, i: usize, power: Power) {
        let name = self.players[i].name.clone();
        let (secs, news) = match power {
            Power::Rocket => (6.0, format!("{name} fikk rakett!")),
            Power::Star => (6.0, format!("{name} fikk stjerne! Løp!")),
            Power::Snow => (15.0, format!("{name} fikk snøballer!")),
            Power::Glogg => {
                for (j, p) in self.players.iter_mut().enumerate() {
                    if i != j {
                        p.drunk = 4.0;
                    }
                }
                (0.0, format!("{name} skjenket alle andre gløgg!"))
            }
            Power::Swap => {
                let others: Vec<_> = (0..self.players.len()).filter(|j| *j != i && self.players[*j].online).collect();
                let Some(j) = fastrand::choice(others) else { return };
                let (a, b) = (&self.players[i], &self.players[j]);
                let (a, b, news) = ((a.x, a.y), (b.x, b.y), format!("{name} byttet plass med {}!", b.name));
                (self.players[i].x, self.players[i].y) = b;
                (self.players[j].x, self.players[j].y) = a;
                (0.0, news)
            }
        };
        if secs > 0.0 {
            let p = &mut self.players[i];
            (p.power, p.power_left, p.ammo) = (Some(power), secs, 5);
        }
        self.say(news);
    }

    fn start_event(&mut self) {
        if self.deck.is_empty() {
            self.deck = EVENTS.to_vec();
            fastrand::shuffle(&mut self.deck);
        }
        let Some(e) = self.deck.pop().filter(|e| !self.has(*e)) else { return };
        self.events.push((e, EVENT_SECS));
        match e {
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
                    self.deer = herd.collect();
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

    fn run_events(&mut self, dt: f32) {
        self.events.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        if self.left <= self.next_event && self.left > 5.0 {
            let (wait, count, _) = KAOS[usize::from(self.rules.kaos)];
            self.next_event -= wait;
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
        if !self.has(Event::Grinch) {
            self.grinch = None;
        }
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
        let rules = Rules { rounds: 4, secs: 60, kaos: 2, pause: 20, upgrades: true };
        let mut g = Game { rules, ..Game::default() };
        for _ in 0..20 {
            g.add_bot();
        }
        assert_eq!(g.players.len(), MAX_PLAYERS);
        g.start();
        for _ in 0..(30 * 330) {
            g.step(DT);
            assert!(g.players.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        }
        assert_eq!(g.phase, Phase::Podium);
        assert!(g.ranking()[0].score > 10);
        assert!(g.players.iter().all(|p| p.upgrades.len() == 3 && p.total.points == p.score));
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
        (g.players[0].x, g.players[0].y) = CHIMNEYS[0];
        g.step(DT);
        let at = (g.players[0].x, g.players[0].y);
        assert!(at != CHIMNEYS[0] && CHIMNEYS.contains(&at));
        for _ in 0..60 {
            g.step(DT);
        }
        assert_eq!((g.players[0].x, g.players[0].y), at);
    }
}
