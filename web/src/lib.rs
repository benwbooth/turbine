//! Turbine in a browser: the page `turbine serve` serves. The workbench
//! runs on the server (where the files are); this draws its screen on a
//! canvas, a cell at a time, and sends back keys, the mouse, pastes and
//! the window's size. Rust throughout (Leptos for the page, web-sys for the
//! canvas and events), built to WebAssembly by web/build.sh.

mod paint;
mod proto;

use leptos::prelude::*;
use paint::{Grid, Metrics};
use proto::{Down, Up};
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlTextAreaElement, KeyboardEvent, MouseEvent, WebSocket, WheelEvent};

/// The font stack: a Nerd Font for Turbine's icons where there is one.
const FAMILY: &str = "TurbineIcons, TurbineSymbols, \"UbuntuMono Nerd Font Mono\", \"DejaVu Sans Mono\", monospace";
const BASE_PX: f64 = 16.0;
/// The zoom the desktop app starts at (its VGA cell is 9 x 21.6 at 1.0).
const ZOOM: f64 = 0.85;
/// The desktop app's fonts, served beside the page (the same files it
/// bundles): the VGA ROM's glyphs (9 and 8 dots wide), a Nerd Font for
/// Turbine's icons, DejaVu Sans Mono for the symbols those haven't (▶) -
/// not the browser's own monospace, which differs from one to the next.
const FONTS: &[(&str, &str)] = &[
    ("TurbineVGA9", "PxPlus_IBM_VGA_9x16.ttf"),
    ("TurbineVGA8", "PxPlus_IBM_VGA_8x16.ttf"),
    ("TurbineIcons", "UbuntuMonoNerdFontMono-Regular.ttf"),
    ("TurbineSymbols", "DejaVuSansMono.ttf"),
];

struct State {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    input: HtmlTextAreaElement,
    ws: Option<WebSocket>,
    grid: Grid,
    m: Metrics,
    zoom: f64,
    /// The cell under the pointer last told (moves within one aren't).
    last_cell: (i32, i32),
    /// Wheel movement not yet a whole line.
    wheel: (f64, f64),
    /// A trackpad's fingers taken as down (its pixel steps coming), and the
    /// timer that takes them as lifted once the steps stop.
    touch: bool,
    touch_timer: i32,
    status: RwSignal<String>,
    /// The VGA fonts are in: drawn as the desktop app draws.
    vga: bool,
    /// The style's character width in dots (9, or 8 for VB-DOS).
    dots: u8,
}

thread_local! {
    static ST: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    ST.with(|s| s.borrow_mut().as_mut().map(f))
}

#[wasm_bindgen(start)]
pub fn start() {
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let input = NodeRef::<leptos::html::Textarea>::new();
    let status = RwSignal::new("Connecting…".to_string());
    Effect::new(move |_| {
        if let (Some(c), Some(i)) = (canvas.get(), input.get()) {
            setup(c, i, status);
        }
    });
    view! {
        <style>{STYLE}</style>
        <canvas node_ref=canvas class="screen"></canvas>
        <textarea node_ref=input class="keys" autocapitalize="off" autocomplete="off" spellcheck="false" aria-label="Turbine"></textarea>
        <div class="status" class:shown=move || !status.get().is_empty()>{move || status.get()}</div>
    }
}

