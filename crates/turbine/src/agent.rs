//! The agent driver: turns high-level actions ("open File/Save As",
//! "type this") into paced, visible input events.
//!
//! An agent never teleports. The pointer glides to its target, menus open
//! item by item, and text is typed at a readable speed, so a person can
//! follow along. Real input from the person pauses the agent.

use serde_json::Value;
use std::collections::VecDeque;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use turbine_ui::event::{Button, KeyEvent};
use turbine_ui::Point;

#[derive(Debug)]
pub enum Step {
    /// Glide the pointer to a point.
    MoveTo(Point),
    /// Glide to a widget found in the automation tree when this step runs
    /// (menus and dialogs only exist once earlier steps have opened them).
    MoveToTarget(String),
    Press(Button),
    Release(Button),
    Key(KeyEvent),
    /// Type one character, waiting the typing interval first.
    Char(char),
    Paste(String),
    Pause(Duration),
    /// Run a command directly (only for things with no UI path).
    Command(String),
    /// Hold everything after it until the active window shows this text.
    WaitText(String, Duration),
    /// Send a reply once everything before it is done.
    Reply(Sender<Value>, Value),
}

/// How fast the agent types by default (characters a second): quick, but
/// still a stream to watch.
pub const DEFAULT_CPS: f64 = 240.0;

pub struct Driver {
    pub queue: VecDeque<Step>,
    /// Where the agent's pointer is (None until it first moves).
    pub pointer: Option<Point>,
    glide: Option<Glide>,
    next_at: Instant,
    /// Characters per second; 0 = instant.
    pub cps: f64,
    /// Pause between pointer actions.
    pub beat: Duration,
    pub paused: bool,
    /// Mouse button the agent is holding down (pointer moves become drags).
    pub held: Option<Button>,
    /// Waiting for text to appear (the workbench clears it).
    pub waiting: Option<(String, Instant)>,
    /// Name shown in the status bar while driving.
    pub agent_name: String,
}

#[derive(Debug, Clone, Copy)]
struct Glide {
    from: Point,
    to: Point,
    start: Instant,
    dur: Duration,
}

/// What the workbench should do for the driver this tick.
pub enum Output {
    /// Pointer moved; the button held at that moment, if any.
    Pointer(Point, Option<Button>),
    Press(Point, Button),
    Release(Point, Button),
    Key(KeyEvent),
    Paste(String),
    Command(String),
    Resolve(String),
    Reply(Sender<Value>, Value),
}

impl Driver {
    pub fn new() -> Self {
        Driver {
            queue: VecDeque::new(),
            pointer: None,
            glide: None,
            next_at: Instant::now(),
            cps: DEFAULT_CPS,
            beat: Duration::from_millis(90),
            paused: false,
            held: None,
            waiting: None,
            agent_name: "Agent".into(),
        }
    }

    pub fn instant(&self) -> bool {
        self.cps <= 0.0
    }

    pub fn busy(&self) -> bool {
        !self.queue.is_empty() || self.glide.is_some() || self.waiting.is_some()
    }

    pub fn cancel(&mut self) {
        // Keep replies so callers aren't left waiting.
        let replies: Vec<Step> = self.queue.drain(..).filter(|s| matches!(s, Step::Reply(..))).collect();
        self.queue.extend(replies);
        self.glide = None;
        self.paused = false;
        self.held = None;
        self.waiting = None;
    }

    /// Replace the step at the front (used when a target resolves).
    pub fn push_front(&mut self, s: Step) {
        self.queue.push_front(s);
    }

