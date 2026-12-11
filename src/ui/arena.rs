//! Draws a game: the arena, the score and the big-screen side panel.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
};

use super::{
    canvas::{Canvas, Rgb, color, mix, text_width},
    results,
};
use crate::{
    game::{COMBOS, Event, Game, H, Phase, Player, Power, W},
    level::{Level, Look, Wall},
    online::State,
};

pub const GOLD: Rgb = [255, 205, 70];
pub const RED: Rgb = [230, 60, 55];
pub const WHITE: Rgb = [245, 245, 250];
pub const GREEN: Rgb = [70, 180, 90];
const NIGHT: Rgb = [22, 38, 56];
const ICE: Rgb = [44, 92, 124];
const PLAYERS: [Rgb; 12] = [
    [255, 85, 85],
    [80, 200, 255],
    [255, 215, 70],
    [110, 225, 110],
    [255, 130, 220],
    [255, 155, 60],
    [175, 135, 255],
    [60, 225, 200],
    [200, 240, 80],
    [255, 180, 170],
    [120, 150, 255],
    [220, 220, 220],
];

pub const SETTINGS: usize = 5;

const NISSE: [&str; 5] = [".P.", "PPP", "KSK", "WWW", "PPP"];
/// For close-ups, at half-size pixels.
const NISSE_BIG: [&str; 11] = [
    "...W...", "...P...", "..PPP..", ".PPPPP.", "WWWWWWW", ".SKSKS.", ".SSTSS.", ".WWWWW.", "PPWWWPP", "PPPWPPP",
    ".KK.KK.",
];
const PRESENT_BIG: [&str; 7] = [".YY.YY.", "..YYY..", "RRRYRRR", "RRRYRRR", "YYYYYYY", "RRRYRRR", "RRRYRRR"];
/// For views between normal and close-up size.
const PRESENT_MID: [&str; 5] = ["Y.Y.Y", "RRYRR", "YYYYY", "RRYRR", "RRYRR"];
const PRESENT: [&str; 3] = ["RYR", "YYY", "RYR"];
const TREE: [&str; 8] = ["...Y...", "...G...", "..GGG..", "..GRG..", ".GGGGG.", ".GYGGG.", "GGGGRGG", "...B..."];
const CHIMNEY: [&str; 6] = ["WWWWWWW", "RKKKKKR", "RKKKKKR", "ORRRORR", "RRORRRR", "ORRRORR"];
const BOX: [&str; 5] = ["VVVVV", "VWWWV", "VVVWV", "VVWVV", "VVWVV"];
const BOMB: [&str; 5] = ["...Y", "..W.", ".KK.", "KKKK", ".KK."];
const DEER: [&str; 7] =
    ["B..B......", ".BB.......", "BBBB......", "RBBBBBBBB.", "..BBBBBBBW", "..B.B.B.B.", "..B.B.B.B."];
const DEER_RIGHT: [&str; 7] =
    ["......B..B", ".......BB.", "......BBBB", ".BBBBBBBBR", "WBBBBBBB..", ".B.B.B.B..", ".B.B.B.B.."];
const SLED: [&str; 9] = [
    "..............R..",
    ".YG.RR.GG......R.",
    ".GYGRRYGGY....RR.",
    "RRRRRRRRRRRRRRRR.",
    "RWWWWWWWWWWWWWRR.",
    "RRRRRRRRRRRRRRR..",
    "..Y....Y....Y....",
    "YYYYYYYYYYYYYYYYY",
    ".YYYYYYYYYYYYYYY.",
];

fn paint(c: u8) -> Option<Rgb> {
    Some(match c {
        b'R' => RED,
        b'Y' => GOLD,
        b'G' => GREEN,
        b'W' => WHITE,
        b'S' => [240, 195, 160],
        b'T' => [225, 120, 100],
        b'B' => [120, 80, 50],
        b'O' => [160, 45, 40],
        b'V' => [165, 90, 230],
        b'K' => [40, 25, 25],
        _ => return None,
    })
}

pub fn tint(p: &Player) -> Rgb {
    PLAYERS[usize::from(p.id) % PLAYERS.len()]
}

/// An event's name, colour and what it means.
fn event_name(e: Event) -> (&'static str, Rgb, &'static str) {
    match e {
        Event::Ice => ("GLATT IS!", [130, 220, 255], "Hele banen er glatt"),
        Event::Dark => ("STRØMBRUDD!", [190, 160, 255], "Du ser bare det som er nær"),
        Event::Rain => ("PAKKEREGN!", GOLD, "Pakker overalt"),
        Event::Grinch => ("GRINCHEN!", [120, 230, 90], "Han jakter på lederen"),
        Event::Storm => ("SNØSTORM!", [220, 235, 255], "Vinden tar deg"),
        Event::Glogg => ("GLØGG!", [255, 130, 220], "Alle løper feil vei"),
        Event::Double => ("DOBLE POENG!", GOLD, "Hver pakke teller to ganger"),
        Event::Runaway => ("SLEDEN STIKKER!", [255, 120, 90], "Ta den igjen for å levere"),
        Event::Deer => ("REINSDYR!", [215, 160, 100], "Kom deg unna flokken"),
        Event::Bombs => ("JULEBOMBER!", [255, 110, 60], "Ikke stå stille"),
        Event::Potato => ("BOMBESISTEN!", [255, 80, 60], "Løp på noen for å gi bort bomba"),
        Event::Stop => ("STÅ STILLE!", RED, "Den som rører seg, fryser"),
        Event::Snowballs => ("SNØBALLKRIG!", [205, 235, 255], "De kommer fra alle kanter"),
    }
}

