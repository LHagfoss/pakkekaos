//! Square pixels from half-blocks, with the sprites and the big font.

use ratatui::{buffer::Buffer, layout::Rect, style::Color};

pub type Rgb = [u8; 3];

/// Apple Terminal before macOS 26 has no truecolor, so fall back to 256 colours.
pub fn color([r, g, b]: Rgb) -> Color {
    static TRUE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        cfg!(windows) || std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit")
    });
    if *TRUE {
        return Color::Rgb(r, g, b);
    }
    // The coloured steps are too far apart for dark greys.
    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
    if high - low < 20 && high < 230 {
        return Color::Indexed(232 + (high.saturating_sub(3) / 10).min(23));
    }
    let step = |v: u8| {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (v - 35) / 40
        }
    };
    Color::Indexed(16 + 36 * step(r) + 6 * step(g) + step(b))
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t.clamp(0.0, 1.0)) as u8)
}

pub struct Canvas {
    pub area: Rect,
    /// Screen pixels per world pixel.
    pub scale: f32,
    pub w: i32,
    pub h: i32,
    /// Screen pixel of the world origin.
    off: (i32, i32),
    px: Vec<Rgb>,
}

impl Canvas {
    /// The largest canvas showing `w` x `h` world pixels that fits `area`, centred.
    pub fn fit(area: Rect, w: f32, h: f32, bg: Rgb) -> Self {
        let scale = (f32::from(area.width) / w).min(f32::from(area.height) * 2.0 / h);
        let (cols, rows) = ((w * scale) as u16, (h * scale / 2.0) as u16);
        let area = Rect::new(area.x + (area.width - cols) / 2, area.y + (area.height - rows) / 2, cols, rows);
        let (w, h) = (i32::from(cols), i32::from(rows) * 2);
        Self { area, scale, w, h, off: (0, 0), px: vec![bg; (w * h) as usize] }
    }

    /// Fills `area` with a close-up of a `world`-sized map around `at`, stopping at its edges.
    pub fn zoom(area: Rect, at: (f32, f32), world: (f32, f32), bg: Rgb) -> Self {
        let (w, h) = (i32::from(area.width), i32::from(area.height) * 2);
        // Halves keep sprites crisp while the view scrolls.
        let scale = (h as f32 / 27.0 * 2.0).round() / 2.0;
        let scale = scale.max(w as f32 / world.0).max(h as f32 / world.1).max(1.0);
        let off = |at: f32, world: f32, size: i32| {
            (size / 2 - (at * scale).round() as i32).clamp((size - (world * scale) as i32).min(0), 0)
        };
        let off = (off(at.0, world.0, w), off(at.1, world.1, h));
        Self { area, scale, w, h, off, px: vec![bg; (w * h) as usize] }
    }

    /// Screen pixel of a world position.
    pub fn at(&self, x: f32, y: f32) -> (i32, i32) {
        ((x * self.scale).round() as i32 + self.off.0, (y * self.scale).round() as i32 + self.off.1)
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    pub fn each(&mut self, f: impl Fn(f32, f32, Rgb) -> Rgb) {
        for (i, p) in self.px.iter_mut().enumerate() {
            let (x, y) = (i as i32 % self.w - self.off.0, i as i32 / self.w - self.off.1);
            *p = f(x as f32 / self.scale, y as f32 / self.scale, *p);
        }
    }

    /// Like `each`, for only the pixels at most (`rx`, `ry`) from (x, y).
    pub fn near(&mut self, (x, y): (f32, f32), (rx, ry): (f32, f32), f: impl Fn(f32, f32, Rgb) -> Rgb) {
        let ((x0, y0), (x1, y1)) = (self.at(x - rx, y - ry), self.at(x + rx, y + ry));
        for py in y0.max(0)..=y1.min(self.h - 1) {
            for px in x0.max(0)..=x1.min(self.w - 1) {
                let (wx, wy) = ((px - self.off.0) as f32 / self.scale, (py - self.off.1) as f32 / self.scale);
                let p = &mut self.px[(py * self.w + px) as usize];
                *p = f(wx, wy, *p);
            }
        }
    }

    /// A rectangle in world pixels.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        let ((x0, y0), (x1, y1)) = (self.at(x, y), self.at(x + w, y + h));
        self.block(x0, y0, x1, y1, c);
    }

    fn block(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        for py in y0..y1.max(y0 + 1) {
            for px in x0..x1.max(x0 + 1) {
                self.set(px, py, c);
            }
        }
    }

    /// Draws rows of palette letters centred on (x, y). Unknown letters are clear.
    pub fn sprite(&mut self, x: f32, y: f32, rows: &[&str], pal: impl Fn(u8) -> Option<Rgb>) {
        self.fine(x, y, 1.0, rows, pal);
    }

    /// A close-up sprite, with whole screen pixels so it never shimmers.
    pub fn close(&mut self, x: f32, y: f32, rows: &[&str], pal: impl Fn(u8) -> Option<Rgb>) {
        self.fine(x, y, (self.scale / 2.0).round().max(1.0) / self.scale, rows, pal);
    }

