//! The interactive menu and the event loop.

mod arena;
mod canvas;
mod keys;
mod results;
mod sound;

use std::{
    io,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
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
    game::Phase,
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
    Play(Client, Pad),
    /// The game, and the setting the host is on.
    Host(Arc<Server>, usize),
}

#[derive(Clone, Copy)]
enum Form {
    Address,
    Join(IpAddr),
    Host,
}

struct App {
    screen: Screen,
    error: String,
    started: Instant,
    /// When Esc was pressed in a game; a second press leaves.
    leaving: Option<Instant>,
    quit: bool,
    sound: Sound,
    /// The terminal can tell us when keys are released.
    releases: bool,
    /// Keys held now. Windows reports repeats as new presses.
    #[cfg(windows)]
    down: Vec<KeyCode>,
}

const MENU: [&str; 3] = ["Bli med", "Vær vert (storskjerm)", "Avslutt"];

pub fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App {
        screen: Screen::Menu { at: 0 },
        error: String::new(),
        started: Instant::now(),
        leaving: None,
        quit: false,
        sound: Sound::new(),
        // Windows always tells, without being asked.
        releases: cfg!(windows) || supports_keyboard_enhancement().unwrap_or(false),
        #[cfg(windows)]
        down: vec![],
    };
    let mut grabbed = false;
    while !app.quit {
        app.check_connection();
        let playing = matches!(app.screen, Screen::Play(..));
        if playing != grabbed && !cfg!(windows) {
            grabbed = playing;
            grab_keys(playing && app.releases)?;
        }
        app.steer();
        app.hear();
        terminal.draw(|f| app.draw(f))?;
        let frame_end = Instant::now() + Duration::from_millis(if playing { 16 } else { 33 });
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
    if grabbed {
        grab_keys(false)?;
    }
    Ok(())
}

/// Asks for key releases, only during a game: the mode changes how typed text arrives.
fn grab_keys(on: bool) -> io::Result<()> {
    use KeyboardEnhancementFlags as Flags;
    if on {
        let flags =
            Flags::DISAMBIGUATE_ESCAPE_CODES | Flags::REPORT_EVENT_TYPES | Flags::REPORT_ALL_KEYS_AS_ESCAPE_CODES;
        execute!(io::stdout(), PushKeyboardEnhancementFlags(flags), EnableFocusChange)
    } else {
        execute!(io::stdout(), PopKeyboardEnhancementFlags, DisableFocusChange)
    }
}

fn join_form(ip: IpAddr) -> Screen {
    Screen::Form { kind: Form::Join(ip), fields: vec![("Navn", String::new()), ("Passord", String::new())], at: 0 }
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
        let (game, me) = match &self.screen {
            Screen::Play(client, _) => (client.game(), Some(client.id)),
            Screen::Host(server, _) => (Some(server.game().clone()), None),
            _ => (None, None),
        };
        self.sound.hear(game, me);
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
                            Some(ip) => join_form(*ip),
                            None => {
                                Screen::Form { kind: Form::Address, fields: vec![("IP-adresse", String::new())], at: 0 }
                            }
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
                KeyCode::Char(c) if fields[*at].1.chars().count() < 24 => fields[*at].1.push(c),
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
        let next = match *kind {
            Form::Address => match value(0).parse() {
                Ok(ip) => Ok(join_form(ip)),
                Err(_) => Err("Skriv en IP-adresse, for eksempel 192.168.1.20.".into()),
            },
            Form::Join(ip) => Client::connect(ip, value(0), value(1)).map(|c| Screen::Play(c, Pad::new(self.releases))),
            Form::Host if value(0).is_empty() => Err("Velg et passord.".into()),
            Form::Host => match Server::start(value(0).into()) {
                Ok(server) => Ok(Screen::Host(server, 0)),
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

    fn game_key(&mut self, key: KeyEvent) {
        let code = key.code;
        let held = key.kind == KeyEventKind::Repeat;
        if code == KeyCode::Esc {
            if held {
                return;
            }
            let sure = self.leaving.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            match &self.screen {
                // The server lives as long as the process.
                Screen::Host(..) if sure => self.quit = true,
                _ if sure => {
                    self.leaving = None;
                    self.screen = Screen::Menu { at: 0 };
                }
                _ => self.leaving = Some(Instant::now()),
            }
            return;
        }
        match &mut self.screen {
            Screen::Play(client, pad) => {
                if pad.key(key, Instant::now()) {
                    return;
                }
                let breaking = client.game().is_some_and(|g| g.phase == Phase::RoundEnd);
                let msg = match code {
                    KeyCode::Char(c @ '1'..='3') if breaking => ClientMsg::Pick(c as u8 - b'1'),
                    KeyCode::Char(' ') if !held => ClientMsg::Dash,
                    KeyCode::Enter => ClientMsg::Start,
                    _ => return,
                };
                client.send(&msg);
            }
            Screen::Host(server, at) => match code {
                KeyCode::Up => *at = at.saturating_sub(1),
                KeyCode::Down => *at = (*at + 1).min(arena::SETTINGS - 1),
                KeyCode::Left => server.game().adjust(*at, false),
                KeyCode::Right => server.game().adjust(*at, true),
                KeyCode::Enter if !held => server.game().start(),
                KeyCode::Char('b' | 'B') => server.game().add_bot(),
                _ => {}
            },
            _ => {}
        }
    }

    fn check_connection(&mut self) {
        if matches!(&self.screen, Screen::Play(c, _) if c.game().is_none()) {
            self.screen = Screen::Menu { at: 0 };
            self.error = "Mistet kontakten med spillet.".into();
        }
    }

    fn draw(&self, f: &mut Frame) {
        let time = self.started.elapsed().as_secs_f32();
        let sure = self.leaving.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        match &self.screen {
            Screen::Play(client, _) => {
                if let Some(game) = client.game() {
                    let hint = if sure { "Trykk Esc igjen for å forlate spillet" } else { "" };
                    arena::draw(f, &game, Some(client.id), None, time, hint);
                }
            }
            Screen::Host(server, at) => {
                let game = server.game().clone();
                let hint = if sure { "Trykk Esc igjen for å stoppe spillet for alle" } else { "" };
                let info = HostInfo { ip: &server.ip, password: &server.password, at: *at, muted: self.sound.muted };
                arena::draw(f, &game, None, Some(info), time, hint);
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
                lines.push(pick(at == games.len(), "Skriv IP-adresse".into()));
            }
            Screen::Form { fields, at, .. } => {
                for (i, (label, value)) in fields.iter().enumerate() {
                    let cursor = if i == *at { "█" } else { "" };
                    lines.push(pick(i == *at, format!("{label}: {value}{cursor}")));
                }
                lines.extend([Line::default(), Line::from("Enter: videre   Esc: tilbake").fg(color([150, 170, 190]))]);
            }
            _ => {}
        }
        f.render_widget(Paragraph::new(lines).centered(), body);
        f.render_widget(Line::from(self.error.as_str()).centered().fg(color([255, 90, 80])), error);
    }
}