/// What the host sees for each chaos level.
const KAOS: [&str; 4] = ["Rolig", "Vanlig", "Vill", "FULLT"];

/// The names of `COMBOS`, and what they mean.
const COMBO: [(&str, &str); COMBOS.len()] = [
    ("REINSDOMMEDAG!", "Reinsdyr, bomber og snøballer"),
    ("JULEBORDET!", "Gløgg, bombesisten og doble poeng"),
    ("NATTSKIFT!", "Mørkt, Grinchen og bomber"),
    ("SNØKAOS!", "Storm, glatt is og snøballer"),
    ("JULESALG!", "Pakkeregn, doble poeng og sleden stikker"),
];

/// A power's name, and what to do with it.
fn power_name(p: Power) -> (&'static str, &'static str) {
    match p {
        Power::Rocket => ("RAKETT!", "Løp som en rakett"),
        Power::Star => ("STJERNE!", "Løp på folk"),
        Power::Snow => ("ISBALLER!", "Kast med mellomrom"),
        Power::Giant => ("KJEMPE!", "Tramp på alle"),
        Power::Magnet => ("MAGNET!", "Pakkene kommer til deg"),
        Power::Freeze => ("FRYS!", "frøs alle andre"),
        Power::Swap => ("BYTT PLASS!", "byttet plass på alle"),
        Power::Rob => ("RAN!", "tok alles pakker"),
        Power::Thunder => ("TORDEN!", "lynte ned lederne"),
    }
}

/// What the big screen shows so people can join.
const NO_TUNNEL: &str = "Fikk ikke åpnet. N: igjen";

pub struct HostInfo<'a> {
    pub ip: &'a str,
    pub password: &'a str,
    /// The setting the host is on.
    pub at: usize,
    pub muted: bool,
    /// The way in from the internet, or why there is none.
    pub online: Option<Result<State, &'static str>>,
}

pub fn draw(f: &mut Frame, game: &Game, me: Option<u8>, host: Option<HostInfo>, time: f32, hint: &str) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    let wide = body.width >= 112;
    let [field, side] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 32 } else { 0 })]).areas(body);

    let narrow_host = host.as_ref().filter(|_| !wide && game.phase == Phase::Lobby);
    let join = narrow_host.map(|h| match &h.online {
        Some(Ok(State::Open(code, _))) => format!("{code}   Passord: {}", h.password),
        Some(Ok(State::Opening)) => "Åpner for internett...".into(),
        Some(Ok(State::Failed)) => NO_TUNNEL.into(),
        Some(Err(why)) => why.to_string(),
        None => format!("IP {}   Passord: {}", h.ip, h.password),
    });
    header(f, head, game, me, join);
    let accent = game.events.last().map_or([90, 115, 140], |e| event_name(e.0).1);
    let block = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(color(accent)));
    let inner = block.inner(field);
    f.render_widget(block, field);
    if inner.width > 10 && inner.height > 5 {
        arena(f, inner, game, me, time);
    }
    if wide {
        panel(f, side, game, me, host);
    } else if let (true, Some(h)) = (game.adjustable() && hint.is_empty(), host) {
        // No room for the panel, so one setting at a time.
        let (name, value) = &settings(game)[h.at];
        let start = if game.phase == Phase::Lobby {
            "Enter: start   B: bot   N: nett   R: regler"
        } else {
            "Enter: neste runde"
        };
        let text = format!("{start}   ▲▼ {name}: ◀ {value} ▶");
        f.render_widget(Line::from(text).centered().fg(color(GOLD)), foot);
        return;
    }
    if !hint.is_empty() {
        f.render_widget(Line::from(hint).centered().fg(color(GOLD)), foot);
    } else if game.phase == Phase::Lobby {
        let start = if me.is_some() { "venter på start" } else { "Enter: start   R: vis reglene   B: legg til bot" };
        if me.is_none() {
            let text = format!("{start}   ▲▼ ◀▶: innstillinger   M: lyd   Esc: ut");
            f.render_widget(Line::from(text).centered().fg(color([150, 170, 190])), foot);
            return;
        }
        let text = format!("Hold piler/WASD: løp   Mellomrom: stup   M: lyd   {start}");
        f.render_widget(Line::from(text).centered().fg(color([150, 170, 190])), foot);
    } else if game.phase == Phase::Podium && me.is_none() {
        f.render_widget(Line::from("Enter: ny kamp   Esc: ut").centered().fg(color([150, 170, 190])), foot);
    } else if !game.news.is_empty() && wide {
        f.render_widget(Line::from(game.news.as_str()).centered().bold().fg(color(WHITE)), foot);
    } else {
        let span = |p: &Player| Span::from(format!(" {} {} ", p.name, p.score)).fg(color(tint(p))).bold();
        let line: Line = game.ranking().into_iter().map(span).collect();
        f.render_widget(line.centered(), foot);
    }
}

