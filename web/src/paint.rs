//! The screen on a canvas: Turbine's cells in device pixels, so lines and
//! glyphs land on whole pixels. Box lines, blocks, braille dots, powerline
//! caps and scroll-bar sliders are drawn, not taken from the font (as the
//! desktop app's cell view does), so frames join with no seams whatever
//! font the browser picks.

use web_sys::CanvasRenderingContext2d as Ctx;

#[derive(Clone, Default, PartialEq)]
pub struct Cell {
    pub s: String,
    pub fg: u32,
    pub bg: u32,
    /// 1 bold, 2 italic, 4 underline, 8 reverse, 16 wide, 32 the right half
    /// of a wide one.
    pub f: u8,
}

pub struct Grid {
    pub cols: i32,
    pub rows: i32,
    pub cells: Vec<Cell>,
    /// x, y, shape (0 underline, 1 block, 2 bar), blinks.
    pub cursor: Option<(i32, i32, i32, bool)>,
    pub cursor_on: bool,
}

impl Grid {
    pub fn new() -> Grid {
        Grid { cols: 0, rows: 0, cells: Vec::new(), cursor: None, cursor_on: true }
    }

    pub fn resize(&mut self, cols: i32, rows: i32) {
        if cols != self.cols || rows != self.rows {
            self.cols = cols.max(0);
            self.rows = rows.max(0);
            self.cells = vec![Cell { s: " ".into(), fg: 0xcccccc, bg: 0, f: 0 }; (self.cols * self.rows) as usize];
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        (x >= 0 && y >= 0 && x < self.cols && y < self.rows).then(|| &self.cells[(y * self.cols + x) as usize])
    }

    /// A row from the server: its runs into cells.
    pub fn set_row(&mut self, y: i32, runs: &[crate::proto::Run]) {
        if y < 0 || y >= self.rows {
            return;
        }
        for r in runs {
            let mut x = r.x;
            let wide = r.f & 16 != 0;
            for s in &r.s {
                if x >= self.cols {
                    break;
                }
                self.cells[(y * self.cols + x) as usize] = Cell { s: s.clone(), fg: r.fg, bg: r.bg, f: r.f };
                if wide && x + 1 < self.cols {
                    self.cells[(y * self.cols + x + 1) as usize] = Cell { s: String::new(), fg: r.fg, bg: r.bg, f: 32 };
                }
                x += if wide { 2 } else { 1 };
            }
        }
    }
}

/// The font and the cell it makes, in device pixels.
pub struct Metrics {
    pub cw: f64,
    pub ch: f64,
    pub ascent: f64,
    pub px: f64,
    pub family: String,
    /// VGA text mode (the desktop app's look): the dot width of a
    /// character (9, or 8 for VB-DOS); cells are then fractional.
    pub vga: Option<u8>,
}

impl Metrics {
    pub fn measure(ctx: &Ctx, family: &str, px: f64) -> Metrics {
        ctx.set_font(&format!("{px}px {family}"));
        let (w, asc, desc) = match ctx.measure_text("M") {
            Ok(m) => (m.width(), m.font_bounding_box_ascent(), m.font_bounding_box_descent()),
            Err(_) => (px * 0.6, px * 0.8, px * 0.2),
        };
        let (asc, desc) = if asc > 0.0 { (asc, desc) } else { (px * 0.8, px * 0.2) };
        // Whole pixels per cell, so lines and glyphs share one grid.
        let cw = w.ceil().max(1.0);
        let line = (asc + desc).max(px * 1.15);
        let ch = line.ceil().max(1.0);
        Metrics { cw, ch, ascent: (asc + (ch - (asc + desc)) / 2.0).round(), px, family: family.to_string(), vga: None }
    }