    /// A sprite with pixels of `d` world pixels.
    pub fn fine(&mut self, x: f32, y: f32, d: f32, rows: &[&str], pal: impl Fn(u8) -> Option<Rgb>) {
        let (x, y) = (x - rows[0].len() as f32 * d / 2.0, y - rows.len() as f32 * d / 2.0);
        for (j, row) in rows.iter().enumerate() {
            for (i, ch) in row.bytes().enumerate() {
                if let Some(c) = pal(ch) {
                    self.rect(x + i as f32 * d, y + j as f32 * d, d, d, c);
                }
            }
        }
    }

    /// Big text centred on screen pixel (x, y), `size` pixels per font pixel, with a shadow.
    pub fn text(&mut self, x: f32, y: f32, size: f32, text: &str, c: Rgb) {
        let left = x - text_width(text) * size / 2.0;
        for (off, c) in [(size * 0.5, [8, 10, 16]), (0.0, c)] {
            let mut at = 0;
            for ch in text.chars() {
                let wide = glyph(ch).len() / 5;
                for (i, on) in glyph(ch).bytes().enumerate() {
                    if on == b'1' {
                        let gx = left + (at + i % wide) as f32 * size;
                        let gy = y + ((i / wide) as f32 - 2.5) * size;
                        let (x0, y0) = ((gx + off).round() as i32, (gy + off).round() as i32);
                        let end = |v: f32| (v + off + size).round() as i32;
                        self.block(x0, y0, end(gx), end(gy), c);
                    }
                }
                at += wide + 1;
            }
        }
    }

    /// A ring in world pixels, squashed a little like everything seen from above.
    pub fn ring(&mut self, x: f32, y: f32, radius: f32, thick: f32, c: Rgb) {
        self.near((x, y), (radius + 1.0, radius + 1.0), |px, py, g| {
            if (radius - thick..radius).contains(&(px - x).hypot((py - y) * 1.1)) { c } else { g }
        });
    }

    pub fn paint(&self, buf: &mut Buffer) {
        for row in 0..self.area.height {
            for col in 0..self.area.width {
                let at = |dy: i32| self.px[((i32::from(row) * 2 + dy) * self.w + i32::from(col)) as usize];
                if let Some(cell) = buf.cell_mut((self.area.x + col, self.area.y + row)) {
                    cell.set_char('▀').set_fg(color(at(0))).set_bg(color(at(1)));
                }
            }
        }
    }

    /// Normal text over the painted canvas, centred on a screen pixel.
    pub fn label(&self, buf: &mut Buffer, (x, y): (i32, i32), text: &str, c: Rgb) {
        let len = text.chars().count() as i32;
        let row = y.div_euclid(2);
        let col = (x - len / 2).clamp(0, (self.w - len).max(0));
        if !(0..self.h / 2).contains(&row) || !(0..self.w).contains(&x) {
            return;
        }
        for (i, ch) in text.chars().take(self.w as usize).enumerate() {
            let bg = mix(self.px[(row * 2 * self.w + col + i as i32) as usize], [8, 10, 16], 0.6);
            if let Some(cell) = buf.cell_mut((self.area.x + col as u16 + i as u16, self.area.y + row as u16)) {
                cell.set_char(ch).set_fg(color(c)).set_bg(color(bg));
            }
        }
    }
}

/// How many font pixels wide big text is.
pub fn text_width(text: &str) -> f32 {
    text.chars().map(|c| glyph(c).len() / 5 + 1).sum::<usize>() as f32 - 1.0
}

/// Five rows of pixels, from the top. Most letters are three wide.
fn glyph(c: char) -> &'static str {
    match c {
        'A' => "111101111101101",
        'B' => "110101110101110",
        'C' => "111100100100111",
        'D' => "110101101101110",
        'E' => "111100110100111",
        'F' => "111100110100100",
        'G' => "111100101101111",
        'H' => "101101111101101",
        'I' => "111010010010111",
        'J' => "001001001101111",
        'K' => "101101110101101",
        'L' => "100100100100111",
        'M' => "1000111011101011000110001",
        'N' => "10011101101110011001",
        'O' | '0' => "111101101101111",
        'P' => "111101111100100",
        'R' => "110101110101101",
        'S' | '5' => "111100111001111",
        'T' => "111010010010010",
        'U' => "101101101101111",
        'V' => "101101101101010",
        'W' => "1000110001101011101110001",
        'X' => "101101010101101",
        'Y' => "101101010010010",
        'Z' => "111001010100111",
        'Å' => "010000111111101",
        '4' => "101101111001001",
        '6' => "111100111101111",
        '7' => "111001010010010",
        '8' => "111101111101111",
        '9' => "111101111001111",
        'Ø' => "011101101101110",
        '1' => "010110010010111",
        '2' => "111001111100111",
        '3' => "111001011001111",
        '!' => "010010010000010",
        _ => "000000000000000",
    }
}
