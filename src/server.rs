//! Hosts a game: sockets, the tick loop and discovery replies.

use std::{
    io::{self, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    game::{Game, Phase},
    proto::{self, ClientMsg, PING, PONG, PORT, ServerMsg, VERSION},
};

const MAX_CONNECTIONS: usize = 40;
/// Messages a second from one player; more means something is wrong with their end.
const MAX_MESSAGES: u32 = 200;
type Frame = Arc<Vec<u8>>;

pub struct Server {
    pub password: String,
    pub ip: String,
    game: Mutex<Game>,
    clients: Mutex<Vec<(usize, SyncSender<Frame>)>>,
    connections: AtomicUsize,
    serial: AtomicUsize,
}

impl Server {
    pub fn start(password: String) -> io::Result<Arc<Self>> {
        let listener = TcpListener::bind(("0.0.0.0", PORT))?;
        let server = Arc::new(Self {
            password,
            ip: local_ip().to_string(),
            game: Mutex::default(),
            clients: Mutex::default(),
            connections: AtomicUsize::new(0),
            serial: AtomicUsize::new(0),
        });
        let s = server.clone();
        thread::spawn(move || s.accept(listener, false));
        let s = server.clone();
        thread::spawn(move || s.tick());
        thread::spawn(answer_pings);
        Ok(server)
    }

    /// A port for players from the internet; only this machine reaches it.
    pub fn listen_online(self: &Arc<Self>) -> io::Result<u16> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let s = self.clone();
        thread::spawn(move || s.accept(listener, true));
        Ok(port)
    }

    pub fn game(&self) -> MutexGuard<'_, Game> {
        self.game.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn clients(&self) -> MutexGuard<'_, Vec<(usize, SyncSender<Frame>)>> {
        self.clients.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn accept(self: Arc<Self>, listener: TcpListener, online: bool) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if self.connections.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
                self.connections.fetch_sub(1, Ordering::Relaxed);
                continue;
            }
            let s = self.clone();
            thread::spawn(move || {
                let _ = s.serve(stream, online);
                s.connections.fetch_sub(1, Ordering::Relaxed);
            });
        }
    }

    fn serve(&self, stream: TcpStream, online: bool) -> io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        // Players from the internet seem to be on this machine too.
        let local = !online && stream.peer_addr()?.ip().is_loopback();

        let ClientMsg::Hello { version, name, password } = proto::recv(&stream, 1024)? else {
            return Ok(());
        };
        let joined = if version != VERSION {
            Err("Ulik versjon. Kjør: pakkekaos --update")
        } else if password.trim() != self.password {
            thread::sleep(Duration::from_millis(500));
            Err("Feil passord.")
        } else {
            self.game().join(&name, false)
        };
        let id = match joined {
            Ok(id) => id,
            Err(why) => return proto::send(&stream, &ServerMsg::Denied(why.into())),
        };
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        let result = self.play(&stream, id, serial, local);
        self.clients().retain(|c| c.0 != serial);
        self.game().leave(id);
        result
    }

    fn play(&self, stream: &TcpStream, id: u8, serial: usize, local: bool) -> io::Result<()> {
        proto::send(stream, &ServerMsg::Welcome(id))?;
        // They say something every second, so silence means they are gone.
        stream.set_read_timeout(Some(Duration::from_secs(8)))?;
        // A slow client misses frames instead of holding up the game.
        let (tx, rx) = sync_channel::<Frame>(3);
        let mut out = stream.try_clone()?;
        thread::spawn(move || {
            for frame in rx {
                if out.write_all(&frame).is_err() {
                    break;
                }
            }
            let _ = out.shutdown(Shutdown::Both);
        });
        self.clients().push((serial, tx));
        let (mut since, mut count) = (Instant::now(), 0);
        loop {
            let msg = proto::recv(stream, 1024)?;
            if since.elapsed() >= Duration::from_secs(1) {
                (since, count) = (Instant::now(), 0);
            }
            count += 1;
            if count > MAX_MESSAGES {
                return Ok(());
            }
            match msg {
                ClientMsg::Turn(x, y) => self.game().turn(id, x, y),
                ClientMsg::Dash => self.game().dash(id),
                ClientMsg::Pick(n) => self.game().pick(id, n),
                ClientMsg::Start if local => {
                    let mut game = self.game();
                    // Only the big screen ends the break, while others are still choosing.
                    if game.phase != Phase::RoundEnd {
                        game.start();
                    }
                }
                _ => {}
            }
        }
    }

    fn tick(&self) {
        let mut last = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(33));
            let dt = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();
            let state = {
                let mut game = self.game();
                game.step(dt);
                game.clone()
            };
            let frame = Arc::new(proto::encode(&ServerMsg::State(Box::new(state))));
            for (_, tx) in self.clients().iter() {
                let _ = tx.try_send(frame.clone());
            }
        }
    }
}

fn answer_pings() {
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", PORT)) else { return };
    let mut reply = PONG.to_vec();
    reply.extend(fastrand::u64(..).to_be_bytes());
    let mut buf = [0; 64];
    loop {
        if let Ok((n, from)) = socket.recv_from(&mut buf)
            && &buf[..n] == PING
        {
            let _ = socket.send_to(&reply, from);
        }
    }
}

/// The address other machines reach us on. Connecting UDP sends no packets.
pub fn local_ip() -> IpAddr {
    let find = || {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("192.0.2.1:9").ok()?;
        s.local_addr().ok()
    };
    find().map_or(Ipv4Addr::LOCALHOST.into(), |a| a.ip())
}
