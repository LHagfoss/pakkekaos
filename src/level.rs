//! The maps. A new one each round.

use std::{collections::VecDeque, sync::LazyLock};

use crate::game::{H, SLEIGH, W};

type Spot = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Look {
    Crate,
    House,
    Candy,
    Rock,
}

/// A solid block: its top left corner and size.
#[derive(serde::Serialize)]
pub struct Wall {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub look: Look,
}

/// Carries everything on it along.
#[derive(serde::Serialize)]
pub struct Belt {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub v: Spot,
}

#[derive(serde::Serialize)]
pub struct Level {
    pub name: &'static str,
    pub ground: [u8; 3],
    /// No snow falls.
    pub indoor: bool,
    pub trees: &'static [Spot],
    pub walls: &'static [Wall],
    /// Always slippery: centre and radii.
    pub ponds: &'static [(f32, f32, f32, f32)],
    /// The sleigh stands on firm snow in the middle of a pond.
    pub island: bool,
    /// Run into one and come out of another.
    pub chimneys: &'static [Spot],
    pub belts: &'static [Belt],
    /// Fall in and freeze.
    pub holes: &'static [Spot],
    /// Seconds between giant snowballs and between icicles. Zero for none.
    pub rolls: f32,
    pub icicles: f32,
}

const fn wall(look: Look, x: f32, y: f32, w: f32, h: f32) -> Wall {
    Wall { x, y, w, h, look }
}

const fn belt(x: f32, y: f32, w: f32, h: f32, v: Spot) -> Belt {
    Belt { x, y, w, h, v }
}