fn header(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>, join: Option<String>) {
    let left = Line::from(Span::from(" PAKKEKAOS").bold().fg(color(RED)));
    f.render_widget(left, area);
    let mut spans: Vec<Span> = vec![];
    spans.extend(join.map(|text| Span::from(text).bold().fg(color(GOLD))));
    let mine = game.potato.filter(|b| me == Some(b.0));
    if let Some((_, left, _)) = mine {
        let text = format!("DU HAR BOMBA! Gi den til noen! {}s", left.ceil());
        spans.push(Span::from(text).bold().fg(color(RED)));
    } else if let Some(p) = game.players.iter().find(|p| me == Some(p.id))
        && let Some(w) = p.power
    {
        spans.push(
            Span::from(format!("{} {} {}s ", power_name(w).0, power_name(w).1, p.power_left.ceil()))
                .bold()
                .fg(color(GOLD)),
        );
    }
    if spans.is_empty() {
        // The newest, as many as fit between the title and the clock.
        let mut room = usize::from(area.width).saturating_sub(40);
        let fits = |e: &&(Event, f32)| {
            let need = event_name(e.0).0.chars().count() + 2;
            let ok = need <= room;
            room = room.saturating_sub(need);
            ok
        };
        for (e, _) in game.events.iter().rev().take_while(fits) {
            let (name, c, _) = event_name(*e);
            spans.push(Span::from(format!(" {name} ")).bold().fg(color(c)));
        }
    }
    f.render_widget(Line::from(spans).centered(), area);
    let rounds = game.rules.rounds;
    let right = match game.phase {
        Phase::Lobby => {
            let n = game.players.len();
            format!("{n} {} ", if n == 1 { "spiller" } else { "spillere" })
        }
        Phase::Podium => "Ferdig! ".into(),
        Phase::Countdown => format!("Runde {}/{rounds}   Klar? ", game.round),
        _ => format!("Runde {}/{rounds}   {:>2}s ", game.round, game.left.ceil()),
    };
    let c = if game.phase == Phase::Play && game.left < 10.0 { RED } else { WHITE };
    f.render_widget(Line::from(Span::from(right).bold().fg(color(c))).alignment(Alignment::Right), area);
}

/// The host's settings, in the order `Game::adjust` takes them.
fn settings(game: &Game) -> [(&'static str, String); SETTINGS] {
    let r = &game.rules;
    let pause = if r.pause == 0 { "Enter".into() } else { format!("{} s", r.pause) };
    let secs = if r.secs < 120 { format!("{} s", r.secs) } else { format!("{} min", r.secs / 60) };
    [
        ("Runder", r.rounds.to_string()),
        ("Rundetid", secs),
        ("Kaos", KAOS[usize::from(r.kaos)].into()),
        ("Pause", pause),
        ("Oppgraderinger", if r.upgrades { "På" } else { "Av" }.into()),
    ]
}

fn panel(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>, host: Option<HostInfo>) {
    let title = if game.phase == Phase::Lobby { " Spillere " } else { " Poeng " };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color([90, 115, 140])))
        .title(Span::from(title).bold().fg(color(WHITE)));
    let mut lines = vec![Line::default()];
    if let (Phase::Lobby, Some(h)) = (game.phase, &host) {
        let row = |k: &str, v: &str| Line::from(vec![format!("  {k:<9}").into(), v.to_string().bold().fg(color(GOLD))]);
        lines.extend([
            Line::from("  BLI MED!").bold().fg(color(RED)),
            Line::default(),
            Line::from("  pakkekaos.lhagfoss.com").bold(),
            Line::default(),
            row("Passord", h.password),
            row("IP", h.ip),
            Line::default(),
        ]);
        let grey = |s: &str| Line::from(format!("  {s}")).fg(color([150, 170, 190]));
        match &h.online {
            None => lines.push(grey("N: spill over internett")),
            Some(Ok(State::Opening)) => lines.push(grey("Åpner for internett...")),
            Some(Ok(State::Failed)) => lines.push(grey(NO_TUNNEL)),
            Some(Err(why)) => {
                // "Do this first: the command"
                lines.extend(why.split_inclusive(": ").map(grey));
            }
            Some(Ok(State::Open(code, copied))) => {
                lines.push(grey(if *copied { "Kode over nett (kopiert):" } else { "Kode over nett:" }));
                let mut rest = code.as_str();
                while !rest.is_empty() {
                    // The code has only ASCII. Split it at a dash.
                    let end = if rest.len() > 28 { rest[..28].rfind('-').map_or(28, |i| i + 1) } else { rest.len() };
                    let (part, after) = rest.split_at(end);
                    lines.push(Line::from(format!("  {part}")).bold().fg(color(GOLD)));
                    rest = after;
                }
            }
        }
        lines.extend([grey("Spille? Åpne et vindu til."), Line::default()]);
    }
    if let (true, Some(h)) = (game.adjustable(), &host) {
        for (i, (name, value)) in settings(game).into_iter().enumerate() {
            let (c, value) = if i == h.at { (GOLD, format!("◀ {value} ▶")) } else { (WHITE, format!("  {value}")) };
            lines.push(Line::from(format!("  {name:<15}{value}")).fg(color(c)));
        }
        let r = &game.rules;
        let secs = u32::from(r.rounds) * u32::from(r.secs + 5) + u32::from(r.rounds - 1) * u32::from(r.pause) + 10;
        let sound = if h.muted { "av" } else { "på" };
        lines.extend([
            Line::from(format!("  Hele spillet: ca. {} min", secs.div_ceil(60))).fg(color([150, 170, 190])),
            Line::from(format!("  M: lyd {sound}")).fg(color([150, 170, 190])),
        ]);
        if game.phase == Phase::RoundEnd {
            lines.push(
                Line::from(if game.round < r.rounds { "  Enter: neste runde" } else { "  Enter: premieutdeling" })
                    .fg(color([150, 170, 190])),
            );
        }
        lines.push(Line::default());
    }
    for (i, p) in game.ranking().iter().enumerate() {
        let mark = if me == Some(p.id) { "▶" } else { " " };
        let c = if p.online { tint(p) } else { [100, 100, 100] };
        let place = if game.phase == Phase::Lobby { "●".into() } else { format!("{:>2}", i + 1) };
        let text = format!("{mark} {place} {:<11}", p.name);
        let mut line = Line::from(Span::from(text).bold().fg(color(c)));
        if game.phase != Phase::Lobby {
            line.push_span(Span::from(format!("{:>4} ", p.score)).bold().fg(color(WHITE)));
            line.push_span(Span::from("■".repeat(p.carry.len().min(5))).fg(color(RED)));
        }
        lines.push(line);
        if area.height > 46 {
            lines.push(Line::default());
        }
    }
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn hash(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    (h ^ (h >> 13)).wrapping_mul(1_274_126_177) >> 16
}

