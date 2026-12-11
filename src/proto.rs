//! Wire messages: a big-endian u32 length, then postcard.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::game::Game;

pub const PORT: u16 = 7777;
pub const VERSION: u8 = 3;
pub const PING: &[u8] = b"PAKKEKAOS?3";
pub const PONG: &[u8] = b"PAKKEKAOS!3";

#[derive(Serialize, Deserialize)]
pub enum ClientMsg {
    Hello {
        version: u8,
        name: String,
        password: String,
    },
    Turn(i8, i8),
    Dash,
    /// Choose an upgrade.
    Pick(u8),
    Start,
}

#[derive(Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome(u8),
    Denied(String),
    State(Box<Game>),
}

pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    let body = postcard::to_allocvec(msg).expect("messages always serialize");
    let mut frame = (body.len() as u32).to_be_bytes().to_vec();
    frame.extend(body);
    frame
}

pub fn send<T: Serialize>(mut to: impl Write, msg: &T) -> io::Result<()> {
    to.write_all(&encode(msg))
}

pub fn recv<T: DeserializeOwned>(mut from: impl Read, max: usize) -> io::Result<T> {
    let mut len = [0; 4];
    from.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(io::Error::other("frame too large"));
    }
    let mut body = vec![0; len];
    from.read_exact(&mut body)?;
    postcard::from_bytes(&body).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_oversized_ones_are_refused() {
        let frame = encode(&ServerMsg::Denied("nei".into()));
        assert!(matches!(recv(&frame[..], 100), Ok(ServerMsg::Denied(s)) if s == "nei"));
        assert!(recv::<ServerMsg>(&frame[..], 2).is_err());
    }
}
