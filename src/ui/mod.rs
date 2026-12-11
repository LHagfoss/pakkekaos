//! The interactive menu and the event loop.

mod arena;
mod canvas;
mod demo;
mod keys;
mod results;
mod sound;

use std::{
    io,
    net::{IpAddr, Ipv4Addr},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
    time::{Duration, Instant},
};

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::{
        event::{
            self, DisableFocusChange, EnableFocusChange, Event as Input, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
            KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
        },
        execute,
        terminal::supports_keyboard_enhancement,
    },
    layout::{Constraint, Layout},
    style::Stylize,
    text::Line,
    widgets::Paragraph,
};

use self::{arena::HostInfo, canvas::color, keys::Pad, sound::Sound};
use crate::{
    client::{Client, Finder},
    game::{
        Game, Phase,
        demo::{Demo, STAR},
    },
    online::{self, Place, Tunnel},
    proto::ClientMsg,
    server::Server,
};

enum Screen {
    Menu {
        at: usize,
    },
    Find {
        at: usize,
        finder: Finder,
    },
    Form {
        kind: Form,
        fields: Vec<(&'static str, String)>,
        at: usize,
    },
    /// Joining, with what was typed.
    Connect {
        place: Place,
        typed: (String, String),
        done: Receiver<Result<Client, String>>,
    },
    Play(Client, Pad),
    Host(Host),
}

struct Host {
    server: Arc<Server>,
    /// The setting the host is on.
    at: usize,
    /// For playing over the internet, or why that did not work.
    online: Option<Result<Tunnel, &'static str>>,
}

impl Host {
    /// What to type to join.
    fn way_in(&self) -> String {
        let place = match self.online.as_ref().and_then(|t| t.as_ref().ok()).map(Tunnel::state) {
            Some(online::State::Open(code, _)) => format!("Kode: {code}"),
            _ => format!("IP: {}", self.server.ip),
        };
        format!("{place}   Passord: {}", self.server.password)
    }

    fn go_online(&mut self) {
        if let Some(Ok(tunnel)) = &self.online
            && !matches!(tunnel.state(), online::State::Failed)
        {
            return;
        }
        let port = self.server.listen_online().map_err(|_| "Fikk ikke åpnet en port");
        self.online = Some(port.and_then(Tunnel::open));
    }
}

#[derive(Clone)]
enum Form {
    Address,
    Join(Place),
    Host,
}

struct App {
    screen: Screen,
    error: String,
    started: Instant,
    /// The game as of this frame.
    game: Option<Arc<Game>>,
    /// The rules, shown over the menu or the host's lobby.
    demo: Option<Demo>,
    /// When the last frame was.
    last: Instant,
    /// When M was pressed.
    hushed: Option<Instant>,
    /// When Esc was pressed in a game; Enter then leaves.
    leaving: Option<Instant>,
    quit: bool,
    sound: Sound,
    /// The terminal can tell us when keys are released.
    releases: bool,
    /// Keys held now. Windows reports repeats as new presses.
    #[cfg(windows)]
    down: Vec<KeyCode>,
}

const MENU: [&str; 4] = ["Bli med", "Vær vert (storskjerm)", "Vis reglene", "Avslutt"];

pub fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App {
        screen: Screen::Menu { at: 0 },
        error: String::new(),
        started: Instant::now(),
        game: None,
        demo: None,
        last: Instant::now(),
        hushed: None,
        leaving: None,
        quit: false,
        sound: Sound::new(),
        // Windows always tells, without being asked.
        releases: cfg!(windows) || supports_keyboard_enhancement().unwrap_or(false),
        #[cfg(windows)]
        down: vec![],
    };
    let mut grabbed = None;
    while !app.quit {
        app.look();
        let playing = matches!(app.screen, Screen::Play(..));
        if playing != grabbed.is_some() && app.releases && !cfg!(windows) {
            grabbed = if playing { Some(Grab::start()?) } else { None };
        }
        app.steer();
        app.hear();
        terminal.draw(|f| app.draw(f))?;
        let frame_end = Instant::now() + Duration::from_millis(if playing || app.demo.is_some() { 16 } else { 33 });
        while event::poll(frame_end.saturating_duration_since(Instant::now()))? {
            match event::read()? {
                Input::Key(key) => app.key(key),
                Input::FocusLost => {
                    #[cfg(windows)]
                    app.down.clear();
                    if let Screen::Play(_, pad) = &mut app.screen {
                        pad.clear();
                    }
                }
                _ => {}
            }
            app.steer();
            if app.quit {
                break;
            }
        }
    }
    Ok(())
}

/// Asks for key releases, only during a game: the mode changes how typed text arrives.
/// Dropping it goes back, even after an error.
struct Grab;