    /// Advance. Returns outputs to apply now, and when to tick next.
    pub fn tick(&mut self, now: Instant) -> (Vec<Output>, Option<Instant>) {
        let mut out = Vec::new();
        if self.paused {
            return (out, None);
        }
        if self.waiting.is_some() {
            return (out, Some(now + Duration::from_millis(16)));
        }
        loop {
            if let Some(g) = self.glide {
                let t = if g.dur.is_zero() { 1.0 } else { (now - g.start).as_secs_f64() / g.dur.as_secs_f64() };
                let t = t.min(1.0);
                // Ease in-out. Like a person, the pointer leaves the menu bar
                // row before it moves sideways, and lines up before going up
                // to it: sliding along the bar would open the menus it passes.
                let ease = |t: f64| t * t * (3.0 - 2.0 * t);
                let (tx, ty) = if g.from.y == 0 && g.to.y > 0 {
                    (((t - 0.15) / 0.85).clamp(0.0, 1.0), (t / 0.3).min(1.0))
                } else if g.to.y == 0 && g.from.y > 0 {
                    ((t / 0.7).min(1.0), ((t - 0.6) / 0.4).clamp(0.0, 1.0))
                } else {
                    (t, t)
                };
                let p = Point::new(
                    g.from.x + ((g.to.x - g.from.x) as f64 * ease(tx)).round() as i32,
                    g.from.y + ((g.to.y - g.from.y) as f64 * ease(ty)).round() as i32,
                );
                if Some(p) != self.pointer {
                    self.pointer = Some(p);
                    out.push(Output::Pointer(p, self.held));
                }
                if t < 1.0 {
                    return (out, Some(now + Duration::from_millis(16)));
                }
                self.glide = None;
                self.next_at = now + self.beat_dur();
            }
            if now < self.next_at && !self.instant() {
                return (out, Some(self.next_at));
            }
            let Some(step) = self.queue.pop_front() else { return (out, None) };
            match step {
                Step::MoveTo(to) => {
                    let from = self.pointer.unwrap_or(Point::new(to.x, 0));
                    let dist = ((to.x - from.x).abs() + (to.y - from.y).abs() * 2) as f64;
                    // (Slow enough to follow with the eye: a quarter second
                    // for a short hop to about a second across the screen,
                    // longer at slower typing speeds.)
                    let pace = (DEFAULT_CPS / self.cps.max(1.0)).clamp(0.5, 2.0);
                    let dur = if self.instant() { Duration::ZERO } else { Duration::from_secs_f64(((dist * 0.014).clamp(0.25, 0.9)) * pace) };
                    self.glide = Some(Glide { from, to, start: now, dur });
                }
                Step::MoveToTarget(t) => {
                    out.push(Output::Resolve(t));
                    // The workbench pushes a MoveTo (or reports failure).
                    return (out, Some(now));
                }
                Step::Press(b) => {
                    let p = self.pointer.unwrap_or_default();
                    out.push(Output::Press(p, b));
                    self.held = Some(b);
                    self.next_at = now + self.beat_dur() / 2;
                }
                Step::Release(b) => {
                    let p = self.pointer.unwrap_or_default();
                    out.push(Output::Release(p, b));
                    self.held = None;
                    self.next_at = now + self.beat_dur();
                    return (out, Some(self.next_at));
                }
                Step::Key(k) => {
                    out.push(Output::Key(k));
                    self.next_at = now + self.beat_dur();
                    return (out, Some(self.next_at));
                }
                Step::Char(c) => {
                    out.push(Output::Key(KeyEvent::plain(turbine_ui::Key::Char(c))));
                    let gap = if self.instant() { Duration::ZERO } else { self.char_gap(c) };
                    // (Faster than frames come: a few characters a frame, at
                    // the speed asked - not one a frame.)
                    let from = self.next_at.max(now.checked_sub(Duration::from_millis(50)).unwrap_or(now));
                    self.next_at = from + gap;
                    if !self.instant() && self.next_at > now {
                        return (out, Some(self.next_at));
                    }
                }
                Step::Paste(s) => out.push(Output::Paste(s)),
                Step::Pause(d) => {
                    if !self.instant() {
                        self.next_at = now + d;
                    }
                }
                Step::Command(c) => {
                    out.push(Output::Command(c));
                    self.next_at = now + self.beat_dur();
                    return (out, Some(self.next_at));
                }
                Step::Reply(tx, v) => out.push(Output::Reply(tx, v)),
                Step::WaitText(t, d) => {
                    self.waiting = Some((t, now + d));
                    return (out, Some(now + Duration::from_millis(16)));
                }
            }
        }
    }

    fn beat_dur(&self) -> Duration {
        if self.instant() { Duration::ZERO } else { self.beat }
    }

