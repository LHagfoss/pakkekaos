//! Draws a game: the arena, the score and the big-screen side panel.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
};

use super::{
    canvas::{Canvas, Rgb, color, mix},
    results,
};
use crate::game::{CHIMNEYS, Event, Game, H, Phase, Player, Power, TREES, W, on_pond};

pub const GOLD: Rgb = [255, 205, 70];
pub const RED: Rgb = [230, 60, 55];
pub const WHITE: Rgb = [245, 245, 250];
pub const GREEN: Rgb = [70, 180, 90];
const NIGHT: Rgb = [22, 38, 56];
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
    }
}

fn power_name(p: Power) -> &'static str {
    match p {
        Power::Rocket => "RAKETT",
        Power::Star => "STJERNE: løp på folk!",
        Power::Snow => "SNØBALLER: kast med mellomrom",
        Power::Glogg | Power::Swap => "",
    }
}

/// What the big screen shows so people can join.
pub struct HostInfo<'a> {
    pub ip: &'a str,
    pub password: &'a str,
    /// The setting the host is on.
    pub at: usize,
    pub muted: bool,
}

pub fn draw(f: &mut Frame, game: &Game, me: Option<u8>, host: Option<HostInfo>, time: f32, hint: &str) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    let wide = body.width >= 112;
    let [field, side] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 32 } else { 0 })]).areas(body);

    header(f, head, game, me);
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
            format!("IP {}  Passord: {}  B: bot", h.ip, h.password)
        } else {
            "Enter: neste runde".into()
        };
        let text = format!("{start}   ▲▼ {name}: ◀ {value} ▶");
        f.render_widget(Line::from(text).centered().fg(color(GOLD)), foot);
        return;
    }
    if !hint.is_empty() {
        f.render_widget(Line::from(hint).centered().fg(color(GOLD)), foot);
    } else if game.phase == Phase::Lobby {
        let start = if me.is_some() { "venter på start" } else { "Enter: start   B: legg til bot" };
        if me.is_none() {
            let text = format!("{start}   ▲▼ ◀▶: innstillinger   M: lyd   Esc: ut");
            f.render_widget(Line::from(text).centered().fg(color([150, 170, 190])), foot);
            return;
        }
        let text = format!("Hold piler/WASD: løp   Mellomrom: stup   M: lyd   {start}");
        f.render_widget(Line::from(text).centered().fg(color([150, 170, 190])), foot);
    } else if !game.news.is_empty() && wide {
        f.render_widget(Line::from(game.news.as_str()).centered().bold().fg(color(WHITE)), foot);
    } else {
        let span = |p: &Player| Span::from(format!(" {} {} ", p.name, p.score)).fg(color(tint(p))).bold();
        let line: Line = game.ranking().into_iter().map(span).collect();
        f.render_widget(line.centered(), foot);
    }
}

