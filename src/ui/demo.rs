//! Shows the rules on the big screen, acted out by bots.

use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Style, Stylize},
    text::Line,
    widgets::{Block, BorderType, Paragraph},
};

use super::{
    arena::{self, GOLD, RED, WHITE},
    canvas::{Canvas, color, text_width},
};
use crate::game::demo::{Demo, SCENES, STAR};

/// A title, what to know, and whether to show it up close.
const RULES: [(&str, [&str; 2], bool); SCENES] = [
    (
        "HENT PAKKER!",
        ["Løp med piltastene eller WASD, plukk pakker og lever i sleden.", "Ett poeng per pakke. Gullpakken gir 5!"],
        true,
    ),
    (
        "STUP I FOLK!",
        ["Trykk mellomrom for å stupe. Den du treffer, mister alt.", "Stup i en som er frosset for å tine dem."],
        true,
    ),
    ("LILLA BOKSER!", ["I boksene er det superkrefter.", "Kjempe, frys, torden, ran og mer."], false),
    ("TA KONGEN!", ["Den som leder, får gullkrone.", "Stup i kongen og stjel 2 poeng!"], true),
    ("KAOS!", ["Reinsdyr, bomber, strømbrudd, snøballkrig ...", "Hva som helst kan skje. Følg med!"], false),
    ("STÅ STILLE!", ["Når skjermen sier STOPP: slipp alle tastene!", "Den som rører seg, blir til is."], true),
    ("BOMBESISTEN!", ["Har du bomba? Løp på noen for å gi den bort.", "Smeller den hos deg, mister du 3 poeng."], true),
    ("NY BANE!", ["Hver runde har sin egen bane.", "Pass deg for hull, glatt is og kjempesnøballer."], false),
    ("OPPGRADER!", ["Mellom rundene velger du én av tre: trykk 1, 2 eller 3.", "Den varer resten av kampen."], true),
    (
        "BLI MED!",
        ["Installer fra pakkekaos.lhagfoss.com", "Start pakkekaos, velg Bli med, og skriv navn og passord."],
        false,
    ),
];

/// `join` tells how to get into the game that is waiting.
pub fn draw(f: &mut Frame, demo: &Demo, join: Option<&str>, time: f32) {
    let tall = f.area().height >= 40;
    let [field, head, text, foot] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(if tall { 7 } else { 4 }),
        Constraint::Length(if tall { 5 } else { 3 }),
        Constraint::Length(1),
    ])
    .areas(f.area());
    let (title, lines, close) = RULES[demo.scene];
    let last = demo.scene + 1 == SCENES;

    let block = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(color([90, 115, 140])));
    let inner = block.inner(field);
    let news = if demo.scene == 7 { demo.game.map().name } else { &demo.game.news };
    let news = if news.is_empty() { String::new() } else { format!(" {news} ") };
    f.render_widget(block.title_bottom(Line::from(news).centered().bold().fg(color(WHITE))), field);
    if inner.width > 10 && inner.height > 5 {
        // The whole map is a blur on a small screen.
        let star = (close || inner.height < 20).then_some(STAR);
        arena::arena(f, inner, &demo.game, star, time);
    }

    let mut c = Canvas::fit(head, f32::from(head.width), f32::from(head.height) * 2.0, [12, 20, 32]);
    let size = (c.w as f32 / (text_width(title) + 5.0)).min(if tall { 2.0 } else { 1.0 });
    c.text(c.w as f32 / 2.0, c.h as f32 / 2.0, size, title, if last { GOLD } else { RED });
    c.paint(f.buffer_mut());

    let mut body: Vec<_> = lines.iter().map(|l| Line::from(*l).bold().fg(color(WHITE))).collect();
    if let (true, Some(join)) = (last, join) {
        body.push(Line::from(join).bold().fg(color(GOLD)));
    }
    if tall {
        body.insert(0, Line::default());
    }
    f.render_widget(Paragraph::new(body).centered(), text);

    let dots: String = (0..SCENES).map(|n| if n == demo.scene { '●' } else { '·' }).collect();
    let space = if demo.paused { "Mellomrom: fortsett" } else { "Mellomrom: pause" };
    let hint = format!("{dots}   ◀▶: bla   {space}   M: lyd   Esc: tilbake");
    f.render_widget(Line::from(hint).centered().fg(color([150, 170, 190])), foot);
}
