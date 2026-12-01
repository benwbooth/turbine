//! Sticky Scroll (VS Code's): the first lines of the blocks the top of
//! the view is inside — the function, the class, the loop — kept at the
//! top while their bodies scroll under them. A click on one goes there.

use super::*;

/// No more than this many lines stick, nor more than a third of the view.
const MAX: usize = 5;

impl EditorView {
    /// The first lines of the blocks around `line` that start above it,
    /// outermost first (from the syntax tree, when it's of this text).
    fn scopes_around(&self, line: usize) -> Vec<usize> {
        if self.structure_version != self.doc.version {
            return Vec::new();
        }
        let mut out: Vec<usize> = self.structure.folds.iter().take_while(|(s, _)| *s < line).filter(|(s, e)| *e >= line && !self.hidden(*s)).map(|(s, _)| *s).collect();
        out.dedup();
        out
    }

    /// The lines to keep at the top for the view as it's scrolled now.
    pub(super) fn sticky_lines(&self, h: i32) -> Vec<usize> {
        // (Not for help pages and chats, nor while lines wrap.)
        if !self.sticky_scroll || self.help_look || self.wrap_width() > 0 {
            return Vec::new();
        }
        let max = MAX.min((h.max(0) / 3) as usize);
        if max == 0 {
            return Vec::new();
        }
        let rows = self.visible_lines(self.scroll_y, max + 1);
        // (n lines stuck cover n rows: the blocks are those around the line
        // that shows first under them — found again until it settles.)
        let mut n = 0;
        let mut chain = Vec::new();
        for _ in 0..=max {
            let Some(&first) = rows.get(n) else { break };
            let mut c = self.scopes_around(first);
            // (The innermost when there are too many: they're the nearest.)
            if c.len() > max {
                c.drain(..c.len() - max);
            }
            let settled = c.len() <= n;
            n = c.len();
            chain = c;
            if settled {
                break;
            }
        }
        chain
    }

    /// Put the stuck lines where they belong for the scroll, scrolling up
    /// when the cursor (just moved) would be under them.
    pub(super) fn place_sticky(&mut self, h: i32, cursor_moved: bool) {
        self.sticky = self.sticky_lines(h);
        if !cursor_moved || self.sticky.is_empty() {
            return;
        }
        let (line, col) = self.cursor_line_col();
        for _ in 0..MAX + 1 {
            if line < self.scroll_y || self.hidden(line) {
                break;
            }
            let row = self.screen_place(line, col).0;
            let n = self.sticky.len() as i32;
            if row >= n || self.scroll_y == 0 {
                break;
            }
            self.scroll_y = self.step_visible(self.scroll_y, -((n - row) as isize));
            self.sticky = self.sticky_lines(h);
        }
    }

    /// The line stuck at a row of the view, if one is.
    pub fn sticky_at(&self, row: i32) -> Option<usize> {
        (row >= 0).then(|| self.sticky.get(row as usize).copied()).flatten()
    }

    /// Draw the stuck lines over the view's top rows: their numbers, their
    /// text in its colours, on a shade apart from the page.
    pub(super) fn draw_sticky(&self, c: &mut Canvas, area: Rect, theme: &Theme) {
        if self.sticky.is_empty() {
            return;
        }
        let s = &theme.scheme;
        let base = s.editor;
        let bg = shade(base.bg, base.fg);
        let gw = self.gutter_width();
        let text_x = area.x + gw;
        let sx = self.scroll_x;
        for (k, &li) in self.sticky.iter().enumerate() {
            let y = area.y + k as i32;
            let row = Rect::new(area.x, y, area.w, 1);
            c.fill(row, " ", Style { bg, ..base });
            if gw > 0 {
                let n = format!("{:>w$} ", li + 1, w = (gw - 1) as usize);
                c.print(area.x, y, &n, Style { bg, ..s.editor_gutter });
            }
            let text = self.doc.line(li);
            let (placed, _) = self.layout_line(li, &text);
            let mut tc = c.sub(Rect::new(text_x, y, area.w - gw, 1));
            for p in &placed {
                let x = text_x + p.col as i32 - sx as i32;
                if x + p.width as i32 <= text_x || x >= area.right() {
                    continue;
                }
                let g = &text[p.offset..p.offset + p.len];
                if g == "\t" || g == "\n" || g == "\r" || g == "\r\n" {
                    continue;
                }
                let st = Style { bg, ..self.syntax_style(li, p.offset, base, theme) };
                tc.print(x, y, g, st);
            }
        }
    }