pub fn arena(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>, time: f32) {
    if game.phase == Phase::Podium {
        return podium(f, area, game, time);
    }
    let ice = game.has(Event::Ice);
    let map = game.map();
    let ground = if ice { ICE } else { map.ground };
    let mine = game.players.iter().find(|p| me == Some(p.id));
    let mut c = match mine {
        Some(p) => Canvas::zoom(area, (p.x, p.y - 1.5), (W, H), ground),
        None => Canvas::fit(area, W, H, ground),
    };
    c.each(|x, y, g| floor(map, x, y, g, time));
    speckle(&mut c);

    let sleigh = game.sleigh;
    for (x, y) in map.chimneys {
        c.sprite(*x, *y, &CHIMNEY, paint);
    }
    if game.has(Event::Double) {
        c.ring(sleigh.0, sleigh.1, 11.0 + (time * 4.0).sin(), 1.5, GOLD);
    }
    for t in map.trees {
        c.sprite(t.0, t.1, &TREE, paint);
    }
    for w in map.walls {
        wall(&mut c, w);
    }
    c.sprite(sleigh.0, sleigh.1, &SLED, paint);
    for i in &game.items {
        if i.value > 1 {
            let shine = if (time * 6.0) as i32 % 2 == 0 { WHITE } else { GOLD };
            c.sprite(i.x, i.y, &[".YYY.", "YYWYY", "YWWWY", "YYWYY", ".YYY."], |k| {
                if k == b'W' { Some(shine) } else { paint(k) }
            });
        } else {
            let green = hash((i.x * 10.0) as i32, (i.y * 10.0) as i32).is_multiple_of(2);
            let pal = |k| if k == b'R' && green { Some(GREEN) } else { paint(k) };
            if c.scale >= 2.0 {
                c.close(i.x, i.y, &PRESENT_BIG, pal);
            } else if c.scale >= 1.5 {
                c.close(i.x, i.y, &PRESENT_MID, pal);
            } else {
                c.sprite(i.x, i.y, &PRESENT, pal);
            }
        }
    }
    for (n, (x, y)) in game.boxes.iter().enumerate() {
        c.sprite(*x, y + (time * 3.0 + n as f32).sin() * 0.7, &BOX, paint);
    }
    for (x, y, left) in &game.icicles {
        // The shadow grows until it lands.
        let size = 5.0 * (1.2 - left * 0.6);
        c.near(
            (*x, *y),
            (7.0, 7.0),
            |px, py, g| if (px - x).hypot((py - y) * 1.4) < size { mix(g, [6, 10, 20], 0.65) } else { g },
        );
        c.ring(*x, *y, 5.5, 0.7, [120, 200, 240]);
    }
    let mut crew: Vec<_> = game.players.iter().filter(|p| p.online).collect();
    crew.sort_by(|a, b| a.y.total_cmp(&b.y));
    for p in &crew {
        nisse(&mut c, p, time, ground);
        // What they carry, then the crown, then the bomb.
        let mut top = p.y - 4.0 - p.carry.len() as f32 * 1.5 - if p.power == Some(Power::Giant) { 8.0 } else { 0.0 };
        if game.king == Some(p.id) {
            c.rect(p.x - 2.5, top - 0.5, 5.0, 1.5, GOLD);
            for n in [-2.5, -0.5, 1.5] {
                c.rect(p.x + n, top - 2.0, 1.0, 1.5, GOLD);
            }
            top -= 2.5;
        }
        if let Some((_, left, _)) = game.potato.filter(|b| b.0 == p.id) {
            let hot = (time * if left < 3.0 { 12.0 } else { 5.0 }) as i32 % 2 == 0;
            c.ring(p.x, p.y, 8.0, 1.0, if hot { [255, 90, 60] } else { [130, 45, 40] });
            c.sprite(p.x, top - 2.0, &BOMB, |k| if k == b'K' && hot { Some(RED) } else { paint(k) });
        }
    }
    for b in &game.snowballs {
        // Blue edges, so they stand out from the falling snow.
        c.rect(b.x - 2.0, b.y - 1.0, 4.0, 2.0, [130, 200, 255]);
        c.rect(b.x - 1.0, b.y - 2.0, 2.0, 4.0, [130, 200, 255]);
        c.rect(b.x - 1.0, b.y - 1.0, 2.0, 2.0, WHITE);
    }
    for b in &game.rollers {
        roller(&mut c, (b.x, b.y), b.v, time);
    }
    for (x, y, left) in &game.icicles {
        c.sprite(*x, y - 3.0 - left * 60.0, &["WIIIW", "WIIIW", ".WIW.", ".WIW.", ".WIW.", "..W..", "..W.."], frost);
    }
    for (x, y, left) in &game.shards {
        let d = (0.4 - left) * 18.0;
        for n in 0..8 {
            let a = n as f32 * 0.785;
            c.rect(
                x + a.cos() * d - 0.5,
                y + a.sin() * d - 0.5,
                1.5,
                1.5,
                if n % 2 == 0 { WHITE } else { [130, 220, 255] },
            );
        }
    }
    for (x, y) in &game.deer {
        let hop = if ((time * 8.0 + y) as i32) % 2 == 0 { -1.0 } else { 0.0 };
        c.sprite(*x, y + hop, if game.wind > 0.0 { &DEER_RIGHT } else { &DEER }, paint);
    }
    for (x, y, left) in &game.bombs {
        let hot = (left * (10.0 - left * 3.0)) as i32 % 2 == 0;
        // The blast it will make.
        c.ring(*x, *y, 10.0, 0.8, if hot { [200, 60, 40] } else { [110, 45, 45] });
        c.sprite(*x, *y, &BOMB, |k| if k == b'K' && hot { Some(RED) } else { paint(k) });
    }
    for (x, y, left) in &game.booms {
        let size = 10.0 * (1.2 - left * 1.4);
        c.ring(*x, *y, size, size * left * 2.0, if *left > 0.3 { WHITE } else { [255, 150, 60] });
    }
    for (x, y, left) in &game.bolts {
        if (left * 14.0) as i32 % 2 == 0 {
            for n in 0..46 {
                let at = y + 2.0 - n as f32 * 2.0;
                let side = (hash(at as i32, *x as i32) % 7) as f32 - 3.0;
                c.rect(x + side - 1.0, at, 2.5, 3.0, if side > 0.0 { GOLD } else { WHITE });
            }
        }
    }
    if let Some((x, y)) = game.grinch {
        let pal = |k| if k == b'K' { Some([20, 60, 20]) } else { paint(k) };
        c.sprite(x, y, &["..RRW", ".RRR.", ".GGG.", "GKGKG", "GGGGG", ".RRR.", ".G.G."], pal);
    }
    let dark = game.has(Event::Dark);
    if let (true, Some(p)) = (dark, mine) {
        c.each(|x, y, g| mix([4, 6, 12], g, (14.0 - (x - p.x).hypot(y - p.y)) / 4.0));
    } else if dark {
        c.each(|_, _, g| mix(g, [4, 6, 12], 0.45));
    }
    let blow = if game.has(Event::Storm) { game.wind } else { 0.0 };
    if !map.indoor || blow != 0.0 {
        snow(&mut c, time, blow);
    }
    let u = (c.w as f32 / 78.0).min(c.h as f32 / 40.0);
    // Close-ups keep big text above your own nisse.
    let (high, big) = if me.is_some() { (4.0 * u, u.max(1.0)) } else { (7.0 * u, 1.6 * u) };
    let mid = c.w as f32 / 2.0;
    // They come so fast at full chaos that the text would never go away.
    let show = if usize::from(game.rules.kaos) + 1 == KAOS.len() { 8.5 } else { 7.5 };
    let newest = game.events.last().filter(|e| e.1 > show).map(|e| event_name(e.0));
    let combo = game.combo.filter(|c| c.1 > 6.5).map(|c| COMBO[usize::from(c.0)]);
    let stop = if game.still() {
        Some("STÅ STILLE!".to_string())
    } else {
        game.stop_warning().map(|s| format!("STOPP OM {}", s.ceil()))
    };
    let news = game.shout.map(|s| (power_name(s.0).0, GOLD)).or(newest.map(|e| (e.0, e.1)));
    let news = combo.map(|c| (c.0, RED)).or(news);
    let news = stop.as_deref().map(|s| (s, RED)).or(news);
    if game.phase == Phase::Countdown && game.left > 3.0 {
        let size = (c.w as f32 / (text_width(map.name) + 5.0)).min(2.0 * u);
        c.text(mid, if me.is_some() { 5.0 * u } else { 9.0 * u }, size, map.name, WHITE);
    }
    match (game.phase, news) {
        (Phase::Countdown, _) if game.left <= 3.0 => c.text(
            mid,
            if me.is_some() { 9.0 * u } else { c.h as f32 / 2.0 },
            3.0 * u,
            &format!("{}", game.left.ceil().max(1.0)),
            GOLD,
        ),
        (Phase::Play, Some((name, col))) => {
            let fits = c.w as f32 / (text_width(name) + 3.0);
            c.text(mid, high, big.min(fits), name, col);
        }
        (Phase::Play, None) if game.left > f32::from(game.rules.secs) - 1.2 => c.text(mid, high, 2.0 * u, "LØP!", GOLD),
        (Phase::RoundEnd, _) => {
            c.each(|_, _, g| mix(g, [4, 6, 12], 0.6));
            let text = format!("RUNDE {} FERDIG", game.round);
            c.text(mid, 5.0 * u.min(1.5), u.clamp(1.0, 1.5), &text, GOLD);
        }
        _ => {}
    }
    c.paint(f.buffer_mut());

    if game.phase == Phase::RoundEnd {
        let top = if u > 1.0 { 7 } else { 5 };
        let skip = Rect { y: c.area.y + top, height: area.bottom().saturating_sub(c.area.y + top), ..c.area };
        results::draw(f, skip, game, me);
        return;
    }
    let by = game.shout.and_then(|(w, id, _)| Some((w, game.players.iter().find(|p| p.id == id)?)));
    if game.phase == Phase::Lobby {
        c.label(f.buffer_mut(), (mid as i32, 3), " Plukk pakker, lever i sleden, stup i folk! ", GOLD);
    }
    let what = match (by, newest) {
        _ if stop.is_some() => Some((format!(" {} ", event_name(Event::Stop).2), WHITE)),
        _ if combo.is_some() => combo.map(|c| (format!(" {} ", c.1), WHITE)),
        // Powers that last explain themselves to whoever has them.
        (Some((w, p)), _) if p.power == Some(w) => Some((format!(" {} ", p.name), tint(p))),
        (Some((w, p)), _) => Some((format!(" {} {} ", p.name, power_name(w).1), tint(p))),
        (None, Some((_, col, what))) => Some((format!(" {what} "), col)),
        _ => None,
    };
    if let (Phase::Play, Some((text, col))) = (game.phase, what) {
        c.label(f.buffer_mut(), (mid as i32, (high + big * 4.0) as i32), &text, col);
    }
    for p in crew {
        let hidden = dark && me.is_some_and(|id| id != p.id);
        if hidden {
            continue;
        }
        let tall = if p.power == Some(Power::Giant) { 8.0 } else { 0.0 };
        let bomb = game.potato.filter(|b| b.0 == p.id);
        let hat = if game.king == Some(p.id) { 2.5 } else { 0.0 } + if bomb.is_some() { 5.0 } else { 0.0 };
        let top = p.y - 4.6 - tall - hat - p.carry.len() as f32 * 1.5;
        if p.cheer > 0.0 {
            let at = c.at(p.x, top - 2.0 - (1.2 - p.cheer) * 3.0);
            c.label(f.buffer_mut(), at, &format!("+{}", p.cheered), GOLD);
        }
        let mut name = if me == Some(p.id) { format!("▼{}▼", p.name) } else { p.name.clone() };
        if let Some((_, left, _)) = bomb {
            name += &format!(" BOMBE {}", left.ceil());
        }
        if p.drunk > 0.0 {
            name += " ?!";
        }
        let (x, y) = c.at(p.x, top);
        // Keep a name on screen while its nisse is.
        let y = if c.at(p.x, p.y).1 >= 0 { y.max(0) } else { y };
        c.label(f.buffer_mut(), (x, y), &name, tint(p));
    }
    if mine.is_some_and(|p| p.online) && game.phase == Phase::Play {
        if let Some(i) = game.items.iter().find(|i| i.value > 1) {
            arrow(f, &c, (i.x, i.y), "GULLPAKKE", [255, 240, 170]);
        }
        if let Some(at) = game.grinch {
            arrow(f, &c, at, "GRINCH", [120, 230, 90]);
        }
        let full = mine.is_some_and(|p| !p.carry.is_empty());
        arrow(f, &c, sleigh, "SLEDE", if full { GOLD } else { [150, 170, 190] });
    }
}

