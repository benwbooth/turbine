//! What `turbine serve` and the page say to each other (JSON over a
//! WebSocket). Kept in step with crates/turbine/src/web.rs.

use serde::{Deserialize, Serialize};

/// From the server.
#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Down {
    /// The screen's changed rows (all of them when `full`), and the cursor.
    Frame {
        w: i32,
        h: i32,
        full: bool,
        rows: Vec<Row>,
        cursor: Option<(i32, i32, i32, bool)>,
        /// The style's character width in dots (VGA text mode).
        #[serde(default)]
        dots: u8,
    },
    Title { s: String },
    /// Text Turbine copied: for the browser's clipboard.
    Clip { s: String },
    /// Turbine quit (a server that stops).
    Bye,
    /// Turbine quit and a fresh one is starting: its screen follows.
    Restart,
}

#[derive(Deserialize)]
pub struct Row {
    pub y: i32,
    pub runs: Vec<Run>,
}

/// Cells side by side in one style: their texts (a wide one takes two
/// cells; its right half isn't sent).
#[derive(Deserialize)]
pub struct Run {
    pub x: i32,
    pub fg: u32,
    pub bg: u32,
    /// 1 bold, 2 italic, 4 underline, 8 reverse, 16 wide.
    pub f: u8,
    pub s: Vec<String>,
}

/// To the server.
#[derive(Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Up<'a> {
    Size { w: i32, h: i32 },
    /// A key, as the browser names it (`k`: KeyboardEvent.key, `c`: .code);
    /// `m`: 1 Shift, 2 Ctrl, 4 Alt, 8 Meta.
    Key { k: &'a str, c: &'a str, m: u8, r: bool, up: bool },
    /// Text an input method made.
    Text { s: &'a str },
    Paste { s: &'a str },
    /// `k`: down, up, drag, move, wheel; `b`: 0 left, 1 middle, 2 right.
    Mouse { k: &'a str, b: i16, x: i32, y: i32, m: u8, dx: i32, dy: i32 },
}