    /// The desktop app's VGA cell: 9 x 21.6 at the zoom (16 lines at 4:3
    /// make a cell 1.35 times as tall as its dots), in device pixels; the
    /// glyphs are the VGA ROM's, 16 dots tall, drawn on that grid.
    pub fn vga(zoom: f64, dpr: f64, dots: u8) -> Metrics {
        let dots = if dots == 8 { 8 } else { 9 };
        let face = if dots == 8 { "TurbineVGA8" } else { "TurbineVGA9" };
        Metrics { cw: 9.0 * zoom * dpr, ch: 21.6 * zoom * dpr, ascent: 12.0, px: 16.0, family: format!("{face}, TurbineIcons, TurbineSymbols, monospace"), vga: Some(dots) }
    }

    fn font(&self, f: u8) -> String {
        let italic = if f & 2 != 0 { "italic " } else { "" };
        let bold = if f & 1 != 0 { "bold " } else { "" };
        format!("{italic}{bold}{}px {}", self.px, self.family)
    }
}

pub fn css(c: u32) -> String {
    format!("#{:06x}", c & 0xffffff)
}

fn colors(c: &Cell) -> (u32, u32) {
    if c.f & 8 != 0 { (c.bg, c.fg) } else { (c.fg, c.bg) }
}

/// Paint a row of the grid (and the cursor, if it's on it).
pub fn paint_row(ctx: &Ctx, g: &Grid, m: &Metrics, y: i32) {
    if let Some(dots) = m.vga {
        return paint_row_vga(ctx, g, m, y, dots);
    }
    let top = y as f64 * m.ch;
    ctx.save();
    ctx.begin_path();
    ctx.rect(0.0, top, g.cols as f64 * m.cw, m.ch);
    ctx.clip();
    // Backgrounds, a span of one colour at a time.
    let mut x = 0;
    while x < g.cols {
        let bg = g.get(x, y).map(|c| colors(c).1).unwrap_or(0);
        let mut x1 = x + 1;
        while x1 < g.cols && g.get(x1, y).map(|c| colors(c).1) == Some(bg) {
            x1 += 1;
        }
        ctx.set_fill_style_str(&css(bg));
        ctx.fill_rect(x as f64 * m.cw, top, (x1 - x) as f64 * m.cw, m.ch);
        x = x1;
    }
    let mut font = String::new();
    for x in 0..g.cols {
        let Some(c) = g.get(x, y) else { continue };
        if c.f & 32 != 0 || c.s == " " || c.s.is_empty() {
            if c.f & 4 != 0 && c.f & 32 == 0 {
                underline(ctx, m, x as f64 * m.cw, top, m.cw, colors(c).0);
            }
            continue;
        }
        let (fg, bg) = colors(c);
        let w = if c.f & 16 != 0 { 2.0 } else { 1.0 } * m.cw;
        let left = x as f64 * m.cw;
        glyph(ctx, m, &c.s, c.f, left, top, w, fg, bg, &mut font);
        if c.f & 4 != 0 {
            underline(ctx, m, left, top, w, fg);
        }
    }
    ctx.restore();
    if let Some((cx, cy, shape, _)) = g.cursor {
        if cy == y && g.cursor_on {
            paint_cursor(ctx, g, m, cx, cy, shape);
        }
    }
}

fn underline(ctx: &Ctx, m: &Metrics, x: f64, top: f64, w: f64, fg: u32) {
    let t = (m.ch / 16.0).round().max(1.0);
    ctx.set_fill_style_str(&css(fg));
    ctx.fill_rect(x, top + m.ch - t * 2.0, w, t);
}

#[allow(clippy::too_many_arguments)]
fn glyph(ctx: &Ctx, m: &Metrics, s: &str, f: u8, x: f64, y: f64, w: f64, fg: u32, bg: u32, font: &mut String) {
    let mut chars = s.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if shape(ctx, m, c, x, y, w, m.ch, fg, bg) {
            return;
        }
    }
    let want = m.font(f);
    if *font != want {
        ctx.set_font(&want);
        *font = want;
    }
    ctx.set_fill_style_str(&css(fg));
    let _ = ctx.fill_text(s, x, y + m.ascent);
}