/// Points at something outside the view, from the edge of the screen.
fn arrow(f: &mut Frame, c: &Canvas, (x, y): (f32, f32), name: &str, col: Rgb) {
    let (px, py) = c.at(x, y);
    if (0..c.w).contains(&px) && (0..c.h).contains(&py) {
        return;
    }
    let half = name.chars().count() as i32 / 2 + 2;
    // Where the line from the middle of the view to the target leaves the view.
    let (mx, my) = (c.w as f32 / 2.0, c.h as f32 / 2.0);
    let (dx, dy) = (px as f32 - mx, py as f32 - my);
    let (tx, ty) = ((mx - 1.0 - half as f32) / dx.abs(), (my - 2.0) / dy.abs());
    let t = tx.min(ty);
    let (cx, cy) = ((mx + dx * t) as i32, (my + dy * t) as i32);
    let text = match (tx < ty, dx > 0.0, dy > 0.0) {
        (true, true, _) => format!(" {name} ▶ "),
        (true, false, _) => format!(" ◀ {name} "),
        (false, _, true) => format!(" ▼ {name} ▼ "),
        _ => format!(" ▲ {name} ▲ "),
    };
    c.label(f.buffer_mut(), (cx, cy), &text, col);
}

/// What the ground looks like here.
fn floor(map: &Level, x: f32, y: f32, ground: Rgb, time: f32) -> Rgb {
    let hole = map.hole(x, y);
    if hole < 1.0 {
        return [6, 14, 34];
    } else if hole < 1.25 {
        return [150, 205, 230];
    }
    if let Some(b) = map.belt(x, y) {
        // Arrowheads that travel with the belt.
        let sideways = b.v.0 != 0.0;
        let (along, across) = if sideways { (x, y - b.y - b.h / 2.0) } else { (y, x - b.x - b.w / 2.0) };
        let edge = across.abs() > if sideways { b.h } else { b.w } / 2.0 - 1.0;
        let v = b.v.0 + b.v.1;
        let mark = ((along - time * v) * v.signum() + across.abs()).rem_euclid(8.0) < 2.0;
        return match (edge, mark) {
            (true, _) => [120, 120, 128],
            (_, true) => [190, 160, 60],
            _ => [72, 72, 80],
        };
    }
    if map.slippery(x, y) {
        // A few long scratches from skates.
        let scratch = hash((x + y) as i32 / 2, (x - y) as i32 / 14).is_multiple_of(37);
        return if scratch { [70, 122, 152] } else { ICE };
    }
    ground
}

