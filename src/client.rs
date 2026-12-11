//! Finds games on the network and talks to one.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use crate::{
    game::Game,
    online::{self, Place},
    proto::{self, ClientMsg, PING, PONG, PORT, ServerMsg, VERSION},
    server,
};

/// The most bytes a state may take.
const MAX_STATE: usize = 1 << 18;

struct Inbox {
    game: Arc<Game>,
    lost: bool,
}

pub struct Client {
    pub id: u8,
    pub place: Place,
    pub name: String,
    pub password: String,
    stream: TcpStream,
    inbox: Arc<Mutex<Inbox>>,
}

impl Client {
    pub fn connect(place: Place, name: &str, password: &str) -> Result<Self, String> {
        Self::dial(place, name, password).map_err(|e| match e.kind() {
            io::ErrorKind::Other => e.to_string(),
            _ => "Fikk ikke kontakt med spillet.".into(),
        })
    }

    fn dial(place: Place, name: &str, password: &str) -> io::Result<Self> {
        let wait = Duration::from_secs(4);
        let stream = match &place {
            Place::Near(ip) => TcpStream::connect_timeout(&SocketAddr::new(*ip, PORT), wait)?,
            Place::Far(code) => online::dial(code)?,
        };
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(wait))?;
        stream.set_write_timeout(Some(wait))?;
        let (name, password) = (name.to_string(), password.to_string());
        let hello = ClientMsg::Hello { version: VERSION, name: name.clone(), password: password.clone() };
        proto::send(&stream, &hello)?;
        let id = match proto::recv(&stream, 1024)? {
            ServerMsg::Welcome(id) => id,
            ServerMsg::Denied(why) => return Err(io::Error::other(why)),
            ServerMsg::State(_) => return Err(io::Error::other("Uventet svar.")),
        };
        let ServerMsg::State(game) = proto::recv(&stream, MAX_STATE)? else {
            return Err(io::Error::other("Uventet svar."));
        };
        if !game.sane() {
            return Err(io::Error::other("Uventet svar."));
        }
        let inbox = Arc::new(Mutex::new(Inbox { game: Arc::new(*game), lost: false }));
        let (from, to) = (stream.try_clone()?, inbox.clone());
        thread::spawn(move || {
            // The server sends 30 states a second, so silence means it is gone.
            while let Ok(ServerMsg::State(game)) = proto::recv(&from, MAX_STATE) {
                if !game.sane() {
                    break;
                }
                to.lock().unwrap().game = Arc::new(*game);
            }
            to.lock().unwrap().lost = true;
        });
        Ok(Self { id, place, name, password, stream, inbox })
    }

    pub fn send(&self, msg: &ClientMsg) {
        if proto::send(&self.stream, msg).is_err() {
            self.inbox.lock().unwrap().lost = true;
        }
    }

    /// The latest state, or `None` once the connection is lost.
    pub fn game(&self) -> Option<Arc<Game>> {
        let inbox = self.inbox.lock().unwrap();
        (!inbox.lost).then(|| inbox.game.clone())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

struct Found {
    game: Vec<u8>,
    ip: IpAddr,
    seen: Instant,
}

/// Searches until dropped.
#[derive(Default)]
pub struct Finder(Arc<Mutex<Vec<Found>>>);

impl Finder {
    pub fn start() -> Self {
        let finder = Self::default();
        let list = Arc::downgrade(&finder.0);
        thread::spawn(move || -> io::Result<()> {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            socket.set_broadcast(true)?;
            socket.set_read_timeout(Some(Duration::from_millis(200)))?;
            let mut next = Instant::now();
            let mut buf = [0; 64];
            while let Some(list) = list.upgrade() {
                if Instant::now() >= next {
                    next = Instant::now() + Duration::from_secs(1);
                    // Windows may send the general broadcast to some virtual network instead of the Wi-Fi.
                    let near = match server::local_ip() {
                        IpAddr::V4(ip) => Ipv4Addr::from(u32::from(ip) | 0xff),
                        IpAddr::V6(_) => Ipv4Addr::BROADCAST,
                    };
                    for ip in [Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST, near] {
                        let _ = socket.send_to(PING, (ip, PORT));
                    }
                }
                let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
                let Some(id) = buf[..n].strip_prefix(PONG) else { continue };
                let mut list = list.lock().unwrap();
                let (ip, seen) = (from.ip(), Instant::now());
                // Our own game answers on loopback and Wi-Fi; keep loopback.
                if let Some(f) = list.iter_mut().find(|f| f.game == id) {
                    f.seen = seen;
                    if ip.is_loopback() {
                        f.ip = ip;
                    }
                } else if list.len() < 10 {
                    list.push(Found { game: id.into(), ip, seen });
                }
            }
            Ok(())
        });
        finder
    }

    pub fn games(&self) -> Vec<IpAddr> {
        let mut list = self.0.lock().unwrap();
        list.retain(|f| f.seen.elapsed() < Duration::from_secs(5));
        list.iter().map(|f| f.ip).collect()
    }
}