impl Grab {
    fn start() -> io::Result<Self> {
        use KeyboardEnhancementFlags as Flags;
        let flags =
            Flags::DISAMBIGUATE_ESCAPE_CODES | Flags::REPORT_EVENT_TYPES | Flags::REPORT_ALL_KEYS_AS_ESCAPE_CODES;
        execute!(io::stdout(), PushKeyboardEnhancementFlags(flags), EnableFocusChange)?;
        Ok(Self)
    }
}

impl Drop for Grab {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags, DisableFocusChange);
    }
}

/// Keeps the big screen from going dark in the middle of the party.
fn stay_awake() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("caffeinate").args(["-di", "-w", &std::process::id().to_string()]).spawn();
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetThreadExecutionState(flags: u32) -> u32;
        }
        // SAFETY: takes only flags: from now on, the system and the display are needed.
        unsafe { SetThreadExecutionState(0x8000_0003) };
    }
}

fn join_form(place: Place, (name, password): (String, String), at: usize) -> Screen {
    Screen::Form { kind: Form::Join(place), fields: vec![("Navn", name), ("Passord", password)], at }
}

impl App {
    /// Tells the server when the held direction changes.
    fn steer(&mut self) {
        if let Screen::Play(client, pad) = &mut self.screen
            && let Some((x, y)) = pad.changed(Instant::now())
        {
            client.send(&ClientMsg::Turn(x, y));
        }
    }

    fn hear(&mut self) {
        if let Some(demo) = &self.demo {
            return self.sound.hear(Some(Arc::new(demo.game.clone())), Some(STAR));
        }
        let me = if let Screen::Play(client, _) = &self.screen { Some(client.id) } else { None };
        self.sound.hear(self.game.clone(), me);
    }

    fn key(&mut self, key: KeyEvent) {
        #[cfg(windows)]
        let key = self.mark_repeat(key);
        if key.kind == KeyEventKind::Release {
            if let Screen::Play(_, pad) = &mut self.screen {
                pad.key(key, Instant::now());
            }
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        let typing = matches!(self.screen, Screen::Form { .. });
        if matches!(key.code, KeyCode::Char('m' | 'M')) && key.kind == KeyEventKind::Press && !typing {
            self.sound.muted = !self.sound.muted;
            self.hushed = Some(Instant::now());
            return;
        }
        if let Some(demo) = &mut self.demo {
            let held = key.kind == KeyEventKind::Repeat;
            match key.code {
                KeyCode::Esc | KeyCode::Char('r' | 'R') if !held => self.demo = None,
                KeyCode::Right | KeyCode::Down | KeyCode::Enter => demo.next(),
                KeyCode::Left | KeyCode::Up => demo.back(),
                KeyCode::Char(' ') if !held => demo.paused = !demo.paused,
                _ => return,
            }
            self.sound.hear(None, None);
            return;
        }
        if matches!(self.screen, Screen::Play(..) | Screen::Host(..)) {
            self.game_key(key);
            return;
        }
        self.error.clear();
        if key.code == KeyCode::Esc {
            match self.screen {
                Screen::Menu { .. } => self.quit = true,
                _ => self.screen = Screen::Menu { at: 0 },
            }
            return;
        }
        match &mut self.screen {
            Screen::Menu { at } => match key.code {
                KeyCode::Up => *at = at.saturating_sub(1),
                KeyCode::Down => *at = (*at + 1).min(MENU.len() - 1),
                KeyCode::Enter => match *at {
                    0 => self.screen = Screen::Find { at: 0, finder: Finder::start() },
                    1 => {
                        let fields = vec![("Passord", String::new())];
                        self.screen = Screen::Form { kind: Form::Host, fields, at: 0 };
                    }
                    2 => self.demo = Some(Demo::new()),
                    _ => self.quit = true,
                },
                _ => {}
            },
            Screen::Find { at, finder } => {
                let games = finder.games();
                *at = (*at).min(games.len());
                match key.code {
                    KeyCode::Up => *at = at.saturating_sub(1),
                    KeyCode::Down => *at = (*at + 1).min(games.len()),
                    KeyCode::Enter => {
                        self.screen = match games.get(*at) {
                            Some(ip) => join_form(Place::Near(*ip), Default::default(), 0),
                            None => Screen::Form {
                                kind: Form::Address,
                                fields: vec![("Kode eller IP", String::new())],
                                at: 0,
                            },
                        }
                    }
                    _ => {}
                }
            }
            Screen::Form { fields, at, .. } => match key.code {
                KeyCode::Up | KeyCode::BackTab => *at = at.saturating_sub(1),
                KeyCode::Down | KeyCode::Tab => *at = (*at + 1).min(fields.len() - 1),
                KeyCode::Backspace => {
                    fields[*at].1.pop();
                }
                KeyCode::Char(c) => {
                    // The server cuts longer names short.
                    let most = match fields[*at].0 {
                        "Navn" => 10,
                        "Passord" => 24,
                        _ => 100,
                    };
                    if !key.modifiers.contains(KeyModifiers::CONTROL) && fields[*at].1.chars().count() < most {
                        fields[*at].1.push(c);
                    }
                }
                KeyCode::Enter if *at + 1 < fields.len() => *at += 1,
                KeyCode::Enter => self.submit(),
                _ => {}
            },
            _ => {}
        }
    }

    #[cfg(windows)]
    fn mark_repeat(&mut self, mut key: KeyEvent) -> KeyEvent {
        let held = self.down.contains(&key.code);
        match key.kind {
            KeyEventKind::Release => self.down.retain(|c| *c != key.code),
            KeyEventKind::Press if held => key.kind = KeyEventKind::Repeat,
            _ if !held => self.down.push(key.code),
            _ => {}
        }
        key
    }

    fn submit(&mut self) {
        let Screen::Form { kind, fields, .. } = &self.screen else { return };
        let value = |i: usize| fields[i].1.trim();
        let next = match kind.clone() {
            Form::Address => match Place::parse(value(0)) {
                Some(place) => Ok(join_form(place, Default::default(), 0)),
                None => Err("Skriv koden fra verten, eller en IP-adresse som 192.168.1.20.".into()),
            },
            Form::Join(place) => {
                let typed = (value(0).to_string(), value(1).to_string());
                let (tx, done) = channel();
                let (name, password) = typed.clone();
                let to = place.clone();
                thread::spawn(move || tx.send(Client::connect(to, &name, &password)));
                Ok(Screen::Connect { place, typed, done })
            }
            Form::Host if value(0).is_empty() => Err("Velg et passord.".into()),
            Form::Host => match Server::start(value(0).into()) {
                Ok(server) => {
                    stay_awake();
                    Ok(Screen::Host(Host { server, at: 0, online: None }))
                }
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
                    Err("Et spill kjører allerede på denne maskinen.".into())
                }
                Err(e) => Err(e.to_string()),
            },
        };
        match next {
            Ok(screen) => self.screen = screen,
            Err(e) => self.error = e,
        }
    }