fn paint_cursor(ctx: &Ctx, g: &Grid, m: &Metrics, x: i32, y: i32, shape: i32) {
    let Some(c) = g.get(x, y) else { return };
    let (fg, bg) = colors(c);
    let (left, top) = (x as f64 * m.cw, y as f64 * m.ch);
    let w = if c.f & 16 != 0 { 2.0 * m.cw } else { m.cw };
    let t = (m.ch / 8.0).round().max(2.0);
    ctx.set_fill_style_str(&css(fg));
    match shape {
        1 => {
            // A block: the cell in reverse.
            ctx.fill_rect(left, top, w, m.ch);
            let mut font = String::new();
            if !c.s.trim().is_empty() {
                glyph(ctx, m, &c.s, c.f, left, top, w, bg, fg, &mut font);
            }
        }
        2 => ctx.fill_rect(left, top, t.min(m.cw / 3.0).max(1.0), m.ch),
        _ => ctx.fill_rect(left, top + m.ch - t, w, t),
    }
}

/// Box drawing: (up, right, down, left), each 0 none, 1 light, 2 heavy, 3 double.
fn arms(c: char) -> Option<(u8, u8, u8, u8)> {
    Some(match c as u32 {
        0x2500 => (0, 1, 0, 1),
        0x2501 => (0, 2, 0, 2),
        0x2502 => (1, 0, 1, 0),
        0x2503 => (2, 0, 2, 0),
        0x250C => (0, 1, 1, 0),
        0x250F => (0, 2, 2, 0),
        0x2510 => (0, 0, 1, 1),
        0x2513 => (0, 0, 2, 2),
        0x2514 => (1, 1, 0, 0),
        0x2517 => (2, 2, 0, 0),
        0x2518 => (1, 0, 0, 1),
        0x251B => (2, 0, 0, 2),
        0x251C => (1, 1, 1, 0),
        0x2524 => (1, 0, 1, 1),
        0x252C => (0, 1, 1, 1),
        0x2534 => (1, 1, 0, 1),
        0x253C => (1, 1, 1, 1),
        0x2550 => (0, 3, 0, 3),
        0x2551 => (3, 0, 3, 0),
        0x2552 => (0, 3, 1, 0),
        0x2553 => (0, 1, 3, 0),
        0x2554 => (0, 3, 3, 0),
        0x2555 => (0, 0, 1, 3),
        0x2556 => (0, 0, 3, 1),
        0x2557 => (0, 0, 3, 3),
        0x2558 => (1, 3, 0, 0),
        0x2559 => (3, 1, 0, 0),
        0x255A => (3, 3, 0, 0),
        0x255B => (1, 0, 0, 3),
        0x255C => (3, 0, 0, 1),
        0x255D => (3, 0, 0, 3),
        0x255E => (1, 3, 1, 0),
        0x255F => (3, 1, 3, 0),
        0x2560 => (3, 3, 3, 0),
        0x2561 => (1, 0, 1, 3),
        0x2562 => (3, 0, 3, 1),
        0x2563 => (3, 0, 3, 3),
        0x2564 => (0, 3, 1, 3),
        0x2565 => (0, 1, 3, 1),
        0x2566 => (0, 3, 3, 3),
        0x2567 => (1, 3, 0, 3),
        0x2568 => (3, 1, 0, 1),
        0x2569 => (3, 3, 0, 3),
        0x256A => (1, 3, 1, 3),
        0x256B => (3, 1, 3, 1),
        0x256C => (3, 3, 3, 3),
        _ => return None,
    })
}