    /// Typing rhythm: a little slower after punctuation and line ends.
    fn char_gap(&self, c: char) -> Duration {
        let base = 1.0 / self.cps;
        let f = match c {
            '\n' => 3.0,
            '.' | ',' | ';' | ':' | '{' | '}' | '(' | ')' => 1.6,
            ' ' => 1.2,
            _ => 1.0,
        };
        Duration::from_secs_f64(base * f)
    }
}

/// Keys that type `text` exactly, as they come: a newline a plain Enter
/// (no auto-indent on top of the text's own), a tab a literal tab.
pub fn plain_steps(text: &str) -> Vec<Step> {
    text.chars().map(char_step).collect()
}

fn char_step(c: char) -> Step {
    match c {
        '\n' => Step::Key(KeyEvent::new(turbine_ui::Key::Enter, turbine_ui::Mods::SHIFT)),
        // (A tab is a tab - a Makefile's recipe needs one - not the Tab key's.)
        '\t' => Step::Paste("\t".into()),
        c => Step::Char(c),
    }
}

fn key(k: turbine_ui::Key) -> Step {
    Step::Key(KeyEvent::plain(k))
}

/// Keys that type `text` exactly, as a person writing code does: a pair -
/// brackets, quotes - typed both at once and filled in, the cursor then
/// stepping past its close; a { block opened up first (the braces, Enter
/// between them, the closing line's indent, back up, a line for the body)
/// and its body typed into the room made. The same text in the end.
pub fn human_steps(text: &str) -> Vec<Step> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    human(&chars, &mut out);
    out
}