fn frost(k: u8) -> Option<Rgb> {
    if k == b'I' { Some([130, 220, 255]) } else { paint(k) }
}

fn wall(c: &mut Canvas, b: &Wall) {
    let (w, h) = (b.w as i32, b.h as i32);
    for j in 0..h {
        for i in 0..w {
            let side = i.min(w - 1 - i);
            let col = match b.look {
                Look::Crate => {
                    // Square boxes with a cross of planks.
                    let (u, v) = (i % 8, j % 8);
                    if u == 0 || v == 0 || u == 7 || v == 7 {
                        [98, 62, 34]
                    } else if u == v || u == 7 - v {
                        [124, 82, 46]
                    } else {
                        [172, 120, 70]
                    }
                }
                Look::House => {
                    let roof = 4;
                    let door = (i - w / 2).abs() < 2 && j > h - 5;
                    let window = (3..6).contains(&side) && (roof + 1..roof + 4).contains(&j);
                    if j < roof {
                        if side < roof - 1 - j {
                            continue;
                        }
                        // Icing with sweets, dripping at the edge.
                        match (j, hash(i + b.x as i32, j) % 7) {
                            (1 | 2, 0) => RED,
                            (1 | 2, 1) => GREEN,
                            _ => WHITE,
                        }
                    } else if j == roof && i % 3 == 0 {
                        WHITE
                    } else if door {
                        [92, 48, 26]
                    } else if window {
                        [255, 220, 120]
                    } else if side == 0 || j == h - 1 {
                        [130, 74, 36]
                    } else {
                        [168, 100, 52]
                    }
                }
                Look::Candy => {
                    if (i + j).rem_euclid(4) < 2 {
                        RED
                    } else {
                        WHITE
                    }
                }
                Look::Rock => {
                    let ragged = (hash(i + b.x as i32, 1) % 2) as i32;
                    let deep = j.min(h - 1 - j);
                    if side + deep < 2 || (deep == 0 && ragged == 0) {
                        continue;
                    }
                    let light = 1.0 - j as f32 / h as f32;
                    let crack = hash(i / 2 + b.x as i32, j + b.y as i32).is_multiple_of(9);
                    mix([52, 58, 56], [136, 144, 138], if crack { light * 0.4 } else { light })
                }
            };
            c.rect(b.x + i as f32, b.y + j as f32, 1.0, 1.0, col);
        }
    }
}