pub static LEVELS: [Level; 5] = [
    Level {
        name: "SKOGEN",
        ground: [22, 38, 56],
        indoor: false,
        trees: &[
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
        ],
        walls: &[],
        ponds: &[(124.0, 23.0, 11.0, 5.0), (30.0, 37.0, 12.0, 5.0), (94.0, 60.0, 10.0, 5.0)],
        island: false,
        chimneys: &[(64.0, 11.0), (148.0, 32.0), (94.0, 76.0), (8.0, 58.0)],
        belts: &[],
        holes: &[],
        rolls: 14.0,
        icicles: 0.0,
    },
    Level {
        name: "ISVANNET",
        ground: [30, 44, 66],
        indoor: false,
        trees: &[
            (30.0, 12.0),
            (52.0, 8.0),
            (104.0, 8.0),
            (126.0, 12.0),
            (8.0, 28.0),
            (148.0, 28.0),
            (8.0, 56.0),
            (148.0, 56.0),
            (30.0, 74.0),
            (126.0, 74.0),
        ],
        walls: &[],
        ponds: &[(78.0, 42.0, 66.0, 33.0)],
        island: true,
        chimneys: &[(12.0, 14.0), (144.0, 14.0), (12.0, 72.0), (144.0, 72.0)],
        belts: &[],
        holes: &[
            (46.0, 24.0),
            (110.0, 24.0),
            (78.0, 18.0),
            (28.0, 42.0),
            (128.0, 42.0),
            (46.0, 60.0),
            (110.0, 60.0),
            (78.0, 67.0),
        ],
        rolls: 12.0,
        icicles: 6.0,
    },
    Level {
        name: "VERKSTEDET",
        ground: [48, 40, 36],
        indoor: true,
        trees: &[],
        walls: &[
            wall(Look::Crate, 8.0, 14.0, 10.0, 8.0),
            wall(Look::Crate, 138.0, 14.0, 10.0, 8.0),
            wall(Look::Crate, 8.0, 62.0, 10.0, 8.0),
            wall(Look::Crate, 138.0, 62.0, 10.0, 8.0),
            wall(Look::Crate, 44.0, 4.0, 18.0, 8.0),
            wall(Look::Crate, 94.0, 4.0, 18.0, 8.0),
            wall(Look::Crate, 44.0, 73.0, 18.0, 11.0),
            wall(Look::Crate, 94.0, 73.0, 18.0, 11.0),
            wall(Look::Crate, 36.0, 28.0, 8.0, 10.0),
            wall(Look::Crate, 36.0, 46.0, 8.0, 10.0),
            wall(Look::Crate, 112.0, 28.0, 8.0, 10.0),
            wall(Look::Crate, 112.0, 46.0, 8.0, 10.0),
        ],
        ponds: &[],
        island: false,
        chimneys: &[(78.0, 11.0), (6.0, 42.0), (150.0, 42.0), (78.0, 76.0)],
        belts: &[
            belt(30.0, 16.0, 96.0, 7.0, (17.0, 0.0)),
            belt(30.0, 61.0, 96.0, 7.0, (-17.0, 0.0)),
            belt(20.0, 24.0, 9.0, 36.0, (0.0, -17.0)),
            belt(127.0, 24.0, 9.0, 36.0, (0.0, 17.0)),
        ],
        holes: &[],
        rolls: 9.0,
        icicles: 0.0,
    },
    Level {
        name: "JULEBYEN",
        ground: [36, 34, 66],
        indoor: false,
        trees: &[(78.0, 10.0), (61.0, 73.0), (95.0, 73.0)],
        walls: &[
            wall(Look::House, 14.0, 5.0, 16.0, 11.0),
            wall(Look::House, 46.0, 5.0, 16.0, 11.0),
            wall(Look::House, 94.0, 5.0, 16.0, 11.0),
            wall(Look::House, 126.0, 5.0, 16.0, 11.0),
            wall(Look::House, 8.0, 37.0, 14.0, 11.0),
            wall(Look::House, 32.0, 37.0, 14.0, 11.0),
            wall(Look::House, 110.0, 37.0, 14.0, 11.0),
            wall(Look::House, 134.0, 37.0, 14.0, 11.0),
            wall(Look::House, 14.0, 68.0, 16.0, 11.0),
            wall(Look::House, 40.0, 68.0, 14.0, 11.0),
            wall(Look::House, 102.0, 68.0, 14.0, 11.0),
            wall(Look::House, 126.0, 68.0, 16.0, 11.0),
            wall(Look::Candy, 70.0, 21.0, 16.0, 2.0),
            wall(Look::Candy, 26.0, 26.0, 24.0, 2.0),
            wall(Look::Candy, 106.0, 26.0, 24.0, 2.0),
            wall(Look::Candy, 26.0, 57.0, 24.0, 2.0),
            wall(Look::Candy, 106.0, 57.0, 24.0, 2.0),
        ],
        ponds: &[(78.0, 67.0, 13.0, 6.0)],
        island: false,
        chimneys: &[(38.0, 14.0), (118.0, 14.0), (34.0, 70.0), (121.0, 70.0)],
        belts: &[],
        holes: &[],
        rolls: 8.0,
        icicles: 5.0,
    },
    Level {
        name: "GRINCHENS HULE",
        ground: [26, 42, 34],
        indoor: true,
        trees: &[],
        walls: &[
            wall(Look::Rock, 18.0, 14.0, 12.0, 9.0),
            wall(Look::Rock, 48.0, 10.0, 16.0, 7.0),
            wall(Look::Rock, 92.0, 12.0, 14.0, 7.0),
            wall(Look::Rock, 126.0, 16.0, 12.0, 9.0),
            wall(Look::Rock, 10.0, 38.0, 13.0, 9.0),
            wall(Look::Rock, 134.0, 40.0, 12.0, 9.0),
            wall(Look::Rock, 36.0, 32.0, 8.0, 7.0),
            wall(Look::Rock, 112.0, 46.0, 8.0, 7.0),
            wall(Look::Rock, 24.0, 60.0, 13.0, 8.0),
            wall(Look::Rock, 52.0, 66.0, 14.0, 7.0),
            wall(Look::Rock, 90.0, 68.0, 16.0, 7.0),
            wall(Look::Rock, 122.0, 62.0, 13.0, 8.0),
        ],
        ponds: &[(38.0, 48.0, 9.0, 5.0), (116.0, 34.0, 9.0, 5.0)],
        island: false,
        chimneys: &[(8.0, 12.0), (148.0, 74.0), (78.0, 12.0)],
        belts: &[],
        holes: &[(78.0, 64.0), (62.0, 24.0), (100.0, 25.0)],
        rolls: 5.0,
        icicles: 2.5,
    },
];

pub fn get(n: u8) -> &'static Level {
    &LEVELS[usize::from(n) % LEVELS.len()]
}

