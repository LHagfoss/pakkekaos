//! Playing over the internet, through a temporary Cloudflare address.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, TcpListener, TcpStream, ToSocketAddrs},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    thread,
    time::Duration,
};

use tungstenite::{Error, Message, WebSocket, client_tls, stream::MaybeTlsStream};

const DOMAIN: &str = ".trycloudflare.com";

/// Where a game is.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Near(IpAddr),
    /// The code the host shows.
    Far(String),
}

impl Place {
    /// Understands an IP address, a code and a whole link.
    pub fn parse(text: &str) -> Option<Self> {
        if let Ok(ip) = text.parse() {
            return Some(Self::Near(ip));
        }
        let text = text.to_lowercase();
        let host = text.trim_start_matches("https://").split('/').next()?;
        let code = host.strip_suffix(DOMAIN).unwrap_or(host);
        let fits = code.contains('-') && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        fits.then(|| Self::Far(code.into()))
    }
}

#[derive(Clone)]
pub enum State {
    Opening,
    /// The code, and whether it is on the clipboard.
    Open(String, bool),
    Failed,
}

/// Makes one local port reachable from the internet until dropped.
pub struct Tunnel {
    child: Child,
    state: Arc<Mutex<State>>,
}

impl Tunnel {
    pub fn open(port: u16) -> Result<Self, &'static str> {
        let mut child = Command::new("cloudflared")
            .args(["tunnel", "--no-autoupdate", "--url", &format!("tcp://127.0.0.1:{port}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| {
                if cfg!(target_os = "macos") {
                    "Kjør først: brew install cloudflared"
                } else if cfg!(windows) {
                    "Kjør først: winget install Cloudflare.cloudflared"
                } else {
                    "Installer cloudflared først"
                }
            })?;
        let state = Arc::new(Mutex::new(State::Opening));
        if let Some(log) = child.stderr.take() {
            let state = state.clone();
            thread::spawn(move || {
                let mut code = None;
                // Read to the end, or a full pipe stops it.
                for line in BufReader::new(log).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line);
                    code = code.or_else(|| find_code(&line));
                    // Earlier, looking the address up fails, and that is remembered for a while.
                    if line.contains("Registered tunnel connection")
                        && let Some(code) = code.take()
                    {
                        let copied = copy(&code);
                        *state.lock().unwrap() = State::Open(code, copied);
                    }
                }
                *state.lock().unwrap() = State::Failed;
            });
        }
        Ok(Self { child, state })
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find_code(line: &str) -> Option<String> {
    let code = line.split_once("https://")?.1.split_once(DOMAIN)?.0;
    // Error messages name the service itself.
    (code != "api").then(|| code.into())
}

/// Puts text on the clipboard; false if that did not work.
fn copy(text: &str) -> bool {
    let program = if cfg!(target_os = "macos") {
        "pbcopy"
    } else if cfg!(windows) {
        "clip"
    } else {
        return false;
    };
    let run = || -> io::Result<bool> {
        let mut child =
            Command::new(program).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        child.stdin.take().map_or(Ok(()), |mut to| to.write_all(text.as_bytes()))?;
        Ok(child.wait()?.success())
    };
    run().unwrap_or(false)
}

/// Connects to a game by its code. What comes back acts like a connection on the same network.
pub fn dial(code: &str) -> io::Result<TcpStream> {
    let host = format!("{code}{DOMAIN}");
    let wait = Duration::from_secs(5);
    let mut addresses = (host.as_str(), 443).to_socket_addrs()?;
    let outside = addresses.find_map(|a| TcpStream::connect_timeout(&a, wait).ok());
    let outside = outside.ok_or(io::ErrorKind::NotConnected)?;
    outside.set_nodelay(true)?;
    outside.set_read_timeout(Some(wait))?;
    outside.set_write_timeout(Some(wait))?;
    let refused = |_| io::Error::from(io::ErrorKind::ConnectionRefused);
    let socket = outside.try_clone()?;
    let (ws, _) = client_tls(format!("wss://{host}/"), outside).map_err(refused)?;
    socket.set_nonblocking(true)?;

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let near = TcpStream::connect(listener.local_addr()?)?;
    let far = loop {
        let (stream, from) = listener.accept()?;
        if from == near.local_addr()? {
            break stream;
        }
    };
    far.set_nodelay(true)?;
    let (tx, rx) = channel();
    let mut from = far.try_clone()?;
    thread::spawn(move || {
        let mut buf = [0; 1024];
        while let Ok(n @ 1..) = from.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || {
        pump(ws, &far, &rx);
        let _ = far.shutdown(Shutdown::Both);
    });
    Ok(near)
}

/// Carries bytes both ways until either end closes.
fn pump(mut ws: WebSocket<MaybeTlsStream<TcpStream>>, mut near: &TcpStream, rx: &Receiver<Vec<u8>>) {
    let later = |e: &Error| matches!(e, Error::Io(e) if e.kind() == io::ErrorKind::WouldBlock);
    loop {
        match ws.read() {
            Ok(Message::Binary(bytes)) => {
                if near.write_all(&bytes).is_err() {
                    return;
                }
            }
            Err(e) if later(&e) => {}
            Ok(Message::Close(_)) | Err(_) => return,
            Ok(_) => {}
        }
        match rx.recv_timeout(Duration::from_millis(4)) {
            Ok(bytes) => {
                if ws.write(Message::binary(bytes)).is_err_and(|e| !later(&e)) {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if ws.flush().is_err_and(|e| !later(&e)) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_links_and_addresses_are_understood() {
        let far = Some(Place::Far("a-b2-c".into()));
        for text in ["a-b2-c", "A-B2-C", "https://a-b2-c.trycloudflare.com/", "a-b2-c.trycloudflare.com"] {
            assert_eq!(Place::parse(text), far, "{text}");
        }
        assert_eq!(Place::parse("10.0.0.2"), Some(Place::Near([10, 0, 0, 2].into())));
        for text in ["", "hei", "10.0.0", "a-b.example.com", "a-b@c", "a-b:80"] {
            assert_eq!(Place::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_code_is_found_in_the_log() {
        let line = "2026-12-11T12:09:41Z INF |  https://one-two-three.trycloudflare.com      |";
        assert_eq!(find_code(line).as_deref(), Some("one-two-three"));
        assert_eq!(find_code("ERR Post \"https://api.trycloudflare.com/tunnel\": timeout"), None);
    }
}