fn roller(c: &mut Canvas, (x, y): (f32, f32), v: (f32, f32), time: f32) {
    const R: f32 = 6.5;
    let roll = time * 30.0;
    let d = v.0.hypot(v.1).max(1.0);
    let way = (v.0 / d, v.1 / d);
    c.near((x, y), (8.0, 11.0), |px, py, g| {
        let (dx, dy) = (px - x, py - y);
        let far = dx.hypot(dy) / R;
        if far >= 1.0 {
            // Its shadow.
            let shade = (dx / R).hypot((dy - R) / 2.5) < 1.0;
            return if shade { mix(g, [6, 10, 20], 0.5) } else { g };
        }
        let along = ((dx * way.0 + dy * way.1) / R).clamp(-1.0, 1.0).asin() * R - roll;
        let across = dy * way.0 - dx * way.1;
        let lump = hash((along / 2.5).floor() as i32, (across / 2.5).floor() as i32).is_multiple_of(4);
        let white = mix([250, 252, 255], [120, 150, 190], (far * far * 0.6 + (dx + dy) / R * 0.3).max(0.0));
        if lump { mix(white, [110, 140, 180], 0.45) } else { white }
    });
}

fn speckle(c: &mut Canvas) {
    c.each(|x, y, g| if hash(x as i32, y as i32).is_multiple_of(23) { mix(g, WHITE, 0.10) } else { g });
}

fn snow(c: &mut Canvas, time: f32, blow: f32) {
    let (w, h) = (c.w as f32, c.h as f32);
    let storm = blow != 0.0;
    for n in 0..if storm { 160 } else { 40 } {
        let (a, b) = (hash(n, 7) as f32, hash(n, 99) as f32);
        let y = (b / 400.0 + time * (4.0 + a % 4.0)) % h;
        let x = (a / 300.0 + (time + b).sin() * 1.5 + blow * time * (50.0 + a % 30.0)).rem_euclid(w);
        for tail in 0..if storm { 3 } else { 1 } {
            c.set(x as i32 + tail, y as i32, [190, 205, 220]);
        }
    }
}

