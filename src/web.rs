//! One instance per browser room. Terminal clients and browsers share protocol v6.

#[allow(clippy::new_without_default)]
pub mod game;
pub mod level;
pub mod proto;

use game::{Game, Phase};
use proto::ServerMsg;
use std::cell::RefCell;

thread_local! {
    static ROOM: RefCell<Game> = RefCell::default();
    static INPUT: RefCell<Vec<u8>> = RefCell::new(vec![0; 65536]);
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn output(bytes: Vec<u8>) -> usize {
    let size = bytes.len();
    OUTPUT.set(bytes);
    size
}

#[unsafe(no_mangle)]
pub fn input_ptr() -> *mut u8 {
    INPUT.with_borrow_mut(|b| b.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub fn output_ptr() -> *const u8 {
    OUTPUT.with_borrow(|b| b.as_ptr())
}

#[unsafe(no_mangle)]
pub fn init(seed: u32) -> usize {
    fastrand::seed(seed.into());
    output(serde_json::to_vec(&level::LEVELS).unwrap())
}

#[unsafe(no_mangle)]
pub fn join(len: usize) -> i32 {
    INPUT.with_borrow(|b| {
        let name = std::str::from_utf8(&b[..len]).unwrap_or_default();
        ROOM.with_borrow_mut(|g| match g.join(name, false) {
            Ok(id) => id.into(),
            Err(reason) => -(output(reason.as_bytes().to_vec()) as i32),
        })
    })
}

#[unsafe(no_mangle)]
pub fn leave(id: u8) {
    ROOM.with_borrow_mut(|g| g.leave(id));
}

#[unsafe(no_mangle)]
pub fn turn(id: u8, x: i8, y: i8) {
    ROOM.with_borrow_mut(|g| g.turn(id, x, y));
}

#[unsafe(no_mangle)]
pub fn dash(id: u8) {
    ROOM.with_borrow_mut(|g| g.dash(id));
}

#[unsafe(no_mangle)]
pub fn pick(id: u8, n: u8) {
    ROOM.with_borrow_mut(|g| g.pick(id, n));
}

#[unsafe(no_mangle)]
pub fn adjust(setting: usize, up: bool) {
    ROOM.with_borrow_mut(|g| g.adjust(setting, up));
}

#[unsafe(no_mangle)]
pub fn bot() {
    ROOM.with_borrow_mut(Game::add_bot);
}

#[unsafe(no_mangle)]
pub fn start() {
    ROOM.with_borrow_mut(Game::start);
}

#[unsafe(no_mangle)]
pub fn tick(dt: f32) -> bool {
    ROOM.with_borrow_mut(|g| {
        if dt > 0.0 {
            g.step(dt);
        }
        let active = matches!(g.phase, Phase::Play | Phase::Countdown | Phase::RoundEnd);
        output(postcard::to_allocvec(&ServerMsg::State(Box::new(g.clone()))).unwrap());
        active
    })
}

#[unsafe(no_mangle)]
pub fn snapshot_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}

#[unsafe(no_mangle)]
pub fn decode(len: usize) -> usize {
    INPUT.with_borrow(|b| match postcard::from_bytes::<ServerMsg>(&b[..len]) {
        Ok(ServerMsg::State(g)) if !g.sane() => 0,
        Ok(msg) => output(serde_json::to_vec(&msg).unwrap()),
        Err(_) => 0,
    })
}