fn header(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>) {
    let left = Line::from(Span::from(" PAKKEKAOS").bold().fg(color(RED)));
    f.render_widget(left, area);
    let mut spans: Vec<Span> = vec![];
    if let Some(p) = game.players.iter().find(|p| me == Some(p.id))
        && let Some(w) = p.power
    {
        spans.push(Span::from(format!("{} {}s ", power_name(w), p.power_left.ceil())).bold().fg(color(GOLD)));
    }
    if spans.is_empty() {
        for (e, _) in &game.events {
            let (name, c, _) = event_name(*e);
            spans.push(Span::from(format!(" {name} ")).bold().fg(color(c)));
        }
    }
    f.render_widget(Line::from(spans).centered(), area);
    let rounds = game.rules.rounds;
    let right = match game.phase {
        Phase::Lobby => format!("{} spillere ", game.players.len()),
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
        ("Kaos", ["Rolig", "Vanlig", "Full"][usize::from(r.kaos)].into()),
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
    }
    if let (true, Some(h)) = (game.adjustable(), &host) {
        for (i, (name, value)) in settings(game).into_iter().enumerate() {
            let (c, value) = if i == h.at { (GOLD, format!("◀ {value} ▶")) } else { (WHITE, format!("  {value}")) };
            lines.push(Line::from(format!("  {name:<15}{value}")).fg(color(c)));
        }
        let r = &game.rules;
        let secs = u32::from(r.rounds) * u32::from(r.secs + 3) + u32::from(r.rounds - 1) * u32::from(r.pause) + 10;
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

fn arena(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>, time: f32) {
    if game.phase == Phase::Podium {
        return podium(f, area, game, time);
    }
    let ice = game.has(Event::Ice);
    let ground = if ice { [44, 92, 124] } else { NIGHT };
    let mine = game.players.iter().find(|p| me == Some(p.id));
    let mut c = match mine {
        Some(p) => Canvas::zoom(area, (p.x, p.y - 1.5), (W, H), ground),
        None => Canvas::fit(area, W, H, ground),
    };
    if !ice {
        c.each(|x, y, g| if on_pond(x, y) { [44, 92, 124] } else { g });
    }
    speckle(&mut c);

    let sleigh = game.sleigh;
    for (x, y) in CHIMNEYS {
        c.sprite(x, y, &CHIMNEY, paint);
    }
    if game.has(Event::Double) {
        c.ring(sleigh.0, sleigh.1, 11.0 + (time * 4.0).sin(), 1.5, GOLD);
    }
    for t in TREES {
        c.sprite(t.0, t.1, &TREE, paint);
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
    let mut crew: Vec<_> = game.players.iter().filter(|p| p.online).collect();
    crew.sort_by(|a, b| a.y.total_cmp(&b.y));
    for p in &crew {
        nisse(&mut c, p, time, ground);
    }
    for b in &game.snowballs {
        c.rect(b.x - 1.0, b.y - 1.0, 2.0, 2.0, WHITE);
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
    snow(&mut c, time, blow);
    let u = (c.w as f32 / 78.0).min(c.h as f32 / 40.0);
    // Close-ups keep big text above your own nisse.
    let (high, big) = if me.is_some() { (4.0 * u, 1.0 * u) } else { (7.0 * u, 1.6 * u) };
    let mid = c.w as f32 / 2.0;
    let newest = game.events.last().filter(|e| e.1 > 7.5).map(|e| event_name(e.0));
    match (game.phase, newest) {
        (Phase::Countdown, _) => c.text(
            mid,
            if me.is_some() { 9.0 * u } else { c.h as f32 / 2.0 },
            3.0 * u,
            &format!("{}", game.left.ceil().max(1.0)),
            GOLD,
        ),
        (Phase::Play, Some((name, col, _))) => c.text(mid, high, big, name, col),
        (Phase::Play, None) if game.left > f32::from(game.rules.secs) - 1.2 => c.text(mid, high, 2.0 * u, "LØP!", GOLD),
        (Phase::RoundEnd, _) => {
            c.each(|_, _, g| mix(g, [4, 6, 12], 0.6));
            let text = format!("RUNDE {} FERDIG", game.round);
            c.text(mid, 5.0 * u.min(1.5), u.min(1.5), &text, GOLD);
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
    if let (Phase::Play, Some((_, col, what))) = (game.phase, newest) {
        c.label(f.buffer_mut(), (mid as i32, (high + big * 4.0) as i32), &format!(" {what} "), col);
    }
    for p in crew {
        let hidden = dark && me.is_some_and(|id| id != p.id);
        if hidden {
            continue;
        }
        let top = p.y - 4.6 - p.carry.len() as f32 * 1.5;
        if p.cheer > 0.0 {
            let at = c.at(p.x, top - 2.0 - (1.2 - p.cheer) * 3.0);
            c.label(f.buffer_mut(), at, &format!("+{}", p.cheered), GOLD);
        }
        let mut name = if me == Some(p.id) { format!("▼{}▼", p.name) } else { p.name.clone() };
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
    if c.scale >= 1.5 {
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