/// The snowy menu background with the logo centred on terminal row `row`.
pub fn title(f: &mut Frame, row: u16, time: f32) {
    let area = f.area();
    let mut c = Canvas::fit(area, f32::from(area.width), f32::from(area.height) * 2.0, NIGHT);
    speckle(&mut c);
    snow(&mut c, time, 0.0);
    let size = (f32::from(area.width) / 38.0).clamp(1.0, 2.0);
    c.text(f32::from(area.width) / 2.0, f32::from(row) * 2.0, size, "PAKKEKAOS", RED);
    c.paint(f.buffer_mut());
}

fn nisse(c: &mut Canvas, p: &Player, time: f32, ground: Rgb) {
    let body = |t: f32| move |k| if k == b'P' { Some(mix(ground, tint(p), t)) } else { None };
    if p.dash > 0.0 {
        for (n, t) in [(3.0, 0.25), (1.5, 0.5)] {
            c.sprite(p.x - p.vx * 0.04 * n, p.y - p.vy * 0.04 * n, &NISSE, body(t));
        }
    }
    let moving = p.vx.abs() + p.vy.abs() > 4.0;
    let bob = if moving && (time * 10.0 + f32::from(p.id)) as i32 % 2 == 0 { -0.5 } else { 0.0 };
    let dizzy = p.stun > 0.0 && (time * 14.0) as i32 % 2 == 0;
    let star = p.power == Some(Power::Star);
    if p.power == Some(Power::Rocket) && moving {
        for n in 1..4 {
            let (d, flick) = (n as f32 * 0.05, ((time * 20.0) as i32 + n) % 2 == 0);
            let col = if flick { GOLD } else { [255, 120, 40] };
            c.rect(p.x - p.vx * d - 1.0, p.y - p.vy * d + 1.0, 2.0, 2.0, col);
        }
    }
    let pal = |k| match k {
        b'P' | b'W' if star => Some(PLAYERS[(time * 16.0) as usize % 7]),
        _ if dizzy => paint(b'W').filter(|_| k != b'.'),
        b'P' => Some(tint(p)),
        _ => paint(k),
    };
    if p.power == Some(Power::Giant) {
        c.fine(p.x, p.y + bob - 4.0, 1.5, &NISSE_BIG, pal);
    } else if c.scale >= 1.5 {
        c.close(p.x, p.y + bob, &NISSE_BIG, pal);
    } else {
        c.sprite(p.x, p.y + bob, &NISSE, pal);
    }
    for (n, v) in p.carry.iter().enumerate() {
        let col = if *v > 1 { GOLD } else { [RED, GREEN, [90, 150, 255]][n % 3] };
        let y = p.y + bob - 4.0 - n as f32 * 1.5;
        c.rect(p.x - 1.5, y, 3.0, 1.5, col);
        c.rect(p.x - 0.5, y, 1.0, 1.5, WHITE);
    }
    if p.frozen > 0.0 {
        // About to thaw.
        let shake = if p.frozen < 0.5 && (time * 20.0) as i32 % 2 == 0 { 0.5 } else { 0.0 };
        c.near((p.x, p.y), (6.0, 6.0), |x, y, g| {
            let (dx, dy) = ((x - p.x - shake).abs(), (y - p.y).abs());
            if dx > 3.6 || dy > 4.4 {
                g
            } else if dx > 2.8 || dy > 3.6 {
                [200, 240, 255]
            } else {
                mix(g, [110, 200, 250], if (x - y).rem_euclid(5.0) < 1.0 { 0.8 } else { 0.5 })
            }
        });
    }
}

fn podium(f: &mut Frame, area: Rect, game: &Game, time: f32) {
    const W: f32 = 78.0;
    const H: f32 = 40.0;
    let mut c = Canvas::fit(area, W, H, NIGHT);
    for n in 0..120 {
        let (a, b) = (hash(n, 3) as f32, hash(n, 5) as f32);
        let (x, y) = ((a * 0.37) % W, (b * 0.11 + time * (6.0 + a % 9.0)) % H);
        c.rect(x, y, 1.0, 1.0, PLAYERS[n as usize % 12]);
    }
    c.text(c.w as f32 / 2.0, 4.0 * c.scale, 1.4 * c.scale, "VINNER!", GOLD);
    let top = game.ranking();
    let steps = [(W / 2.0, 14.0, GOLD), (W / 2.0 - 18.0, 9.0, [190, 200, 210]), (W / 2.0 + 18.0, 6.0, [200, 130, 80])];
    for (p, (x, h, col)) in top.iter().zip(steps) {
        c.rect(x - 8.0, H - h, 16.0, h, col);
        let hop = if col == GOLD { (time * 5.0).sin().abs() * 2.0 } else { 0.0 };
        c.sprite(x, H - h - 3.0 - hop, &NISSE, |k| if k == b'P' { Some(tint(p)) } else { paint(k) });
    }
    c.paint(f.buffer_mut());
    for (n, (p, (x, h, _))) in top.iter().zip(steps).enumerate() {
        let text = format!(" {}. {} {} ", n + 1, p.name, p.score);
        c.label(f.buffer_mut(), c.at(x, H - h + 2.5), &text, tint(p));
    }
    for (n, text) in results::awards(game, |p| p.total).into_iter().enumerate() {
        let at = ((c.w / 2), ((9.5 + n as f32 * 2.5) * c.scale).round() as i32 / 2 * 2);
        c.label(f.buffer_mut(), at, &text, GOLD);
    }
}