    /// Esc was pressed a moment ago.
    fn sure(&self) -> bool {
        self.leaving.is_some_and(|t| t.elapsed() < Duration::from_secs(4))
    }

    fn game_key(&mut self, key: KeyEvent) {
        let code = key.code;
        let held = key.kind == KeyEventKind::Repeat;
        if code == KeyCode::Esc {
            if held {
                return;
            }
            self.leaving = Some(Instant::now());
            return;
        }
        // Not a second Esc: without key releases, holding it looks like pressing it twice.
        if code == KeyCode::Enter && !held && self.sure() {
            self.leaving = None;
            match &self.screen {
                // The server lives as long as the process.
                Screen::Host(..) => self.quit = true,
                _ => self.screen = Screen::Menu { at: 0 },
            }
            return;
        }
        match &mut self.screen {
            Screen::Play(client, pad) => {
                if pad.key(key, Instant::now()) {
                    return;
                }
                if code == KeyCode::Char(' ') {
                    pad.interrupted(Instant::now());
                }
                let breaking = self.game.as_ref().is_some_and(|g| g.phase == Phase::RoundEnd);
                let msg = match code {
                    KeyCode::Char(c @ '1'..='3') if breaking => ClientMsg::Pick(c as u8 - b'1'),
                    KeyCode::Char(' ') if !held => ClientMsg::Dash,
                    KeyCode::Enter => ClientMsg::Start,
                    _ => return,
                };
                client.send(&msg);
            }
            Screen::Host(host) => match code {
                KeyCode::Char('r' | 'R') if !held && host.server.game().phase == Phase::Lobby => {
                    self.demo = Some(Demo::new());
                }
                KeyCode::Char('n' | 'N') if !held => host.go_online(),
                KeyCode::Up => host.at = host.at.saturating_sub(1),
                KeyCode::Down => host.at = (host.at + 1).min(arena::SETTINGS - 1),
                KeyCode::Left => host.server.game().adjust(host.at, false),
                KeyCode::Right => host.server.game().adjust(host.at, true),
                KeyCode::Enter if !held => host.server.game().start(),
                KeyCode::Char('b' | 'B') => host.server.game().add_bot(),
                _ => {}
            },
            _ => {}
        }
    }