    /// A character's colour from the syntax (the language server's, then
    /// tree-sitter's), on `base`.
    pub(super) fn syntax_style(&self, li: usize, offset: usize, base: Style, theme: &Theme) -> Style {
        let find = |spans: Option<&Vec<(u32, u32, u8)>>| spans.and_then(|spans| spans.iter().rev().find(|(a, b, _)| (*a as usize) <= offset && offset < *b as usize)).map(|&(_, _, k)| k as usize);
        let semantic = if self.semantic_version == self.doc.version { find(self.semantic.get(li)) } else { None };
        let mut st = base;
        if let Some(k) = semantic.or_else(|| find(self.highlights.get(li))) {
            if let Some(Some(c)) = theme.scheme.syntax.get(k) {
                st.fg = crate::list::readable(*c, st.bg);
            }
            if k == 0 && theme.scheme.bold_keywords {
                st.attrs.bold = true;
            }
        }
        st
    }
}

/// A shade a step from the page toward its text: lighter on dark pages,
/// darker on light ones.
fn shade(bg: crate::theme::Color, fg: crate::theme::Color) -> crate::theme::Color {
    let mix = |a: u8, b: u8| (a as i32 + (b as i32 - a as i32) * 10 / 100) as u8;
    crate::theme::Color(mix(bg.0, fg.0), mix(bg.1, fg.1), mix(bg.2, fg.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbine_text::Document;

    fn view(lines: usize) -> EditorView {
        let mut text = String::from("mod a {\n    fn f() {\n");
        for i in 0..lines {
            text.push_str(&format!("        let x{i} = {i};\n"));
        }
        text.push_str("    }\n}\n");
        let mut ed = EditorView::new(Document::from_str(&text));
        ed.sticky_scroll = true;
        ed.structure.folds = vec![(0, lines + 2), (1, lines + 1)];
        ed.structure_version = ed.doc.version;
        ed
    }

    #[test]
    fn blocks_scrolled_away_stick_at_the_top() {
        let mut ed = view(60);
        let theme = Theme::default();
        let mut surf = crate::surface::Surface::new(60, 20);
        // At the top: nothing sticks (the blocks' lines show themselves).
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 60, 20), &theme, false, false);
        assert!(ed.sticky.is_empty(), "{:?}", ed.sticky);
        // Scrolled into fn f: mod a and fn f stay on top.
        ed.scroll_y = 20;
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 60, 20), &theme, false, false);
        assert_eq!(ed.sticky, vec![0, 1]);
        let t = surf.to_text();
        let rows: Vec<&str> = t.lines().collect();
        assert!(rows[0].contains("mod a {") && rows[1].contains("fn f() {"), "{t}");
        // A click on one: the cursor there, it shown in its place.
        assert_eq!(ed.sticky_at(1), Some(1));
        // The cursor moved up to a line under them: the view scrolls so it
        // shows below them.
        ed.cursor = ed.doc.rope.line_to_char(21);
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 60, 20), &theme, true, true);
        let row = ed.screen_place(21, 0).0;
        assert!(row >= ed.sticky.len() as i32, "row {row}, {:?}", ed.sticky);
        // Off: none.
        ed.sticky_scroll = false;
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 60, 20), &theme, false, false);
        assert!(ed.sticky.is_empty());
    }
}