const STYLE: &str = "
html, body { margin: 0; height: 100%; overflow: hidden; background: #000; }
.screen { position: fixed; inset: 0; display: block; cursor: default; }
.keys { position: fixed; left: 0; top: 0; width: 1px; height: 1px; opacity: 0; border: 0; padding: 0; resize: none; }
.status { position: fixed; right: 12px; bottom: 12px; padding: 6px 10px; background: #00a; color: #ff5; font: 14px monospace;
          border: 2px solid #aaa; display: none; }
.status.shown { display: block; }
";

fn setup(canvas: HtmlCanvasElement, input: HtmlTextAreaElement, status: RwSignal<String>) {
    if ST.with(|s| s.borrow().is_some()) {
        return;
    }
    let Some(ctx) = canvas.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) else {
        status.set("This browser can't draw on a canvas".into());
        return;
    };
    let zoom = storage().and_then(|s| s.get_item("turbine.zoom2").ok().flatten()).and_then(|z| z.parse().ok()).unwrap_or(ZOOM).clamp(0.5, 3.0);
    let m = Metrics::measure(&ctx, FAMILY, (BASE_PX * zoom / ZOOM * dpr()).round());
    ST.with(|s| *s.borrow_mut() = Some(State { canvas, ctx, input: input.clone(), ws: None, grid: Grid::new(), m, zoom, last_cell: (-1, -1), wheel: (0.0, 0.0), touch: false, touch_timer: 0, status, vga: false, dots: 9 }));
    load_fonts();
    listen_input(&input);
    listen_canvas();
    listen_window();
    // (Fonts load after the page: measure again once they're in.)
    if let Ok(p) = document().fonts().ready() {
        let f = Closure::once(move |_: JsValue| refit());
        let _ = p.then(&f);
        f.forget();
    }
    refit();
    connect();
    // The cursor's blink.
    let blink = Closure::<dyn FnMut()>::new(|| {
        with(|st| {
            if let Some((_, y, _, true)) = st.grid.cursor {
                st.grid.cursor_on = !st.grid.cursor_on;
                paint::paint_row(&st.ctx, &st.grid, &st.m, y);
            }
        });
    });
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(blink.as_ref().unchecked_ref(), 530);
    blink.forget();
    let _ = input.focus();
}

/// The desktop app's fonts as web fonts; once they're in, the screen is
/// drawn in VGA text mode. (Without them: the browser's monospace.)
fn load_fonts() {
    let set = document().fonts();
    let mut loads = js_sys::Array::new();
    for (family, file) in FONTS {
        let Ok(face) = web_sys::FontFace::new_with_str(family, &format!("url(/fonts/{file})")) else { return };
        let _ = set.add(&face);
        match face.load() {
            Ok(p) => {
                loads.push(&p);
            }
            Err(_) => return,
        }
    }
    let ok = Closure::once(move |_: JsValue| {
        with(|st| st.vga = true);
        refit();
    });
    let failed = Closure::once(move |_: JsValue| {});
    let _ = js_sys::Promise::all(&loads).then2(&ok, &failed);
    ok.forget();
    failed.forget();
    let _ = &mut loads;
}

fn window() -> web_sys::Window {
    web_sys::window().expect("a window")
}

fn document() -> web_sys::Document {
    window().document().expect("a document")
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

fn dpr() -> f64 {
    window().device_pixel_ratio().max(0.5)
}

fn send(msg: &Up) {
    with(|st| {
        if let Some(ws) = &st.ws {
            if ws.ready_state() == WebSocket::OPEN {
                if let Ok(t) = serde_json::to_string(msg) {
                    let _ = ws.send_with_str(&t);
                }
            }
        }
    });
}

/// The canvas to the window (in device pixels, so cells are whole pixels),
/// the grid to what fits, the server told.
fn refit() {
    let size = with(|st| {
        let d = dpr();
        st.m = if st.vga { Metrics::vga(st.zoom, d, st.dots) } else { Metrics::measure(&st.ctx, FAMILY, (BASE_PX * st.zoom / ZOOM * d).round()) };
        let (w, h) = (window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(800.0), window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(600.0));
        st.canvas.set_width((w * d).round() as u32);
        st.canvas.set_height((h * d).round() as u32);
        let style = web_sys::HtmlElement::style(&st.canvas);
        let _ = style.set_property("width", &format!("{w}px"));
        let _ = style.set_property("height", &format!("{h}px"));
        let cols = ((w * d) / st.m.cw).floor().max(20.0) as i32;
        let rows = ((h * d) / st.m.ch).floor().max(8.0) as i32;
        // (What's there already, painted again at the new size.)
        st.ctx.set_fill_style_str("#000");
        st.ctx.fill_rect(0.0, 0.0, w * d, h * d);
        for y in 0..st.grid.rows {
            paint::paint_row(&st.ctx, &st.grid, &st.m, y);
        }
        (cols, rows)
    });
    if let Some((w, h)) = size {
        send(&Up::Size { w, h });
    }
}

fn connect() {
    let loc = window().location();
    let proto = if loc.protocol().is_ok_and(|p| p == "https:") { "wss" } else { "ws" };
    let url = format!("{proto}://{}/ws", loc.host().unwrap_or_default());
    let Ok(ws) = WebSocket::new(&url) else {
        retry();
        return;
    };
    let on_open = Closure::<dyn FnMut()>::new(|| {
        with(|st| st.status.set(String::new()));
        refit();
    });
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    on_open.forget();
    let on_msg = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|e: web_sys::MessageEvent| {
        if let Some(t) = e.data().as_string() {
            if let Ok(d) = serde_json::from_str::<Down>(&t) {
                received(d);
            }
        }
    });
    ws.set_onmessage(Some(on_msg.as_ref().unchecked_ref()));
    on_msg.forget();
    let on_close = Closure::<dyn FnMut(web_sys::CloseEvent)>::new(|_: web_sys::CloseEvent| {
        let gone = with(|st| {
            st.ws = None;
            st.status.get_untracked() == "Turbine has quit"
        });
        if gone != Some(true) {
            with(|st| st.status.set("Disconnected: trying again…".into()));
            retry();
        }
    });
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
    on_close.forget();
    with(|st| st.ws = Some(ws));
}

fn retry() {
    let f = Closure::once(connect);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(f.as_ref().unchecked_ref(), 1000);
    f.forget();
}

fn received(d: Down) {
    match d {
        Down::Frame { w, h, full, rows, cursor, dots } => {
            // (Another style's character width: the cells change size.)
            let dots = if dots == 8 { 8 } else { 9 };
            if with(|st| std::mem::replace(&mut st.dots, dots) != dots && st.vga) == Some(true) {
                refit();
            }
            with(|st| {
                // (The new Turbine's screen: it's back.)
                if st.status.get_untracked().starts_with("Restarting") {
                    st.status.set(String::new());
                }
                if full || w != st.grid.cols || h != st.grid.rows {
                    st.grid.resize(w, h);
                }
                let mut dirty: Vec<i32> = rows.iter().map(|r| r.y).collect();
                for r in &rows {
                    st.grid.set_row(r.y, &r.runs);
                }
                // (The rows the cursor leaves and lands on, painted again.)
                if st.grid.cursor != cursor {
                    dirty.extend(st.grid.cursor.map(|c| c.1));
                    dirty.extend(cursor.map(|c| c.1));
                    st.grid.cursor_on = true;
                }
                st.grid.cursor = cursor;
                if full {
                    let (cw, ch) = (st.canvas.width() as f64, st.canvas.height() as f64);
                    st.ctx.set_fill_style_str(&paint::css(st.grid.get(0, 0).map(|c| c.bg).unwrap_or(0)));
                    st.ctx.fill_rect(0.0, 0.0, cw, ch);
                    dirty = (0..st.grid.rows).collect();
                }
                dirty.sort_unstable();
                dirty.dedup();
                for y in dirty {
                    paint::paint_row(&st.ctx, &st.grid, &st.m, y);
                }
            });
        }
        Down::Title { s } => document().set_title(&s),
        Down::Clip { s } => {
            let _ = window().navigator().clipboard().write_text(&s);
        }
        Down::Restart => {
            with(|st| st.status.set("Restarting Turbine…".into()));
        }
        Down::Bye => {
            with(|st| st.status.set("Turbine has quit".into()));
        }
    }
}

fn mods_of(shift: bool, ctrl: bool, alt: bool, meta: bool) -> u8 {
    shift as u8 | (ctrl as u8) << 1 | (alt as u8) << 2 | (meta as u8) << 3
}

fn listen_input(input: &HtmlTextAreaElement) {
    let keydown = Closure::<dyn FnMut(KeyboardEvent)>::new(|e: KeyboardEvent| key(&e, false));
    let _ = input.add_event_listener_with_callback("keydown", keydown.as_ref().unchecked_ref());
    keydown.forget();
    let keyup = Closure::<dyn FnMut(KeyboardEvent)>::new(|e: KeyboardEvent| key(&e, true));
    let _ = input.add_event_listener_with_callback("keyup", keyup.as_ref().unchecked_ref());
    keyup.forget();
    // An input method's text (and phones' keyboards), as typed text.
    let composed = Closure::<dyn FnMut(web_sys::CompositionEvent)>::new(|e: web_sys::CompositionEvent| {
        if let Some(t) = e.data().filter(|t| !t.is_empty()) {
            send(&Up::Text { s: &t });
        }
        clear_input();
    });
    let _ = input.add_event_listener_with_callback("compositionend", composed.as_ref().unchecked_ref());
    composed.forget();
    let typed = Closure::<dyn FnMut(web_sys::InputEvent)>::new(|e: web_sys::InputEvent| {
        if e.is_composing() {
            return;
        }
        if let Some(t) = e.data().filter(|t| !t.is_empty()) {
            send(&Up::Text { s: &t });
        }
        clear_input();
    });
    let _ = input.add_event_listener_with_callback("input", typed.as_ref().unchecked_ref());
    typed.forget();
    let paste = Closure::<dyn FnMut(web_sys::ClipboardEvent)>::new(|e: web_sys::ClipboardEvent| {
        e.prevent_default();
        if let Some(t) = e.clipboard_data().and_then(|d| d.get_data("text/plain").ok()) {
            send(&Up::Paste { s: &t });
        }
    });
    let _ = input.add_event_listener_with_callback("paste", paste.as_ref().unchecked_ref());
    paste.forget();
}

fn clear_input() {
    with(|st| st.input.set_value(""));
}

fn key(e: &KeyboardEvent, up: bool) {
    if e.is_composing() || e.key_code() == 229 {
        return;
    }
    let k = e.key();
    // (A modifier key itself, down and up: Turbine notices one tapped alone.)
    if matches!(k.as_str(), "Shift" | "Control" | "Alt" | "Meta") {
        if !e.repeat() {
            send(&Up::Key { k: &k, c: &e.code(), m: 0, r: false, up });
        }
        return;
    }
    if matches!(k.as_str(), "AltGraph" | "CapsLock" | "NumLock" | "ScrollLock" | "Dead" | "Process" | "Unidentified" | "Compose") {
        return;
    }
    let (ctrl, meta, shift, alt) = (e.ctrl_key(), e.meta_key(), e.shift_key(), e.alt_key());
    // Pasting: the browser's paste event brings the text (keys can't).
    let paste_key = ((ctrl || meta) && !alt && k.eq_ignore_ascii_case("v")) || (shift && k == "Insert");
    if paste_key {
        return;
    }
    // Zoom, as the desktop app's: Ctrl+= bigger, Ctrl+- smaller, Ctrl+0 back.
    if ctrl && !alt && !meta && !up && matches!(k.as_str(), "=" | "+" | "-" | "_" | "0") {
        e.prevent_default();
        with(|st| {
            st.zoom = if k == "0" { ZOOM } else { (st.zoom * if k == "-" || k == "_" { 1.0 / 1.1 } else { 1.1 }).clamp(0.5, 3.0) };
            if let Some(s) = storage() {
                let _ = s.set_item("turbine.zoom2", &st.zoom.to_string());
            }
        });
        refit();
        return;
    }
    e.prevent_default();
    // (Typing shows the cursor at once.)
    if !up {
        with(|st| st.grid.cursor_on = true);
    }
    send(&Up::Key { k: &k, c: &e.code(), m: mods_of(shift, ctrl, alt, meta), r: e.repeat(), up });
}

fn cell_of(e: &MouseEvent) -> (i32, i32) {
    with(|st| {
        let d = dpr();
        ((e.offset_x() as f64 * d / st.m.cw).floor() as i32, (e.offset_y() as f64 * d / st.m.ch).floor() as i32)
    })
    .unwrap_or((0, 0))
}

fn listen_canvas() {
    let Some(canvas) = with(|st| st.canvas.clone()) else { return };
    let mouse = |kind: &'static str| {
        Closure::<dyn FnMut(MouseEvent)>::new(move |e: MouseEvent| {
            let (x, y) = cell_of(&e);
            let m = mods_of(e.shift_key(), e.ctrl_key(), e.alt_key(), e.meta_key());
            let mut k = kind;
            if kind == "move" {
                // (Moves within one cell aren't news.)
                if with(|st| std::mem::replace(&mut st.last_cell, (x, y))) == Some((x, y)) {
                    return;
                }
                if e.buttons() != 0 {
                    k = "drag";
                }
            } else {
                with(|st| st.last_cell = (x, y));
                e.prevent_default();
                // (The keys stay with Turbine after a click.)
                with(|st| {
                    let _ = st.input.focus();
                });
            }
            let b = if k == "drag" {
                if e.buttons() & 1 != 0 { 0 } else if e.buttons() & 2 != 0 { 2 } else { 1 }
            } else {
                e.button()
            };
            send(&Up::Mouse { k, b, x, y, m, dx: 0, dy: 0 });
        })
    };
    for (ev, kind) in [("mousedown", "down"), ("mouseup", "up"), ("mousemove", "move")] {
        let f = mouse(kind);
        let _ = canvas.add_event_listener_with_callback(ev, f.as_ref().unchecked_ref());
        f.forget();
    }
    let no_menu = Closure::<dyn FnMut(MouseEvent)>::new(|e: MouseEvent| e.prevent_default());
    let _ = canvas.add_event_listener_with_callback("contextmenu", no_menu.as_ref().unchecked_ref());
    no_menu.forget();
    let wheel = Closure::<dyn FnMut(WheelEvent)>::new(|e: WheelEvent| {
        e.prevent_default();
        let (x, y) = cell_of(&e);
        let m = mods_of(e.shift_key(), e.ctrl_key(), e.alt_key(), e.meta_key());
        // Lines: a wheel's notch is three; a trackpad's pixels add up.
        let per = match e.delta_mode() {
            1 => 1.0 / 3.0,
            2 => 1.0 / 30.0,
            _ => 40.0 / 3.0,
        };
        // (A trackpad - pixel steps: browsers don't say when its fingers
        // touch or lift, so they're down while its steps come and lifted
        // 120 ms after the last; meanwhile the scroll follows them a line a
        // step, and Turbine's glide starts only once they lift.)
        let trackpad = e.delta_mode() == 0;
        if trackpad {
            let first = with(|st| !std::mem::replace(&mut st.touch, true)).unwrap_or(false);
            if first {
                send(&Up::Mouse { k: "touch", b: 1, x, y, m, dx: 0, dy: 0 });
            }
            let lift = Closure::once_into_js(move || {
                with(|st| st.touch = false);
                send(&Up::Mouse { k: "touch", b: 0, x, y, m: 0, dx: 0, dy: 0 });
            });
            with(|st| {
                window().clear_timeout_with_handle(st.touch_timer);
                st.touch_timer = window().set_timeout_with_callback_and_timeout_and_arguments_0(lift.unchecked_ref(), 120).unwrap_or(0);
            });
        }
        // (Fingers down: a line a step; a wheel's notch: three lines a step.)
        let per_step = if trackpad { 1.0 } else { 3.0 };
        let steps = with(|st| {
            st.wheel.0 += e.delta_x() / per / per_step;
            st.wheel.1 += e.delta_y() / per / per_step;
            let (dx, dy) = (st.wheel.0.trunc(), st.wheel.1.trunc());
            st.wheel.0 -= dx;
            st.wheel.1 -= dy;
            (dx as i32, dy as i32)
        });
        if let Some((dx, dy)) = steps {
            if dx != 0 || dy != 0 {
                send(&Up::Mouse { k: "wheel", b: 0, x, y, m, dx, dy });
            }
        }
    });
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_passive(false);
    let _ = canvas.add_event_listener_with_callback_and_add_event_listener_options("wheel", wheel.as_ref().unchecked_ref(), &opts);
    wheel.forget();
}

fn listen_window() {
    let resize = Closure::<dyn FnMut()>::new(refit);
    let _ = window().add_event_listener_with_callback("resize", resize.as_ref().unchecked_ref());
    resize.forget();
    // (Back to the page: the keys go to Turbine again.)
    let focus = Closure::<dyn FnMut()>::new(|| {
        with(|st| {
            let _ = st.input.focus();
        });
    });
    let _ = window().add_event_listener_with_callback("focus", focus.as_ref().unchecked_ref());
    focus.forget();
}