fn within(x: f32, y: f32, (bx, by, bw, bh): (f32, f32, f32, f32)) -> bool {
    (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
}

impl Level {
    /// No room for a nisse standing here.
    pub fn solid(&self, x: f32, y: f32) -> bool {
        self.trees.iter().any(|t| (x - t.0).abs() < 3.5 && (y - t.1).abs() < 4.5)
            || self.walls.iter().any(|b| within(x, y, (b.x - 2.0, b.y - 2.5, b.w + 4.0, b.h + 5.0)))
    }

    pub fn slippery(&self, x: f32, y: f32) -> bool {
        let island = self.island && ((x - SLEIGH.0) / 20.0).hypot((y - SLEIGH.1) / 11.0) < 1.0;
        !island && self.ponds.iter().any(|(px, py, rx, ry)| ((x - px) / rx).hypot((y - py) / ry) < 1.0)
    }

    /// How far from a hole, where 1 is its edge.
    pub fn hole(&self, x: f32, y: f32) -> f32 {
        self.holes.iter().map(|h| ((x - h.0) / 4.5).hypot((y - h.1) / 3.5)).fold(9.0, f32::min)
    }

    pub fn belt(&self, x: f32, y: f32) -> Option<&Belt> {
        self.belts.iter().find(|b| within(x, y, (b.x, b.y, b.w, b.h)))
    }
}

/// The map in squares, for bots.
const CELL: f32 = 2.0;
const COLS: usize = (W / CELL) as usize;
const ROWS: usize = (H / CELL) as usize;

/// Squares a nisse can stand anywhere in.
static FREE: LazyLock<Vec<Vec<bool>>> = LazyLock::new(|| {
    let open = |l: &Level, n: usize| {
        let (x, y) = ((n % COLS) as f32 * CELL, (n / COLS) as f32 * CELL);
        let ok = |x, y| !l.solid(x, y) && l.hole(x, y) > 1.0;
        x >= 2.0
            && x + CELL <= W - 2.0
            && y >= 7.0
            && y + CELL <= H - 3.0
            && [0.0, 0.5, 1.0].iter().all(|i| [0.0, 0.5, 1.0].iter().all(|j| ok(x + CELL * i, y + CELL * j)))
    };
    LEVELS.iter().map(|l| (0..COLS * ROWS).map(|n| open(l, n)).collect()).collect()
});

fn cell(at: Spot) -> usize {
    let (i, j) = ((at.0 / CELL).max(0.0) as usize, (at.1 / CELL).max(0.0) as usize);
    j.min(ROWS - 1) * COLS + i.min(COLS - 1)
}

/// For every square, the next one on the shortest way to `to`. Stops early once it knows about `from`.
fn routes(level: u8, to: usize, from: usize) -> Vec<Option<usize>> {
    let free = &FREE[usize::from(level) % LEVELS.len()];
    let mut next = vec![None; COLS * ROWS];
    let mut queue = VecDeque::from([to]);
    next[to] = Some(to);
    while let Some(n) = queue.pop_front() {
        let (i, j) = (n % COLS, n / COLS);
        let around = [
            (i > 0).then(|| n - 1),
            (i + 1 < COLS).then_some(n + 1),
            (j > 0).then(|| n - COLS),
            (j + 1 < ROWS).then_some(n + COLS),
        ];
        for m in around.into_iter().flatten() {
            if next[m].is_none() && (free[m] || m == from) {
                next[m] = Some(n);
                if m == from {
                    return next;
                }
                queue.push_back(m);
            }
        }
    }
    next
}

/// Which way to run to get from one place to another, around everything.
pub fn way(level: u8, from: Spot, to: Spot) -> Option<Spot> {
    let (a, b) = (cell(from), cell(to));
    let n = routes(level, b, a)[a].filter(|n| *n != a)?;
    Some(((n % COLS) as f32 - (a % COLS) as f32, (n / COLS) as f32 - (a / COLS) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_on_every_level_leads_to_the_sleigh() {
        for (l, level) in LEVELS.iter().enumerate() {
            let next = routes(l as u8, cell(SLEIGH), usize::MAX);
            let lost: Vec<_> = (0..COLS * ROWS)
                .filter(|n| FREE[l][*n] && next[*n].is_none())
                .map(|n| (n % COLS * 2, n / COLS * 2))
                .collect();
            assert!(lost.is_empty(), "{}: {lost:?}", level.name);
            assert!(next.iter().flatten().count() > COLS * ROWS / 3);
        }
    }

    #[test]
    fn starting_places_and_chimneys_are_clear() {
        for l in &LEVELS {
            for n in 0..64 {
                let a = n as f32 / 64.0 * std::f32::consts::TAU;
                let (x, y) = (SLEIGH.0 + 26.0 * a.cos(), SLEIGH.1 + 14.0 * a.sin());
                assert!(!l.solid(x, y) && l.hole(x, y) > 1.0, "{} at {x} {y}", l.name);
            }
            assert!(l.chimneys.len() > 1);
            for (x, y) in l.chimneys {
                assert!(!l.solid(*x, *y) && *y >= 7.0, "{} chimney {x} {y}", l.name);
            }
        }
    }
}
