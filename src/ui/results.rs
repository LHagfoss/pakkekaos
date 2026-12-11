//! The break between rounds: results, awards and upgrades.

use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::Stylize,
    text::Line,
    widgets::{Clear, Paragraph},
};

use super::{
    arena::{GOLD, GREEN, WHITE, tint},
    canvas::{Rgb, color},
};
use crate::game::{Game, Tally, Upgrade};

const GREY: Rgb = [150, 170, 190];

fn about(u: Upgrade) -> (&'static str, &'static str) {
    match u {
        Upgrade::Shoes => ("Joggesko", "Løp fortere"),
        Upgrade::Sack => ("Større sekk", "Bær fem pakker"),
        Upgrade::Dash => ("Sprettbein", "Stup dobbelt så ofte"),
        Upgrade::Spikes => ("Brodder", "Tåler is og snøstorm"),
        Upgrade::Magnet => ("Magnet", "Ta pakker på lengre hold"),
        Upgrade::Helmet => ("Hjelm", "Mist bare halvparten når du faller"),
        Upgrade::Thief => ("Tyvfingre", "Stjel en pakke når du dunker noen"),
    }
}

/// Who did the most of what.
pub fn awards(game: &Game, tally: impl Fn(&crate::game::Player) -> Tally) -> Vec<String> {
    type Kind = (&'static str, fn(Tally) -> u16, &'static str);
    let kinds: [Kind; 3] = [
        ("Postnissen", |t| t.parcels, "pakker levert"),
        ("Bøllenissen", |t| t.bumps, "dunk"),
        ("Pechnissen", |t| t.bumped, "ganger i bakken"),
    ];
    let best = |(title, count, what): Kind| {
        let p = game.players.iter().max_by_key(|p| count(tally(p)))?;
        let n = count(tally(p));
        (n > 0).then(|| format!("{title}: {}, {n} {what}", p.name))
    };
    kinds.into_iter().filter_map(best).collect()
}

pub fn draw(f: &mut Frame, area: Rect, game: &Game, me: Option<u8>) {
    let mine = game.players.iter().find(|p| me == Some(p.id));
    let last = game.round >= game.rules.rounds;
    let mut end = vec![Line::default()];
    end.extend(awards(game, |p| p.tally).into_iter().map(|a| Line::from(a).fg(color(GOLD))));
    if let Some(p) = mine.filter(|_| !last) {
        end.push(Line::default());
        if p.offer.is_empty() {
            let text = match p.upgrades.last() {
                Some(u) if game.rules.upgrades => format!("{}: {}", about(*u).0, about(*u).1),
                _ => "Gjør deg klar!".into(),
            };
            end.push(Line::from(text).bold().fg(color(GREEN)));
        } else {
            end.push(Line::from("Velg en oppgradering: trykk 1, 2 eller 3").bold().fg(color(WHITE)));
            for (n, u) in p.offer.iter().enumerate() {
                let (name, what) = about(*u);
                end.push(Line::from(format!("{}  {name:<12} {what:<34}", n + 1)).bold().fg(color(GREEN)));
            }
        }
    } else if !last {
        let waiting: Vec<_> =
            game.players.iter().filter(|p| p.online && !p.offer.is_empty()).map(|p| p.name.as_str()).collect();
        if !waiting.is_empty() {
            end.push(Line::default());
            end.push(Line::from(format!("Velger oppgradering: {}", waiting.join(", "))).fg(color(GREY)));
        }
    }
    end.push(Line::default());
    let next = if last { "Premieutdeling" } else { "Neste runde" };
    end.push(if game.left > 0.0 {
        Line::from(format!("{next} om {} s", game.left.ceil())).fg(color(GREY))
    } else {
        Line::from("Venter på verten").fg(color(GREY))
    });

    let room = area.height;
    let spare = usize::from(room).saturating_sub(end.len() + 1);
    let mut lines = vec![];
    if spare > 0 {
        lines.push(
            Line::from(format!("{:>4} {:<11}{:>6}{:>6}{:>8}{:>6}", "", "", "Runde", "Sum", "Pakker", "Dunk"))
                .fg(color(GREY)),
        );
    }
    let ranking = game.ranking();
    // Short screens show the top, and always yourself.
    let place = ranking.iter().position(|p| me == Some(p.id)).unwrap_or(0);
    let top = if place < spare { spare } else { spare.saturating_sub(1) };
    for (i, p) in ranking.into_iter().enumerate().filter(|(i, _)| spare > 0 && (*i < top || *i == place)) {
        let mine = me == Some(p.id);
        let t = p.tally;
        let points = format!("+{}", t.points);
        let text = format!("{:>3}. {:<11}{points:>6}{:>6}{:>8}{:>6}", i + 1, p.name, p.score, t.parcels, t.bumps);
        let line = Line::from(text).fg(color(tint(p)));
        lines.push(if mine { line.bold().reversed() } else { line.bold() });
    }
    lines.extend(end);

    let spot = area.centered_horizontally(Constraint::Max(64));
    let spot = Rect { height: spot.height.min(lines.len() as u16), ..spot };
    f.render_widget(Clear, spot);
    f.render_widget(Paragraph::new(lines).centered().bg(color([10, 16, 26])), spot);
}