    /// Sees what has happened on the network since the last frame.
    fn look(&mut self) {
        if let Screen::Connect { place, typed, done } = &mut self.screen {
            let (place, typed) = (place.clone(), std::mem::take(typed));
            match done.try_recv() {
                Err(TryRecvError::Empty) => {
                    let Screen::Connect { typed: kept, .. } = &mut self.screen else { return };
                    *kept = typed;
                }
                Ok(Ok(client)) => self.screen = Screen::Play(client, Pad::new(self.releases)),
                Ok(Err(why)) => {
                    let at = usize::from(why.contains("passord"));
                    self.screen = join_form(place, typed, at);
                    self.error = why;
                }
                Err(TryRecvError::Disconnected) => self.screen = join_form(place, typed, 1),
            }
        }
        self.game = match &self.screen {
            Screen::Play(client, _) => client.game(),
            Screen::Host(host) => Some(Arc::new(host.server.game().clone())),
            _ => None,
        };
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        // Somebody started the game.
        if self.game.as_ref().is_some_and(|g| g.phase != Phase::Lobby) {
            self.demo = None;
        }
        if self.demo.as_mut().is_some_and(|d| d.step(dt)) {
            // What changed between two scenes is not worth a sound.
            self.sound.hear(None, None);
        }
        if let (Screen::Play(client, _), None) = (&self.screen, &self.game) {
            let typed = (client.name.clone(), client.password.clone());
            self.screen = join_form(client.place.clone(), typed, 1);
            self.error = "Mistet kontakten. Trykk Enter for å bli med igjen.".into();
        }
    }

    fn draw(&self, f: &mut Frame) {
        let time = self.started.elapsed().as_secs_f32();
        if let Some(demo) = &self.demo {
            let join = if let Screen::Host(host) = &self.screen { Some(host.way_in()) } else { None };
            return demo::draw(f, demo, join.as_deref(), time);
        }
        let hint = match &self.screen {
            Screen::Host(..) if self.sure() => "Enter: stopp spillet for alle",
            _ if self.sure() => "Enter: forlat spillet",
            _ if self.hushed.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) => {
                if self.sound.muted {
                    "Lyd av"
                } else {
                    "Lyd på"
                }
            }
            _ => "",
        };
        match (&self.screen, &self.game) {
            (Screen::Play(client, _), Some(game)) => arena::draw(f, game, Some(client.id), None, time, hint),
            (Screen::Host(host), Some(game)) => {
                let info = HostInfo {
                    ip: &host.server.ip,
                    password: &host.server.password,
                    at: host.at,
                    muted: self.sound.muted,
                    online: host.online.as_ref().map(|t| t.as_ref().map(Tunnel::state).map_err(|e| *e)),
                };
                arena::draw(f, game, None, Some(info), time, hint);
            }
            _ => self.draw_menu(f, time),
        }
    }

    fn draw_menu(&self, f: &mut Frame, time: f32) {
        let [_, logo, body, error, _] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(7),
            Constraint::Length(9),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(f.area());
        arena::title(f, logo.y + 3, time);
        let pick = |on: bool, text: String| {
            if on {
                Line::from(format!("▶ {text}  ")).bold().fg(color([255, 205, 70]))
            } else {
                Line::from(text).fg(color([230, 235, 240]))
            }
        };
        let mut lines = vec![Line::default()];
        match &self.screen {
            Screen::Menu { at } => lines.extend(MENU.iter().enumerate().map(|(i, m)| pick(i == *at, m.to_string()))),
            Screen::Find { at, finder } => {
                let games = finder.games();
                let at = (*at).min(games.len());
                let title = if games.is_empty() { "Leter etter spill..." } else { "Velg spill" };
                lines.extend([Line::from(title).fg(color([150, 170, 190])), Line::default()]);
                for (i, ip) in games.iter().enumerate() {
                    let here = *ip == IpAddr::V4(Ipv4Addr::LOCALHOST);
                    let name = if here { "Spillet på denne maskinen".into() } else { format!("Spill på {ip}") };
                    lines.push(pick(i == at, name));
                }
                lines.push(pick(at == games.len(), "Skriv kode eller IP-adresse".into()));
            }
            Screen::Form { fields, at, .. } => {
                for (i, (label, value)) in fields.iter().enumerate() {
                    let cursor = if i == *at { "█" } else { "" };
                    lines.push(pick(i == *at, format!("{label}: {value}{cursor}")));
                }
                lines.extend([Line::default(), Line::from("Enter: videre   Esc: tilbake").fg(color([150, 170, 190]))]);
            }
            Screen::Connect { .. } => lines.extend([
                Line::from("Kobler til...").bold().fg(color([255, 205, 70])),
                Line::default(),
                Line::from("Esc: avbryt").fg(color([150, 170, 190])),
            ]),
            _ => {}
        }
        f.render_widget(Paragraph::new(lines).centered(), body);
        f.render_widget(Line::from(self.error.as_str()).centered().fg(color([255, 90, 80])), error);
    }
}