/// A quote's close: the next one unescaped on its line.
fn quote_close(c: &[char], i: usize) -> Option<usize> {
    let q = c[i];
    // (An apostrophe in a word - don't - isn't a quote.)
    if q == '\'' && i > 0 && c[i - 1].is_alphanumeric() {
        return None;
    }
    let mut k = i + 1;
    while k < c.len() && c[k] != '\n' {
        if c[k] == '\\' {
            k += 2;
            continue;
        }
        if c[k] == q {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// A bracket's close: the same kind at the same depth (quotes stepped over;
/// ( and [ on their own line).
fn bracket_close(c: &[char], i: usize) -> Option<usize> {
    let (open, close) = (c[i], match c[i] {
        '(' => ')',
        '[' => ']',
        _ => '}',
    });
    let mut depth = 0;
    let mut k = i + 1;
    while k < c.len() {
        match c[k] {
            '\n' if open != '{' => return None,
            '"' | '\'' => {
                if let Some(e) = quote_close(c, k) {
                    k = e;
                }
            }
            x if x == open => depth += 1,
            x if x == close => {
                if depth == 0 {
                    return Some(k);
                }
                depth -= 1;
            }
            _ => {}
        }
        k += 1;
    }
    None
}

fn human(c: &[char], out: &mut Vec<Step>) {
    use turbine_ui::Key;
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        match ch {
            '(' | '[' | '{' => {
                if let Some(j) = bracket_close(c, i) {
                    let inner = &c[i + 1..j];
                    let last_nl = inner.iter().rposition(|x| *x == '\n');
                    match last_nl {
                        // (On one line: both, back inside, filled, past the close.)
                        None => {
                            out.extend([Step::Char(ch), Step::Char(c[j]), key(Key::Left)]);
                            human(inner, out);
                            out.push(key(Key::Right));
                        }
                        // (A block: room made first, then its body.)
                        Some(nl) if ch == '{' && inner.first() == Some(&'\n') && inner[nl + 1..].iter().all(|x| *x == ' ' || *x == '\t') => {
                            let ind = &inner[nl + 1..];
                            out.extend([Step::Char('{'), Step::Char('}'), key(Key::Left), char_step('\n')]);
                            out.extend(ind.iter().map(|x| char_step(*x)));
                            if nl == 0 {
                                out.push(key(Key::Right));
                            } else {
                                // (Back up to the open brace's line end, a line for the body.)
                                for _ in 0..=ind.len() {
                                    out.push(key(Key::Left));
                                }
                                out.push(char_step('\n'));
                                human(&inner[1..nl], out);
                                // (Past the close: the line's end, its indent, the brace.)
                                for _ in 0..ind.len() + 2 {
                                    out.push(key(Key::Right));
                                }
                            }
                        }
                        Some(_) => {
                            out.push(Step::Char(ch));
                            i += 1;
                            continue;
                        }
                    }
                    i = j + 1;
                    continue;
                }
                out.push(Step::Char(ch));
            }
            '"' | '\'' => {
                if let Some(j) = quote_close(c, i) {
                    out.extend([Step::Char(ch), Step::Char(ch), key(Key::Left)]);
                    out.extend(c[i + 1..j].iter().map(|x| char_step(*x)));
                    out.push(key(Key::Right));
                    i = j + 1;
                    continue;
                }
                out.push(Step::Char(ch));
            }
            x => out.push(char_step(x)),
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_glides_slowly_enough_to_follow() {
        let mut d = Driver::new();
        d.pointer = Some(Point::new(0, 10));
        d.queue.push_back(Step::MoveTo(Point::new(40, 10)));
        let t0 = Instant::now();
        let at = |d: &mut Driver, ms: u64| {
            d.tick(t0 + Duration::from_millis(ms));
            d.pointer.unwrap()
        };
        at(&mut d, 0);
        // (40 cells at the default speed: over half a second, on its way
        // at a quarter of a second, not there yet.)
        let mid = at(&mut d, 250);
        assert!(mid.x > 2 && mid.x < 38, "{mid:?}");
        assert_eq!(at(&mut d, 800), Point::new(40, 10));
    }

    /// Every point the pointer passes on a glide from `from` to `to`.
    fn path(from: Point, to: Point) -> Vec<Point> {
        let mut d = Driver::new();
        d.cps = 60.0;
        d.pointer = Some(from);
        d.queue.push_back(Step::MoveTo(to));
        let t0 = Instant::now();
        let mut pts = vec![from];
        for ms in (0..4000).step_by(4) {
            let (out, _) = d.tick(t0 + Duration::from_millis(ms));
            pts.extend(out.into_iter().filter_map(|o| match o {
                Output::Pointer(p, _) => Some(p),
                _ => None,
            }));
        }
        pts
    }

    #[test]
    fn human_typing_opens_pairs_and_blocks_first() {
        use turbine_ui::Key;
        let names = |steps: Vec<Step>| -> String {
            steps
                .iter()
                .map(|s| match s {
                    Step::Char(c) => c.to_string(),
                    Step::Key(k) if k.key == Key::Left => "←".into(),
                    Step::Key(k) if k.key == Key::Right => "→".into(),
                    Step::Key(k) if k.key == Key::Enter => "⏎".into(),
                    Step::Paste(t) => t.clone(),
                    _ => "?".into(),
                })
                .collect()
        };
        assert_eq!(names(human_steps("f(\"hi\")")), "f()←\"\"←hi→→");
        assert_eq!(names(human_steps("if (x) {\n    go();\n}")), "if ()←x→ {}←⏎←⏎    go()←→;→→");
        assert_eq!(names(human_steps("it's")), "it's", "an apostrophe isn't a quote");
    }

    #[test]
    fn types_at_its_speed_though_frames_come_slower() {
        let mut d = Driver::new();
        d.cps = 120.0;
        for _ in 0..400 {
            d.queue.push_back(Step::Char('x'));
        }
        let start = Instant::now();
        let mut typed = 0;
        for f in 0..=60 {
            let (outs, _) = d.tick(start + Duration::from_millis(16 * f));
            typed += outs.len();
        }
        assert!((100..=130).contains(&typed), "{typed} in about a second");
    }

    #[test]
    fn glides_leave_the_menu_bar_before_moving_sideways() {
        // From a menu title down-left to one of its items, and back up.
        let down = path(Point::new(70, 0), Point::new(62, 6));
        assert_eq!(down.last(), Some(&Point::new(62, 6)));
        assert!(down.iter().all(|p| p.y > 0 || p.x == 70), "slid along the bar: {down:?}");
        let up = path(Point::new(62, 6), Point::new(20, 0));
        assert_eq!(up.last(), Some(&Point::new(20, 0)));
        assert!(up.iter().all(|p| p.y > 0 || p.x == 20), "slid along the bar: {up:?}");
    }
}