/// Draw a character that's a shape; false when the font should.
#[allow(clippy::too_many_arguments)]
fn shape(ctx: &Ctx, m: &Metrics, c: char, x: f64, y: f64, w: f64, h: f64, fg: u32, bg: u32) -> bool {
    let u = c as u32;
    let fill = |x: f64, y: f64, w: f64, h: f64| ctx.fill_rect(x, y, w, h);
    ctx.set_fill_style_str(&css(fg));
    match u {
        0x2800..=0x28FF => {
            // Braille (the minimap): dots 1-8 at (column, row).
            const POS: [(f64, f64); 8] = [(0.0, 0.0), (0.0, 1.0), (0.0, 2.0), (1.0, 0.0), (1.0, 1.0), (1.0, 2.0), (0.0, 3.0), (1.0, 3.0)];
            let bits = u - 0x2800;
            let (dw, dh) = ((w / 4.0).round().max(1.0), (h / 8.0).round().max(1.0));
            for (i, (cx, cy)) in POS.iter().enumerate() {
                if bits & (1 << i) != 0 {
                    fill(x + (w * (0.25 + 0.5 * cx)).round() - dw / 2.0, y + (h * (0.125 + 0.25 * cy)).round() - dh / 2.0, dw, dh);
                }
            }
            return true;
        }
        0x2588 => fill(x, y, w, h),
        0x2580 => fill(x, y, w, (h / 2.0).round()),
        0x2584 => {
            let hh = (h / 2.0).round();
            fill(x, y + h - hh, w, hh)
        }
        0x258C => fill(x, y, (w / 2.0).round(), h),
        0x2590 => {
            let hw = (w / 2.0).round();
            fill(x + w - hw, y, hw, h)
        }
        0x2591..=0x2593 => {
            // Shades: the colour over the background, a quarter to three.
            ctx.set_fill_style_str(&css(bg));
            fill(x, y, w, h);
            ctx.set_global_alpha([0.25, 0.5, 0.75][(u - 0x2591) as usize]);
            ctx.set_fill_style_str(&css(fg));
            fill(x, y, w, h);
            ctx.set_global_alpha(1.0);
        }
        0xE0B4..=0xE0B7 => {
            // Powerline's rounded caps, as half ellipses filling the cell.
            let left = u == 0xE0B6 || u == 0xE0B7;
            let outline = u == 0xE0B5 || u == 0xE0B7;
            let cx = if left { x + w } else { x };
            ctx.save();
            ctx.begin_path();
            ctx.rect(x, y, w, h);
            ctx.clip();
            ctx.begin_path();
            let (a0, a1) = if left { (std::f64::consts::FRAC_PI_2, 3.0 * std::f64::consts::FRAC_PI_2) } else { (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2) };
            let _ = ctx.ellipse(cx, y + h / 2.0, w, h / 2.0, 0.0, a0, a1);
            if outline {
                ctx.set_stroke_style_str(&css(fg));
                ctx.set_line_width((h / 16.0).max(1.0));
                ctx.stroke();
            } else {
                ctx.close_path();
                ctx.fill();
            }
            ctx.restore();
        }
        0x10FF00..=0x10FF07 => {
            // Turbine's overlay scroll-bar slider: a thin pill on the far edge.
            let across = u >= 0x10FF04;
            let piece = u - if across { 0x10FF04 } else { 0x10FF00 };
            let thick = ((if across { h } else { w }) * 0.45).round().max(3.0);
            let margin = (thick / 4.0).round().max(1.0);
            let inset = ((if across { w } else { h }) * 0.15).round();
            let (start, end) = (piece == 0 || piece == 3, piece == 2 || piece == 3);
            let (mut bx, mut by, mut bw, mut bh) = if across { (x, y + h - margin - thick, w, thick) } else { (x + w - margin - thick, y, thick, h) };
            if across {
                if start {
                    bx += inset;
                    bw -= inset;
                }
                if end {
                    bw -= inset;
                }
            } else {
                if start {
                    by += inset;
                    bh -= inset;
                }
                if end {
                    bh -= inset;
                }
            }
            let r = thick / 2.0;
            // (Pieces meet seamlessly: round only where the slider ends.)
            if !start {
                if across { bx -= r; bw += r } else { by -= r; bh += r }
            }
            if !end {
                if across { bw += r } else { bh += r }
            }
            ctx.save();
            ctx.begin_path();
            ctx.rect(x, y, w, h);
            ctx.clip();
            ctx.begin_path();
            let _ = ctx.arc(bx + bw - r, by + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
            let _ = ctx.arc(bx + bw - r, by + bh - r, r, 0.0, std::f64::consts::FRAC_PI_2);
            let _ = ctx.arc(bx + r, by + bh - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
            let _ = ctx.arc(bx + r, by + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
            ctx.close_path();
            ctx.fill();
            ctx.restore();
        }
        _ => {
            let Some((au, ar, ad, al)) = arms(c) else { return false };
            let t = (m.ch / 16.0).round().max(1.0);
            let tt = (m.ch / 8.0).round().max(t + 1.0);
            let g = (m.cw / 5.0).round().max(t);
            let (cx, cy) = ((x + w / 2.0).round(), (y + h / 2.0).round());
            let any_double = au == 3 || ar == 3 || ad == 3 || al == 3;
            let ext = if any_double { g } else { 0.0 };
            let hline = |x0: f64, x1: f64, yy: f64, lw: f64| ctx.fill_rect(x0.min(x1), yy - (lw / 2.0).floor(), (x1 - x0).abs(), lw);
            let vline = |y0: f64, y1: f64, xx: f64, lw: f64| ctx.fill_rect(xx - (lw / 2.0).floor(), y0.min(y1), lw, (y1 - y0).abs());
            let lw = |a: u8| if a == 2 { tt } else { t };
            let (right, bottom) = (x + w, y + h);
            if ar == 3 {
                hline(if au != 0 { cx + g } else { cx - g }, right, cy - g, t);
                hline(if ad != 0 { cx + g } else { cx - g }, right, cy + g, t);
            } else if ar != 0 {
                hline(cx - lw(ar) / 2.0 - ext, right, cy, lw(ar));
            }
            if al == 3 {
                hline(x, if au != 0 { cx - g } else { cx + g }, cy - g, t);
                hline(x, if ad != 0 { cx - g } else { cx + g }, cy + g, t);
            } else if al != 0 {
                hline(x, cx + lw(al) / 2.0 + ext, cy, lw(al));
            }
            if ad == 3 {
                vline(if al != 0 { cy + g } else { cy - g }, bottom, cx - g, t);
                vline(if ar != 0 { cy + g } else { cy - g }, bottom, cx + g, t);
            } else if ad != 0 {
                vline(cy - lw(ad) / 2.0 - ext, bottom, cx, lw(ad));
            }
            if au == 3 {
                vline(y, if al != 0 { cy - g } else { cy + g }, cx - g, t);
                vline(y, if ar != 0 { cy - g } else { cy + g }, cx + g, t);
            } else if au != 0 {
                vline(y, cy + lw(au) / 2.0 + ext, cx, lw(au));
            }
        }
    }
    true
}

/// A row in VGA text mode, as the desktop app paints it: the glyphs on a
/// grid of dots (`dots` x 16 a cell) scaled to the cell; fills, lines,
/// blocks and braille on the screen's own pixels so cells meet with no
/// seams; underline and cursor on the VGA's scan lines; one weight (a DOS
/// font has no bold or italic: emphasis is a colour).
fn paint_row_vga(ctx: &Ctx, g: &Grid, m: &Metrics, y: i32, dots: u8) {
    let (cw, ch) = (m.cw, m.ch);
    let d = dots as f64;
    let (sx, sy) = (cw / d, ch / 16.0);
    let px = |x: i32| (x as f64 * cw).round();
    let top = (y as f64 * ch).round();
    let bottom = ((y + 1) as f64 * ch).round();
    let h = bottom - top;
    ctx.save();
    ctx.begin_path();
    ctx.rect(0.0, top, px(g.cols), h);
    ctx.clip();
    let mut x = 0;
    while x < g.cols {
        let bg = g.get(x, y).map(|c| colors(c).1).unwrap_or(0);
        let mut x1 = x + 1;
        while x1 < g.cols && g.get(x1, y).map(|c| colors(c).1) == Some(bg) {
            x1 += 1;
        }
        ctx.set_fill_style_str(&css(bg));
        ctx.fill_rect(px(x), top, px(x1) - px(x), h);
        x = x1;
    }
    let font = format!("16px {}", m.family);
    ctx.set_font(&font);
    let mut x = 0;
    while x < g.cols {
        let Some(c) = g.get(x, y) else { break };
        if c.f & 32 != 0 {
            x += 1;
            continue;
        }
        let (fg, bg) = colors(c);
        let w = if c.f & 16 != 0 { 2 } else { 1 };
        let mut x1 = x + w;
        // Runs of plain ASCII in one style; one cell at a time otherwise.
        let mut run = c.s.clone();
        let ascii = |s: &str| s.len() == 1 && s.as_bytes()[0] < 0x80;
        if ascii(&c.s) && w == 1 {
            while let Some(n) = g.get(x1, y).filter(|n| n.fg == c.fg && n.bg == c.bg && n.f == c.f && ascii(&n.s)) {
                run.push_str(&n.s);
                x1 += 1;
            }
        }
        if !run.trim().is_empty() {
            let mut chars = run.chars();
            let one = chars.next().filter(|_| chars.next().is_none());
            let shaped = one.is_some_and(|c0| {
                let u = c0 as u32;
                (0x2500..=0x259F).contains(&u) || (0x2800..=0x28FF).contains(&u) || (0xE0B4..=0xE0B7).contains(&u) || (0x10FF00..=0x10FF07).contains(&u)
            }) && shape(ctx, m, one.unwrap(), px(x), top, px(x + w) - px(x), h, fg, bg);
            if !shaped {
                ctx.set_fill_style_str(&css(fg));
                let _ = ctx.set_transform(sx, 0.0, 0.0, sy, 0.0, 0.0);
                let (gx, gy) = (x as f64 * d, y as f64 * 16.0 + m.ascent);
                let _ = ctx.fill_text(&run, gx, gy);
                // Icons (Nerd Font's) come from a thin outline font: drawn
                // again half a dot over, as heavy as the VGA font's strokes.
                if one.is_some_and(|c0| (0xE000..=0xF8FF).contains(&(c0 as u32)) || (c0 as u32) > 0xFFFF) {
                    let _ = ctx.fill_text(&run, gx + 0.5, gy);
                }
                let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            }
        }
        if c.f & 4 != 0 {
            ctx.set_fill_style_str(&css(fg));
            ctx.fill_rect(px(x), top + (15.0 * sy).round(), px(x1) - px(x), sy.round().max(1.0));
        }
        x = x1;
    }
    ctx.restore();
    // The cursor: the VGA's two bottom scan lines, a bar, or the whole cell.
    if let Some((cx, cy, cursor, _)) = g.cursor {
        if cy == y && g.cursor_on {
            if let Some(c) = g.get(cx, cy) {
                let (fg, bg) = colors(c);
                let w = if c.f & 16 != 0 { 2 } else { 1 };
                let (left, width) = (px(cx), px(cx + w) - px(cx));
                ctx.set_fill_style_str(&css(fg));
                match cursor {
                    0 => ctx.fill_rect(left, top + (14.0 * sy).round(), width, (2.0 * sy).round().max(1.0)),
                    2 => ctx.fill_rect(left, top, (2.0 * sx).round().max(1.0), h),
                    _ => {
                        ctx.fill_rect(left, top, width, h);
                        if !c.s.trim().is_empty() {
                            ctx.set_font(&font);
                            ctx.set_fill_style_str(&css(bg));
                            let _ = ctx.set_transform(sx, 0.0, 0.0, sy, 0.0, 0.0);
                            let _ = ctx.fill_text(&c.s, cx as f64 * d, cy as f64 * 16.0 + m.ascent);
                            let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
                        }
                    }
                }
            }
        }
    }
}
