#include "ben_common.hpp"

int64_t ui__ui_canvas_new(int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_canvas_new", "/home/ben/src/benos/benlang/stdlib/ui.ben", 11);
  BEN_TRACE_LINE(12);
  return ui_canvas__canvas_new(w, h);
}

void ui__ui_canvas_resize(int64_t id, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_canvas_resize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 14);
  BEN_TRACE_LINE(15);
  ui_canvas__canvas_resize(id, w, h, static_cast<int64_t>(0LL));
}

void ui__ui_clip_push(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_clip_push", "/home/ben/src/benos/benlang/stdlib/ui.ben", 17);
  BEN_TRACE_LINE(18);
  ui_canvas__canvas_clip_push(id, x, y, w, h);
}

void ui__ui_clip_pop(int64_t id) {
  BEN_TRACE_FN("ui__ui_clip_pop", "/home/ben/src/benos/benlang/stdlib/ui.ben", 20);
  BEN_TRACE_LINE(21);
  ui_canvas__canvas_clip_pop(id);
}

void ui__ui_clip_reset(int64_t id) {
  BEN_TRACE_FN("ui__ui_clip_reset", "/home/ben/src/benos/benlang/stdlib/ui.ben", 23);
  BEN_TRACE_LINE(24);
  ui_canvas__canvas_clip_reset(id);
}

void ui__ui_clip_set(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_clip_set", "/home/ben/src/benos/benlang/stdlib/ui.ben", 26);
  BEN_TRACE_LINE(27);
  ui_canvas__canvas_clip_set(id, x, y, w, h);
}

void ui__ui_clip_clear(int64_t id) {
  BEN_TRACE_FN("ui__ui_clip_clear", "/home/ben/src/benos/benlang/stdlib/ui.ben", 29);
  BEN_TRACE_LINE(30);
  ui_canvas__canvas_clear_clip(id);
}

void ui__ui_fill_shadow(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t spread, int64_t max_a) {
  BEN_TRACE_FN("ui__ui_fill_shadow", "/home/ben/src/benos/benlang/stdlib/ui.ben", 32);
  BEN_TRACE_LINE(33);
  vulkan__batch_fill_shadow(id, x, y, w, h, rad, spread, max_a);
}

void ui__ui_fill_glass(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t r, int64_t g, int64_t b, int64_t a, bool dark) {
  BEN_TRACE_FN("ui__ui_fill_glass", "/home/ben/src/benos/benlang/stdlib/ui.ben", 35);
  BEN_TRACE_LINE(36);
  vulkan__batch_fill_glass(id, x, y, w, h, rad, r, g, b, a, dark);
}

void ui__ui_fill_rect(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_fill_rect", "/home/ben/src/benos/benlang/stdlib/ui.ben", 38);
  BEN_TRACE_LINE(39);
  vulkan__batch_fill_rect(id, x, y, w, h, rad, r, g, b, a);
}

void ui__ui_stroke_rect(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_stroke_rect", "/home/ben/src/benos/benlang/stdlib/ui.ben", 41);
  BEN_TRACE_LINE(42);
  vulkan__batch_stroke_rect(id, x, y, w, h, rad, r, g, b, a);
}

void ui__ui_stroke_rect_w(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t bw, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_stroke_rect_w", "/home/ben/src/benos/benlang/stdlib/ui.ben", 44);
  BEN_TRACE_LINE(45);
  vulkan__batch_stroke_rect_w(id, x, y, w, h, rad, bw, r, g, b, a);
}

void ui__ui_draw_line(int64_t id, int64_t x0, int64_t y0, int64_t x1, int64_t y1, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_draw_line", "/home/ben/src/benos/benlang/stdlib/ui.ben", 47);
  BEN_TRACE_LINE(48);
  vulkan__batch_draw_line(id, x0, y0, x1, y1, r, g, b, a);
}

void ui__ui_draw_image(int64_t id, const ben::String& path, int64_t x, int64_t y, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_draw_image", "/home/ben/src/benos/benlang/stdlib/ui.ben", 50);
  BEN_TRACE_LINE(51);
  vulkan__batch_draw_image(id, path, x, y, w, h);
}

bool ui__ui_draw_icon(int64_t id, const ben::String& name, int64_t x, int64_t y, int64_t sz, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_draw_icon", "/home/ben/src/benos/benlang/stdlib/ui.ben", 53);
  BEN_TRACE_LINE(54);
  return vulkan__batch_draw_icon(id, name, x, y, sz, r, g, b, a);
}

void ui__ui_draw_text(int64_t id, int64_t x, int64_t y, const ben::String& text, int64_t px, bool bold, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_draw_text", "/home/ben/src/benos/benlang/stdlib/ui.ben", 56);
  BEN_TRACE_LINE(57);
  vulkan__batch_draw_text(id, x, y, text, px, bold, r, g, b, a, false);
}

void ui__ui_draw_text_mono(int64_t id, int64_t x, int64_t y, const ben::String& text, int64_t px, bool bold, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__ui_draw_text_mono", "/home/ben/src/benos/benlang/stdlib/ui.ben", 59);
  BEN_TRACE_LINE(60);
  vulkan__batch_draw_text(id, x, y, text, px, bold, r, g, b, a, true);
}

int64_t ui__ui_measure_text(const ben::String& text, int64_t px) {
  BEN_TRACE_FN("ui__ui_measure_text", "/home/ben/src/benos/benlang/stdlib/ui.ben", 62);
  BEN_TRACE_LINE(63);
  return ui_canvas__measure_text_px(text, px, false, false);
}

int64_t ui__ui_measure_text_bold(const ben::String& text, int64_t px) {
  BEN_TRACE_FN("ui__ui_measure_text_bold", "/home/ben/src/benos/benlang/stdlib/ui.ben", 65);
  BEN_TRACE_LINE(66);
  return ui_canvas__measure_text_px(text, px, true, false);
}

int64_t ui__ui_measure_text_mono(const ben::String& text, int64_t px) {
  BEN_TRACE_FN("ui__ui_measure_text_mono", "/home/ben/src/benos/benlang/stdlib/ui.ben", 68);
  BEN_TRACE_LINE(69);
  return ui_canvas__measure_text_px(text, px, false, true);
}

int64_t ui__ui_measure_text_mono_bold(const ben::String& text, int64_t px) {
  BEN_TRACE_FN("ui__ui_measure_text_mono_bold", "/home/ben/src/benos/benlang/stdlib/ui.ben", 71);
  BEN_TRACE_LINE(72);
  return ui_canvas__measure_text_px(text, px, true, true);
}

int64_t ui__ui_measure_text_scaled(const ben::String& text, int64_t px, int64_t sc, bool bold, bool mono) {
  BEN_TRACE_FN("ui__ui_measure_text_scaled", "/home/ben/src/benos/benlang/stdlib/ui.ben", 74);
  BEN_TRACE_LINE(75);
  return ui_canvas__measure_text_px_scaled(text, px, sc, bold, mono);
}

int64_t ui__ui_kde_color_rgb(const ben::String& section, const ben::String& key, int64_t fallback_packed) {
  BEN_TRACE_FN("ui__ui_kde_color_rgb", "/home/ben/src/benos/benlang/stdlib/ui.ben", 77);
  BEN_TRACE_LINE(78);
  return ui_canvas__kde_color_rgb(section, key, fallback_packed);
}

ben::String ui__ui_gpu_name() {
  BEN_TRACE_FN("ui__ui_gpu_name", "/home/ben/src/benos/benlang/stdlib/ui.ben", 80);
  BEN_TRACE_LINE(81);
  return vulkan__gpu_device_name();
}

bool ui__ui_save_ppm(int64_t id, const ben::String& path) {
  BEN_TRACE_FN("ui__ui_save_ppm", "/home/ben/src/benos/benlang/stdlib/ui.ben", 83);
  BEN_TRACE_LINE(84);
  vulkan__batch_flush(id);
  BEN_TRACE_LINE(85);
  return ui_canvas__save_ppm(id, path);
}

bool ui__ui_present_window(int64_t id, const ben::String& title) {
  BEN_TRACE_FN("ui__ui_present_window", "/home/ben/src/benos/benlang/stdlib/ui.ben", 87);
  BEN_TRACE_LINE(88);
  auto shot = ui__ui_shot_path();
  BEN_TRACE_LINE(89);
  if ((!shot.empty())) {
    return ui__ui_save_ppm(id, shot);
  }
  BEN_TRACE_LINE(91);
  return true;
}

ben::String ui__ui_shot_path() {
  BEN_TRACE_FN("ui__ui_shot_path", "/home/ben/src/benos/benlang/stdlib/ui.ben", 93);
  BEN_TRACE_LINE(94);
  auto s1 = ben::or_else(ben::env_get(ben::String("BENUI_SCREENSHOT")), ben::String(""));
  BEN_TRACE_LINE(95);
  if ((!s1.empty())) {
    return s1;
  }
  BEN_TRACE_LINE(97);
  return ben::or_else(ben::env_get(ben::String("SHEAF_SCREENSHOT")), ben::String(""));
}

bool ui__ui_window_open(const ben::String& title) {
  BEN_TRACE_FN("ui__ui_window_open", "/home/ben/src/benos/benlang/stdlib/ui.ben", 99);
  BEN_TRACE_LINE(100);
  if ((!ui__ui_shot_path().empty())) {
    return true;
  }
  BEN_TRACE_LINE(102);
  return wayland__window_open(title);
}

bool ui__ui_window_open_app(const ben::String& title, const ben::String& app_id, bool frameless) {
  BEN_TRACE_FN("ui__ui_window_open_app", "/home/ben/src/benos/benlang/stdlib/ui.ben", 104);
  BEN_TRACE_LINE(105);
  if ((!ui__ui_shot_path().empty())) {
    return true;
  }
  BEN_TRACE_LINE(107);
  return wayland__window_open_app(title, app_id, frameless);
}

bool ui__ui_layer_window_open(const ben::String& title, int64_t width, int64_t height, int64_t layer, int64_t anchor, int64_t exclusive_zone) {
  BEN_TRACE_FN("ui__ui_layer_window_open", "/home/ben/src/benos/benlang/stdlib/ui.ben", 109);
  BEN_TRACE_LINE(110);
  if ((!ui__ui_shot_path().empty())) {
    return true;
  }
  BEN_TRACE_LINE(112);
  return wayland__layer_open(title, width, height, layer, anchor, exclusive_zone);
}

void ui__ui_window_minimize() {
  BEN_TRACE_FN("ui__ui_window_minimize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 114);
  BEN_TRACE_LINE(115);
  wayland__window_minimize();
}

void ui__ui_window_toggle_maximize() {
  BEN_TRACE_FN("ui__ui_window_toggle_maximize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 117);
  BEN_TRACE_LINE(118);
  wayland__window_toggle_maximize();
}

void ui__ui_window_start_move() {
  BEN_TRACE_FN("ui__ui_window_start_move", "/home/ben/src/benos/benlang/stdlib/ui.ben", 120);
  BEN_TRACE_LINE(121);
  wayland__window_start_move();
}

void ui__ui_window_attach_global_menu(const ben::String& service, const ben::String& path) {
  BEN_TRACE_FN("ui__ui_window_attach_global_menu", "/home/ben/src/benos/benlang/stdlib/ui.ben", 123);
  BEN_TRACE_LINE(124);
  if ((!ui__ui_shot_path().empty())) {
    return;
  }
  BEN_TRACE_LINE(126);
  wayland__window_attach_global_menu(service, path);
}

bool ui__ui_window_present(int64_t canvas_id) {
  BEN_TRACE_FN("ui__ui_window_present", "/home/ben/src/benos/benlang/stdlib/ui.ben", 128);
  BEN_TRACE_LINE(129);
  auto shot = ui__ui_shot_path();
  BEN_TRACE_LINE(130);
  if ((!shot.empty())) {
    return ui__ui_save_ppm(canvas_id, shot);
  }
  BEN_TRACE_LINE(132);
  auto pw = ui_canvas__canvas_pixel_w(canvas_id);
  BEN_TRACE_LINE(133);
  auto ph = ui_canvas__canvas_pixel_h(canvas_id);
  BEN_TRACE_LINE(134);
  auto sc = ui_canvas__canvas_scale(canvas_id);
  BEN_TRACE_LINE(135);
  if (wayland__has_dmabuf()) {
    auto dslot = vulkan__batch_flush_dmabuf(canvas_id);
    if ((dslot >= static_cast<int64_t>(0LL))) {
      if (wayland__present_dmabuf(dslot, pw, ph, sc, vulkan__dmabuf_fd0(), vulkan__dmabuf_fd1(), vulkan__dmabuf_stride())) {
        return true;
      }
    }
  }
  BEN_TRACE_LINE(140);
  auto bb = wayland__acquire_backbuffer(pw, ph);
  BEN_TRACE_LINE(141);
  if (((bb != static_cast<int64_t>(0LL)) && vulkan__batch_flush_to(canvas_id, bb))) {
    return wayland__commit_backbuffer(pw, ph, sc);
  }
  BEN_TRACE_LINE(143);
  vulkan__batch_flush(canvas_id);
  BEN_TRACE_LINE(144);
  auto px = ui_canvas__canvas_pixels_ptr(canvas_id);
  BEN_TRACE_LINE(145);
  if ((px == static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(147);
  return wayland__present_pixels(px, pw, ph, sc);
}

int64_t ui__ui_scroll_state() {
  BEN_TRACE_FN("ui__ui_scroll_state", "/home/ben/src/benos/benlang/stdlib/ui.ben", 152);
  BEN_TRACE_LINE(153);
  int64_t p = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(154);
  {
    p = ben::ffi_global_get(static_cast<int64_t>(7LL));
    if ((p == static_cast<int64_t>(0LL))) {
      p = ben::ffi_alloc(static_cast<int64_t>(48LL));
      ben::ffi_memset(p, static_cast<int64_t>(0LL), static_cast<int64_t>(48LL));
      ben::ffi_global_set(static_cast<int64_t>(7LL), p);
    }
  }
  BEN_TRACE_LINE(160);
  return p;
}

void ui__ui_set_scrollbar_dragging(bool v) {
  BEN_TRACE_FN("ui__ui_set_scrollbar_dragging", "/home/ben/src/benos/benlang/stdlib/ui.ben", 162);
  BEN_TRACE_LINE(163);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(164);
  int64_t iv = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(165);
  if (v) {
    iv = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(167);
  {
    ben::ffi_write_i64(ss, static_cast<int64_t>(40LL), iv);
  }
}

bool ui__ui_scrollbar_is_dragging() {
  BEN_TRACE_FN("ui__ui_scrollbar_is_dragging", "/home/ben/src/benos/benlang/stdlib/ui.ben", 170);
  BEN_TRACE_LINE(171);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(172);
  int64_t iv = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(173);
  {
    iv = ben::ffi_read_i64(ss, static_cast<int64_t>(40LL));
  }
  BEN_TRACE_LINE(175);
  return (iv != static_cast<int64_t>(0LL));
}

void ui__ui_caret_reset() {
  BEN_TRACE_FN("ui__ui_caret_reset", "/home/ben/src/benos/benlang/stdlib/ui.ben", 177);
  BEN_TRACE_LINE(178);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(179);
  auto now = ben::os_monotonic_ms(ben::Unit{});
  BEN_TRACE_LINE(180);
  {
    ben::ffi_write_i64(ss, static_cast<int64_t>(32LL), now);
  }
}

bool ui__ui_caret_visible() {
  BEN_TRACE_FN("ui__ui_caret_visible", "/home/ben/src/benos/benlang/stdlib/ui.ben", 183);
  BEN_TRACE_LINE(184);
  if ((!ui__ui_shot_path().empty())) {
    return true;
  }
  BEN_TRACE_LINE(186);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(187);
  auto now = ben::os_monotonic_ms(ben::Unit{});
  BEN_TRACE_LINE(188);
  int64_t reset_ms = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(189);
  {
    reset_ms = ben::ffi_read_i64(ss, static_cast<int64_t>(32LL));
  }
  BEN_TRACE_LINE(191);
  auto elapsed = (now - reset_ms);
  BEN_TRACE_LINE(192);
  if ((elapsed < static_cast<int64_t>(0LL))) {
    return true;
  }
  BEN_TRACE_LINE(194);
  return (((elapsed / static_cast<int64_t>(530LL)) % static_cast<int64_t>(2LL)) == static_cast<int64_t>(0LL));
}

void ui__ui_scroll_step_tick(int64_t ss, int64_t add_raw) {
  BEN_TRACE_FN("ui__ui_scroll_step_tick", "/home/ben/src/benos/benlang/stdlib/ui.ben", 196);
  BEN_TRACE_LINE(197);
  auto now = ben::os_monotonic_ms(ben::Unit{});
  BEN_TRACE_LINE(198);
  {
    auto vel = ben::ffi_read_i64(ss, static_cast<int64_t>(0LL));
    auto last_ms = ben::ffi_read_i64(ss, static_cast<int64_t>(16LL));
    auto frac = ben::ffi_read_i64(ss, static_cast<int64_t>(24LL));
    auto dt = (((last_ms > static_cast<int64_t>(0LL)) && (vel != static_cast<int64_t>(0LL))) ? ((now - last_ms)) : (static_cast<int64_t>(6LL)));
    if ((dt < static_cast<int64_t>(1LL))) {
      dt = static_cast<int64_t>(1LL);
    }
    if ((dt > static_cast<int64_t>(32LL))) {
      dt = static_cast<int64_t>(6LL);
    }
    if ((add_raw != static_cast<int64_t>(0LL))) {
      if ((((vel > static_cast<int64_t>(0LL)) && (add_raw < static_cast<int64_t>(0LL))) || ((vel < static_cast<int64_t>(0LL)) && (add_raw > static_cast<int64_t>(0LL))))) {
        vel = static_cast<int64_t>(0LL);
        frac = static_cast<int64_t>(0LL);
      }
      vel = (vel + (add_raw * static_cast<int64_t>(36LL)));
      if ((vel > static_cast<int64_t>(8000LL))) {
        vel = static_cast<int64_t>(8000LL);
      }
      if ((vel < (-static_cast<int64_t>(8000LL)))) {
        vel = (-static_cast<int64_t>(8000LL));
      }
      if ((dt < static_cast<int64_t>(4LL))) {
        dt = static_cast<int64_t>(4LL);
      }
    }
    auto total_mpx = (frac + (vel * dt));
    auto step = (total_mpx / static_cast<int64_t>(1000LL));
    frac = (total_mpx - (step * static_cast<int64_t>(1000LL)));
    if ((((step == static_cast<int64_t>(0LL)) && (vel != static_cast<int64_t>(0LL))) && (add_raw != static_cast<int64_t>(0LL)))) {
      if ((vel > static_cast<int64_t>(0LL))) {
        step = static_cast<int64_t>(1LL);
      } else {
        step = (-static_cast<int64_t>(1LL));
      }
    }
    auto d_rem = dt;
    while ((d_rem > static_cast<int64_t>(0LL))) {
      vel = ((vel * static_cast<int64_t>(995LL)) / static_cast<int64_t>(1000LL));
      d_rem -= static_cast<int64_t>(1LL);
    }
    if (((vel > (-static_cast<int64_t>(20LL))) && (vel < static_cast<int64_t>(20LL)))) {
      vel = static_cast<int64_t>(0LL);
      frac = static_cast<int64_t>(0LL);
    }
    ben::ffi_write_i64(ss, static_cast<int64_t>(0LL), vel);
    ben::ffi_write_i64(ss, static_cast<int64_t>(8LL), step);
    ben::ffi_write_i64(ss, static_cast<int64_t>(16LL), now);
    ben::ffi_write_i64(ss, static_cast<int64_t>(24LL), frac);
  }
}

int64_t ui__ui_window_wait_event() {
  BEN_TRACE_FN("ui__ui_window_wait_event", "/home/ben/src/benos/benlang/stdlib/ui.ben", 242);
  BEN_TRACE_LINE(243);
  if ((!ui__ui_shot_path().empty())) {
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(245);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(246);
  int64_t vel = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(247);
  int64_t last_ms = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(248);
  {
    vel = ben::ffi_read_i64(ss, static_cast<int64_t>(0LL));
    last_ms = ben::ffi_read_i64(ss, static_cast<int64_t>(16LL));
  }
  BEN_TRACE_LINE(251);
  if ((vel != static_cast<int64_t>(0LL))) {
    int64_t wait_ms = static_cast<int64_t>(12LL);
    if ((!wayland__frame_pending())) {
      auto now = ben::os_monotonic_ms(ben::Unit{});
      wait_ms = (static_cast<int64_t>(3LL) - (now - last_ms));
      if ((wait_ms < static_cast<int64_t>(0LL))) {
        wait_ms = static_cast<int64_t>(0LL);
      }
      if ((wait_ms > static_cast<int64_t>(3LL))) {
        wait_ms = static_cast<int64_t>(3LL);
      }
    }
    auto ev = wayland__window_wait_event_timeout(wait_ms);
    if (((ev == static_cast<int64_t>(8LL)) || (ev == static_cast<int64_t>(0LL)))) {
      ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
      return static_cast<int64_t>(3LL);
    }
    if ((ev == static_cast<int64_t>(5LL))) {
      if ((!wayland__frame_pending())) {
        ui__ui_scroll_step_tick(ss, static_cast<int64_t>(0LL));
        return static_cast<int64_t>(3LL);
      }
      return static_cast<int64_t>(5LL);
    }
    if ((ev == static_cast<int64_t>(3LL))) {
      ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
      return static_cast<int64_t>(3LL);
    }
    if (((((ev == static_cast<int64_t>(1LL)) || (ev == static_cast<int64_t>(2LL))) || (ev == static_cast<int64_t>(4LL))) || (ev == static_cast<int64_t>(6LL)))) {
      {
        ben::ffi_write_i64(ss, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
        ben::ffi_write_i64(ss, static_cast<int64_t>(8LL), static_cast<int64_t>(0LL));
        ben::ffi_write_i64(ss, static_cast<int64_t>(24LL), static_cast<int64_t>(0LL));
      }
    }
    return ev;
  }
  BEN_TRACE_LINE(280);
  if ((last_ms > static_cast<int64_t>(0LL))) {
    auto now_idle = ben::os_monotonic_ms(ben::Unit{});
    auto age = (now_idle - last_ms);
    if ((age < static_cast<int64_t>(1300LL))) {
      int64_t wait_fade = static_cast<int64_t>(12LL);
      if ((age < static_cast<int64_t>(850LL))) {
        wait_fade = (static_cast<int64_t>(850LL) - age);
      }
      auto ev_f = wayland__window_wait_event_timeout(wait_fade);
      if (((ev_f == static_cast<int64_t>(0LL)) || (ev_f == static_cast<int64_t>(8LL)))) {
        {
          ben::ffi_write_i64(ss, static_cast<int64_t>(8LL), static_cast<int64_t>(0LL));
        }
        if (((ben::os_monotonic_ms(ben::Unit{}) - last_ms) >= static_cast<int64_t>(1300LL))) {
          {
            ben::ffi_write_i64(ss, static_cast<int64_t>(16LL), static_cast<int64_t>(0LL));
          }
        }
        return static_cast<int64_t>(3LL);
      }
      if ((ev_f == static_cast<int64_t>(3LL))) {
        ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
        return static_cast<int64_t>(3LL);
      }
      return ev_f;
    } else {
      {
        ben::ffi_write_i64(ss, static_cast<int64_t>(16LL), static_cast<int64_t>(0LL));
      }
    }
  }
  BEN_TRACE_LINE(303);
  auto sched_ms = ui_anim__next_repaint_timeout_ms();
  BEN_TRACE_LINE(304);
  if ((sched_ms == static_cast<int64_t>(0LL))) {
    int64_t wait_anim = static_cast<int64_t>(12LL);
    if ((!wayland__frame_pending())) {
      wait_anim = static_cast<int64_t>(2LL);
    }
    auto ev_a = wayland__window_wait_event_timeout(wait_anim);
    if ((ev_a == static_cast<int64_t>(3LL))) {
      ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
      return static_cast<int64_t>(3LL);
    }
    if ((ev_a == static_cast<int64_t>(8LL))) {
      return static_cast<int64_t>(0LL);
    }
    return ev_a;
  }
  BEN_TRACE_LINE(315);
  if ((sched_ms > static_cast<int64_t>(0LL))) {
    auto ev_t = wayland__window_wait_event_timeout(sched_ms);
    if ((ev_t == static_cast<int64_t>(3LL))) {
      ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
      return static_cast<int64_t>(3LL);
    }
    if ((ev_t == static_cast<int64_t>(8LL))) {
      return static_cast<int64_t>(0LL);
    }
    return ev_t;
  }
  BEN_TRACE_LINE(323);
  auto ev = wayland__window_wait_event();
  BEN_TRACE_LINE(324);
  if ((ev == static_cast<int64_t>(3LL))) {
    ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
    return static_cast<int64_t>(3LL);
  }
  BEN_TRACE_LINE(327);
  if ((ev == static_cast<int64_t>(8LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(329);
  return ev;
}

int64_t ui__ui_window_wait_event_timeout(int64_t timeout_ms) {
  BEN_TRACE_FN("ui__ui_window_wait_event_timeout", "/home/ben/src/benos/benlang/stdlib/ui.ben", 331);
  BEN_TRACE_LINE(332);
  if ((!ui__ui_shot_path().empty())) {
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(334);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(335);
  int64_t vel = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(336);
  int64_t last_ms = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(337);
  {
    vel = ben::ffi_read_i64(ss, static_cast<int64_t>(0LL));
    last_ms = ben::ffi_read_i64(ss, static_cast<int64_t>(16LL));
  }
  BEN_TRACE_LINE(340);
  auto tms = timeout_ms;
  BEN_TRACE_LINE(341);
  if ((vel != static_cast<int64_t>(0LL))) {
    auto now = ben::os_monotonic_ms(ben::Unit{});
    int64_t wait_ms = (static_cast<int64_t>(4LL) - (now - last_ms));
    if ((wait_ms < static_cast<int64_t>(0LL))) {
      wait_ms = static_cast<int64_t>(0LL);
    }
    if (((tms < static_cast<int64_t>(0LL)) || (tms > wait_ms))) {
      tms = wait_ms;
    }
  }
  BEN_TRACE_LINE(348);
  auto ev = wayland__window_wait_event_timeout(tms);
  BEN_TRACE_LINE(349);
  if ((((ev == static_cast<int64_t>(0LL)) || (ev == static_cast<int64_t>(5LL))) && (vel != static_cast<int64_t>(0LL)))) {
    ui__ui_scroll_step_tick(ss, static_cast<int64_t>(0LL));
    return static_cast<int64_t>(3LL);
  }
  BEN_TRACE_LINE(352);
  if ((ev == static_cast<int64_t>(3LL))) {
    ui__ui_scroll_step_tick(ss, wayland__scroll_dy());
    return static_cast<int64_t>(3LL);
  }
  BEN_TRACE_LINE(355);
  if (((((ev == static_cast<int64_t>(1LL)) || (ev == static_cast<int64_t>(2LL))) || (ev == static_cast<int64_t>(4LL))) || (ev == static_cast<int64_t>(6LL)))) {
    {
      ben::ffi_write_i64(ss, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
      ben::ffi_write_i64(ss, static_cast<int64_t>(8LL), static_cast<int64_t>(0LL));
      ben::ffi_write_i64(ss, static_cast<int64_t>(24LL), static_cast<int64_t>(0LL));
    }
  }
  BEN_TRACE_LINE(360);
  return ev;
}

int64_t ui__ui_mouse_x() {
  BEN_TRACE_FN("ui__ui_mouse_x", "/home/ben/src/benos/benlang/stdlib/ui.ben", 362);
  BEN_TRACE_LINE(363);
  return wayland__mouse_x();
}

int64_t ui__ui_mouse_y() {
  BEN_TRACE_FN("ui__ui_mouse_y", "/home/ben/src/benos/benlang/stdlib/ui.ben", 365);
  BEN_TRACE_LINE(366);
  return wayland__mouse_y();
}

bool ui__ui_mouse_down() {
  BEN_TRACE_FN("ui__ui_mouse_down", "/home/ben/src/benos/benlang/stdlib/ui.ben", 368);
  BEN_TRACE_LINE(369);
  return wayland__mouse_down();
}

int64_t ui__ui_window_width() {
  BEN_TRACE_FN("ui__ui_window_width", "/home/ben/src/benos/benlang/stdlib/ui.ben", 371);
  BEN_TRACE_LINE(372);
  return wayland__window_width();
}

int64_t ui__ui_window_height() {
  BEN_TRACE_FN("ui__ui_window_height", "/home/ben/src/benos/benlang/stdlib/ui.ben", 374);
  BEN_TRACE_LINE(375);
  return wayland__window_height();
}

int64_t ui__ui_window_scale() {
  BEN_TRACE_FN("ui__ui_window_scale", "/home/ben/src/benos/benlang/stdlib/ui.ben", 377);
  BEN_TRACE_LINE(378);
  return wayland__window_scale();
}

int64_t ui__ui_scroll_dy() {
  BEN_TRACE_FN("ui__ui_scroll_dy", "/home/ben/src/benos/benlang/stdlib/ui.ben", 380);
  BEN_TRACE_LINE(381);
  auto ss = ui__ui_scroll_state();
  BEN_TRACE_LINE(382);
  int64_t step = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(383);
  {
    step = ben::ffi_read_i64(ss, static_cast<int64_t>(8LL));
  }
  BEN_TRACE_LINE(385);
  return step;
}

int64_t ui__ui_key_code() {
  BEN_TRACE_FN("ui__ui_key_code", "/home/ben/src/benos/benlang/stdlib/ui.ben", 387);
  BEN_TRACE_LINE(388);
  return wayland__key_code();
}

ben::String ui__ui_key_char() {
  BEN_TRACE_FN("ui__ui_key_char", "/home/ben/src/benos/benlang/stdlib/ui.ben", 390);
  BEN_TRACE_LINE(391);
  return wayland__key_char();
}

void ui__ui_wake_ui() {
  BEN_TRACE_FN("ui__ui_wake_ui", "/home/ben/src/benos/benlang/stdlib/ui.ben", 393);
  BEN_TRACE_LINE(394);
  wayland__wake_ui();
}

Color ui__color_from_packed(int64_t p) {
  BEN_TRACE_FN("ui__color_from_packed", "/home/ben/src/benos/benlang/stdlib/ui.ben", 419);
  BEN_TRACE_LINE(420);
  auto r = ((p / static_cast<int64_t>(65536LL)) % static_cast<int64_t>(256LL));
  BEN_TRACE_LINE(421);
  auto g = ((p / static_cast<int64_t>(256LL)) % static_cast<int64_t>(256LL));
  BEN_TRACE_LINE(422);
  auto b = (p % static_cast<int64_t>(256LL));
  BEN_TRACE_LINE(423);
  return Color{ben::move(r), ben::move(g), ben::move(b), static_cast<int64_t>(255LL)};
}

Theme ui__breeze_theme() {
  BEN_TRACE_FN("ui__breeze_theme", "/home/ben/src/benos/benlang/stdlib/ui.ben", 426);
  BEN_TRACE_LINE(427);
  auto bg = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Window"), ben::String("BackgroundNormal"), static_cast<int64_t>(2303529LL)));
  BEN_TRACE_LINE(428);
  auto surface = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:View"), ben::String("BackgroundNormal"), static_cast<int64_t>(1777184LL)));
  BEN_TRACE_LINE(429);
  auto panel = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Button"), ben::String("BackgroundNormal"), static_cast<int64_t>(3225147LL)));
  BEN_TRACE_LINE(430);
  auto accent = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Selection"), ben::String("BackgroundNormal"), static_cast<int64_t>(4042473LL)));
  BEN_TRACE_LINE(431);
  auto text = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Window"), ben::String("ForegroundNormal"), static_cast<int64_t>(15724785LL)));
  BEN_TRACE_LINE(432);
  auto muted = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Window"), ben::String("ForegroundInactive"), static_cast<int64_t>(10594737LL)));
  BEN_TRACE_LINE(433);
  auto border = ui__color_from_packed(ui__ui_kde_color_rgb(ben::String("Colors:Header"), ben::String("BackgroundNormal"), static_cast<int64_t>(5067351LL)));
  BEN_TRACE_LINE(434);
  return Theme{ben::String("breeze"), ben::move(bg), ben::move(surface), ben::move(panel), ben::move(accent), ben::move(text), ben::move(muted), ben::move(border), static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(36LL), static_cast<int64_t>(26LL), static_cast<int64_t>(6LL)};
}

Theme ui__hearth_dark() {
  BEN_TRACE_FN("ui__hearth_dark", "/home/ben/src/benos/benlang/stdlib/ui.ben", 449);
  BEN_TRACE_LINE(450);
  return Theme{ben::String("hearth-dark"), Color{static_cast<int64_t>(32LL), static_cast<int64_t>(35LL), static_cast<int64_t>(38LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(41LL), static_cast<int64_t>(44LL), static_cast<int64_t>(48LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(49LL), static_cast<int64_t>(54LL), static_cast<int64_t>(59LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(252LL), static_cast<int64_t>(252LL), static_cast<int64_t>(252LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(161LL), static_cast<int64_t>(169LL), static_cast<int64_t>(177LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(63LL), static_cast<int64_t>(68LL), static_cast<int64_t>(74LL), static_cast<int64_t>(255LL)}, static_cast<int64_t>(6LL), static_cast<int64_t>(14LL), static_cast<int64_t>(44LL), static_cast<int64_t>(27LL), static_cast<int64_t>(6LL)};
}

Theme ui__hearth_light() {
  BEN_TRACE_FN("ui__hearth_light", "/home/ben/src/benos/benlang/stdlib/ui.ben", 452);
  BEN_TRACE_LINE(453);
  return Theme{ben::String("hearth-light"), Color{static_cast<int64_t>(239LL), static_cast<int64_t>(240LL), static_cast<int64_t>(241LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(252LL), static_cast<int64_t>(252LL), static_cast<int64_t>(252LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(122LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(35LL), static_cast<int64_t>(38LL), static_cast<int64_t>(41LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(110LL), static_cast<int64_t>(120LL), static_cast<int64_t>(130LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(201LL), static_cast<int64_t>(206LL), static_cast<int64_t>(211LL), static_cast<int64_t>(255LL)}, static_cast<int64_t>(6LL), static_cast<int64_t>(14LL), static_cast<int64_t>(44LL), static_cast<int64_t>(27LL), static_cast<int64_t>(6LL)};
}

SignalI64 ui__signal_i64(int64_t init) {
  BEN_TRACE_FN("ui__signal_i64", "/home/ben/src/benos/benlang/stdlib/ui.ben", 460);
  BEN_TRACE_LINE(461);
  return SignalI64{init, static_cast<int64_t>(1LL)};
}

void ui__signal_set_i64(SignalI64& s, int64_t v) {
  BEN_TRACE_FN("ui__signal_set_i64", "/home/ben/src/benos/benlang/stdlib/ui.ben", 463);
  BEN_TRACE_LINE(464);
  if ((s.value != v)) {
    s.value = v;
    s.version = (s.version + static_cast<int64_t>(1LL));
  }
}

SignalStr ui__signal_str(const ben::String& init) {
  BEN_TRACE_FN("ui__signal_str", "/home/ben/src/benos/benlang/stdlib/ui.ben", 472);
  BEN_TRACE_LINE(473);
  return SignalStr{init, static_cast<int64_t>(1LL)};
}

void ui__signal_set_str(SignalStr& s, const ben::String& v) {
  BEN_TRACE_FN("ui__signal_set_str", "/home/ben/src/benos/benlang/stdlib/ui.ben", 475);
  BEN_TRACE_LINE(476);
  if ((s.value != v)) {
    s.value = v;
    s.version = (s.version + static_cast<int64_t>(1LL));
  }
}

SurfaceSpec ui__window_surface(const ben::String& title, int64_t width, int64_t height) {
  BEN_TRACE_FN("ui__window_surface", "/home/ben/src/benos/benlang/stdlib/ui.ben", 497);
  BEN_TRACE_LINE(498);
  return SurfaceSpec{ben::String("xdg-window"), title, width, height, ben::String("none"), ben::String("none"), static_cast<int64_t>(0LL)};
}

SurfaceSpec ui__layer_surface(const ben::String& name, int64_t width, int64_t height, const ben::String& layer, const ben::String& anchor, int64_t exclusive_zone) {
  BEN_TRACE_FN("ui__layer_surface", "/home/ben/src/benos/benlang/stdlib/ui.ben", 500);
  BEN_TRACE_LINE(501);
  return SurfaceSpec{ben::String("layer-shell"), name, width, height, layer, anchor, exclusive_zone};
}

Color ui__color_none() {
  BEN_TRACE_FN("ui__color_none", "/home/ben/src/benos/benlang/stdlib/ui.ben", 549);
  BEN_TRACE_LINE(550);
  return Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
}

Color ui__color_rgb(int64_t r, int64_t g, int64_t b) {
  BEN_TRACE_FN("ui__color_rgb", "/home/ben/src/benos/benlang/stdlib/ui.ben", 552);
  BEN_TRACE_LINE(553);
  return Color{r, g, b, static_cast<int64_t>(255LL)};
}

UiTree ui__ui_tree_new(const Theme& theme) {
  BEN_TRACE_FN("ui__ui_tree_new", "/home/ben/src/benos/benlang/stdlib/ui.ben", 555);
  BEN_TRACE_LINE(556);
  ben::Array<UiNode> ns;
  BEN_TRACE_LINE(557);
  return UiTree{ben::move(ns), theme, {}};
}

int64_t ui__ui_add_node(UiTree& tree, const ben::String& kind, const ben::String& text, int64_t fixed_w, int64_t fixed_h, int64_t flex, int64_t padding, int64_t spacing, int64_t radius) {
  BEN_TRACE_FN("ui__ui_add_node", "/home/ben/src/benos/benlang/stdlib/ui.ben", 559);
  BEN_TRACE_LINE(560);
  auto id = static_cast<int64_t>((tree.nodes).size());
  BEN_TRACE_LINE(561);
  ben::Array<int64_t> ch;
  BEN_TRACE_LINE(562);
  auto node = UiNode{id, kind, text, fixed_w, fixed_h, flex, padding, spacing, radius, ui__color_none(), tree.theme.text, ui__color_none(), static_cast<int64_t>(13LL), false, false, false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), ben::String(""), {}, {}, {}, {}, Rect{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::move(ch)};
  BEN_TRACE_LINE(563);
  tree.nodes.push_back(ben::move(node));
  BEN_TRACE_LINE(564);
  return id;
}

void ui__ui_set_bg(UiTree& tree, int64_t id, const Color& c) {
  BEN_TRACE_FN("ui__ui_set_bg", "/home/ben/src/benos/benlang/stdlib/ui.ben", 566);
  BEN_TRACE_LINE(567);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(568);
  n.bg = c;
  BEN_TRACE_LINE(569);
  tree.nodes.set(id, n);
}

void ui__ui_set_fg(UiTree& tree, int64_t id, const Color& c) {
  BEN_TRACE_FN("ui__ui_set_fg", "/home/ben/src/benos/benlang/stdlib/ui.ben", 571);
  BEN_TRACE_LINE(572);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(573);
  n.fg = c;
  BEN_TRACE_LINE(574);
  tree.nodes.set(id, n);
}

void ui__ui_set_border(UiTree& tree, int64_t id, const Color& c) {
  BEN_TRACE_FN("ui__ui_set_border", "/home/ben/src/benos/benlang/stdlib/ui.ben", 576);
  BEN_TRACE_LINE(577);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(578);
  n.border = c;
  BEN_TRACE_LINE(579);
  tree.nodes.set(id, n);
}

void ui__ui_set_radius(UiTree& tree, int64_t id, int64_t r) {
  BEN_TRACE_FN("ui__ui_set_radius", "/home/ben/src/benos/benlang/stdlib/ui.ben", 581);
  BEN_TRACE_LINE(582);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(583);
  n.radius = r;
  BEN_TRACE_LINE(584);
  tree.nodes.set(id, n);
}

void ui__ui_set_font(UiTree& tree, int64_t id, int64_t px, bool bold) {
  BEN_TRACE_FN("ui__ui_set_font", "/home/ben/src/benos/benlang/stdlib/ui.ben", 586);
  BEN_TRACE_LINE(587);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(588);
  n.font_size = px;
  BEN_TRACE_LINE(589);
  n.bold = bold;
  BEN_TRACE_LINE(590);
  tree.nodes.set(id, n);
}

void ui__ui_set_align(UiTree& tree, int64_t id, int64_t align) {
  BEN_TRACE_FN("ui__ui_set_align", "/home/ben/src/benos/benlang/stdlib/ui.ben", 592);
  BEN_TRACE_LINE(593);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(594);
  n.align = align;
  BEN_TRACE_LINE(595);
  tree.nodes.set(id, n);
}

void ui__ui_set_action(UiTree& tree, int64_t id, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_set_action", "/home/ben/src/benos/benlang/stdlib/ui.ben", 597);
  BEN_TRACE_LINE(598);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(599);
  n.action = action;
  BEN_TRACE_LINE(600);
  tree.nodes.set(id, n);
}

void ui__ui_set_checked(UiTree& tree, int64_t id, bool checked) {
  BEN_TRACE_FN("ui__ui_set_checked", "/home/ben/src/benos/benlang/stdlib/ui.ben", 602);
  BEN_TRACE_LINE(603);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(604);
  n.checked = checked;
  BEN_TRACE_LINE(605);
  tree.nodes.set(id, n);
}

void ui__ui_set_value(UiTree& tree, int64_t id, int64_t val) {
  BEN_TRACE_FN("ui__ui_set_value", "/home/ben/src/benos/benlang/stdlib/ui.ben", 607);
  BEN_TRACE_LINE(608);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(609);
  n.value = val;
  BEN_TRACE_LINE(610);
  tree.nodes.set(id, n);
}

void ui__ui_append(UiTree& tree, int64_t parent, int64_t child) {
  BEN_TRACE_FN("ui__ui_append", "/home/ben/src/benos/benlang/stdlib/ui.ben", 612);
  BEN_TRACE_LINE(613);
  auto p = tree.nodes[parent];
  BEN_TRACE_LINE(614);
  p.children.push_back(child);
  BEN_TRACE_LINE(615);
  tree.nodes.set(parent, p);
}

int64_t ui__ui_row(UiTree& tree, int64_t spacing, int64_t padding, int64_t fixed_h, int64_t flex) {
  BEN_TRACE_FN("ui__ui_row", "/home/ben/src/benos/benlang/stdlib/ui.ben", 618);
  BEN_TRACE_LINE(619);
  return ui__ui_add_node(tree, ben::String("row"), ben::String(""), static_cast<int64_t>(0LL), fixed_h, flex, padding, spacing, static_cast<int64_t>(0LL));
}

int64_t ui__ui_column(UiTree& tree, int64_t spacing, int64_t padding, int64_t fixed_w, int64_t flex) {
  BEN_TRACE_FN("ui__ui_column", "/home/ben/src/benos/benlang/stdlib/ui.ben", 621);
  BEN_TRACE_LINE(622);
  return ui__ui_add_node(tree, ben::String("column"), ben::String(""), fixed_w, static_cast<int64_t>(0LL), flex, padding, spacing, static_cast<int64_t>(0LL));
}

int64_t ui__ui_center(UiTree& tree, int64_t flex) {
  BEN_TRACE_FN("ui__ui_center", "/home/ben/src/benos/benlang/stdlib/ui.ben", 624);
  BEN_TRACE_LINE(625);
  return ui__ui_add_node(tree, ben::String("center"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), flex, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
}

int64_t ui__ui_card(UiTree& tree, int64_t padding, int64_t spacing, int64_t fixed_h, int64_t flex, int64_t radius) {
  BEN_TRACE_FN("ui__ui_card", "/home/ben/src/benos/benlang/stdlib/ui.ben", 627);
  BEN_TRACE_LINE(628);
  auto id = ui__ui_add_node(tree, ben::String("column"), ben::String(""), static_cast<int64_t>(0LL), fixed_h, flex, padding, spacing, radius);
  BEN_TRACE_LINE(629);
  ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(38LL), static_cast<int64_t>(38LL), static_cast<int64_t>(40LL)));
  BEN_TRACE_LINE(630);
  ui__ui_set_border(tree, id, ui__color_rgb(static_cast<int64_t>(58LL), static_cast<int64_t>(58LL), static_cast<int64_t>(62LL)));
  BEN_TRACE_LINE(631);
  return id;
}

int64_t ui__ui_label(UiTree& tree, const ben::String& text, int64_t fixed_w, int64_t fixed_h, int64_t flex) {
  BEN_TRACE_FN("ui__ui_label", "/home/ben/src/benos/benlang/stdlib/ui.ben", 633);
  BEN_TRACE_LINE(634);
  return ui__ui_add_node(tree, ben::String("label"), text, fixed_w, fixed_h, flex, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
}

int64_t ui__ui_button(UiTree& tree, const ben::String& label, int64_t fixed_w, int64_t fixed_h) {
  BEN_TRACE_FN("ui__ui_button", "/home/ben/src/benos/benlang/stdlib/ui.ben", 636);
  BEN_TRACE_LINE(637);
  auto id = ui__ui_add_node(tree, ben::String("button"), label, fixed_w, fixed_h, static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), tree.theme.radius);
  BEN_TRACE_LINE(638);
  ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(56LL), static_cast<int64_t>(56LL), static_cast<int64_t>(60LL)));
  BEN_TRACE_LINE(639);
  ui__ui_set_align(tree, id, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(640);
  return id;
}

int64_t ui__ui_pill_button(UiTree& tree, const ben::String& label, int64_t fixed_w, int64_t fixed_h, bool primary, bool enabled, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_pill_button", "/home/ben/src/benos/benlang/stdlib/ui.ben", 642);
  BEN_TRACE_LINE(643);
  auto id = ui__ui_add_node(tree, ben::String("button"), label, fixed_w, fixed_h, static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), static_cast<int64_t>(0LL), (fixed_h / static_cast<int64_t>(2LL)));
  BEN_TRACE_LINE(644);
  if ((primary && enabled)) {
    ui__ui_set_bg(tree, id, tree.theme.accent);
    ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)));
    ui__ui_set_font(tree, id, static_cast<int64_t>(13LL), true);
  } else {
    if ((primary && (!enabled))) {
      ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(23LL), static_cast<int64_t>(77LL), static_cast<int64_t>(128LL)));
      ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(120LL), static_cast<int64_t>(155LL), static_cast<int64_t>(190LL)));
      ui__ui_set_font(tree, id, static_cast<int64_t>(13LL), true);
    } else {
      if (enabled) {
        ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(56LL), static_cast<int64_t>(56LL), static_cast<int64_t>(60LL)));
        ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL)));
        ui__ui_set_font(tree, id, static_cast<int64_t>(13LL), true);
      } else {
        ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(37LL), static_cast<int64_t>(37LL), static_cast<int64_t>(39LL)));
        ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(115LL), static_cast<int64_t>(115LL), static_cast<int64_t>(120LL)));
        ui__ui_set_font(tree, id, static_cast<int64_t>(13LL), false);
      }
    }
  }
  BEN_TRACE_LINE(660);
  ui__ui_set_align(tree, id, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(661);
  auto btn = tree.nodes[id];
  BEN_TRACE_LINE(662);
  btn.enabled = enabled;
  BEN_TRACE_LINE(663);
  tree.nodes.set(id, btn);
  BEN_TRACE_LINE(664);
  if (enabled) {
    ui__ui_set_action(tree, id, action);
  }
  BEN_TRACE_LINE(666);
  return id;
}

int64_t ui__ui_checkbox(UiTree& tree, const ben::String& label, bool checked, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_checkbox", "/home/ben/src/benos/benlang/stdlib/ui.ben", 668);
  BEN_TRACE_LINE(669);
  auto id = ui__ui_add_node(tree, ben::String("checkbox"), label, static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(670);
  ui__ui_set_checked(tree, id, checked);
  BEN_TRACE_LINE(671);
  ui__ui_set_action(tree, id, action);
  BEN_TRACE_LINE(672);
  ui__ui_set_font(tree, id, static_cast<int64_t>(14LL), false);
  BEN_TRACE_LINE(673);
  return id;
}

int64_t ui__ui_switch(UiTree& tree, const ben::String& label, bool checked, int64_t fixed_w, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_switch", "/home/ben/src/benos/benlang/stdlib/ui.ben", 675);
  BEN_TRACE_LINE(676);
  auto id = ui__ui_add_node(tree, ben::String("switch"), label, fixed_w, static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL));
  BEN_TRACE_LINE(677);
  ui__ui_set_checked(tree, id, checked);
  BEN_TRACE_LINE(678);
  ui__ui_set_action(tree, id, action);
  BEN_TRACE_LINE(679);
  ui__ui_set_font(tree, id, static_cast<int64_t>(13LL), false);
  BEN_TRACE_LINE(680);
  return id;
}

int64_t ui__ui_progress(UiTree& tree, int64_t pct, int64_t fixed_h) {
  BEN_TRACE_FN("ui__ui_progress", "/home/ben/src/benos/benlang/stdlib/ui.ben", 682);
  BEN_TRACE_LINE(683);
  auto id = ui__ui_add_node(tree, ben::String("progress"), ben::String(""), static_cast<int64_t>(0LL), fixed_h, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), (fixed_h / static_cast<int64_t>(2LL)));
  BEN_TRACE_LINE(684);
  ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(62LL), static_cast<int64_t>(62LL), static_cast<int64_t>(66LL)));
  BEN_TRACE_LINE(685);
  ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(48LL), static_cast<int64_t>(209LL), static_cast<int64_t>(88LL)));
  BEN_TRACE_LINE(686);
  ui__ui_set_value(tree, id, pct);
  BEN_TRACE_LINE(687);
  return id;
}

int64_t ui__ui_divider(UiTree& tree, bool vertical) {
  BEN_TRACE_FN("ui__ui_divider", "/home/ben/src/benos/benlang/stdlib/ui.ben", 689);
  BEN_TRACE_LINE(690);
  int64_t id = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(691);
  if (vertical) {
    id = ui__ui_add_node(tree, ben::String("divider"), ben::String(""), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  } else {
    id = ui__ui_add_node(tree, ben::String("divider"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  }
  BEN_TRACE_LINE(695);
  ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(60LL), static_cast<int64_t>(60LL), static_cast<int64_t>(64LL)));
  BEN_TRACE_LINE(696);
  return id;
}

int64_t ui__ui_chrome_buttons(UiTree& tree) {
  BEN_TRACE_FN("ui__ui_chrome_buttons", "/home/ben/src/benos/benlang/stdlib/ui.ben", 698);
  BEN_TRACE_LINE(699);
  auto id = ui__ui_add_node(tree, ben::String("chrome"), ben::String(""), static_cast<int64_t>(76LL), static_cast<int64_t>(32LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(700);
  ui__ui_set_action(tree, id, ben::String("window:close"));
  BEN_TRACE_LINE(701);
  return id;
}

int64_t ui__ui_spacer(UiTree& tree, int64_t flex) {
  BEN_TRACE_FN("ui__ui_spacer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 703);
  BEN_TRACE_LINE(704);
  return ui__ui_add_node(tree, ben::String("spacer"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), flex, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
}

int64_t ui__ui_scroll(UiTree& tree, int64_t scroll_y, int64_t padding, int64_t spacing, int64_t flex) {
  BEN_TRACE_FN("ui__ui_scroll", "/home/ben/src/benos/benlang/stdlib/ui.ben", 707);
  BEN_TRACE_LINE(708);
  auto id = ui__ui_add_node(tree, ben::String("scroll"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), flex, padding, spacing, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(709);
  ui__ui_set_value(tree, id, scroll_y);
  BEN_TRACE_LINE(710);
  return id;
}

int64_t ui__ui_flow(UiTree& tree, int64_t spacing, int64_t padding) {
  BEN_TRACE_FN("ui__ui_flow", "/home/ben/src/benos/benlang/stdlib/ui.ben", 713);
  BEN_TRACE_LINE(714);
  return ui__ui_add_node(tree, ben::String("flow"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), padding, spacing, static_cast<int64_t>(0LL));
}

int64_t ui__ui_wrap_label(UiTree& tree, const ben::String& text, int64_t fixed_h, int64_t flex) {
  BEN_TRACE_FN("ui__ui_wrap_label", "/home/ben/src/benos/benlang/stdlib/ui.ben", 717);
  BEN_TRACE_LINE(718);
  return ui__ui_add_node(tree, ben::String("wrap_label"), text, static_cast<int64_t>(0LL), fixed_h, flex, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
}

int64_t ui__ui_textfield(UiTree& tree, const ben::String& text, const ben::String& placeholder, bool focused, const ben::String& action, const ben::String& icon) {
  BEN_TRACE_FN("ui__ui_textfield", "/home/ben/src/benos/benlang/stdlib/ui.ben", 721);
  BEN_TRACE_LINE(722);
  auto shown = text;
  BEN_TRACE_LINE(723);
  auto is_ph = false;
  BEN_TRACE_LINE(724);
  if ((shown.empty() && (!focused))) {
    shown = placeholder;
    is_ph = true;
  }
  BEN_TRACE_LINE(727);
  auto is_dark = (tree.theme.bg.r < static_cast<int64_t>(128LL));
  BEN_TRACE_LINE(728);
  auto id = ui__ui_add_node(tree, ben::String("textfield"), shown, static_cast<int64_t>(0LL), static_cast<int64_t>(32LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(16LL));
  BEN_TRACE_LINE(729);
  if (is_dark) {
    ui__ui_set_bg(tree, id, Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(20LL)});
  } else {
    ui__ui_set_bg(tree, id, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(13LL)});
  }
  BEN_TRACE_LINE(733);
  if (focused) {
    ui__ui_set_border(tree, id, Color{tree.theme.accent.r, tree.theme.accent.g, tree.theme.accent.b, static_cast<int64_t>(179LL)});
  } else {
    ui__ui_set_border(tree, id, ui__color_none());
  }
  BEN_TRACE_LINE(737);
  if (is_ph) {
    if (is_dark) {
      ui__ui_set_fg(tree, id, Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(82LL)});
    } else {
      ui__ui_set_fg(tree, id, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(71LL)});
    }
  } else {
    if (is_dark) {
      ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(245LL), static_cast<int64_t>(245LL), static_cast<int64_t>(247LL)));
    } else {
      ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(29LL), static_cast<int64_t>(29LL), static_cast<int64_t>(31LL)));
    }
  }
  BEN_TRACE_LINE(747);
  ui__ui_set_checked(tree, id, focused);
  BEN_TRACE_LINE(748);
  ui__ui_set_action(tree, id, action);
  BEN_TRACE_LINE(749);
  if ((!icon.empty())) {
    auto n = tree.nodes[id];
    n.icon = icon;
    tree.nodes.set(id, n);
  }
  BEN_TRACE_LINE(753);
  return id;
}

int64_t ui__ui_sheet_backdrop(UiTree& tree) {
  BEN_TRACE_FN("ui__ui_sheet_backdrop", "/home/ben/src/benos/benlang/stdlib/ui.ben", 756);
  BEN_TRACE_LINE(757);
  auto id = ui__ui_add_node(tree, ben::String("sheet"), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(758);
  ui__ui_set_bg(tree, id, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(150LL)});
  BEN_TRACE_LINE(759);
  return id;
}

int64_t ui__ui_toast(UiTree& tree, const ben::String& message) {
  BEN_TRACE_FN("ui__ui_toast", "/home/ben/src/benos/benlang/stdlib/ui.ben", 762);
  BEN_TRACE_LINE(763);
  auto id = ui__ui_add_node(tree, ben::String("button"), message, static_cast<int64_t>(0LL), static_cast<int64_t>(34LL), static_cast<int64_t>(0LL), static_cast<int64_t>(16LL), static_cast<int64_t>(0LL), static_cast<int64_t>(17LL));
  BEN_TRACE_LINE(764);
  ui__ui_set_bg(tree, id, ui__color_rgb(static_cast<int64_t>(48LL), static_cast<int64_t>(50LL), static_cast<int64_t>(56LL)));
  BEN_TRACE_LINE(765);
  ui__ui_set_border(tree, id, ui__color_rgb(static_cast<int64_t>(82LL), static_cast<int64_t>(86LL), static_cast<int64_t>(94LL)));
  BEN_TRACE_LINE(766);
  ui__ui_set_fg(tree, id, ui__color_rgb(static_cast<int64_t>(245LL), static_cast<int64_t>(245LL), static_cast<int64_t>(250LL)));
  BEN_TRACE_LINE(767);
  ui__ui_set_align(tree, id, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(768);
  return id;
}

ben::String ui__ui_key_edit(const ben::String& current, int64_t key_code, const ben::String& ch) {
  BEN_TRACE_FN("ui__ui_key_edit", "/home/ben/src/benos/benlang/stdlib/ui.ben", 771);
  BEN_TRACE_LINE(772);
  if ((ui__key_code() == static_cast<int64_t>(14LL))) {
    auto n = static_cast<int64_t>((current).size());
    if ((n > static_cast<int64_t>(0LL))) {
      return ben::ben_slice(current, static_cast<int64_t>(0LL), (n - static_cast<int64_t>(1LL)));
    }
    return current;
  }
  BEN_TRACE_LINE(778);
  if ((!ch.empty())) {
    return (ben::to_str(current) + ben::to_str(ch));
  }
  BEN_TRACE_LINE(780);
  return current;
}

int64_t ui___ui_measure_px(const ben::String& txt, int64_t px, bool bold) {
  BEN_TRACE_FN("ui___ui_measure_px", "/home/ben/src/benos/benlang/stdlib/ui.ben", 783);
  BEN_TRACE_LINE(784);
  if (bold) {
    return ui__ui_measure_text_bold(txt, px);
  }
  BEN_TRACE_LINE(786);
  return ui__ui_measure_text(txt, px);
}

ben::String ui___ui_break_long_word(ben::Array<ben::String>& lines, const ben::String& word, int64_t px, bool bold, int64_t max_w) {
  BEN_TRACE_FN("ui___ui_break_long_word", "/home/ben/src/benos/benlang/stdlib/ui.ben", 789);
  BEN_TRACE_LINE(790);
  auto rem = word;
  BEN_TRACE_LINE(791);
  while (((!rem.empty()) && (ui___ui_measure_px(rem, px, bold) > max_w))) {
    int64_t best = static_cast<int64_t>(1LL);
    int64_t break_sep = (-static_cast<int64_t>(1LL));
    auto rlen = __ben_field_or_len(rem);
    int64_t k = static_cast<int64_t>(1LL);
    while ((k < rlen)) {
      auto sub = ben::ben_slice(rem, static_cast<int64_t>(0LL), k);
      if ((ui___ui_measure_px(sub, px, bold) > max_w)) {
        break;
      }
      best = k;
      auto ch = ben::ben_slice(rem, (k - static_cast<int64_t>(1LL)), k);
      if (((((ch == ben::String("-")) || (ch == ben::String("_"))) || (ch == ben::String("/"))) || (ch == ben::String(".")))) {
        break_sep = k;
      }
      k += static_cast<int64_t>(1LL);
    }
    auto cut = best;
    if ((break_sep > static_cast<int64_t>(1LL))) {
      cut = break_sep;
    }
    lines.push_back(ben::ben_slice(rem, static_cast<int64_t>(0LL), cut));
    rem = ben::ben_slice(rem, cut, static_cast<int64_t>(rem.size()));
  }
  BEN_TRACE_LINE(810);
  return rem;
}

ben::Array<ben::String> ui__ui_wrap_lines(const ben::String& txt, int64_t px, bool bold, int64_t max_w) {
  BEN_TRACE_FN("ui__ui_wrap_lines", "/home/ben/src/benos/benlang/stdlib/ui.ben", 812);
  BEN_TRACE_LINE(813);
  ben::Array<ben::String> lines;
  BEN_TRACE_LINE(814);
  if (((max_w <= static_cast<int64_t>(20LL)) || txt.empty())) {
    lines.push_back(txt);
    return lines;
  }
  BEN_TRACE_LINE(817);
  auto n = static_cast<int64_t>((txt).size());
  BEN_TRACE_LINE(818);
  auto cur = ben::String("");
  BEN_TRACE_LINE(819);
  auto word = ben::String("");
  BEN_TRACE_LINE(820);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(821);
  while ((i <= n)) {
    auto is_sp = true;
    if ((i < n)) {
      is_sp = (ben::ben_slice(txt, i, (i + static_cast<int64_t>(1LL))) == ben::String(" "));
    }
    if ((is_sp || (i == n))) {
      if ((!word.empty())) {
        auto cand = word;
        if ((!cur.empty())) {
          cand = (ben::to_str(cur) + ben::String(" ") + ben::to_str(word));
        }
        auto cw = ui___ui_measure_px(cand, px, bold);
        if ((cw <= max_w)) {
          cur = cand;
        } else {
          if ((!cur.empty())) {
            lines.push_back(cur);
            cur = ben::String("");
          }
          if ((ui___ui_measure_px(word, px, bold) <= max_w)) {
            cur = word;
          } else {
            cur = ui___ui_break_long_word(lines, word, px, bold, max_w);
          }
        }
        word = ben::String("");
      }
    } else {
      word = (ben::to_str(word) + ben::to_str(ben::ben_slice(txt, i, (i + static_cast<int64_t>(1LL)))));
    }
    i = (i + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(845);
  if ((!cur.empty())) {
    lines.push_back(ben::move(cur));
  }
  BEN_TRACE_LINE(847);
  if ((static_cast<int64_t>((lines).size()) == static_cast<int64_t>(0LL))) {
    lines.push_back(txt);
  }
  BEN_TRACE_LINE(849);
  return lines;
}

int64_t ui__ui_scroll_clamp(const UiTree& tree, int64_t scroll_id, int64_t scroll_y) {
  BEN_TRACE_FN("ui__ui_scroll_clamp", "/home/ben/src/benos/benlang/stdlib/ui.ben", 852);
  BEN_TRACE_LINE(853);
  auto n = tree.nodes[scroll_id];
  BEN_TRACE_LINE(854);
  auto inner_h = (n.rect.h - (static_cast<int64_t>(2LL) * n.padding));
  BEN_TRACE_LINE(855);
  auto content_h = ui__ui_intrinsic_h_for_w(tree, scroll_id, n.rect.w);
  BEN_TRACE_LINE(856);
  auto max_scroll = (content_h - inner_h);
  BEN_TRACE_LINE(857);
  if ((max_scroll < static_cast<int64_t>(0LL))) {
    max_scroll = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(859);
  auto sy = scroll_y;
  BEN_TRACE_LINE(860);
  if ((sy < static_cast<int64_t>(0LL))) {
    sy = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(862);
  if ((sy > max_scroll)) {
    sy = ben::move(max_scroll);
  }
  BEN_TRACE_LINE(864);
  return sy;
}

int64_t ui__ui_intrinsic_w(const UiTree& tree, int64_t id) {
  BEN_TRACE_FN("ui__ui_intrinsic_w", "/home/ben/src/benos/benlang/stdlib/ui.ben", 867);
  BEN_TRACE_LINE(868);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(869);
  if ((n.fixed_w > static_cast<int64_t>(0LL))) {
    return n.fixed_w;
  }
  BEN_TRACE_LINE(871);
  if ((n.kind == ben::String("checkbox"))) {
    if (n.text.empty()) {
      return static_cast<int64_t>(20LL);
    }
    return (static_cast<int64_t>(28LL) + ui__ui_measure_text(n.text, n.font_size));
  }
  BEN_TRACE_LINE(875);
  if ((n.kind == ben::String("switch"))) {
    if (n.text.empty()) {
      return static_cast<int64_t>(38LL);
    }
    return (static_cast<int64_t>(48LL) + ui__ui_measure_text(n.text, n.font_size));
  }
  BEN_TRACE_LINE(879);
  if (((n.kind == ben::String("label")) || (n.kind == ben::String("button")))) {
    if (n.text.empty()) {
      return static_cast<int64_t>(0LL);
    }
    int64_t tw = static_cast<int64_t>(0LL);
    if (n.mono) {
      if (n.bold) {
        tw = ui__ui_measure_text_mono_bold(n.text, n.font_size);
      } else {
        tw = ui__ui_measure_text_mono(n.text, n.font_size);
      }
    } else {
      if (n.bold) {
        tw = ui__ui_measure_text_bold(n.text, n.font_size);
      } else {
        tw = ui__ui_measure_text(n.text, n.font_size);
      }
    }
    return (tw + (n.padding * static_cast<int64_t>(2LL)));
  }
  BEN_TRACE_LINE(894);
  auto nc = static_cast<int64_t>((n.children).size());
  BEN_TRACE_LINE(895);
  if ((nc == static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(897);
  if ((n.kind == ben::String("row"))) {
    int64_t sum = ((n.padding * static_cast<int64_t>(2LL)) + (n.spacing * (nc - static_cast<int64_t>(1LL))));
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      sum = (sum + ui__ui_intrinsic_w(tree, cid));
    } }
    return sum;
  }
  BEN_TRACE_LINE(902);
  int64_t mx = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(903);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    auto w = ui__ui_intrinsic_w(tree, cid);
    if ((w > mx)) {
      mx = w;
    }
  } }
  BEN_TRACE_LINE(907);
  return (mx + (n.padding * static_cast<int64_t>(2LL)));
}

bool ui___ui_has_flex_child(const UiTree& tree, int64_t id) {
  BEN_TRACE_FN("ui___ui_has_flex_child", "/home/ben/src/benos/benlang/stdlib/ui.ben", 909);
  BEN_TRACE_LINE(910);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(911);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    auto c = tree.nodes[cid];
    if ((((c.flex > static_cast<int64_t>(0LL)) || (c.kind == ben::String("scroll"))) || (c.kind == ben::String("spacer")))) {
      return true;
    }
  } }
  BEN_TRACE_LINE(915);
  return false;
}

int64_t ui__ui_intrinsic_h_for_w(const UiTree& tree, int64_t id, int64_t avail_w) {
  BEN_TRACE_FN("ui__ui_intrinsic_h_for_w", "/home/ben/src/benos/benlang/stdlib/ui.ben", 918);
  BEN_TRACE_LINE(919);
  auto n = tree.nodes[id];
  BEN_TRACE_LINE(920);
  if ((n.fixed_h > static_cast<int64_t>(0LL))) {
    return n.fixed_h;
  }
  BEN_TRACE_LINE(922);
  auto eff_w = avail_w;
  BEN_TRACE_LINE(923);
  if ((n.fixed_w > static_cast<int64_t>(0LL))) {
    eff_w = n.fixed_w;
  } else {
    if ((eff_w <= static_cast<int64_t>(0LL))) {
      eff_w = n.rect.w;
    }
  }
  BEN_TRACE_LINE(927);
  if ((n.kind == ben::String("wrap_label"))) {
    auto text_w = (eff_w - (n.padding * static_cast<int64_t>(2LL)));
    if ((text_w <= static_cast<int64_t>(0LL))) {
      text_w = static_cast<int64_t>(420LL);
    }
    auto lines = ui__ui_wrap_lines(n.text, n.font_size, n.bold, text_w);
    auto lcnt = static_cast<int64_t>((lines).size());
    if ((lcnt < static_cast<int64_t>(1LL))) {
      lcnt = static_cast<int64_t>(1LL);
    }
    return ((lcnt * (n.font_size + static_cast<int64_t>(5LL))) + (n.padding * static_cast<int64_t>(2LL)));
  }
  BEN_TRACE_LINE(936);
  auto nc = static_cast<int64_t>((n.children).size());
  BEN_TRACE_LINE(937);
  if ((nc == static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(939);
  auto inner_w = (eff_w - (n.padding * static_cast<int64_t>(2LL)));
  BEN_TRACE_LINE(940);
  if ((inner_w < static_cast<int64_t>(0LL))) {
    inner_w = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(942);
  if ((((((n.kind == ben::String("column")) || (n.kind == ben::String("card"))) || (n.kind == ben::String("panel"))) || (n.kind == ben::String("group"))) || (n.kind == ben::String("scroll")))) {
    int64_t sum = (n.padding * static_cast<int64_t>(2LL));
    int64_t in_flow = static_cast<int64_t>(0LL);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      auto c = tree.nodes[cid];
      if (((c.kind == ben::String("popup")) || (c.kind == ben::String("sheet")))) {
        continue;
      }
      auto child_w = inner_w;
      if (((c.fixed_w > static_cast<int64_t>(0LL)) && ((inner_w <= static_cast<int64_t>(0LL)) || (c.fixed_w < inner_w)))) {
        child_w = c.fixed_w;
      }
      sum = (sum + ui__ui_intrinsic_h_for_w(tree, cid, child_w));
      in_flow = (in_flow + static_cast<int64_t>(1LL));
    } }
    if ((in_flow > static_cast<int64_t>(1LL))) {
      sum = (sum + (n.spacing * (in_flow - static_cast<int64_t>(1LL))));
    }
    return sum;
  }
  BEN_TRACE_LINE(957);
  if ((n.kind == ben::String("row"))) {
    int64_t fixed_total = static_cast<int64_t>(0LL);
    int64_t flex_total = static_cast<int64_t>(0LL);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      auto c = tree.nodes[cid];
      if ((c.flex > static_cast<int64_t>(0LL))) {
        flex_total = (flex_total + c.flex);
      } else {
        fixed_total = (fixed_total + ui__ui_intrinsic_w(tree, cid));
      }
    } }
    auto total_gaps = (n.spacing * (nc - static_cast<int64_t>(1LL)));
    auto row_avail = (inner_w - total_gaps);
    if ((row_avail < static_cast<int64_t>(0LL))) {
      row_avail = static_cast<int64_t>(0LL);
    }
    auto rem = (row_avail - fixed_total);
    if ((rem < static_cast<int64_t>(0LL))) {
      rem = static_cast<int64_t>(0LL);
    }
    auto need_shrink = (((inner_w > static_cast<int64_t>(0LL)) && (fixed_total > row_avail)) && (fixed_total > static_cast<int64_t>(0LL)));
    int64_t mx = static_cast<int64_t>(0LL);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      auto c = tree.nodes[cid];
      auto cw = ui__ui_intrinsic_w(tree, cid);
      if ((((c.flex > static_cast<int64_t>(0LL)) && (flex_total > static_cast<int64_t>(0LL))) && (inner_w > static_cast<int64_t>(0LL)))) {
        cw = ((rem * c.flex) / flex_total);
      } else {
        if (need_shrink) {
          cw = ((cw * row_avail) / fixed_total);
        }
      }
      auto h = ui__ui_intrinsic_h_for_w(tree, cid, cw);
      if ((h > mx)) {
        mx = h;
      }
    } }
    return (mx + (n.padding * static_cast<int64_t>(2LL)));
  }
  BEN_TRACE_LINE(986);
  if ((n.kind == ben::String("flow"))) {
    auto f_avail = ben::move(inner_w);
    if ((f_avail <= static_cast<int64_t>(0LL))) {
      f_avail = static_cast<int64_t>(480LL);
    }
    auto row_gap = n.spacing;
    if ((row_gap <= static_cast<int64_t>(0LL))) {
      row_gap = static_cast<int64_t>(10LL);
    }
    int64_t cx = static_cast<int64_t>(0LL);
    int64_t row_h = static_cast<int64_t>(0LL);
    int64_t total_h = static_cast<int64_t>(0LL);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      auto cw = ui__ui_intrinsic_w(tree, cid);
      if (((cw > f_avail) && (f_avail > static_cast<int64_t>(0LL)))) {
        cw = f_avail;
      }
      auto ch = ui__ui_intrinsic_h_for_w(tree, cid, cw);
      if (((cx > static_cast<int64_t>(0LL)) && ((cx + cw) > f_avail))) {
        total_h = ((total_h + row_h) + row_gap);
        cx = static_cast<int64_t>(0LL);
        row_h = static_cast<int64_t>(0LL);
      }
      if ((ch > row_h)) {
        row_h = ch;
      }
      cx = ((cx + cw) + n.spacing);
    } }
    return ((total_h + row_h) + (n.padding * static_cast<int64_t>(2LL)));
  }
  BEN_TRACE_LINE(1009);
  int64_t mx = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(1010);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    auto h = ui__ui_intrinsic_h_for_w(tree, cid, inner_w);
    if ((h > mx)) {
      mx = h;
    }
  } }
  BEN_TRACE_LINE(1014);
  return (mx + (n.padding * static_cast<int64_t>(2LL)));
}

int64_t ui__ui_intrinsic_h(const UiTree& tree, int64_t id) {
  BEN_TRACE_FN("ui__ui_intrinsic_h", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1017);
  BEN_TRACE_LINE(1018);
  return ui__ui_intrinsic_h_for_w(tree, id, static_cast<int64_t>(0LL));
}

ben::String ui__ui_elide_text(const ben::String& txt, int64_t px, bool bold, int64_t max_w, bool mono) {
  BEN_TRACE_FN("ui__ui_elide_text", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1021);
  BEN_TRACE_LINE(1022);
  if ((max_w <= static_cast<int64_t>(0LL))) {
    return txt;
  }
  BEN_TRACE_LINE(1025);
  if (((((__ben_field_or_len(txt) * px) * static_cast<int64_t>(68LL)) / static_cast<int64_t>(100LL)) < max_w)) {
    return txt;
  }
  BEN_TRACE_LINE(1027);
  int64_t tw = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(1028);
  if (mono) {
    if (bold) {
      tw = ui__ui_measure_text_mono_bold(txt, px);
    } else {
      tw = ui__ui_measure_text_mono(txt, px);
    }
  } else {
    if (bold) {
      tw = ui__ui_measure_text_bold(txt, px);
    } else {
      tw = ui__ui_measure_text(txt, px);
    }
  }
  BEN_TRACE_LINE(1038);
  if ((tw <= max_w)) {
    return txt;
  }
  BEN_TRACE_LINE(1040);
  auto n = __ben_field_or_len(txt);
  BEN_TRACE_LINE(1041);
  int64_t lo = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(1042);
  int64_t hi = ben::move(n);
  BEN_TRACE_LINE(1043);
  int64_t best = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(1044);
  while ((lo <= hi)) {
    auto mid = ((lo + hi) / static_cast<int64_t>(2LL));
    auto cand = (ben::to_str(ben::ben_slice(txt, static_cast<int64_t>(0LL), mid)) + ben::String("…"));
    int64_t cw = static_cast<int64_t>(0LL);
    if (mono) {
      if (bold) {
        cw = ui__ui_measure_text_mono_bold(cand, px);
      } else {
        cw = ui__ui_measure_text_mono(cand, px);
      }
    } else {
      if (bold) {
        cw = ui__ui_measure_text_bold(cand, px);
      } else {
        cw = ui__ui_measure_text(cand, px);
      }
    }
    if ((cw <= max_w)) {
      best = mid;
      lo = (mid + static_cast<int64_t>(1LL));
    } else {
      hi = (mid - static_cast<int64_t>(1LL));
    }
  }
  BEN_TRACE_LINE(1063);
  return (ben::to_str(ben::ben_slice(txt, static_cast<int64_t>(0LL), best)) + ben::String("…"));
}

void ui__ui_layout(UiTree& tree, int64_t node_id, int64_t x, int64_t y, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__ui_layout", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1066);
  BEN_TRACE_LINE(1067);
  auto node = tree.nodes[node_id];
  BEN_TRACE_LINE(1068);
  node.rect = Rect{x, y, w, h};
  BEN_TRACE_LINE(1069);
  tree.nodes.set(node_id, node);
  BEN_TRACE_LINE(1071);
  auto n = static_cast<int64_t>((node.children).size());
  BEN_TRACE_LINE(1072);
  if ((n == static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(1075);
  auto pad = node.padding;
  BEN_TRACE_LINE(1076);
  auto sp = node.spacing;
  BEN_TRACE_LINE(1077);
  auto inner_x = (x + pad);
  BEN_TRACE_LINE(1078);
  auto inner_y = (y + pad);
  BEN_TRACE_LINE(1079);
  auto inner_w = (w - (static_cast<int64_t>(2LL) * pad));
  BEN_TRACE_LINE(1080);
  auto inner_h = (h - (static_cast<int64_t>(2LL) * pad));
  BEN_TRACE_LINE(1081);
  if ((inner_w < static_cast<int64_t>(0LL))) {
    inner_w = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1083);
  if ((inner_h < static_cast<int64_t>(0LL))) {
    inner_h = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1086);
  if ((node.kind == ben::String("row"))) {
    int64_t fixed_total = static_cast<int64_t>(0LL);
    int64_t flex_total = static_cast<int64_t>(0LL);
    int64_t i = static_cast<int64_t>(0LL);
    while ((i < n)) {
      auto cid = node.children[i];
      auto c = tree.nodes[cid];
      if ((c.flex > static_cast<int64_t>(0LL))) {
        flex_total = (flex_total + c.flex);
      } else {
        fixed_total = (fixed_total + ui__ui_intrinsic_w(tree, cid));
      }
      i = (i + static_cast<int64_t>(1LL));
    }
    auto total_gaps = (sp * (n - static_cast<int64_t>(1LL)));
    auto avail_w = (inner_w - total_gaps);
    if ((avail_w < static_cast<int64_t>(0LL))) {
      avail_w = static_cast<int64_t>(0LL);
    }
    auto rem = (avail_w - fixed_total);
    if ((rem < static_cast<int64_t>(0LL))) {
      rem = static_cast<int64_t>(0LL);
    }
    auto need_shrink = ((fixed_total > avail_w) && (fixed_total > static_cast<int64_t>(0LL)));
    auto cx = inner_x;
    auto max_x = (inner_x + inner_w);
    i = static_cast<int64_t>(0LL);
    while ((i < n)) {
      auto cid = node.children[i];
      auto c = tree.nodes[cid];
      auto cw = ui__ui_intrinsic_w(tree, cid);
      if (((c.flex > static_cast<int64_t>(0LL)) && (flex_total > static_cast<int64_t>(0LL)))) {
        cw = ((rem * c.flex) / flex_total);
      } else {
        if (need_shrink) {
          cw = ((cw * avail_w) / fixed_total);
        }
      }
      if (((cx + cw) > max_x)) {
        cw = (max_x - cx);
      }
      if ((cw < static_cast<int64_t>(0LL))) {
        cw = static_cast<int64_t>(0LL);
      }
      auto ch = inner_h;
      auto is_stretch_pane = ((((c.kind == ben::String("scroll")) || (c.kind == ben::String("panel"))) || ((c.kind == ben::String("column")) && ((((c.bg.a > static_cast<int64_t>(0LL)) || (c.border.a > static_cast<int64_t>(0LL))) || (node.flex > static_cast<int64_t>(0LL))) || ui___ui_has_flex_child(tree, cid)))) || ((c.kind == ben::String("row")) && (((c.bg.a > static_cast<int64_t>(0LL)) || (c.border.a > static_cast<int64_t>(0LL))) || (node.flex > static_cast<int64_t>(0LL)))));
      if (((!is_stretch_pane) || (c.fixed_h > static_cast<int64_t>(0LL)))) {
        auto ih = ui__ui_intrinsic_h_for_w(tree, cid, cw);
        if (((ih > static_cast<int64_t>(0LL)) && (ih < inner_h))) {
          ch = ih;
        }
      }
      auto cy = (inner_y + ((inner_h - ch) / static_cast<int64_t>(2LL)));
      ui__ui_layout(tree, cid, cx, cy, cw, ch);
      cx = ((cx + cw) + sp);
      i = (i + static_cast<int64_t>(1LL));
    }
  } else {
    if (((((node.kind == ben::String("column")) || (node.kind == ben::String("card"))) || (node.kind == ben::String("panel"))) || (node.kind == ben::String("group")))) {
      int64_t fixed_total = static_cast<int64_t>(0LL);
      int64_t flex_total = static_cast<int64_t>(0LL);
      int64_t in_flow = static_cast<int64_t>(0LL);
      int64_t i = static_cast<int64_t>(0LL);
      while ((i < n)) {
        auto cid = node.children[i];
        auto c = tree.nodes[cid];
        if (((c.kind == ben::String("popup")) || (c.kind == ben::String("sheet")))) {
          i = (i + static_cast<int64_t>(1LL));
          continue;
        }
        in_flow = (in_flow + static_cast<int64_t>(1LL));
        if ((c.flex > static_cast<int64_t>(0LL))) {
          flex_total = (flex_total + c.flex);
        } else {
          auto child_w = inner_w;
          if (((c.fixed_w > static_cast<int64_t>(0LL)) && (c.fixed_w < inner_w))) {
            child_w = c.fixed_w;
          }
          fixed_total = (fixed_total + ui__ui_intrinsic_h_for_w(tree, cid, child_w));
        }
        i = (i + static_cast<int64_t>(1LL));
      }
      int64_t total_gaps = static_cast<int64_t>(0LL);
      if ((in_flow > static_cast<int64_t>(1LL))) {
        total_gaps = (sp * (in_flow - static_cast<int64_t>(1LL)));
      }
      auto rem = ((inner_h - fixed_total) - total_gaps);
      if ((rem < static_cast<int64_t>(0LL))) {
        rem = static_cast<int64_t>(0LL);
      }
      auto cy = inner_y;
      auto max_y = (inner_y + inner_h);
      i = static_cast<int64_t>(0LL);
      while ((i < n)) {
        auto cid = node.children[i];
        auto c = tree.nodes[cid];
        if (((c.kind == ben::String("popup")) || (c.kind == ben::String("sheet")))) {
          ui__ui_layout(tree, cid, x, y, w, h);
          i = (i + static_cast<int64_t>(1LL));
          continue;
        }
        auto cw = inner_w;
        if (((c.fixed_w > static_cast<int64_t>(0LL)) && (c.fixed_w < inner_w))) {
          cw = c.fixed_w;
        }
        auto ch = ui__ui_intrinsic_h_for_w(tree, cid, cw);
        if (((c.flex > static_cast<int64_t>(0LL)) && (flex_total > static_cast<int64_t>(0LL)))) {
          ch = ((rem * c.flex) / flex_total);
        }
        if (((cy + ch) > max_y)) {
          ch = (max_y - cy);
        }
        if ((ch < static_cast<int64_t>(0LL))) {
          ch = static_cast<int64_t>(0LL);
        }
        ui__ui_layout(tree, cid, inner_x, cy, cw, ch);
        cy = ((cy + ch) + sp);
        i = (i + static_cast<int64_t>(1LL));
      }
    } else {
      if ((node.kind == ben::String("scroll"))) {
        int64_t content_h = static_cast<int64_t>(0LL);
        int64_t i = static_cast<int64_t>(0LL);
        while ((i < n)) {
          auto cid = node.children[i];
          auto ch = ui__ui_intrinsic_h_for_w(tree, cid, inner_w);
          content_h = (content_h + ch);
          if (((i + static_cast<int64_t>(1LL)) < n)) {
            content_h = (content_h + sp);
          }
          i = (i + static_cast<int64_t>(1LL));
        }
        auto max_scroll = (content_h - inner_h);
        if ((max_scroll < static_cast<int64_t>(0LL))) {
          max_scroll = static_cast<int64_t>(0LL);
        }
        auto sy = node.value;
        if ((sy < static_cast<int64_t>(0LL))) {
          sy = static_cast<int64_t>(0LL);
        }
        if ((sy > max_scroll)) {
          sy = ben::move(max_scroll);
        }
        auto sn = tree.nodes[node_id];
        sn.value = sy;
        sn.align = content_h;
        tree.nodes.set(node_id, sn);
        auto cy = (inner_y - sy);
        i = static_cast<int64_t>(0LL);
        while ((i < n)) {
          auto cid = node.children[i];
          auto ch = ui__ui_intrinsic_h_for_w(tree, cid, inner_w);
          ui__ui_layout(tree, cid, inner_x, cy, inner_w, ch);
          cy = ((cy + ch) + sp);
          i = (i + static_cast<int64_t>(1LL));
        }
      } else {
        if ((node.kind == ben::String("flow"))) {
          auto row_gap = sp;
          if ((row_gap <= static_cast<int64_t>(0LL))) {
            row_gap = static_cast<int64_t>(10LL);
          }
          auto cy = ben::move(inner_y);
          int64_t row_start = static_cast<int64_t>(0LL);
          while ((row_start < n)) {
            auto cx = inner_x;
            int64_t row_h = static_cast<int64_t>(0LL);
            auto row_end = row_start;
            while ((row_end < n)) {
              auto cid = node.children[row_end];
              auto cw = ui__ui_intrinsic_w(tree, cid);
              if (((cw > inner_w) && (inner_w > static_cast<int64_t>(0LL)))) {
                cw = inner_w;
              }
              if (((row_end > row_start) && ((cx + cw) > (inner_x + inner_w)))) {
                break;
              }
              auto ch = ui__ui_intrinsic_h_for_w(tree, cid, cw);
              if ((ch > row_h)) {
                row_h = ch;
              }
              cx = ((cx + cw) + sp);
              row_end = (row_end + static_cast<int64_t>(1LL));
            }
            cx = inner_x;
            auto j = ben::move(row_start);
            while ((j < row_end)) {
              auto cid = node.children[j];
              auto c = tree.nodes[cid];
              auto cw = ui__ui_intrinsic_w(tree, cid);
              if (((cw > inner_w) && (inner_w > static_cast<int64_t>(0LL)))) {
                cw = inner_w;
              }
              auto ch = ui__ui_intrinsic_h_for_w(tree, cid, cw);
              if (((c.fixed_h == static_cast<int64_t>(0LL)) && ((((c.kind == ben::String("column")) || (c.kind == ben::String("card"))) || (c.kind == ben::String("panel"))) || (c.kind == ben::String("group"))))) {
                ch = row_h;
              }
              ui__ui_layout(tree, cid, cx, cy, cw, ch);
              cx = ((cx + cw) + sp);
              j = (j + static_cast<int64_t>(1LL));
            }
            cy = ((cy + row_h) + row_gap);
            row_start = row_end;
          }
        } else {
          if ((node.kind == ben::String("popup"))) {
            auto px = node.padding;
            auto py = node.spacing;
            auto pw = node.fixed_w;
            if ((pw <= static_cast<int64_t>(0LL))) {
              pw = static_cast<int64_t>(220LL);
            }
            if (((px + pw) > ((x + w) - static_cast<int64_t>(8LL)))) {
              px = (((x + w) - pw) - static_cast<int64_t>(8LL));
            }
            if ((px < static_cast<int64_t>(8LL))) {
              px = static_cast<int64_t>(8LL);
            }
            int64_t i = static_cast<int64_t>(0LL);
            while ((i < n)) {
              auto cid = node.children[i];
              auto ch = ui__ui_intrinsic_h_for_w(tree, cid, pw);
              ui__ui_layout(tree, cid, px, py, pw, ch);
              i = (i + static_cast<int64_t>(1LL));
            }
          } else {
            if ((node.kind == ben::String("center"))) {
              int64_t i = static_cast<int64_t>(0LL);
              while ((i < n)) {
                auto cid = node.children[i];
                auto c = tree.nodes[cid];
                auto cw = inner_w;
                if (((c.fixed_w > static_cast<int64_t>(0LL)) && (c.fixed_w < inner_w))) {
                  cw = c.fixed_w;
                }
                auto ch = inner_h;
                if (((c.fixed_h > static_cast<int64_t>(0LL)) && (c.fixed_h < inner_h))) {
                  ch = c.fixed_h;
                }
                auto cx = (inner_x + ((inner_w - cw) / static_cast<int64_t>(2LL)));
                auto cy = (inner_y + ((inner_h - ch) / static_cast<int64_t>(2LL)));
                ui__ui_layout(tree, cid, cx, cy, cw, ch);
                i = (i + static_cast<int64_t>(1LL));
              }
            } else {
              int64_t i = static_cast<int64_t>(0LL);
              while ((i < n)) {
                auto cid = node.children[i];
                ui__ui_layout(tree, cid, inner_x, inner_y, inner_w, inner_h);
                i = (i + static_cast<int64_t>(1LL));
              }
            }
          }
        }
      }
    }
  }
}

void ui__ui_render_node(int64_t c, const UiTree& tree, int64_t node_id) {
  BEN_TRACE_FN("ui__ui_render_node", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1290);
  BEN_TRACE_LINE(1291);
  auto n = tree.nodes[node_id];
  BEN_TRACE_LINE(1292);
  auto r = n.rect;
  BEN_TRACE_LINE(1293);
  if (((r.w <= static_cast<int64_t>(0LL)) || (r.h <= static_cast<int64_t>(0LL)))) {
    return;
  }
  BEN_TRACE_LINE(1296);
  auto sc = ui_canvas__canvas_scale(c);
  BEN_TRACE_LINE(1297);
  if ((sc > static_cast<int64_t>(0LL))) {
    auto cx0 = (ui_canvas__canvas_clip_x0(c) / sc);
    auto cy0 = (ui_canvas__canvas_clip_y0(c) / sc);
    auto cx1 = (ui_canvas__canvas_clip_x1(c) / sc);
    auto cy1 = (ui_canvas__canvas_clip_y1(c) / sc);
    if (((cx1 > cx0) && (((r.x + r.w) <= cx0) || (r.x >= cx1)))) {
      return;
    }
    if (((cy1 > cy0) && (((r.y + r.h) <= cy0) || (r.y >= cy1)))) {
      return;
    }
  }
  BEN_TRACE_LINE(1308);
  auto is_glass_card = (((((n.kind == ben::String("card")) || (n.kind == ben::String("column"))) && (n.radius >= static_cast<int64_t>(10LL))) && (n.bg.a > static_cast<int64_t>(0LL))) && (n.bg.a < static_cast<int64_t>(250LL)));
  BEN_TRACE_LINE(1309);
  if (is_glass_card) {
    auto is_dark_glass = (tree.theme.bg.r < static_cast<int64_t>(128LL));
    ui__ui_fill_glass(c, r.x, r.y, r.w, r.h, n.radius, n.bg.r, n.bg.g, n.bg.b, n.bg.a, is_dark_glass);
  } else {
    if ((n.bg.a > static_cast<int64_t>(0LL))) {
      ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, n.radius, n.bg.r, n.bg.g, n.bg.b, n.bg.a);
    }
    if ((((n.border.a > static_cast<int64_t>(0LL)) && (n.kind != ben::String("sparkline"))) && (n.kind != ben::String("textfield")))) {
      ui__ui_stroke_rect(c, r.x, r.y, r.w, r.h, n.radius, n.border.r, n.border.g, n.border.b, n.border.a);
    }
  }
  BEN_TRACE_LINE(1319);
  if (((n.kind == ben::String("label")) || (n.kind == ben::String("button")))) {
    auto fg_a = n.fg.a;
    if ((!n.enabled)) {
      fg_a = ((fg_a * static_cast<int64_t>(35LL)) / static_cast<int64_t>(100LL));
    }
    auto icon_drawn = false;
    if (ben::str_starts_with(n.text, ben::String("@icon:"))) {
      auto raw_name = ben::ben_slice(n.text, static_cast<int64_t>(6LL), static_cast<int64_t>(n.text.size()));
      auto svg_spec = raw_name;
      if ((raw_name == ben::String("sidebar"))) {
        svg_spec = ben::String("sidebar-show-symbolic|view-left-pane|view-sidetree");
      } else {
        if ((raw_name == ben::String("menu"))) {
          svg_spec = ben::String("overflow-menu-symbolic|application-menu|open-menu-symbolic");
        } else {
          if ((raw_name == ben::String("refresh"))) {
            svg_spec = ben::String("view-refresh-symbolic|view-refresh");
          } else {
            if ((raw_name == ben::String("overview"))) {
              svg_spec = ben::String("zoom-fit-best-symbolic|view-preview|zoom-original-symbolic");
            } else {
              if ((raw_name == ben::String("scanner"))) {
                svg_spec = ben::String("scanner|document-scan|scanner-symbolic");
              } else {
                if ((raw_name == ben::String("network_scanner"))) {
                  svg_spec = ben::String("printer-network|scanner|network-server");
                } else {
                  if ((raw_name == ben::String("help"))) {
                    svg_spec = ben::String("help-about-symbolic|help-about|help-contents");
                  }
                }
              }
            }
          }
        }
      }
      auto isz = r.w;
      if ((r.h < isz)) {
        isz = r.h;
      }
      if (((n.padding > static_cast<int64_t>(0LL)) && (isz > ((n.padding * static_cast<int64_t>(2LL)) + static_cast<int64_t>(8LL))))) {
        isz = (isz - (n.padding * static_cast<int64_t>(2LL)));
      }
      if ((isz > static_cast<int64_t>(64LL))) {
        isz = static_cast<int64_t>(64LL);
      }
      if ((isz < static_cast<int64_t>(12LL))) {
        isz = static_cast<int64_t>(12LL);
      }
      auto ix = (r.x + ((r.w - isz) / static_cast<int64_t>(2LL)));
      auto iy = (r.y + ((r.h - isz) / static_cast<int64_t>(2LL)));
      if (((raw_name != ben::String("graft_app")) && (raw_name != ben::String("combo_arrows")))) {
        icon_drawn = ui__ui_draw_icon(c, svg_spec, ix, iy, isz, n.fg.r, n.fg.g, n.fg.b, fg_a);
      }
    }
    if (icon_drawn) {
      auto _noop = static_cast<int64_t>(0LL);
    } else {
      if ((n.text == ben::String("@icon:sidebar"))) {
        auto ix = (r.x + ((r.w - static_cast<int64_t>(16LL)) / static_cast<int64_t>(2LL)));
        auto iy = (r.y + ((r.h - static_cast<int64_t>(14LL)) / static_cast<int64_t>(2LL)));
        ui__ui_stroke_rect(c, ix, iy, static_cast<int64_t>(16LL), static_cast<int64_t>(14LL), static_cast<int64_t>(2LL), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
        ui__ui_draw_line(c, (ix + static_cast<int64_t>(5LL)), (iy + static_cast<int64_t>(1LL)), (ix + static_cast<int64_t>(5LL)), (iy + static_cast<int64_t>(13LL)), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
        ui__ui_draw_line(c, (ix + static_cast<int64_t>(9LL)), (iy + static_cast<int64_t>(5LL)), (ix + static_cast<int64_t>(12LL)), (iy + static_cast<int64_t>(7LL)), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
        ui__ui_draw_line(c, (ix + static_cast<int64_t>(12LL)), (iy + static_cast<int64_t>(7LL)), (ix + static_cast<int64_t>(9LL)), (iy + static_cast<int64_t>(9LL)), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
      } else {
        if ((n.text == ben::String("@icon:menu"))) {
          auto mx = (r.x + (r.w / static_cast<int64_t>(2LL)));
          auto my = (r.y + (r.h / static_cast<int64_t>(2LL)));
          ui__ui_fill_rect(c, (mx - static_cast<int64_t>(1LL)), (my - static_cast<int64_t>(7LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(2LL), static_cast<int64_t>(1LL), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
          ui__ui_fill_rect(c, (mx - static_cast<int64_t>(1LL)), (my - static_cast<int64_t>(1LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(2LL), static_cast<int64_t>(1LL), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
          ui__ui_fill_rect(c, (mx - static_cast<int64_t>(1LL)), (my + static_cast<int64_t>(5LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(2LL), static_cast<int64_t>(1LL), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(225LL), static_cast<int64_t>(220LL));
        } else {
          if ((n.text == ben::String("@icon:help"))) {
            auto hx = (r.x + ((r.w - static_cast<int64_t>(28LL)) / static_cast<int64_t>(2LL)));
            auto hy = (r.y + ((r.h - static_cast<int64_t>(28LL)) / static_cast<int64_t>(2LL)));
            ui__ui_fill_rect(c, hx, hy, static_cast<int64_t>(28LL), static_cast<int64_t>(28LL), static_cast<int64_t>(14LL), static_cast<int64_t>(48LL), static_cast<int64_t>(48LL), static_cast<int64_t>(52LL), static_cast<int64_t>(255LL));
            auto tw = ui__ui_measure_text(ben::String("?"), static_cast<int64_t>(14LL));
            ui__ui_draw_text(c, (hx + ((static_cast<int64_t>(28LL) - tw) / static_cast<int64_t>(2LL))), (hy + static_cast<int64_t>(6LL)), ben::String("?"), static_cast<int64_t>(14LL), false, static_cast<int64_t>(225LL), static_cast<int64_t>(225LL), static_cast<int64_t>(230LL), static_cast<int64_t>(245LL));
          } else {
            if ((n.text == ben::String("@icon:graft_app"))) {
              ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, static_cast<int64_t>(11LL), static_cast<int64_t>(46LL), static_cast<int64_t>(160LL), static_cast<int64_t>(67LL), static_cast<int64_t>(255LL));
              auto pw = ((r.w * static_cast<int64_t>(42LL)) / static_cast<int64_t>(100LL));
              auto ph = ((r.h * static_cast<int64_t>(64LL)) / static_cast<int64_t>(100LL));
              auto px = (r.x + ((r.w - pw) / static_cast<int64_t>(2LL)));
              auto py = (r.y + ((r.h - ph) / static_cast<int64_t>(2LL)));
              ui__ui_fill_rect(c, px, py, pw, ph, static_cast<int64_t>(4LL), static_cast<int64_t>(248LL), static_cast<int64_t>(250LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
              auto sx = (r.x + (r.w / static_cast<int64_t>(2LL)));
              auto sy0 = (py + ((ph * static_cast<int64_t>(42LL)) / static_cast<int64_t>(100LL)));
              auto sy1 = (py + ((ph * static_cast<int64_t>(82LL)) / static_cast<int64_t>(100LL)));
              ui__ui_draw_line(c, sx, sy0, sx, sy1, static_cast<int64_t>(46LL), static_cast<int64_t>(160LL), static_cast<int64_t>(67LL), static_cast<int64_t>(255LL));
              ui__ui_draw_line(c, (sx + static_cast<int64_t>(1LL)), sy0, (sx + static_cast<int64_t>(1LL)), sy1, static_cast<int64_t>(46LL), static_cast<int64_t>(160LL), static_cast<int64_t>(67LL), static_cast<int64_t>(255LL));
              ui__ui_fill_rect(c, (sx - static_cast<int64_t>(6LL)), (sy0 - static_cast<int64_t>(3LL)), static_cast<int64_t>(6LL), static_cast<int64_t>(5LL), static_cast<int64_t>(3LL), static_cast<int64_t>(46LL), static_cast<int64_t>(160LL), static_cast<int64_t>(67LL), static_cast<int64_t>(255LL));
              ui__ui_fill_rect(c, (sx + static_cast<int64_t>(1LL)), (sy0 - static_cast<int64_t>(5LL)), static_cast<int64_t>(6LL), static_cast<int64_t>(5LL), static_cast<int64_t>(3LL), static_cast<int64_t>(46LL), static_cast<int64_t>(160LL), static_cast<int64_t>(67LL), static_cast<int64_t>(255LL));
            } else {
              if ((n.text == ben::String("@icon:phone"))) {
                auto px = (r.x + ((r.w - static_cast<int64_t>(14LL)) / static_cast<int64_t>(2LL)));
                auto py = (r.y + ((r.h - static_cast<int64_t>(22LL)) / static_cast<int64_t>(2LL)));
                ui__ui_fill_rect(c, px, py, static_cast<int64_t>(14LL), static_cast<int64_t>(22LL), static_cast<int64_t>(3LL), static_cast<int64_t>(152LL), static_cast<int64_t>(152LL), static_cast<int64_t>(158LL), static_cast<int64_t>(255LL));
                ui__ui_fill_rect(c, (px + static_cast<int64_t>(2LL)), (py + static_cast<int64_t>(3LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(15LL), static_cast<int64_t>(1LL), static_cast<int64_t>(168LL), static_cast<int64_t>(168LL), static_cast<int64_t>(174LL), static_cast<int64_t>(255LL));
              } else {
                if ((n.text == ben::String("@icon:undo"))) {
                  auto ux = (r.x + (r.w / static_cast<int64_t>(2LL)));
                  auto uy = (r.y + (r.h / static_cast<int64_t>(2LL)));
                  ui__ui_draw_line(c, (ux - static_cast<int64_t>(5LL)), (uy - static_cast<int64_t>(2LL)), (ux + static_cast<int64_t>(3LL)), (uy - static_cast<int64_t>(2LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                  ui__ui_draw_line(c, (ux + static_cast<int64_t>(3LL)), (uy - static_cast<int64_t>(2LL)), (ux + static_cast<int64_t>(5LL)), (uy + static_cast<int64_t>(1LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                  ui__ui_draw_line(c, (ux + static_cast<int64_t>(5LL)), (uy + static_cast<int64_t>(1LL)), (ux + static_cast<int64_t>(3LL)), (uy + static_cast<int64_t>(4LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                  ui__ui_draw_line(c, (ux + static_cast<int64_t>(3LL)), (uy + static_cast<int64_t>(4LL)), (ux - static_cast<int64_t>(2LL)), (uy + static_cast<int64_t>(4LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                  ui__ui_draw_line(c, (ux - static_cast<int64_t>(5LL)), (uy - static_cast<int64_t>(2LL)), (ux - static_cast<int64_t>(2LL)), (uy - static_cast<int64_t>(5LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                  ui__ui_draw_line(c, (ux - static_cast<int64_t>(5LL)), (uy - static_cast<int64_t>(2LL)), (ux - static_cast<int64_t>(2LL)), (uy + static_cast<int64_t>(1LL)), n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                } else {
                  if ((n.text == ben::String("@icon:combo_arrows"))) {
                    auto ax = (r.x + ((r.w - static_cast<int64_t>(18LL)) / static_cast<int64_t>(2LL)));
                    auto ay = (r.y + ((r.h - static_cast<int64_t>(18LL)) / static_cast<int64_t>(2LL)));
                    ui__ui_fill_rect(c, ax, ay, static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                    auto cx = (ax + static_cast<int64_t>(9LL));
                    ui__ui_draw_line(c, (cx - static_cast<int64_t>(3LL)), (ay + static_cast<int64_t>(7LL)), cx, (ay + static_cast<int64_t>(4LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                    ui__ui_draw_line(c, cx, (ay + static_cast<int64_t>(4LL)), (cx + static_cast<int64_t>(3LL)), (ay + static_cast<int64_t>(7LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                    ui__ui_draw_line(c, (cx - static_cast<int64_t>(3LL)), (ay + static_cast<int64_t>(11LL)), cx, (ay + static_cast<int64_t>(14LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                    ui__ui_draw_line(c, cx, (ay + static_cast<int64_t>(14LL)), (cx + static_cast<int64_t>(3LL)), (ay + static_cast<int64_t>(11LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                  } else {
                    if (((n.text == ben::String("@icon:scanner")) || (n.text == ben::String("@icon:network_scanner")))) {
                      auto sz = r.w;
                      if ((r.h < sz)) {
                        sz = r.h;
                      }
                      auto ix = (r.x + ((r.w - sz) / static_cast<int64_t>(2LL)));
                      auto iy = (r.y + ((r.h - sz) / static_cast<int64_t>(2LL)));
                      auto bw = ((sz * static_cast<int64_t>(78LL)) / static_cast<int64_t>(100LL));
                      auto bh = ((sz * static_cast<int64_t>(56LL)) / static_cast<int64_t>(100LL));
                      auto bx = (ix + ((sz - bw) / static_cast<int64_t>(2LL)));
                      auto by = (iy + ((sz - bh) / static_cast<int64_t>(2LL)));
                      ui__ui_fill_rect(c, bx, by, bw, bh, static_cast<int64_t>(4LL), static_cast<int64_t>(72LL), static_cast<int64_t>(78LL), static_cast<int64_t>(90LL), static_cast<int64_t>(255LL));
                      ui__ui_stroke_rect(c, bx, by, bw, bh, static_cast<int64_t>(4LL), static_cast<int64_t>(170LL), static_cast<int64_t>(180LL), static_cast<int64_t>(198LL), static_cast<int64_t>(220LL));
                      ui__ui_fill_rect(c, (bx + static_cast<int64_t>(4LL)), (by + static_cast<int64_t>(4LL)), (bw - static_cast<int64_t>(8LL)), (bh - static_cast<int64_t>(12LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(220LL), static_cast<int64_t>(228LL), static_cast<int64_t>(238LL), static_cast<int64_t>(240LL));
                      auto bar_y = ((by + static_cast<int64_t>(4LL)) + (((bh - static_cast<int64_t>(12LL)) * static_cast<int64_t>(55LL)) / static_cast<int64_t>(100LL)));
                      ui__ui_fill_rect(c, (bx + static_cast<int64_t>(4LL)), bar_y, (bw - static_cast<int64_t>(8LL)), static_cast<int64_t>(3LL), static_cast<int64_t>(1LL), static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
                      ui__ui_fill_rect(c, ((bx + bw) - static_cast<int64_t>(9LL)), ((by + bh) - static_cast<int64_t>(6LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(3LL), static_cast<int64_t>(1LL), static_cast<int64_t>(48LL), static_cast<int64_t>(209LL), static_cast<int64_t>(88LL), static_cast<int64_t>(255LL));
                    } else {
                      if ((n.text == ben::String("@icon:refresh"))) {
                        auto cx = (r.x + (r.w / static_cast<int64_t>(2LL)));
                        auto cy = (r.y + (r.h / static_cast<int64_t>(2LL)));
                        ui__ui_stroke_rect(c, (cx - static_cast<int64_t>(5LL)), (cy - static_cast<int64_t>(5LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(10LL), static_cast<int64_t>(5LL), static_cast<int64_t>(180LL), static_cast<int64_t>(184LL), static_cast<int64_t>(192LL), static_cast<int64_t>(220LL));
                        ui__ui_fill_rect(c, (cx + static_cast<int64_t>(2LL)), (cy - static_cast<int64_t>(6LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(1LL), static_cast<int64_t>(180LL), static_cast<int64_t>(184LL), static_cast<int64_t>(192LL), static_cast<int64_t>(240LL));
                      } else {
                        if ((n.text == ben::String("@icon:overview"))) {
                          auto cx = (r.x + (r.w / static_cast<int64_t>(2LL)));
                          auto cy = (r.y + (r.h / static_cast<int64_t>(2LL)));
                          ui__ui_stroke_rect(c, (cx - static_cast<int64_t>(6LL)), (cy - static_cast<int64_t>(6LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(10LL), static_cast<int64_t>(5LL), static_cast<int64_t>(180LL), static_cast<int64_t>(184LL), static_cast<int64_t>(192LL), static_cast<int64_t>(220LL));
                          ui__ui_draw_line(c, (cx + static_cast<int64_t>(2LL)), (cy + static_cast<int64_t>(2LL)), (cx + static_cast<int64_t>(6LL)), (cy + static_cast<int64_t>(6LL)), static_cast<int64_t>(180LL), static_cast<int64_t>(184LL), static_cast<int64_t>(192LL), static_cast<int64_t>(230LL));
                        } else {
                          if ((!n.text.empty())) {
                            auto max_tw = (r.w - (n.padding * static_cast<int64_t>(2LL)));
                            auto shown = ui__ui_elide_text(n.text, n.font_size, n.bold, max_tw, n.mono);
                            auto tx = (r.x + n.padding);
                            if ((n.align == static_cast<int64_t>(1LL))) {
                              auto ipk = ui_canvas__measure_text_ink_packed(shown, n.font_size, sc, n.bold, n.mono);
                              auto ink_w = (ipk / static_cast<int64_t>(65536LL));
                              auto ink_min = ((ipk % static_cast<int64_t>(65536LL)) - static_cast<int64_t>(32768LL));
                              tx = ((r.x + ((r.w - ink_w) / static_cast<int64_t>(2LL))) - ink_min);
                            } else {
                              if ((n.align == static_cast<int64_t>(2LL))) {
                                auto tw = ui__ui_measure_text_scaled(shown, n.font_size, sc, n.bold, n.mono);
                                tx = (((r.x + r.w) - tw) - n.padding);
                              }
                            }
                            auto ty = (r.y + ((((r.h * static_cast<int64_t>(100LL)) - (n.font_size * static_cast<int64_t>(96LL))) + static_cast<int64_t>(100LL)) / static_cast<int64_t>(200LL)));
                            if (n.mono) {
                              ui__ui_draw_text_mono(c, tx, ty, shown, n.font_size, n.bold, n.fg.r, n.fg.g, n.fg.b, fg_a);
                            } else {
                              ui__ui_draw_text(c, tx, ty, shown, n.font_size, n.bold, n.fg.r, n.fg.g, n.fg.b, fg_a);
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  } else {
    if ((n.kind == ben::String("wrap_label"))) {
      auto wrap_w = (r.w - (n.padding * static_cast<int64_t>(2LL)));
      ben::Array<ben::String> lines = n.cached_lines;
      if (((n.cached_lines_w != wrap_w) || lines.empty())) {
        lines = ui__ui_wrap_lines(n.text, n.font_size, n.bold, wrap_w);
      }
      auto ly = r.y;
      auto line_h = (n.font_size + static_cast<int64_t>(5LL));
      { auto __ben_iter = lines;
      for (const auto& ln : __ben_iter) {
        ui__ui_draw_text(c, (r.x + n.padding), ly, ln, n.font_size, n.bold, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
        ly = (ly + line_h);
      } }
    } else {
      if ((n.kind == ben::String("textfield"))) {
        if ((((n.checked && (n.border.a > static_cast<int64_t>(0LL))) && (r.w > static_cast<int64_t>(4LL))) && (r.h > static_cast<int64_t>(4LL)))) {
          ui__ui_stroke_rect_w(c, r.x, r.y, r.w, r.h, n.radius, static_cast<int64_t>(2LL), n.border.r, n.border.g, n.border.b, n.border.a);
        }
        auto text_x = (r.x + n.padding);
        if ((!n.icon.empty())) {
          auto iy = (r.y + ((r.h - static_cast<int64_t>(14LL)) / static_cast<int64_t>(2LL)));
          if ((tree.theme.bg.r < static_cast<int64_t>(128LL))) {
            ui__ui_draw_icon(c, n.icon, (r.x + static_cast<int64_t>(9LL)), iy, static_cast<int64_t>(14LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(98LL));
          } else {
            ui__ui_draw_icon(c, n.icon, (r.x + static_cast<int64_t>(9LL)), iy, static_cast<int64_t>(14LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(89LL));
          }
          text_x = (r.x + static_cast<int64_t>(28LL));
        }
        auto max_tw = ((r.w - (text_x - r.x)) - static_cast<int64_t>(10LL));
        auto shown = ui__ui_elide_text(n.text, n.font_size, false, max_tw, false);
        auto ty = (r.y + ((r.h - n.font_size) / static_cast<int64_t>(2LL)));
        if ((!shown.empty())) {
          ui__ui_draw_text(c, text_x, ty, shown, n.font_size, false, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
        }
        if ((n.checked && ui__ui_caret_visible())) {
          auto cx = text_x;
          if ((!shown.empty())) {
            cx = ((text_x + ui__ui_measure_text_scaled(shown, n.font_size, sc, false, false)) + static_cast<int64_t>(1LL));
          }
          auto ch = (n.font_size + static_cast<int64_t>(3LL));
          auto cy = (r.y + ((r.h - ch) / static_cast<int64_t>(2LL)));
          ui__ui_fill_rect(c, cx, cy, static_cast<int64_t>(1LL), ch, static_cast<int64_t>(0LL), n.fg.r, n.fg.g, n.fg.b, static_cast<int64_t>(235LL));
        }
      } else {
        if ((n.kind == ben::String("checkbox"))) {
          auto by = (r.y + ((r.h - static_cast<int64_t>(18LL)) / static_cast<int64_t>(2LL)));
          if (n.checked) {
            ui__ui_fill_rect(c, r.x, by, static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), tree.theme.accent.r, tree.theme.accent.g, tree.theme.accent.b, static_cast<int64_t>(255LL));
            auto chk_ok = ui__ui_draw_icon(c, ben::String("checkmark-symbolic|dialog-ok-apply-symbolic|checkmark"), (r.x + static_cast<int64_t>(2LL)), (by + static_cast<int64_t>(2LL)), static_cast<int64_t>(14LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
            if ((!chk_ok)) {
              ui__ui_draw_line(c, (r.x + static_cast<int64_t>(4LL)), (by + static_cast<int64_t>(9LL)), (r.x + static_cast<int64_t>(8LL)), (by + static_cast<int64_t>(13LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
              ui__ui_draw_line(c, (r.x + static_cast<int64_t>(8LL)), (by + static_cast<int64_t>(13LL)), (r.x + static_cast<int64_t>(14LL)), (by + static_cast<int64_t>(5LL)), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
            }
          } else {
            ui__ui_fill_rect(c, r.x, by, static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), static_cast<int64_t>(46LL), static_cast<int64_t>(48LL), static_cast<int64_t>(52LL), static_cast<int64_t>(255LL));
            ui__ui_stroke_rect(c, r.x, by, static_cast<int64_t>(18LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), static_cast<int64_t>(90LL), static_cast<int64_t>(92LL), static_cast<int64_t>(98LL), static_cast<int64_t>(200LL));
          }
          if ((!n.text.empty())) {
            auto ty = (r.y + ((r.h - n.font_size) / static_cast<int64_t>(2LL)));
            ui__ui_draw_text(c, (r.x + static_cast<int64_t>(26LL)), ty, n.text, n.font_size, n.bold, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
          }
        } else {
          if ((n.kind == ben::String("switch"))) {
            auto sy = (r.y + ((r.h - static_cast<int64_t>(20LL)) / static_cast<int64_t>(2LL)));
            if (n.checked) {
              ui__ui_fill_rect(c, r.x, sy, static_cast<int64_t>(36LL), static_cast<int64_t>(20LL), static_cast<int64_t>(10LL), tree.theme.accent.r, tree.theme.accent.g, tree.theme.accent.b, static_cast<int64_t>(255LL));
              ui__ui_fill_shadow(c, (r.x + static_cast<int64_t>(18LL)), (sy + static_cast<int64_t>(2LL)), static_cast<int64_t>(16LL), static_cast<int64_t>(16LL), static_cast<int64_t>(8LL), static_cast<int64_t>(2LL), static_cast<int64_t>(60LL));
              ui__ui_fill_rect(c, (r.x + static_cast<int64_t>(18LL)), (sy + static_cast<int64_t>(2LL)), static_cast<int64_t>(16LL), static_cast<int64_t>(16LL), static_cast<int64_t>(8LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
            } else {
              ui__ui_fill_rect(c, r.x, sy, static_cast<int64_t>(36LL), static_cast<int64_t>(20LL), static_cast<int64_t>(10LL), static_cast<int64_t>(58LL), static_cast<int64_t>(58LL), static_cast<int64_t>(62LL), static_cast<int64_t>(255LL));
              ui__ui_stroke_rect(c, r.x, sy, static_cast<int64_t>(36LL), static_cast<int64_t>(20LL), static_cast<int64_t>(10LL), static_cast<int64_t>(78LL), static_cast<int64_t>(78LL), static_cast<int64_t>(84LL), static_cast<int64_t>(255LL));
              ui__ui_fill_shadow(c, (r.x + static_cast<int64_t>(2LL)), (sy + static_cast<int64_t>(2LL)), static_cast<int64_t>(16LL), static_cast<int64_t>(16LL), static_cast<int64_t>(8LL), static_cast<int64_t>(2LL), static_cast<int64_t>(60LL));
              ui__ui_fill_rect(c, (r.x + static_cast<int64_t>(2LL)), (sy + static_cast<int64_t>(2LL)), static_cast<int64_t>(16LL), static_cast<int64_t>(16LL), static_cast<int64_t>(8LL), static_cast<int64_t>(250LL), static_cast<int64_t>(250LL), static_cast<int64_t>(252LL), static_cast<int64_t>(255LL));
            }
            if ((!n.text.empty())) {
              auto ty = (r.y + ((r.h - n.font_size) / static_cast<int64_t>(2LL)));
              ui__ui_draw_text(c, (r.x + static_cast<int64_t>(44LL)), ty, n.text, n.font_size, n.bold, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
            }
          } else {
            if ((n.kind == ben::String("progress"))) {
              auto pct = n.value;
              if ((pct < static_cast<int64_t>(0LL))) {
                pct = static_cast<int64_t>(0LL);
              }
              if ((pct > static_cast<int64_t>(100LL))) {
                pct = static_cast<int64_t>(100LL);
              }
              auto fw = ((r.w * pct) / static_cast<int64_t>(100LL));
              if ((fw > static_cast<int64_t>(0LL))) {
                ui__ui_fill_rect(c, r.x, r.y, fw, r.h, n.radius, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
              }
            } else {
              if ((n.kind == ben::String("meter"))) {
                auto parts = ben::str_split(n.text, ben::String("|"));
                auto segs_raw = ben::get_idx<0>(parts);
                auto overlay = ben::String("");
                if ((__ben_field_or_len(parts) > static_cast<int64_t>(1LL))) {
                  overlay = ben::get_idx<1>(parts);
                }
                ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, n.radius, n.bg.r, n.bg.g, n.bg.b, n.bg.a);
                auto cur_x = r.x;
                if ((!segs_raw.empty())) {
                  auto segs = ben::str_split(segs_raw, ben::String(";"));
                  { auto __ben_iter = segs;
                  for (const auto& sg : __ben_iter) {
                    if (sg.empty()) {
                      continue;
                    }
                    auto kv = ben::str_split(sg, ben::String(":"));
                    if ((__ben_field_or_len(kv) >= static_cast<int64_t>(2LL))) {
                      auto pct = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<0>(kv))), static_cast<int64_t>(0LL));
                      auto rgb = ben::str_split(ben::get_idx<1>(kv), ben::String(","));
                      if (((pct > static_cast<int64_t>(0LL)) && (__ben_field_or_len(rgb) >= static_cast<int64_t>(3LL)))) {
                        auto sr = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<0>(rgb))), static_cast<int64_t>(80LL));
                        auto sgc = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<1>(rgb))), static_cast<int64_t>(180LL));
                        auto sb = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<2>(rgb))), static_cast<int64_t>(100LL));
                        auto sw = ((r.w * pct) / static_cast<int64_t>(100LL));
                        if ((sw < static_cast<int64_t>(1LL))) {
                          sw = static_cast<int64_t>(1LL);
                        }
                        if (((cur_x + sw) > (r.x + r.w))) {
                          sw = ((r.x + r.w) - cur_x);
                        }
                        if ((sw > static_cast<int64_t>(0LL))) {
                          ui__ui_fill_rect(c, cur_x, r.y, sw, r.h, static_cast<int64_t>(2LL), sr, sgc, sb, static_cast<int64_t>(235LL));
                          cur_x += sw;
                        }
                      }
                    }
                  } }
                }
                if ((!overlay.empty())) {
                  auto tw = ui__ui_measure_text_mono(overlay, n.font_size);
                  auto tx = (((r.x + r.w) - tw) - static_cast<int64_t>(4LL));
                  if ((tx < (r.x + static_cast<int64_t>(4LL)))) {
                    tx = (r.x + static_cast<int64_t>(4LL));
                  }
                  auto ty = ((r.y + ((r.h - n.font_size) / static_cast<int64_t>(2LL))) + static_cast<int64_t>(1LL));
                  if ((cur_x > (tx - static_cast<int64_t>(4LL)))) {
                    ui__ui_fill_rect(c, (tx - static_cast<int64_t>(3LL)), (r.y + static_cast<int64_t>(1LL)), (tw + static_cast<int64_t>(6LL)), (r.h - static_cast<int64_t>(2LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(24LL), static_cast<int64_t>(27LL), static_cast<int64_t>(32LL), static_cast<int64_t>(165LL));
                  }
                  ui__ui_draw_text_mono(c, tx, ty, overlay, n.font_size, false, n.fg.r, n.fg.g, n.fg.b, n.fg.a);
                }
              } else {
                if ((n.kind == ben::String("sparkline"))) {
                  auto mirrored = n.checked;
                  auto mid_y = ((r.y + r.h) - static_cast<int64_t>(1LL));
                  if (mirrored) {
                    mid_y = (r.y + (r.h / static_cast<int64_t>(2LL)));
                  }
                  ui__ui_draw_line(c, r.x, mid_y, (r.x + r.w), mid_y, static_cast<int64_t>(128LL), static_cast<int64_t>(128LL), static_cast<int64_t>(128LL), static_cast<int64_t>(70LL));
                  auto series = ben::str_split(n.text, ben::String("|"));
                  auto max_v = n.value;
                  if ((max_v <= static_cast<int64_t>(0LL))) {
                    max_v = static_cast<int64_t>(1LL);
                    { auto __ben_iter = series;
                    for (const auto& ser : __ben_iter) {
                      if (ser.empty()) {
                        continue;
                      }
                      { auto __ben_iter = ben::str_split(ser, ben::String(","));
                      for (const auto& tok : __ben_iter) {
                        auto v = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(tok)), static_cast<int64_t>(0LL));
                        if ((v > max_v)) {
                          max_v = v;
                        }
                      } }
                    } }
                    max_v = ((max_v * static_cast<int64_t>(115LL)) / static_cast<int64_t>(100LL));
                    if ((max_v < static_cast<int64_t>(1LL))) {
                      max_v = static_cast<int64_t>(1LL);
                    }
                  }
                  auto span = (r.h - static_cast<int64_t>(2LL));
                  if (mirrored) {
                    span = ((r.h / static_cast<int64_t>(2LL)) - static_cast<int64_t>(2LL));
                  }
                  if ((span < static_cast<int64_t>(2LL))) {
                    span = static_cast<int64_t>(2LL);
                  }
                  int64_t si = static_cast<int64_t>(0LL);
                  while ((si < __ben_field_or_len(series))) {
                    auto ser = series[si];
                    if ((!ser.empty())) {
                      auto toks = ben::str_split(ser, ben::String(","));
                      if ((__ben_field_or_len(toks) >= static_cast<int64_t>(2LL))) {
                        auto lr = n.fg.r;
                        auto lg = n.fg.g;
                        auto lb = n.fg.b;
                        if ((si == static_cast<int64_t>(1LL))) {
                          lr = n.border.r;
                          lg = n.border.g;
                          lb = n.border.b;
                        }
                        auto down = (mirrored && (si == static_cast<int64_t>(1LL)));
                        int64_t prev_x = r.x;
                        int64_t prev_y = mid_y;
                        int64_t i = static_cast<int64_t>(0LL);
                        while ((i < __ben_field_or_len(toks))) {
                          auto v = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(toks[i])), static_cast<int64_t>(0LL));
                          if ((v < static_cast<int64_t>(0LL))) {
                            v = static_cast<int64_t>(0LL);
                          }
                          if ((v > max_v)) {
                            v = max_v;
                          }
                          auto px = (r.x + ((i * (r.w - static_cast<int64_t>(1LL))) / (__ben_field_or_len(toks) - static_cast<int64_t>(1LL))));
                          auto dy = ((v * span) / max_v);
                          auto py = (mid_y - dy);
                          if (down) {
                            py = (mid_y + dy);
                          }
                          if ((dy > static_cast<int64_t>(0LL))) {
                            auto bw = (r.w / __ben_field_or_len(toks));
                            if ((bw < static_cast<int64_t>(2LL))) {
                              bw = static_cast<int64_t>(2LL);
                            }
                            if (((px + bw) > (r.x + r.w))) {
                              bw = ((r.x + r.w) - px);
                            }
                            if ((bw > static_cast<int64_t>(0LL))) {
                              if (down) {
                                ui__ui_fill_rect(c, px, mid_y, bw, dy, static_cast<int64_t>(0LL), lr, lg, lb, static_cast<int64_t>(64LL));
                              } else {
                                ui__ui_fill_rect(c, px, py, bw, dy, static_cast<int64_t>(0LL), lr, lg, lb, static_cast<int64_t>(64LL));
                              }
                            }
                          }
                          if ((i > static_cast<int64_t>(0LL))) {
                            ui__ui_draw_line(c, prev_x, prev_y, px, py, lr, lg, lb, static_cast<int64_t>(240LL));
                            ui__ui_draw_line(c, prev_x, (prev_y + static_cast<int64_t>(1LL)), px, (py + static_cast<int64_t>(1LL)), lr, lg, lb, static_cast<int64_t>(180LL));
                          }
                          prev_x = px;
                          prev_y = py;
                          i += static_cast<int64_t>(1LL);
                        }
                      }
                    }
                    si += static_cast<int64_t>(1LL);
                  }
                } else {
                  if ((n.kind == ben::String("image"))) {
                    if ((!n.text.empty())) {
                      ui__ui_draw_image(c, n.text, r.x, r.y, r.w, r.h);
                    }
                  } else {
                    if ((n.kind == ben::String("chrome"))) {
                      auto cy = (r.y + (r.h / static_cast<int64_t>(2LL)));
                      auto mx = (r.x + static_cast<int64_t>(14LL));
                      ui__ui_draw_line(c, (mx - static_cast<int64_t>(5LL)), (cy - static_cast<int64_t>(2LL)), mx, (cy + static_cast<int64_t>(3LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                      ui__ui_draw_line(c, mx, (cy + static_cast<int64_t>(3LL)), (mx + static_cast<int64_t>(5LL)), (cy - static_cast<int64_t>(2LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                      auto ux = (r.x + static_cast<int64_t>(38LL));
                      ui__ui_draw_line(c, (ux - static_cast<int64_t>(5LL)), (cy + static_cast<int64_t>(3LL)), ux, (cy - static_cast<int64_t>(2LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                      ui__ui_draw_line(c, ux, (cy - static_cast<int64_t>(2LL)), (ux + static_cast<int64_t>(5LL)), (cy + static_cast<int64_t>(3LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                      auto cx = (r.x + static_cast<int64_t>(62LL));
                      ui__ui_draw_line(c, (cx - static_cast<int64_t>(4LL)), (cy - static_cast<int64_t>(4LL)), (cx + static_cast<int64_t>(4LL)), (cy + static_cast<int64_t>(4LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                      ui__ui_draw_line(c, (cx + static_cast<int64_t>(4LL)), (cy - static_cast<int64_t>(4LL)), (cx - static_cast<int64_t>(4LL)), (cy + static_cast<int64_t>(4LL)), static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(230LL));
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(1655);
  if ((n.kind == ben::String("scroll"))) {
    ui__ui_clip_push(c, r.x, r.y, r.w, r.h);
    auto clip_y0 = r.y;
    auto clip_y1 = (r.y + r.h);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      auto cn = tree.nodes[cid];
      auto cr = cn.rect;
      if ((((cr.y + cr.h) >= clip_y0) && (cr.y <= clip_y1))) {
        ui__ui_render_node(c, tree, cid);
      }
    } }
    ui__ui_clip_pop(c);
    auto inner_h = (r.h - (static_cast<int64_t>(2LL) * n.padding));
    auto content_h = n.align;
    if (((content_h > inner_h) && (inner_h > static_cast<int64_t>(20LL)))) {
      auto thumb_h = ((inner_h * inner_h) / content_h);
      if ((thumb_h < static_cast<int64_t>(28LL))) {
        thumb_h = static_cast<int64_t>(28LL);
      }
      auto max_scroll = (content_h - inner_h);
      auto thumb_y = (r.y + static_cast<int64_t>(4LL));
      if ((max_scroll > static_cast<int64_t>(0LL))) {
        thumb_y = ((r.y + static_cast<int64_t>(4LL)) + ((((r.h - static_cast<int64_t>(8LL)) - thumb_h) * n.value) / max_scroll));
      }
      auto mx = ui__ui_mouse_x();
      auto my = ui__ui_mouse_y();
      auto sb_hover = (((((mx >= ((r.x + r.w) - static_cast<int64_t>(20LL))) && (mx <= (r.x + r.w))) && (my >= r.y)) && (my <= (r.y + r.h))) || ui__ui_scrollbar_is_dragging());
      if (sb_hover) {
        ui__ui_fill_rect(c, ((r.x + r.w) - static_cast<int64_t>(15LL)), (r.y + static_cast<int64_t>(2LL)), static_cast<int64_t>(13LL), (r.h - static_cast<int64_t>(4LL)), static_cast<int64_t>(6LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(16LL));
        ui__ui_fill_rect(c, ((r.x + r.w) - static_cast<int64_t>(13LL)), thumb_y, static_cast<int64_t>(9LL), thumb_h, static_cast<int64_t>(5LL), static_cast<int64_t>(196LL), static_cast<int64_t>(200LL), static_cast<int64_t>(212LL), static_cast<int64_t>(215LL));
      } else {
        auto ss = ui__ui_scroll_state();
        int64_t vel_sb = static_cast<int64_t>(0LL);
        int64_t last_sb = static_cast<int64_t>(0LL);
        {
          vel_sb = ben::ffi_read_i64(ss, static_cast<int64_t>(0LL));
          last_sb = ben::ffi_read_i64(ss, static_cast<int64_t>(16LL));
        }
        int64_t sb_a = static_cast<int64_t>(0LL);
        if ((vel_sb != static_cast<int64_t>(0LL))) {
          sb_a = static_cast<int64_t>(145LL);
        } else {
          if ((last_sb > static_cast<int64_t>(0LL))) {
            auto age = (ben::os_monotonic_ms(ben::Unit{}) - last_sb);
            if ((age < static_cast<int64_t>(850LL))) {
              sb_a = static_cast<int64_t>(145LL);
            } else {
              if ((age < static_cast<int64_t>(1250LL))) {
                sb_a = ((static_cast<int64_t>(145LL) * (static_cast<int64_t>(1250LL) - age)) / static_cast<int64_t>(400LL));
              }
            }
          }
        }
        if ((sb_a > static_cast<int64_t>(4LL))) {
          ui__ui_fill_rect(c, ((r.x + r.w) - static_cast<int64_t>(8LL)), thumb_y, static_cast<int64_t>(5LL), thumb_h, static_cast<int64_t>(3LL), static_cast<int64_t>(168LL), static_cast<int64_t>(172LL), static_cast<int64_t>(182LL), sb_a);
        }
      }
    }
  } else {
    if (n.overflow_hidden) {
      ui__ui_clip_push(c, r.x, r.y, r.w, r.h);
      { auto __ben_iter = n.children;
      for (const auto& cid : __ben_iter) {
        ui__ui_render_node(c, tree, cid);
      } }
      ui__ui_clip_pop(c);
    } else {
      { auto __ben_iter = n.children;
      for (const auto& cid : __ben_iter) {
        ui__ui_render_node(c, tree, cid);
      } }
    }
  }
  BEN_TRACE_LINE(1709);
  if (((((!n.action.empty()) && n.enabled) && (n.kind != ben::String("textfield"))) && (n.action != ben::String("window:drag")))) {
    auto pp = ui_anim__press_progress(n.action);
    if ((pp > static_cast<int64_t>(0LL))) {
      auto prad = static_cast<int64_t>(6LL);
      if ((n.radius > static_cast<int64_t>(0LL))) {
        prad = n.radius;
      }
      auto fill_a = ((pp * static_cast<int64_t>(58LL)) / static_cast<int64_t>(1000LL));
      auto rim_a = ((pp * static_cast<int64_t>(105LL)) / static_cast<int64_t>(1000LL));
      if ((fill_a > static_cast<int64_t>(1LL))) {
        ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, prad, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), fill_a);
      }
      if ((rim_a > static_cast<int64_t>(2LL))) {
        ui__ui_stroke_rect(c, r.x, r.y, r.w, r.h, prad, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), rim_a);
      }
    }
  }
}

void ui___ui_render_debug_overlay(int64_t c, const UiTree& tree, int64_t node_id, int64_t px, int64_t py, int64_t pw, int64_t ph) {
  BEN_TRACE_FN("ui___ui_render_debug_overlay", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1723);
  BEN_TRACE_LINE(1724);
  auto n = tree.nodes[node_id];
  BEN_TRACE_LINE(1725);
  auto r = n.rect;
  BEN_TRACE_LINE(1726);
  if (((r.w <= static_cast<int64_t>(0LL)) || (r.h <= static_cast<int64_t>(0LL)))) {
    return;
  }
  BEN_TRACE_LINE(1728);
  auto overflow = (((pw > static_cast<int64_t>(0LL)) && (ph > static_cast<int64_t>(0LL))) && ((((r.x < px) || (r.y < py)) || ((r.x + r.w) > (px + pw))) || ((r.y + r.h) > (py + ph))));
  BEN_TRACE_LINE(1729);
  if (overflow) {
    ui__ui_stroke_rect(c, r.x, r.y, r.w, r.h, static_cast<int64_t>(0LL), static_cast<int64_t>(255LL), static_cast<int64_t>(69LL), static_cast<int64_t>(58LL), static_cast<int64_t>(220LL));
  } else {
    ui__ui_stroke_rect(c, r.x, r.y, r.w, r.h, static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(90LL));
  }
  BEN_TRACE_LINE(1733);
  if ((((n.padding > static_cast<int64_t>(0LL)) && (r.w > (n.padding * static_cast<int64_t>(2LL)))) && (r.h > (n.padding * static_cast<int64_t>(2LL))))) {
    ui__ui_stroke_rect(c, (r.x + n.padding), (r.y + n.padding), (r.w - (n.padding * static_cast<int64_t>(2LL))), (r.h - (n.padding * static_cast<int64_t>(2LL))), static_cast<int64_t>(0LL), static_cast<int64_t>(48LL), static_cast<int64_t>(209LL), static_cast<int64_t>(88LL), static_cast<int64_t>(70LL));
  }
  BEN_TRACE_LINE(1735);
  auto ix = (r.x + n.padding);
  BEN_TRACE_LINE(1736);
  auto iy = (r.y + n.padding);
  BEN_TRACE_LINE(1737);
  auto iw = (r.w - (n.padding * static_cast<int64_t>(2LL)));
  BEN_TRACE_LINE(1738);
  auto ih = (r.h - (n.padding * static_cast<int64_t>(2LL)));
  BEN_TRACE_LINE(1739);
  if ((n.kind == ben::String("scroll"))) {
    iw = static_cast<int64_t>(0LL);
    ih = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1742);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    ui___ui_render_debug_overlay(c, tree, cid, ix, iy, iw, ih);
  } }
}

void ui__ui_render_tree(int64_t c, const UiTree& tree, int64_t root_id) {
  BEN_TRACE_FN("ui__ui_render_tree", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1746);
  BEN_TRACE_LINE(1747);
  ui__ui_clip_reset(c);
  BEN_TRACE_LINE(1748);
  vulkan__batch_begin(c);
  BEN_TRACE_LINE(1749);
  ui__ui_render_node(c, tree, root_id);
  BEN_TRACE_LINE(1750);
  auto dbg = ben::or_else(ben::env_get(ben::String("BENUI_DEBUG_LAYOUT")), ben::String(""));
  BEN_TRACE_LINE(1751);
  if ((dbg == ben::String("1"))) {
    ui___ui_render_debug_overlay(c, tree, root_id, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  }
}

int64_t ui__ui_scroll_value(const UiTree& tree) {
  BEN_TRACE_FN("ui__ui_scroll_value", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1755);
  BEN_TRACE_LINE(1756);
  { auto __ben_iter = tree.nodes;
  for (const auto& n : __ben_iter) {
    if ((n.kind == ben::String("scroll"))) {
      return n.value;
    }
  } }
  BEN_TRACE_LINE(1759);
  return static_cast<int64_t>(0LL);
}

void ui___ui_shift_subtree_y(UiTree& tree, int64_t nid, int64_t dy) {
  BEN_TRACE_FN("ui___ui_shift_subtree_y", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1761);
  BEN_TRACE_LINE(1762);
  auto n = tree.nodes[nid];
  BEN_TRACE_LINE(1763);
  n.rect = Rect{n.rect.x, (n.rect.y + dy), n.rect.w, n.rect.h};
  BEN_TRACE_LINE(1764);
  tree.nodes.set(nid, n);
  BEN_TRACE_LINE(1765);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    ui___ui_shift_subtree_y(tree, cid, dy);
  } }
}

int64_t ui__ui_scroll_shift_tree(UiTree& tree, int64_t scroll_id, int64_t new_scroll_y) {
  BEN_TRACE_FN("ui__ui_scroll_shift_tree", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1769);
  BEN_TRACE_LINE(1770);
  if (((scroll_id < static_cast<int64_t>(0LL)) || (scroll_id >= __ben_field_or_len(tree.nodes)))) {
    return new_scroll_y;
  }
  BEN_TRACE_LINE(1772);
  auto n = tree.nodes[scroll_id];
  BEN_TRACE_LINE(1773);
  if ((n.kind != ben::String("scroll"))) {
    return new_scroll_y;
  }
  BEN_TRACE_LINE(1775);
  auto inner_h = (n.rect.h - (static_cast<int64_t>(2LL) * n.padding));
  BEN_TRACE_LINE(1776);
  auto content_h = n.align;
  BEN_TRACE_LINE(1777);
  auto max_scroll = (content_h - inner_h);
  BEN_TRACE_LINE(1778);
  if ((max_scroll < static_cast<int64_t>(0LL))) {
    max_scroll = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1780);
  auto clamped = new_scroll_y;
  BEN_TRACE_LINE(1781);
  if ((clamped < static_cast<int64_t>(0LL))) {
    clamped = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1783);
  if ((clamped > max_scroll)) {
    clamped = ben::move(max_scroll);
  }
  BEN_TRACE_LINE(1785);
  auto old_y = n.value;
  BEN_TRACE_LINE(1786);
  auto delta = (clamped - old_y);
  BEN_TRACE_LINE(1787);
  if ((delta != static_cast<int64_t>(0LL))) {
    n.value = clamped;
    tree.nodes.set(scroll_id, n);
    { auto __ben_iter = n.children;
    for (const auto& cid : __ben_iter) {
      ui___ui_shift_subtree_y(tree, cid, (static_cast<int64_t>(0LL) - delta));
    } }
    auto sr = n.rect;
    int64_t hi = static_cast<int64_t>(0LL);
    while ((hi < __ben_field_or_len(tree.hitboxes))) {
      auto hb = tree.hitboxes[hi];
      if (((((hb.clip.x >= sr.x) && (hb.clip.y >= sr.y)) && ((hb.clip.x + hb.clip.w) <= (sr.x + sr.w))) && ((hb.clip.y + hb.clip.h) <= (sr.y + sr.h)))) {
        hb.rect = Rect{hb.rect.x, (hb.rect.y - delta), hb.rect.w, hb.rect.h};
        tree.hitboxes.set(hi, hb);
      }
      hi += static_cast<int64_t>(1LL);
    }
  }
  BEN_TRACE_LINE(1801);
  return clamped;
}

void ui___ui_prepaint_node(UiTree& tree, int64_t nid, int64_t cx0, int64_t cy0, int64_t cx1, int64_t cy1) {
  BEN_TRACE_FN("ui___ui_prepaint_node", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1804);
  BEN_TRACE_LINE(1805);
  auto n = tree.nodes[nid];
  BEN_TRACE_LINE(1806);
  auto r = n.rect;
  BEN_TRACE_LINE(1807);
  if (((n.kind == ben::String("wrap_label")) && (r.w > static_cast<int64_t>(0LL)))) {
    auto wrap_w = (r.w - (n.padding * static_cast<int64_t>(2LL)));
    if ((n.cached_lines_w != wrap_w)) {
      n.cached_lines = ui__ui_wrap_lines(n.text, n.font_size, n.bold, wrap_w);
      n.cached_lines_w = ben::move(wrap_w);
      tree.nodes.set(nid, n);
    }
  }
  BEN_TRACE_LINE(1813);
  if (((((!n.action.empty()) && n.enabled) && (r.w > static_cast<int64_t>(0LL))) && (r.h > static_cast<int64_t>(0LL)))) {
    tree.hitboxes.push_back(Hitbox{r, Rect{cx0, cy0, (cx1 - cx0), (cy1 - cy0)}, n.action, n.radius, n.kind, n.enabled});
  }
  BEN_TRACE_LINE(1815);
  auto ncx0 = cx0;
  BEN_TRACE_LINE(1816);
  auto ncy0 = cy0;
  BEN_TRACE_LINE(1817);
  auto ncx1 = cx1;
  BEN_TRACE_LINE(1818);
  auto ncy1 = cy1;
  BEN_TRACE_LINE(1819);
  if (((n.kind == ben::String("scroll")) || n.overflow_hidden)) {
    if ((r.x > ncx0)) {
      ncx0 = r.x;
    }
    if ((r.y > ncy0)) {
      ncy0 = r.y;
    }
    if (((r.x + r.w) < ncx1)) {
      ncx1 = (r.x + r.w);
    }
    if (((r.y + r.h) < ncy1)) {
      ncy1 = (r.y + r.h);
    }
    if ((ncx1 < ncx0)) {
      ncx1 = ncx0;
    }
    if ((ncy1 < ncy0)) {
      ncy1 = ncy0;
    }
  }
  BEN_TRACE_LINE(1832);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    ui___ui_prepaint_node(tree, cid, ncx0, ncy0, ncx1, ncy1);
  } }
}

void ui__ui_prepaint(UiTree& tree, int64_t root_id, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui__ui_prepaint", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1835);
  BEN_TRACE_LINE(1836);
  tree.hitboxes = {};
  BEN_TRACE_LINE(1837);
  if (((root_id >= static_cast<int64_t>(0LL)) && (root_id < __ben_field_or_len(tree.nodes)))) {
    ui___ui_prepaint_node(tree, root_id, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), win_w, win_h);
  }
}

bool ui__ui_scrollbar_hit(const UiTree& tree, int64_t scroll_id, int64_t mx, int64_t my) {
  BEN_TRACE_FN("ui__ui_scrollbar_hit", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1841);
  BEN_TRACE_LINE(1842);
  if (((scroll_id < static_cast<int64_t>(0LL)) || (scroll_id >= __ben_field_or_len(tree.nodes)))) {
    return false;
  }
  BEN_TRACE_LINE(1844);
  auto n = tree.nodes[scroll_id];
  BEN_TRACE_LINE(1845);
  if ((n.kind != ben::String("scroll"))) {
    return false;
  }
  BEN_TRACE_LINE(1847);
  auto r = n.rect;
  BEN_TRACE_LINE(1848);
  auto inner_h = (r.h - (static_cast<int64_t>(2LL) * n.padding));
  BEN_TRACE_LINE(1849);
  auto content_h = n.align;
  BEN_TRACE_LINE(1850);
  if (((content_h <= inner_h) || (inner_h <= static_cast<int64_t>(20LL)))) {
    return false;
  }
  BEN_TRACE_LINE(1852);
  return ((((mx >= ((r.x + r.w) - static_cast<int64_t>(20LL))) && (mx <= (r.x + r.w))) && (my >= r.y)) && (my <= (r.y + r.h)));
}

int64_t ui__ui_scrollbar_thumb_offset(const UiTree& tree, int64_t scroll_id, int64_t my) {
  BEN_TRACE_FN("ui__ui_scrollbar_thumb_offset", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1854);
  BEN_TRACE_LINE(1855);
  if (((scroll_id < static_cast<int64_t>(0LL)) || (scroll_id >= __ben_field_or_len(tree.nodes)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1857);
  auto n = tree.nodes[scroll_id];
  BEN_TRACE_LINE(1858);
  auto r = n.rect;
  BEN_TRACE_LINE(1859);
  auto inner_h = (r.h - (static_cast<int64_t>(2LL) * n.padding));
  BEN_TRACE_LINE(1860);
  auto content_h = n.align;
  BEN_TRACE_LINE(1861);
  if (((content_h <= inner_h) || (inner_h <= static_cast<int64_t>(20LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1863);
  auto thumb_h = ((inner_h * inner_h) / content_h);
  BEN_TRACE_LINE(1864);
  if ((thumb_h < static_cast<int64_t>(28LL))) {
    thumb_h = static_cast<int64_t>(28LL);
  }
  BEN_TRACE_LINE(1866);
  auto max_scroll = (content_h - inner_h);
  BEN_TRACE_LINE(1867);
  auto thumb_y = (r.y + static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(1868);
  if ((max_scroll > static_cast<int64_t>(0LL))) {
    thumb_y = ((r.y + static_cast<int64_t>(4LL)) + ((((r.h - static_cast<int64_t>(8LL)) - thumb_h) * n.value) / max_scroll));
  }
  BEN_TRACE_LINE(1870);
  if (((my >= thumb_y) && (my <= (thumb_y + thumb_h)))) {
    return (my - thumb_y);
  }
  BEN_TRACE_LINE(1872);
  return (thumb_h / static_cast<int64_t>(2LL));
}

int64_t ui__ui_scrollbar_y_for_mouse(const UiTree& tree, int64_t scroll_id, int64_t my, int64_t grab_off) {
  BEN_TRACE_FN("ui__ui_scrollbar_y_for_mouse", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1874);
  BEN_TRACE_LINE(1875);
  if (((scroll_id < static_cast<int64_t>(0LL)) || (scroll_id >= __ben_field_or_len(tree.nodes)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1877);
  auto n = tree.nodes[scroll_id];
  BEN_TRACE_LINE(1878);
  auto r = n.rect;
  BEN_TRACE_LINE(1879);
  auto inner_h = (r.h - (static_cast<int64_t>(2LL) * n.padding));
  BEN_TRACE_LINE(1880);
  auto content_h = n.align;
  BEN_TRACE_LINE(1881);
  if (((content_h <= inner_h) || (inner_h <= static_cast<int64_t>(20LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1883);
  auto thumb_h = ((inner_h * inner_h) / content_h);
  BEN_TRACE_LINE(1884);
  if ((thumb_h < static_cast<int64_t>(28LL))) {
    thumb_h = static_cast<int64_t>(28LL);
  }
  BEN_TRACE_LINE(1886);
  auto track_h = ((r.h - static_cast<int64_t>(8LL)) - thumb_h);
  BEN_TRACE_LINE(1887);
  if ((track_h <= static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1889);
  auto max_scroll = (content_h - inner_h);
  BEN_TRACE_LINE(1890);
  auto pos = ((my - grab_off) - (r.y + static_cast<int64_t>(4LL)));
  BEN_TRACE_LINE(1891);
  if ((pos < static_cast<int64_t>(0LL))) {
    pos = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(1893);
  if ((pos > track_h)) {
    pos = track_h;
  }
  BEN_TRACE_LINE(1895);
  return ((pos * max_scroll) / track_h);
}

ben::String ui__ui_hit_test_node(const UiTree& tree, int64_t node_id, int64_t mx, int64_t my, int64_t cx0, int64_t cy0, int64_t cx1, int64_t cy1) {
  BEN_TRACE_FN("ui__ui_hit_test_node", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1898);
  BEN_TRACE_LINE(1899);
  auto n = tree.nodes[node_id];
  BEN_TRACE_LINE(1900);
  auto r = n.rect;
  BEN_TRACE_LINE(1901);
  if (((((mx < cx0) || (mx > cx1)) || (my < cy0)) || (my > cy1))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(1903);
  auto ncx0 = cx0;
  BEN_TRACE_LINE(1904);
  auto ncy0 = cy0;
  BEN_TRACE_LINE(1905);
  auto ncx1 = cx1;
  BEN_TRACE_LINE(1906);
  auto ncy1 = cy1;
  BEN_TRACE_LINE(1907);
  if ((n.kind == ben::String("scroll"))) {
    if ((r.x > ncx0)) {
      ncx0 = r.x;
    }
    if ((r.y > ncy0)) {
      ncy0 = r.y;
    }
    if (((r.x + r.w) < ncx1)) {
      ncx1 = (r.x + r.w);
    }
    if (((r.y + r.h) < ncy1)) {
      ncy1 = (r.y + r.h);
    }
    if (((((mx < ncx0) || (mx > ncx1)) || (my < ncy0)) || (my > ncy1))) {
      return ben::String("");
    }
  }
  BEN_TRACE_LINE(1919);
  auto ci = (__ben_field_or_len(n.children) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(1920);
  while ((ci >= static_cast<int64_t>(0LL))) {
    auto hit = ui__ui_hit_test_node(tree, n.children[ci], mx, my, ncx0, ncy0, ncx1, ncy1);
    if ((!hit.empty())) {
      return hit;
    }
    ci -= static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(1925);
  if ((!n.action.empty())) {
    if (((((mx >= r.x) && (mx <= (r.x + r.w))) && (my >= r.y)) && (my <= (r.y + r.h)))) {
      return n.action;
    }
  }
  BEN_TRACE_LINE(1928);
  return ben::String("");
}

ben::String ui__ui_hit_test(const UiTree& tree, int64_t mx, int64_t my) {
  BEN_TRACE_FN("ui__ui_hit_test", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1930);
  BEN_TRACE_LINE(1931);
  if (tree.nodes.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(1933);
  auto r = ben::get_idx<0>(tree.nodes).rect;
  BEN_TRACE_LINE(1934);
  return ui__ui_hit_test_node(tree, static_cast<int64_t>(0LL), mx, my, r.x, r.y, (r.x + r.w), (r.y + r.h));
}

Color ui__ui_rgb(int64_t r, int64_t g, int64_t b) {
  BEN_TRACE_FN("ui__ui_rgb", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1941);
  BEN_TRACE_LINE(1942);
  return ui__color_rgb(r, g, b);
}

ben::String ui__ui_icon_glyph(const ben::String& name) {
  BEN_TRACE_FN("ui__ui_icon_glyph", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1945);
  BEN_TRACE_LINE(1946);
  return [&]() -> ben::String { auto __m = (name); if (__m == ben::String("application-menu")) { return ben::String("☰");
} else if (__m == ben::String("view-refresh")) { return ben::String("↻");
} else if (__m == ben::String("media-playback-pause")) { return ben::String("⏸");
} else if (__m == ben::String("media-playback-start")) { return ben::String("▶");
} else if (__m == ben::String("help-about")) { return ben::String("?");
} else if (__m == ben::String("window-close")) { return ben::String("✕");
} else if (__m == ben::String("go-down")) { return ben::String("▾");
} else if (__m == ben::String("go-next")) { return ben::String("▸");
} else if (__m == ben::String("edit-find")) { return ben::String("⌕");
} else if (__m == ben::String("configure")) { return ben::String("⚙");
} else if (__m == ben::String("process-stop")) { return ben::String("✕");
} else if (__m == ben::String("document-properties")) { return ben::String("i");
} else { return ben::String("");
} }();
}

El ui__ui_Row(int64_t spacing, int64_t pad, int64_t height, int64_t width, int64_t flex, int64_t radius, bool has_bg, const Color& bg, const ben::String& action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Row", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1990);
  BEN_TRACE_LINE(1991);
  return El{ben::String("row"), {}, {}, {}, action, spacing, pad, width, height, flex, radius, {}, {}, {}, {}, {}, {}, {}, {}, {}, has_bg, bg, {}, {}, {}, {}, children};
}

El ui__ui_Column(int64_t spacing, int64_t pad, int64_t width, int64_t height, int64_t flex, bool has_bg, const Color& bg, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Column", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1993);
  BEN_TRACE_LINE(1994);
  return El{ben::String("column"), {}, {}, {}, {}, spacing, pad, width, height, flex, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, has_bg, bg, {}, {}, {}, {}, children};
}

El ui__ui_Scroll(int64_t scroll_y, int64_t pad, int64_t spacing, int64_t flex, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Scroll", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1996);
  BEN_TRACE_LINE(1997);
  return El{ben::String("scroll"), {}, {}, {}, {}, spacing, pad, {}, {}, flex, {}, {}, scroll_y, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, children};
}

El ui__ui_Flow(int64_t spacing, int64_t pad, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Flow", "/home/ben/src/benos/benlang/stdlib/ui.ben", 1999);
  BEN_TRACE_LINE(2000);
  return El{ben::String("flow"), {}, {}, {}, {}, spacing, pad, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, children};
}

El ui__ui_Card(int64_t pad, int64_t spacing, int64_t width, int64_t height, int64_t flex, int64_t radius, const Color& bg, const Color& border, const ben::String& action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Card", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2002);
  BEN_TRACE_LINE(2003);
  return El{ben::String("card"), {}, {}, {}, action, spacing, pad, width, height, flex, radius, {}, {}, {}, {}, {}, {}, {}, {}, {}, true, bg, {}, {}, true, border, children};
}

El ui__ui_Image(const ben::String& path, int64_t width, int64_t height, int64_t flex, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Image", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2005);
  BEN_TRACE_LINE(2006);
  return El{ben::String("image"), path, {}, {}, action, {}, {}, width, height, flex, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_Group(int64_t pad, int64_t spacing, int64_t radius, const Color& bg, const Color& border, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Group", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2008);
  BEN_TRACE_LINE(2009);
  return El{ben::String("group"), {}, {}, {}, {}, spacing, pad, {}, {}, {}, radius, {}, {}, {}, {}, {}, {}, {}, {}, {}, true, bg, {}, {}, true, border, children};
}

El ui__ui_Sheet(const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Sheet", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2011);
  BEN_TRACE_LINE(2012);
  return El{ben::String("sheet"), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, children};
}

El ui__ui_Popup(int64_t x, int64_t y, int64_t width, const ben::String& dismiss_action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Popup", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2014);
  BEN_TRACE_LINE(2015);
  return El{ben::String("popup"), {}, {}, {}, dismiss_action, y, x, width, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, children};
}

El ui__ui_ToolBar(int64_t height, int64_t pad, int64_t spacing, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_ToolBar", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2018);
  BEN_TRACE_LINE(2019);
  auto t = ui__breeze_theme();
  BEN_TRACE_LINE(2020);
  return El{ben::String("row"), {}, {}, {}, {}, spacing, pad, {}, height, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, true, t.panel, {}, {}, {}, {}, children};
}

El ui__ui_ToolButton(const ben::String& text, const ben::String& action, bool checked, int64_t width, int64_t height) {
  BEN_TRACE_FN("ui__ui_ToolButton", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2022);
  BEN_TRACE_LINE(2023);
  auto t = ui__breeze_theme();
  BEN_TRACE_LINE(2024);
  auto bg = Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
  BEN_TRACE_LINE(2025);
  auto has_bg = false;
  BEN_TRACE_LINE(2026);
  if (checked) {
    bg = Color{t.accent.r, t.accent.g, t.accent.b, static_cast<int64_t>(70LL)};
    has_bg = true;
  }
  BEN_TRACE_LINE(2029);
  return El{ben::String("button"), text, {}, {}, action, {}, static_cast<int64_t>(8LL), width, height, {}, static_cast<int64_t>(4LL), static_cast<int64_t>(12LL), {}, {}, {}, {}, {}, checked, {}, {}, has_bg, ben::move(bg), true, t.text, {}, {}, {}};
}

El ui__ui_ComboBox(const ben::String& text, const ben::String& action, int64_t width, int64_t height) {
  BEN_TRACE_FN("ui__ui_ComboBox", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2031);
  BEN_TRACE_LINE(2032);
  auto t = ui__breeze_theme();
  BEN_TRACE_LINE(2033);
  return El{ben::String("button"), (ben::to_str(text) + ben::String(" ⌄")), {}, {}, action, {}, static_cast<int64_t>(10LL), width, height, {}, (height / static_cast<int64_t>(2LL)), static_cast<int64_t>(12LL), {}, {}, {}, {}, {}, {}, {}, {}, true, t.panel, true, t.text, true, t.border, {}};
}

El ui__ui_Menu(int64_t x, int64_t y, int64_t width, const ben::String& dismiss_action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ui_Menu", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2035);
  BEN_TRACE_LINE(2037);
  auto glass_bg = Color{static_cast<int64_t>(28LL), static_cast<int64_t>(30LL), static_cast<int64_t>(36LL), static_cast<int64_t>(218LL)};
  BEN_TRACE_LINE(2038);
  auto glass_rim = Color{static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(44LL)};
  BEN_TRACE_LINE(2039);
  auto panel = El{ben::String("card"), {}, {}, {}, {}, static_cast<int64_t>(2LL), static_cast<int64_t>(6LL), width, {}, {}, static_cast<int64_t>(12LL), {}, {}, {}, {}, {}, {}, {}, {}, {}, true, ben::move(glass_bg), {}, {}, true, ben::move(glass_rim), children};
  BEN_TRACE_LINE(2040);
  return El{ben::String("popup"), {}, {}, {}, dismiss_action, y, x, width, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, [&]() { auto _v0 = ben::move(panel); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()};
}

El ui__ui_ChromeButtons() {
  BEN_TRACE_FN("ui__ui_ChromeButtons", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2043);
  BEN_TRACE_LINE(2044);
  auto fg = Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(220LL)};
  BEN_TRACE_LINE(2045);
  auto trans = Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
  BEN_TRACE_LINE(2046);
  return ui__ui_Row(static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(78LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(El{ben::String("button"), ben::String("@icon:window-minimize-symbolic|go-down-symbolic"), {}, {}, ben::String("window:minimize"), {}, static_cast<int64_t>(4LL), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), {}, static_cast<int64_t>(11LL), {}, {}, {}, {}, {}, {}, {}, true, {}, true, trans, true, fg, {}, {}, {}}, El{ben::String("button"), ben::String("@icon:window-maximize-symbolic|go-up-symbolic"), {}, {}, ben::String("window:maximize"), {}, static_cast<int64_t>(4LL), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), {}, static_cast<int64_t>(11LL), {}, {}, {}, {}, {}, {}, {}, true, {}, true, trans, true, fg, {}, {}, {}}, El{ben::String("button"), ben::String("@icon:window-close-symbolic|window-close"), {}, {}, ben::String("window:close"), {}, static_cast<int64_t>(4LL), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), {}, static_cast<int64_t>(11LL), {}, {}, {}, {}, {}, {}, {}, true, {}, true, trans, true, fg, {}, {}, {}}));
}

El ui__ui_MenuItem(const ben::String& text, const ben::String& action, bool checked) {
  BEN_TRACE_FN("ui__ui_MenuItem", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2052);
  BEN_TRACE_LINE(2053);
  auto t = ui__breeze_theme();
  BEN_TRACE_LINE(2054);
  auto label = (ben::String("  ") + ben::to_str(text));
  BEN_TRACE_LINE(2055);
  if (checked) {
    label = (ben::String("✓ ") + ben::to_str(text));
  }
  BEN_TRACE_LINE(2057);
  auto trans = Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)};
  BEN_TRACE_LINE(2058);
  return El{ben::String("button"), ben::move(label), {}, {}, action, {}, static_cast<int64_t>(10LL), {}, static_cast<int64_t>(28LL), {}, static_cast<int64_t>(7LL), static_cast<int64_t>(12LL), {}, {}, {}, (-static_cast<int64_t>(1LL)), {}, {}, true, {}, true, ben::move(trans), true, t.text, {}, {}, {}};
}

El ui__ui_MenuSeparator() {
  BEN_TRACE_FN("ui__ui_MenuSeparator", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2060);
  BEN_TRACE_LINE(2061);
  return El{ben::String("divider"), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_TabButton(const ben::String& text, const ben::String& action, bool checked, int64_t width) {
  BEN_TRACE_FN("ui__ui_TabButton", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2063);
  BEN_TRACE_LINE(2064);
  auto t = ui__breeze_theme();
  BEN_TRACE_LINE(2065);
  auto bg = t.bg;
  BEN_TRACE_LINE(2066);
  if (checked) {
    bg = t.panel;
  }
  BEN_TRACE_LINE(2068);
  return El{ben::String("button"), text, {}, {}, action, {}, static_cast<int64_t>(10LL), width, static_cast<int64_t>(28LL), {}, static_cast<int64_t>(4LL), static_cast<int64_t>(12LL), {}, checked, {}, {}, {}, checked, {}, {}, true, ben::move(bg), true, t.text, {}, {}, {}};
}

int64_t ui__ui_listview_first_row(int64_t scroll_y, int64_t row_h) {
  BEN_TRACE_FN("ui__ui_listview_first_row", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2071);
  BEN_TRACE_LINE(2072);
  if (((row_h <= static_cast<int64_t>(0LL)) || (scroll_y <= static_cast<int64_t>(0LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(2074);
  return (scroll_y / row_h);
}

int64_t ui__ui_listview_last_row(int64_t scroll_y, int64_t viewport_h, int64_t row_h, int64_t total_count) {
  BEN_TRACE_FN("ui__ui_listview_last_row", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2076);
  BEN_TRACE_LINE(2077);
  if (((row_h <= static_cast<int64_t>(0LL)) || (total_count <= static_cast<int64_t>(0LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(2079);
  auto first = ui__ui_listview_first_row(scroll_y, row_h);
  BEN_TRACE_LINE(2080);
  auto last = ((first + (viewport_h / row_h)) + static_cast<int64_t>(3LL));
  BEN_TRACE_LINE(2081);
  if ((last > total_count)) {
    last = total_count;
  }
  BEN_TRACE_LINE(2083);
  return last;
}

El ui__ui_listview_top_spacer(int64_t first_row, int64_t row_h) {
  BEN_TRACE_FN("ui__ui_listview_top_spacer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2085);
  BEN_TRACE_LINE(2086);
  auto h = (first_row * row_h);
  BEN_TRACE_LINE(2087);
  return El{ben::String("row"), {}, {}, {}, {}, {}, {}, {}, ben::move(h), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_listview_bottom_spacer(int64_t last_row, int64_t total_count, int64_t row_h) {
  BEN_TRACE_FN("ui__ui_listview_bottom_spacer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2089);
  BEN_TRACE_LINE(2090);
  auto rem = (total_count - last_row);
  BEN_TRACE_LINE(2091);
  auto h = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(2092);
  if ((rem > static_cast<int64_t>(0LL))) {
    h = (rem * row_h);
  }
  BEN_TRACE_LINE(2094);
  return El{ben::String("row"), {}, {}, {}, {}, {}, {}, {}, h, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_Label(const ben::String& text, int64_t size, bool bold, bool mono, int64_t width, int64_t height, int64_t flex, int64_t align, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Label", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2096);
  BEN_TRACE_LINE(2097);
  return El{ben::String("label"), text, {}, {}, action, {}, {}, width, height, flex, {}, size, {}, bold, mono, align, {}, {}, {}, {}, {}, {}, true, fg, {}, {}, {}};
}

El ui__ui_WrapLabel(const ben::String& text, int64_t size, bool bold, const Color& fg) {
  BEN_TRACE_FN("ui__ui_WrapLabel", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2099);
  BEN_TRACE_LINE(2100);
  return El{ben::String("wrap_label"), text, {}, {}, {}, {}, {}, {}, {}, {}, {}, size, {}, bold, {}, {}, {}, {}, {}, {}, {}, {}, true, fg, {}, {}, {}};
}

El ui__ui_Icon(const ben::String& name, int64_t width, int64_t height, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Icon", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2102);
  BEN_TRACE_LINE(2103);
  return El{ben::String("label"), (ben::String("@icon:") + ben::to_str(name)), {}, {}, action, {}, {}, width, height, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, true, fg, {}, {}, {}};
}

El ui__ui_Button(const ben::String& text, int64_t width, int64_t height, int64_t pad, int64_t radius, int64_t size, bool bold, bool primary, bool enabled, bool has_bg, const Color& bg, bool has_fg, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Button", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2105);
  BEN_TRACE_LINE(2106);
  return El{ben::String("button"), text, {}, {}, action, {}, pad, width, height, {}, radius, size, {}, bold, {}, {}, {}, primary, enabled, {}, has_bg, bg, has_fg, fg, {}, {}, {}};
}

El ui__ui_Switch(const ben::String& label, bool checked, int64_t width, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Switch", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2108);
  BEN_TRACE_LINE(2109);
  return El{ben::String("switch"), label, {}, {}, action, {}, {}, width, {}, {}, {}, {}, {}, {}, {}, {}, checked, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_Checkbox(const ben::String& label, bool checked, int64_t width, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_Checkbox", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2111);
  BEN_TRACE_LINE(2112);
  return El{ben::String("checkbox"), label, {}, {}, action, {}, {}, width, {}, {}, {}, {}, {}, {}, {}, {}, checked, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_TextField(const ben::String& text, const ben::String& placeholder, bool focused, int64_t width, const ben::String& action, const ben::String& icon, int64_t flex) {
  BEN_TRACE_FN("ui__ui_TextField", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2114);
  BEN_TRACE_LINE(2115);
  return El{ben::String("textfield"), text, placeholder, icon, action, {}, {}, width, {}, flex, {}, {}, {}, {}, {}, {}, {}, {}, {}, focused, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_Progress(int64_t value, int64_t height) {
  BEN_TRACE_FN("ui__ui_Progress", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2117);
  BEN_TRACE_LINE(2118);
  return El{ben::String("progress"), {}, {}, {}, {}, {}, {}, {}, height, {}, {}, {}, value, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_MeterBar(const ben::String& spec, int64_t height, int64_t flex, int64_t size, const Color& bg, const Color& fg) {
  BEN_TRACE_FN("ui__ui_MeterBar", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2120);
  BEN_TRACE_LINE(2121);
  return El{ben::String("meter"), spec, {}, {}, {}, {}, {}, {}, height, flex, {}, size, {}, {}, {}, {}, {}, {}, {}, {}, true, bg, true, fg, {}, {}, {}};
}

El ui__ui_Sparkline(const ben::String& series, int64_t height, int64_t max_val, bool mirrored, const Color& fg, const Color& fg2) {
  BEN_TRACE_FN("ui__ui_Sparkline", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2123);
  BEN_TRACE_LINE(2124);
  return El{ben::String("sparkline"), series, {}, {}, {}, {}, {}, {}, height, {}, {}, {}, max_val, {}, {}, {}, mirrored, {}, {}, {}, {}, {}, true, fg, true, fg2, {}};
}

El ui__ui_Spacer(int64_t flex) {
  BEN_TRACE_FN("ui__ui_Spacer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2126);
  BEN_TRACE_LINE(2127);
  return El{ben::String("spacer"), {}, {}, {}, {}, {}, {}, {}, {}, flex, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

El ui__ui_Divider() {
  BEN_TRACE_FN("ui__ui_Divider", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2129);
  BEN_TRACE_LINE(2130);
  return El{ben::String("divider"), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

int64_t ui__ui_mount(UiTree& t, const El& el) {
  BEN_TRACE_FN("ui__ui_mount", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2133);
  BEN_TRACE_LINE(2134);
  int64_t id = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(2135);
  if ((el.kind == ben::String("row"))) {
    id = ui__ui_row(t, el.spacing, el.pad, el.height, el.flex);
    if ((el.width > static_cast<int64_t>(0LL))) {
      auto n = t.nodes[id];
      n.fixed_w = el.width;
      t.nodes.set(id, n);
    }
    if (el.has_bg) {
      ui__ui_set_bg(t, id, el.bg);
    }
    if ((el.radius > static_cast<int64_t>(0LL))) {
      ui__ui_set_radius(t, id, el.radius);
    }
    if ((!el.action.empty())) {
      ui__ui_set_action(t, id, el.action);
    }
    { auto __ben_iter = el.children;
    for (const auto& c : __ben_iter) {
      auto cid = ui__ui_mount(t, c);
      ui__ui_append(t, id, cid);
    } }
  } else {
    if ((el.kind == ben::String("column"))) {
      id = ui__ui_column(t, el.spacing, el.pad, el.width, el.flex);
      if ((el.height > static_cast<int64_t>(0LL))) {
        auto n = t.nodes[id];
        n.fixed_h = el.height;
        t.nodes.set(id, n);
      }
      if (el.has_bg) {
        ui__ui_set_bg(t, id, el.bg);
      }
      { auto __ben_iter = el.children;
      for (const auto& c : __ben_iter) {
        auto cid = ui__ui_mount(t, c);
        ui__ui_append(t, id, cid);
      } }
    } else {
      if ((el.kind == ben::String("scroll"))) {
        id = ui__ui_scroll(t, el.value, el.pad, el.spacing, el.flex);
        { auto __ben_iter = el.children;
        for (const auto& c : __ben_iter) {
          auto cid = ui__ui_mount(t, c);
          ui__ui_append(t, id, cid);
        } }
      } else {
        if ((el.kind == ben::String("flow"))) {
          id = ui__ui_flow(t, el.spacing, el.pad);
          { auto __ben_iter = el.children;
          for (const auto& c : __ben_iter) {
            auto cid = ui__ui_mount(t, c);
            ui__ui_append(t, id, cid);
          } }
        } else {
          if ((el.kind == ben::String("card"))) {
            id = ui__ui_card(t, el.pad, el.spacing, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), el.radius);
            if ((((el.width > static_cast<int64_t>(0LL)) || (el.height > static_cast<int64_t>(0LL))) || (el.flex > static_cast<int64_t>(0LL)))) {
              auto n = t.nodes[id];
              if ((el.width > static_cast<int64_t>(0LL))) {
                n.fixed_w = el.width;
              }
              if ((el.height > static_cast<int64_t>(0LL))) {
                n.fixed_h = el.height;
              }
              if ((el.flex > static_cast<int64_t>(0LL))) {
                n.flex = el.flex;
              }
              t.nodes.set(id, n);
            }
            if (el.has_bg) {
              ui__ui_set_bg(t, id, el.bg);
            }
            if (el.has_border) {
              ui__ui_set_border(t, id, el.border);
            }
            if ((!el.action.empty())) {
              ui__ui_set_action(t, id, el.action);
            }
            { auto __ben_iter = el.children;
            for (const auto& c : __ben_iter) {
              auto cid = ui__ui_mount(t, c);
              ui__ui_append(t, id, cid);
            } }
          } else {
            if ((el.kind == ben::String("group"))) {
              id = ui__ui_card(t, el.pad, el.spacing, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), el.radius);
              if (el.has_bg) {
                ui__ui_set_bg(t, id, el.bg);
              }
              if (el.has_border) {
                ui__ui_set_border(t, id, el.border);
              }
              int64_t i = static_cast<int64_t>(0LL);
              while ((i < __ben_field_or_len(el.children))) {
                if ((i > static_cast<int64_t>(0LL))) {
                  ui__ui_append(t, id, ui__ui_divider(t, false));
                }
                auto cid = ui__ui_mount(t, el.children[i]);
                ui__ui_append(t, id, cid);
                i = (i + static_cast<int64_t>(1LL));
              }
            } else {
              if ((el.kind == ben::String("sheet"))) {
                id = ui__ui_sheet_backdrop(t);
                { auto __ben_iter = el.children;
                for (const auto& c : __ben_iter) {
                  auto cid = ui__ui_mount(t, c);
                  ui__ui_append(t, id, cid);
                } }
              } else {
                if ((el.kind == ben::String("popup"))) {
                  id = ui__ui_add_node(t, ben::String("popup"), ben::String(""), el.width, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), el.pad, el.spacing, static_cast<int64_t>(0LL));
                  ui__ui_set_action(t, id, el.action);
                  { auto __ben_iter = el.children;
                  for (const auto& c : __ben_iter) {
                    auto cid = ui__ui_mount(t, c);
                    ui__ui_append(t, id, cid);
                  } }
                } else {
                  if ((el.kind == ben::String("label"))) {
                    id = ui__ui_label(t, el.text, el.width, el.height, el.flex);
                    ui__ui_set_font(t, id, el.size, el.bold);
                    if (el.mono) {
                      auto n = t.nodes[id];
                      n.mono = true;
                      t.nodes.set(id, n);
                    }
                    if (el.has_fg) {
                      ui__ui_set_fg(t, id, el.fg);
                    }
                    if ((el.align != static_cast<int64_t>(0LL))) {
                      ui__ui_set_align(t, id, el.align);
                    }
                    if ((!el.action.empty())) {
                      ui__ui_set_action(t, id, el.action);
                    }
                  } else {
                    if ((el.kind == ben::String("wrap_label"))) {
                      id = ui__ui_wrap_label(t, el.text, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
                      ui__ui_set_font(t, id, el.size, el.bold);
                      if (el.has_fg) {
                        ui__ui_set_fg(t, id, el.fg);
                      }
                    } else {
                      if ((el.kind == ben::String("button"))) {
                        id = ui__ui_pill_button(t, el.text, el.width, el.height, el.primary, el.enabled, el.action);
                        auto n = t.nodes[id];
                        if ((el.pad >= static_cast<int64_t>(0LL))) {
                          n.padding = el.pad;
                        }
                        if ((el.radius > static_cast<int64_t>(0LL))) {
                          n.radius = el.radius;
                        }
                        if ((el.align < static_cast<int64_t>(0LL))) {
                          n.align = static_cast<int64_t>(0LL);
                        } else {
                          if ((el.align > static_cast<int64_t>(0LL))) {
                            n.align = el.align;
                          }
                        }
                        t.nodes.set(id, n);
                        if (el.has_bg) {
                          ui__ui_set_bg(t, id, el.bg);
                        }
                        if (el.has_fg) {
                          ui__ui_set_fg(t, id, el.fg);
                        }
                        if (el.has_border) {
                          ui__ui_set_border(t, id, el.border);
                        }
                        if ((el.size > static_cast<int64_t>(0LL))) {
                          ui__ui_set_font(t, id, el.size, el.bold);
                        } else {
                          ui__ui_set_font(t, id, static_cast<int64_t>(13LL), el.bold);
                        }
                      } else {
                        if ((el.kind == ben::String("switch"))) {
                          id = ui__ui_switch(t, el.text, el.checked, el.width, el.action);
                        } else {
                          if ((el.kind == ben::String("checkbox"))) {
                            id = ui__ui_checkbox(t, el.text, el.checked, el.action);
                            if ((el.width > static_cast<int64_t>(0LL))) {
                              auto n = t.nodes[id];
                              n.fixed_w = el.width;
                              t.nodes.set(id, n);
                            }
                          } else {
                            if ((el.kind == ben::String("textfield"))) {
                              id = ui__ui_textfield(t, el.text, el.placeholder, el.focused, el.action, el.icon);
                              auto n = t.nodes[id];
                              if ((el.flex > static_cast<int64_t>(0LL))) {
                                n.flex = el.flex;
                                n.fixed_w = static_cast<int64_t>(0LL);
                              } else {
                                if ((el.width > static_cast<int64_t>(0LL))) {
                                  n.fixed_w = el.width;
                                }
                              }
                              if ((el.height > static_cast<int64_t>(0LL))) {
                                n.fixed_h = el.height;
                                n.radius = (el.height / static_cast<int64_t>(2LL));
                              }
                              t.nodes.set(id, n);
                            } else {
                              if ((el.kind == ben::String("progress"))) {
                                id = ui__ui_progress(t, el.value, el.height);
                              } else {
                                if ((el.kind == ben::String("meter"))) {
                                  id = ui__ui_add_node(t, ben::String("meter"), el.text, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
                                  auto n = t.nodes[id];
                                  n.fixed_h = el.height;
                                  n.flex = el.flex;
                                  n.radius = static_cast<int64_t>(3LL);
                                  n.font_size = el.size;
                                  n.bg = el.bg;
                                  n.fg = el.fg;
                                  t.nodes.set(id, n);
                                } else {
                                  if ((el.kind == ben::String("sparkline"))) {
                                    id = ui__ui_add_node(t, ben::String("sparkline"), el.text, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
                                    auto n = t.nodes[id];
                                    n.fixed_h = el.height;
                                    n.flex = static_cast<int64_t>(1LL);
                                    n.value = el.value;
                                    n.checked = el.checked;
                                    n.fg = el.fg;
                                    n.border = el.border;
                                    t.nodes.set(id, n);
                                  } else {
                                    if ((el.kind == ben::String("spacer"))) {
                                      id = ui__ui_spacer(t, el.flex);
                                    } else {
                                      if ((el.kind == ben::String("divider"))) {
                                        id = ui__ui_divider(t, false);
                                      } else {
                                        if ((el.kind == ben::String("image"))) {
                                          id = ui__ui_add_node(t, ben::String("image"), el.text, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
                                          auto n = t.nodes[id];
                                          n.fixed_w = el.width;
                                          n.fixed_h = el.height;
                                          n.flex = el.flex;
                                          n.action = el.action;
                                          t.nodes.set(id, n);
                                        }
                                      }
                                    }
                                  }
                                }
                              }
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(2309);
  return id;
}

UiTree ui__ui_build_themed(const El& root_el, const Theme& theme, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui__ui_build_themed", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2312);
  BEN_TRACE_LINE(2313);
  auto t = ui__ui_tree_new(theme);
  BEN_TRACE_LINE(2314);
  auto root_id = ui__ui_mount(t, root_el);
  BEN_TRACE_LINE(2315);
  ui__ui_layout(t, root_id, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), win_w, win_h);
  BEN_TRACE_LINE(2316);
  ui__ui_prepaint(t, root_id, win_w, win_h);
  BEN_TRACE_LINE(2317);
  return t;
}

UiTree ui__ui_build(const El& root_el, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui__ui_build", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2319);
  BEN_TRACE_LINE(2320);
  return ui__ui_build_themed(root_el, ui__breeze_theme(), win_w, win_h);
}

void ui___ui_render_menu_item_lit(int64_t c, const UiTree& tree, int64_t node_id) {
  BEN_TRACE_FN("ui___ui_render_menu_item_lit", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2324);
  BEN_TRACE_LINE(2325);
  auto n = tree.nodes[node_id];
  BEN_TRACE_LINE(2326);
  auto r = n.rect;
  BEN_TRACE_LINE(2327);
  auto rad = static_cast<int64_t>(9LL);
  BEN_TRACE_LINE(2328);
  if ((n.radius > static_cast<int64_t>(0LL))) {
    rad = n.radius;
  }
  BEN_TRACE_LINE(2330);
  if ((tree.theme.bg.r < static_cast<int64_t>(128LL))) {
    ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
  } else {
    ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(0LL), static_cast<int64_t>(122LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
  }
  BEN_TRACE_LINE(2334);
  { auto __ben_iter = n.children;
  for (const auto& cid : __ben_iter) {
    auto cn = tree.nodes[cid];
    auto cr = cn.rect;
    if ((((cr.w <= static_cast<int64_t>(0LL)) || (cr.h <= static_cast<int64_t>(0LL))) || cn.text.empty())) {
      continue;
    }
    if (ben::str_starts_with(cn.text, ben::String("@icon:"))) {
      auto raw_name = ben::ben_slice(cn.text, static_cast<int64_t>(6LL), static_cast<int64_t>(cn.text.size()));
      auto isz = cr.w;
      if ((cr.h < isz)) {
        isz = cr.h;
      }
      if ((isz > static_cast<int64_t>(16LL))) {
        isz = static_cast<int64_t>(16LL);
      }
      if ((isz < static_cast<int64_t>(10LL))) {
        isz = static_cast<int64_t>(10LL);
      }
      auto ix = (cr.x + ((cr.w - isz) / static_cast<int64_t>(2LL)));
      auto iy = (cr.y + ((cr.h - isz) / static_cast<int64_t>(2LL)));
      (void)(ui__ui_draw_icon(c, raw_name, ix, iy, isz, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)));
    } else {
      auto sc_m = ui_canvas__canvas_scale(c);
      auto max_tw = (cr.w - (cn.padding * static_cast<int64_t>(2LL)));
      auto shown = ui__ui_elide_text(cn.text, cn.font_size, cn.bold, max_tw, cn.mono);
      auto tx = (cr.x + cn.padding);
      if ((cn.align == static_cast<int64_t>(1LL))) {
        auto ipk = ui_canvas__measure_text_ink_packed(shown, cn.font_size, sc_m, cn.bold, cn.mono);
        auto ink_w = (ipk / static_cast<int64_t>(65536LL));
        auto ink_min = ((ipk % static_cast<int64_t>(65536LL)) - static_cast<int64_t>(32768LL));
        tx = ((cr.x + ((cr.w - ink_w) / static_cast<int64_t>(2LL))) - ink_min);
      } else {
        if ((cn.align == static_cast<int64_t>(2LL))) {
          auto tw = ui__ui_measure_text_scaled(shown, cn.font_size, sc_m, cn.bold, cn.mono);
          tx = (((cr.x + cr.w) - tw) - cn.padding);
        }
      }
      auto ty = (cr.y + ((((cr.h * static_cast<int64_t>(100LL)) - (cn.font_size * static_cast<int64_t>(96LL))) + static_cast<int64_t>(100LL)) / static_cast<int64_t>(200LL)));
      ui__ui_draw_text(c, tx, ty, shown, cn.font_size, cn.bold, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
    }
  } }
}

void ui__ui_render_tree_hovered(int64_t c, const UiTree& tree, const ben::String& hovered_action) {
  BEN_TRACE_FN("ui__ui_render_tree_hovered", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2369);
  BEN_TRACE_LINE(2370);
  ui__ui_render_tree(c, tree, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(2371);
  if (((((hovered_action.empty() || (hovered_action == ben::String("window:drag"))) || (hovered_action == ben::String("menu:close"))) || (hovered_action == ben::String("popup:close"))) || (hovered_action == ben::String("sheet:backdrop")))) {
    return;
  }
  BEN_TRACE_LINE(2373);
  if ((!tree.hitboxes.empty())) {
    int64_t hi = (__ben_field_or_len(tree.hitboxes) - static_cast<int64_t>(1LL));
    while ((hi >= static_cast<int64_t>(0LL))) {
      auto hb = tree.hitboxes[hi];
      if (((((hb.action == hovered_action) && hb.enabled) && (hb.rect.w > static_cast<int64_t>(0LL))) && (hb.rect.h > static_cast<int64_t>(0LL)))) {
        if ((hb.kind == ben::String("textfield"))) {
          return;
        }
        auto r = hb.rect;
        auto rad = static_cast<int64_t>(6LL);
        if ((hb.radius > static_cast<int64_t>(0LL))) {
          rad = hb.radius;
        }
        ui__ui_clip_push(c, hb.clip.x, hb.clip.y, hb.clip.w, hb.clip.h);
        auto menu_lit = false;
        if ((((hb.kind == ben::String("row")) && (hb.radius >= static_cast<int64_t>(8LL))) && (hb.radius <= static_cast<int64_t>(10LL)))) {
          int64_t ni = (__ben_field_or_len(tree.nodes) - static_cast<int64_t>(1LL));
          while ((ni >= static_cast<int64_t>(0LL))) {
            auto nd = tree.nodes[ni];
            if ((((((((nd.kind == ben::String("row")) && (nd.action == hovered_action)) && (nd.bg.a == static_cast<int64_t>(0LL))) && (nd.rect.x == r.x)) && (nd.rect.y == r.y)) && (nd.rect.w == r.w)) && (nd.rect.h == r.h))) {
              ui___ui_render_menu_item_lit(c, tree, ni);
              menu_lit = true;
              break;
            }
            ni -= static_cast<int64_t>(1LL);
          }
        }
        if ((!menu_lit)) {
          if ((hovered_action == ben::String("window:close"))) {
            ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(218LL), static_cast<int64_t>(68LL), static_cast<int64_t>(83LL), static_cast<int64_t>(195LL));
          } else {
            ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(20LL));
          }
        }
        ui__ui_clip_pop(c);
        return;
      }
      hi -= static_cast<int64_t>(1LL);
    }
  }
  BEN_TRACE_LINE(2404);
  { auto __ben_iter = tree.nodes;
  for (const auto& n : __ben_iter) {
    if (((((n.action == hovered_action) && n.enabled) && (n.rect.w > static_cast<int64_t>(0LL))) && (n.rect.h > static_cast<int64_t>(0LL)))) {
      if ((n.kind == ben::String("textfield"))) {
        break;
      }
      auto r = n.rect;
      auto rad = static_cast<int64_t>(6LL);
      if ((n.radius > static_cast<int64_t>(0LL))) {
        rad = n.radius;
      }
      if (((((n.kind == ben::String("row")) && (n.bg.a == static_cast<int64_t>(0LL))) && (n.radius >= static_cast<int64_t>(8LL))) && (n.radius <= static_cast<int64_t>(10LL)))) {
        ui___ui_render_menu_item_lit(c, tree, n.id);
      } else {
        if ((hovered_action == ben::String("window:close"))) {
          ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(218LL), static_cast<int64_t>(68LL), static_cast<int64_t>(83LL), static_cast<int64_t>(195LL));
        } else {
          ui__ui_fill_rect(c, r.x, r.y, r.w, r.h, rad, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(20LL));
        }
      }
      break;
    }
  } }
}

SignalBool ui__signal_bool(bool init) {
  BEN_TRACE_FN("ui__signal_bool", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2426);
  BEN_TRACE_LINE(2427);
  return SignalBool{init, static_cast<int64_t>(1LL)};
}

bool ui__signal_set_bool(SignalBool& s, bool v) {
  BEN_TRACE_FN("ui__signal_set_bool", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2429);
  BEN_TRACE_LINE(2430);
  if ((s.value != v)) {
    s.value = v;
    s.version = (s.version + static_cast<int64_t>(1LL));
    return true;
  }
  BEN_TRACE_LINE(2434);
  return false;
}

ben::String ui__ui_render_tui(const UiTree& tree, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("ui__ui_render_tui", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2438);
  BEN_TRACE_LINE(2439);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(2440);
  out.push_back(ben::String("x1b[2Jx1b[H"));
  BEN_TRACE_LINE(2441);
  int64_t row = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(2442);
  { auto __ben_iter = tree.nodes;
  for (const auto& n : __ben_iter) {
    if ((row > rows)) {
      break;
    }
    if (((n.kind == ben::String("label")) || (n.kind == ben::String("wrap_label")))) {
      if ((!n.text.empty())) {
        out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H") + ben::to_str(n.text)));
        row += static_cast<int64_t>(1LL);
      }
    } else {
      if (((n.kind == ben::String("button")) || (n.kind == ben::String("pill_button")))) {
        out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H[ ") + ben::to_str(n.text) + ben::String(" ]")));
        row += static_cast<int64_t>(1LL);
      } else {
        if ((n.kind == ben::String("checkbox"))) {
          auto mark = ben::String(" ");
          if (n.checked) {
            mark = ben::String("x");
          }
          out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H[") + ben::to_str(mark) + ben::String("] ") + ben::to_str(n.text)));
          row += static_cast<int64_t>(1LL);
        } else {
          if ((n.kind == ben::String("switch"))) {
            auto st = ben::String("OFF");
            if (n.checked) {
              st = ben::String("ON");
            }
            out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H(") + ben::to_str(st) + ben::String(") ") + ben::to_str(n.text)));
            row += static_cast<int64_t>(1LL);
          } else {
            if ((n.kind == ben::String("progress"))) {
              auto filled = (n.value / static_cast<int64_t>(5LL));
              if ((filled < static_cast<int64_t>(0LL))) {
                filled = static_cast<int64_t>(0LL);
              }
              if ((filled > static_cast<int64_t>(20LL))) {
                filled = static_cast<int64_t>(20LL);
              }
              auto bar = ben::String("");
              int64_t bi = static_cast<int64_t>(0LL);
              while ((bi < static_cast<int64_t>(20LL))) {
                if ((bi < filled)) {
                  bar += ben::String("#");
                } else {
                  bar += ben::String("-");
                }
                bi += static_cast<int64_t>(1LL);
              }
              out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H[") + ben::to_str(bar) + ben::String("] ") + ben::to_str(n.value) + ben::String("%")));
              row += static_cast<int64_t>(1LL);
            } else {
              if ((n.kind == ben::String("divider"))) {
                out.push_back((ben::String("x1b[") + ben::to_str(row) + ben::String(";2H----------------------------------------")));
                row += static_cast<int64_t>(1LL);
              }
            }
          }
        }
      }
    }
  } }
  BEN_TRACE_LINE(2483);
  return string__join(out, ben::String(""));
}

ben::String ui__ui_render_html(const UiTree& tree, const ben::String& title) {
  BEN_TRACE_FN("ui__ui_render_html", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2487);
  BEN_TRACE_LINE(2488);
  ben::Array<ben::String> items;
  BEN_TRACE_LINE(2489);
  { auto __ben_iter = tree.nodes;
  for (const auto& n : __ben_iter) {
    auto r = n.rect;
    if (((n.kind == ben::String("label")) || (n.kind == ben::String("wrap_label")))) {
      items.push_back((ben::String("<div class=\"ben-label\" style=\"position:absolute;left:") + ben::to_str(r.x) + ben::String("px;top:") + ben::to_str(r.y) + ben::String("px;width:") + ben::to_str(r.w) + ben::String("px;height:") + ben::to_str(r.h) + ben::String("px\">") + ben::to_str(n.text) + ben::String("</div>")));
    } else {
      if (((n.kind == ben::String("button")) || (n.kind == ben::String("pill_button")))) {
        items.push_back((ben::String("<button class=\"ben-btn\" data-action=\"") + ben::to_str(n.action) + ben::String("\" style=\"position:absolute;left:") + ben::to_str(r.x) + ben::String("px;top:") + ben::to_str(r.y) + ben::String("px;width:") + ben::to_str(r.w) + ben::String("px;height:") + ben::to_str(r.h) + ben::String("px\">") + ben::to_str(n.text) + ben::String("</button>")));
      } else {
        if (((n.kind == ben::String("checkbox")) || (n.kind == ben::String("switch")))) {
          auto chk = ben::String("");
          if (n.checked) {
            chk = ben::String(" checked");
          }
          items.push_back((ben::String("<label style=\"position:absolute;left:") + ben::to_str(r.x) + ben::String("px;top:") + ben::to_str(r.y) + ben::String("px\"><input type=\"checkbox\"") + ben::to_str(chk) + ben::String(" data-action=\"") + ben::to_str(n.action) + ben::String("\"> ") + ben::to_str(n.text) + ben::String("</label>")));
        } else {
          if ((n.kind == ben::String("progress"))) {
            items.push_back((ben::String("<progress value=\"") + ben::to_str(n.value) + ben::String("\" max=\"100\" style=\"position:absolute;left:") + ben::to_str(r.x) + ben::String("px;top:") + ben::to_str(r.y) + ben::String("px;width:") + ben::to_str(r.w) + ben::String("px;height:") + ben::to_str(r.h) + ben::String("px\"></progress>")));
          }
        }
      }
    }
  } }
  BEN_TRACE_LINE(2502);
  auto body = string__join(items, ben::String("\n"));
  BEN_TRACE_LINE(2503);
  return (ben::String("<!doctype html><html><head><meta charset=\"utf-8\"><title>") + ben::to_str(title) + ben::String("</title><style>body{background:#1b1e23;color:#eff0f1;font-family:system-ui,sans-serif;margin:0;position:relative}</style></head><body>\n") + ben::to_str(body) + ben::String("\n</body></html>"));
}

ben::String ui__ui_dump_layout_json(const UiTree& tree) {
  BEN_TRACE_FN("ui__ui_dump_layout_json", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2505);
  BEN_TRACE_LINE(2506);
  ben::Array<ben::String> items;
  BEN_TRACE_LINE(2507);
  { auto __ben_iter = tree.nodes;
  for (const auto& n : __ben_iter) {
    auto r = n.rect;
    items.push_back((ben::String("{\"id\":") + ben::to_str(n.id) + ben::String(",\"kind\":\"") + ben::to_str(n.kind) + ben::String("\",\"x\":") + ben::to_str(r.x) + ben::String(",\"y\":") + ben::to_str(r.y) + ben::String(",\"w\":") + ben::to_str(r.w) + ben::String(",\"h\":") + ben::to_str(r.h) + ben::String(",\"action\":\"") + ben::to_str(n.action) + ben::String("\"}")));
  } }
  BEN_TRACE_LINE(2510);
  return (ben::String("[") + ben::to_str(string__join(items, ben::String(","))) + ben::String("]"));
}

Color ui__rgb(int64_t r, int64_t g, int64_t b) {
  BEN_TRACE_FN("ui__rgb", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2513);
  BEN_TRACE_LINE(2513);
  return ui__color_rgb(r, g, b);
}

Color ui__rgba(int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui__rgba", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2514);
  BEN_TRACE_LINE(2514);
  return Color{r, g, b, a};
}

El ui__Row(int64_t spacing, int64_t pad, int64_t height, int64_t width, int64_t flex, int64_t radius, bool has_bg, const Color& bg, const ben::String& action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Row", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2515);
  BEN_TRACE_LINE(2515);
  return ui__ui_Row(spacing, pad, height, width, flex, radius, has_bg, bg, action, children);
}

El ui__Column(int64_t spacing, int64_t pad, int64_t width, int64_t height, int64_t flex, bool has_bg, const Color& bg, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Column", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2516);
  BEN_TRACE_LINE(2516);
  return ui__ui_Column(spacing, pad, width, height, flex, has_bg, bg, children);
}

El ui__Center(int64_t pad, int64_t spacing, int64_t flex, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Center", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2517);
  BEN_TRACE_LINE(2517);
  return ui__ui_Column(spacing, pad, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), flex, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, children);
}

El ui__Scroll(int64_t scroll_y, int64_t pad, int64_t spacing, int64_t flex, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Scroll", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2518);
  BEN_TRACE_LINE(2518);
  return ui__ui_Scroll(scroll_y, pad, spacing, flex, children);
}

El ui__ScrollView(int64_t scroll_y, int64_t pad, int64_t spacing, int64_t flex, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ScrollView", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2519);
  BEN_TRACE_LINE(2519);
  return ui__ui_Scroll(scroll_y, pad, spacing, flex, children);
}

El ui__Flow(int64_t spacing, int64_t pad, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Flow", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2520);
  BEN_TRACE_LINE(2520);
  return ui__ui_Flow(spacing, pad, children);
}

El ui__Card(int64_t pad, int64_t spacing, int64_t width, int64_t height, int64_t flex, int64_t radius, const Color& bg, const Color& border, const ben::String& action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Card", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2521);
  BEN_TRACE_LINE(2521);
  return ui__ui_Card(pad, spacing, width, height, flex, radius, bg, border, action, children);
}

El ui__Image(const ben::String& path, int64_t width, int64_t height, int64_t flex, const ben::String& action) {
  BEN_TRACE_FN("ui__Image", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2522);
  BEN_TRACE_LINE(2522);
  return ui__ui_Image(path, width, height, flex, action);
}

El ui__Group(int64_t pad, int64_t spacing, int64_t radius, const Color& bg, const Color& border, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Group", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2523);
  BEN_TRACE_LINE(2523);
  return ui__ui_Group(pad, spacing, radius, bg, border, children);
}

El ui__Sheet(const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Sheet", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2524);
  BEN_TRACE_LINE(2524);
  return ui__ui_Sheet(children);
}

El ui__Popup(int64_t x, int64_t y, int64_t width, const ben::String& dismiss_action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Popup", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2525);
  BEN_TRACE_LINE(2525);
  return ui__ui_Popup(x, y, width, dismiss_action, children);
}

El ui__ToolBar(int64_t height, int64_t pad, int64_t spacing, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__ToolBar", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2526);
  BEN_TRACE_LINE(2526);
  return ui__ui_ToolBar(height, pad, spacing, children);
}

El ui__ToolButton(const ben::String& text, const ben::String& action, bool checked, int64_t width, int64_t height) {
  BEN_TRACE_FN("ui__ToolButton", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2527);
  BEN_TRACE_LINE(2527);
  return ui__ui_ToolButton(text, action, checked, width, height);
}

El ui__ComboBox(const ben::String& text, const ben::String& action, int64_t width, int64_t height) {
  BEN_TRACE_FN("ui__ComboBox", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2528);
  BEN_TRACE_LINE(2528);
  return ui__ui_ComboBox(text, action, width, height);
}

El ui__Menu(int64_t x, int64_t y, int64_t width, const ben::String& dismiss_action, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui__Menu", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2529);
  BEN_TRACE_LINE(2529);
  return ui__ui_Menu(x, y, width, dismiss_action, children);
}

El ui__ChromeButtons() {
  BEN_TRACE_FN("ui__ChromeButtons", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2530);
  BEN_TRACE_LINE(2530);
  return ui__ui_ChromeButtons();
}

El ui__MenuItem(const ben::String& text, const ben::String& action, bool checked) {
  BEN_TRACE_FN("ui__MenuItem", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2531);
  BEN_TRACE_LINE(2531);
  return ui__ui_MenuItem(text, action, checked);
}

El ui__MenuSeparator() {
  BEN_TRACE_FN("ui__MenuSeparator", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2532);
  BEN_TRACE_LINE(2532);
  return ui__ui_MenuSeparator();
}

El ui__TabButton(const ben::String& text, const ben::String& action, bool checked, int64_t width) {
  BEN_TRACE_FN("ui__TabButton", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2533);
  BEN_TRACE_LINE(2533);
  return ui__ui_TabButton(text, action, checked, width);
}

El ui__Label(const ben::String& text, int64_t size, bool bold, bool mono, int64_t width, int64_t height, int64_t flex, int64_t align, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__Label", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2534);
  BEN_TRACE_LINE(2534);
  return ui__ui_Label(text, size, bold, mono, width, height, flex, align, fg, action);
}

El ui__WrapLabel(const ben::String& text, int64_t size, bool bold, const Color& fg) {
  BEN_TRACE_FN("ui__WrapLabel", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2535);
  BEN_TRACE_LINE(2535);
  return ui__ui_WrapLabel(text, size, bold, fg);
}

El ui__Icon(const ben::String& name, int64_t width, int64_t height, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__Icon", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2536);
  BEN_TRACE_LINE(2536);
  return ui__ui_Icon(name, width, height, fg, action);
}

El ui__Button(const ben::String& text, int64_t width, int64_t height, int64_t pad, int64_t radius, int64_t size, bool bold, bool primary, bool enabled, bool has_bg, const Color& bg, bool has_fg, const Color& fg, const ben::String& action) {
  BEN_TRACE_FN("ui__Button", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2537);
  BEN_TRACE_LINE(2537);
  return ui__ui_Button(text, width, height, pad, radius, size, bold, primary, enabled, has_bg, bg, has_fg, fg, action);
}

El ui__Switch(const ben::String& label, bool checked, int64_t width, const ben::String& action) {
  BEN_TRACE_FN("ui__Switch", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2538);
  BEN_TRACE_LINE(2538);
  return ui__ui_Switch(label, checked, width, action);
}

El ui__Checkbox(const ben::String& label, bool checked, int64_t width, const ben::String& action) {
  BEN_TRACE_FN("ui__Checkbox", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2539);
  BEN_TRACE_LINE(2539);
  return ui__ui_Checkbox(label, checked, width, action);
}

El ui__TextField(const ben::String& text, const ben::String& placeholder, bool focused, int64_t width, const ben::String& action, const ben::String& icon, int64_t flex) {
  BEN_TRACE_FN("ui__TextField", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2540);
  BEN_TRACE_LINE(2540);
  return ui__ui_TextField(text, placeholder, focused, width, action, icon, flex);
}

El ui__Progress(int64_t value, int64_t height) {
  BEN_TRACE_FN("ui__Progress", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2541);
  BEN_TRACE_LINE(2541);
  return ui__ui_Progress(value, height);
}

El ui__MeterBar(const ben::String& spec, int64_t height, int64_t flex, int64_t size, const Color& bg, const Color& fg) {
  BEN_TRACE_FN("ui__MeterBar", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2542);
  BEN_TRACE_LINE(2542);
  return ui__ui_MeterBar(spec, height, flex, size, bg, fg);
}

El ui__Sparkline(const ben::String& series, int64_t height, int64_t max_val, bool mirrored, const Color& fg, const Color& fg2) {
  BEN_TRACE_FN("ui__Sparkline", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2543);
  BEN_TRACE_LINE(2543);
  return ui__ui_Sparkline(series, height, max_val, mirrored, fg, fg2);
}

El ui__ui_WebView(const ben::String& url, const ben::String& html, const ben::String& title, const ben::String& engine, int64_t scroll_y, int64_t flex, bool dark, bool show_bar, const ben::String& action) {
  BEN_TRACE_FN("ui__ui_WebView", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2544);
  BEN_TRACE_LINE(2545);
  auto bg_c = Color{static_cast<int64_t>(250LL), static_cast<int64_t>(251LL), static_cast<int64_t>(253LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2546);
  auto bdr_c = Color{static_cast<int64_t>(214LL), static_cast<int64_t>(218LL), static_cast<int64_t>(226LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2547);
  auto bar_bg = Color{static_cast<int64_t>(238LL), static_cast<int64_t>(241LL), static_cast<int64_t>(246LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2548);
  auto fg_hi = Color{static_cast<int64_t>(24LL), static_cast<int64_t>(28LL), static_cast<int64_t>(36LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2549);
  auto fg_lo = Color{static_cast<int64_t>(92LL), static_cast<int64_t>(100LL), static_cast<int64_t>(114LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2550);
  auto link_c = Color{static_cast<int64_t>(37LL), static_cast<int64_t>(99LL), static_cast<int64_t>(235LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2551);
  auto code_bg = Color{static_cast<int64_t>(234LL), static_cast<int64_t>(238LL), static_cast<int64_t>(244LL), static_cast<int64_t>(255LL)};
  BEN_TRACE_LINE(2552);
  if (dark) {
    bg_c = Color{static_cast<int64_t>(22LL), static_cast<int64_t>(24LL), static_cast<int64_t>(29LL), static_cast<int64_t>(255LL)};
    bdr_c = Color{static_cast<int64_t>(52LL), static_cast<int64_t>(56LL), static_cast<int64_t>(66LL), static_cast<int64_t>(255LL)};
    bar_bg = Color{static_cast<int64_t>(30LL), static_cast<int64_t>(33LL), static_cast<int64_t>(40LL), static_cast<int64_t>(255LL)};
    fg_hi = Color{static_cast<int64_t>(238LL), static_cast<int64_t>(240LL), static_cast<int64_t>(246LL), static_cast<int64_t>(255LL)};
    fg_lo = Color{static_cast<int64_t>(162LL), static_cast<int64_t>(168LL), static_cast<int64_t>(182LL), static_cast<int64_t>(255LL)};
    link_c = Color{static_cast<int64_t>(96LL), static_cast<int64_t>(165LL), static_cast<int64_t>(250LL), static_cast<int64_t>(255LL)};
    code_bg = Color{static_cast<int64_t>(14LL), static_cast<int64_t>(16LL), static_cast<int64_t>(20LL), static_cast<int64_t>(255LL)};
  }
  BEN_TRACE_LINE(2560);
  ben::Array<El> body_items;
  BEN_TRACE_LINE(2561);
  auto blocks = webview__webview_parse_blocks(html);
  BEN_TRACE_LINE(2562);
  if (blocks.empty()) {
    auto fallback_txt = ben::String("Empty WebView");
    if ((!title.empty())) {
      fallback_txt = title;
    } else {
      if ((!url.empty())) {
        fallback_txt = url;
      }
    }
    body_items.push_back(ui__ui_Label(fallback_txt, static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_lo, ben::String("")));
  } else {
    { auto __ben_iter = blocks;
    for (const auto& blk : __ben_iter) {
      if ((blk.kind == ben::String("h1"))) {
        body_items.push_back(ui__ui_Label(blk.text, static_cast<int64_t>(20LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_hi, ben::String("")));
      } else {
        if ((blk.kind == ben::String("h2"))) {
          body_items.push_back(ui__ui_Label(blk.text, static_cast<int64_t>(16LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_hi, ben::String("")));
        } else {
          if ((blk.kind == ben::String("h3"))) {
            body_items.push_back(ui__ui_Label(blk.text, static_cast<int64_t>(14LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_hi, ben::String("")));
          } else {
            if ((blk.kind == ben::String("code"))) {
              body_items.push_back(ui__ui_Card(static_cast<int64_t>(10LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), code_bg, bdr_c, ben::String(""), [&]() { auto _v0 = ui__ui_Label(blk.text, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), fg_hi, ben::String("")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
            } else {
              if ((blk.kind == ben::String("quote"))) {
                body_items.push_back(ui__ui_Card(static_cast<int64_t>(10LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(6LL), bar_bg, link_c, ben::String(""), [&]() { auto _v0 = ui__ui_WrapLabel(blk.text, static_cast<int64_t>(12LL), false, fg_lo); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
              } else {
                if ((blk.kind == ben::String("li"))) {
                  body_items.push_back(ui__ui_WrapLabel((ben::String("• ") + ben::to_str(blk.text)), static_cast<int64_t>(13LL), false, fg_hi));
                } else {
                  if ((blk.kind == ben::String("hr"))) {
                    body_items.push_back(El{ben::String("divider"), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}});
                  } else {
                    if ((!blk.href.empty())) {
                      body_items.push_back(ui__ui_Label((ben::to_str(blk.text) + ben::String("  (") + ben::to_str(blk.href) + ben::String(")")), static_cast<int64_t>(13LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), link_c, (ben::to_str(action) + ben::String(":") + ben::to_str(blk.href))));
                    } else {
                      body_items.push_back(ui__ui_WrapLabel(blk.text, static_cast<int64_t>(13LL), false, fg_hi));
                    }
                  }
                }
              }
            }
          }
        }
      }
    } }
  }
  BEN_TRACE_LINE(2594);
  ben::Array<El> top_ch;
  BEN_TRACE_LINE(2595);
  if (show_bar) {
    auto hdr_label = url;
    if (hdr_label.empty()) {
      hdr_label = title;
    }
    if (hdr_label.empty()) {
      hdr_label = ben::String("about:blank");
    }
    ben::Array<El> bar_ch = [&]() { auto _v0 = ui__ui_Label(hdr_label, static_cast<int64_t>(12LL), false, true, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), fg_lo, ben::String("")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
    if ((!engine.empty())) {
      bar_ch.push_back(ui__ui_Card(static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), Color{static_cast<int64_t>(34LL), static_cast<int64_t>(82LL), static_cast<int64_t>(148LL), static_cast<int64_t>(230LL)}, link_c, ben::String(""), [&]() { auto _v0 = ui__ui_Label(engine, static_cast<int64_t>(11LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(224LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)}, ben::String("")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
    }
    top_ch.push_back(ui__ui_Row(static_cast<int64_t>(8LL), static_cast<int64_t>(8LL), static_cast<int64_t>(36LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), true, bar_bg, ben::String(""), bar_ch));
  }
  BEN_TRACE_LINE(2609);
  top_ch.push_back(ui__ui_Scroll(scroll_y, static_cast<int64_t>(14LL), static_cast<int64_t>(10LL), static_cast<int64_t>(1LL), body_items));
  BEN_TRACE_LINE(2610);
  return ui__ui_Card(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), flex, static_cast<int64_t>(12LL), bg_c, bdr_c, action, top_ch);
}

El ui__WebView(const ben::String& url, const ben::String& html, const ben::String& title, const ben::String& engine, int64_t scroll_y, int64_t flex, bool dark, bool show_bar, const ben::String& action) {
  BEN_TRACE_FN("ui__WebView", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2612);
  BEN_TRACE_LINE(2612);
  return ui__ui_WebView(url, html, title, engine, scroll_y, flex, dark, show_bar, action);
}

El ui__Spacer(int64_t flex) {
  BEN_TRACE_FN("ui__Spacer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2613);
  BEN_TRACE_LINE(2613);
  return ui__ui_Spacer(flex);
}

El ui__Divider() {
  BEN_TRACE_FN("ui__Divider", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2614);
  BEN_TRACE_LINE(2614);
  return El{ben::String("divider"), {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}};
}

int64_t ui__canvas_new(int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__canvas_new", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2617);
  BEN_TRACE_LINE(2617);
  return ui__ui_canvas_new(w, h);
}

void ui__canvas_resize(int64_t id, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__canvas_resize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2618);
  BEN_TRACE_LINE(2618);
  ui__ui_canvas_resize(id, w, h);
}

bool ui__window_open(const ben::String& title) {
  BEN_TRACE_FN("ui__window_open", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2619);
  BEN_TRACE_LINE(2619);
  return ui__ui_window_open(title);
}

bool ui__window_open_app(const ben::String& title, const ben::String& app_id, bool frameless) {
  BEN_TRACE_FN("ui__window_open_app", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2620);
  BEN_TRACE_LINE(2620);
  return ui__ui_window_open_app(title, app_id, frameless);
}

bool ui__layer_window_open(const ben::String& title, int64_t width, int64_t height, int64_t layer, int64_t anchor, int64_t exclusive_zone) {
  BEN_TRACE_FN("ui__layer_window_open", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2621);
  BEN_TRACE_LINE(2621);
  return ui__ui_layer_window_open(title, width, height, layer, anchor, exclusive_zone);
}

void ui__window_minimize() {
  BEN_TRACE_FN("ui__window_minimize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2622);
  BEN_TRACE_LINE(2622);
  ui__ui_window_minimize();
}

void ui__window_toggle_maximize() {
  BEN_TRACE_FN("ui__window_toggle_maximize", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2623);
  BEN_TRACE_LINE(2623);
  ui__ui_window_toggle_maximize();
}

void ui__window_start_move() {
  BEN_TRACE_FN("ui__window_start_move", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2624);
  BEN_TRACE_LINE(2624);
  ui__ui_window_start_move();
}

void ui__window_attach_global_menu(const ben::String& service, const ben::String& path) {
  BEN_TRACE_FN("ui__window_attach_global_menu", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2625);
  BEN_TRACE_LINE(2625);
  ui__ui_window_attach_global_menu(service, path);
}

bool ui__window_present(int64_t canvas_id) {
  BEN_TRACE_FN("ui__window_present", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2626);
  BEN_TRACE_LINE(2626);
  return ui__ui_window_present(canvas_id);
}

int64_t ui__window_wait_event() {
  BEN_TRACE_FN("ui__window_wait_event", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2627);
  BEN_TRACE_LINE(2627);
  return ui__ui_window_wait_event();
}

int64_t ui__window_wait_event_timeout(int64_t timeout_ms) {
  BEN_TRACE_FN("ui__window_wait_event_timeout", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2628);
  BEN_TRACE_LINE(2628);
  return ui__ui_window_wait_event_timeout(timeout_ms);
}

int64_t ui__mouse_x() {
  BEN_TRACE_FN("ui__mouse_x", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2629);
  BEN_TRACE_LINE(2629);
  return ui__ui_mouse_x();
}

int64_t ui__mouse_y() {
  BEN_TRACE_FN("ui__mouse_y", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2630);
  BEN_TRACE_LINE(2630);
  return ui__ui_mouse_y();
}

bool ui__mouse_down() {
  BEN_TRACE_FN("ui__mouse_down", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2631);
  BEN_TRACE_LINE(2631);
  return ui__ui_mouse_down();
}

bool ui__scrollbar_hit(const UiTree& tree, int64_t scroll_id, int64_t mx, int64_t my) {
  BEN_TRACE_FN("ui__scrollbar_hit", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2632);
  BEN_TRACE_LINE(2632);
  return ui__ui_scrollbar_hit(tree, scroll_id, mx, my);
}

int64_t ui__scrollbar_thumb_offset(const UiTree& tree, int64_t scroll_id, int64_t my) {
  BEN_TRACE_FN("ui__scrollbar_thumb_offset", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2633);
  BEN_TRACE_LINE(2633);
  return ui__ui_scrollbar_thumb_offset(tree, scroll_id, my);
}

int64_t ui__scrollbar_y_for_mouse(const UiTree& tree, int64_t scroll_id, int64_t my, int64_t grab_off) {
  BEN_TRACE_FN("ui__scrollbar_y_for_mouse", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2634);
  BEN_TRACE_LINE(2634);
  return ui__ui_scrollbar_y_for_mouse(tree, scroll_id, my, grab_off);
}

void ui__set_scrollbar_dragging(bool v) {
  BEN_TRACE_FN("ui__set_scrollbar_dragging", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2635);
  BEN_TRACE_LINE(2635);
  ui__ui_set_scrollbar_dragging(v);
}

int64_t ui__window_width() {
  BEN_TRACE_FN("ui__window_width", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2636);
  BEN_TRACE_LINE(2636);
  return ui__ui_window_width();
}

int64_t ui__window_height() {
  BEN_TRACE_FN("ui__window_height", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2637);
  BEN_TRACE_LINE(2637);
  return ui__ui_window_height();
}

int64_t ui__window_scale() {
  BEN_TRACE_FN("ui__window_scale", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2638);
  BEN_TRACE_LINE(2638);
  return ui__ui_window_scale();
}

int64_t ui__key_code() {
  BEN_TRACE_FN("ui__key_code", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2639);
  BEN_TRACE_LINE(2639);
  return ui__ui_key_code();
}

ben::String ui__key_char() {
  BEN_TRACE_FN("ui__key_char", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2640);
  BEN_TRACE_LINE(2640);
  return ui__ui_key_char();
}

ben::String ui__key_edit(const ben::String& current, int64_t kc, const ben::String& ch) {
  BEN_TRACE_FN("ui__key_edit", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2641);
  BEN_TRACE_LINE(2641);
  return ui__ui_key_edit(current, kc, ch);
}

void ui__render_tree(int64_t c, const UiTree& tree, int64_t root_id) {
  BEN_TRACE_FN("ui__render_tree", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2642);
  BEN_TRACE_LINE(2642);
  ui__ui_render_tree(c, tree, root_id);
}

void ui__render_tree_hovered(int64_t c, const UiTree& tree, const ben::String& hovered_action) {
  BEN_TRACE_FN("ui__render_tree_hovered", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2643);
  BEN_TRACE_LINE(2643);
  ui__ui_render_tree_hovered(c, tree, hovered_action);
}

ben::String ui__hit_test(const UiTree& tree, int64_t mx, int64_t my) {
  BEN_TRACE_FN("ui__hit_test", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2644);
  BEN_TRACE_LINE(2644);
  return ui__ui_hit_test(tree, mx, my);
}

UiTree ui__build(const El& root_el, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui__build", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2645);
  BEN_TRACE_LINE(2645);
  return ui__ui_build(root_el, win_w, win_h);
}

UiTree ui__build_themed(const El& root_el, const Theme& theme, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui__build_themed", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2646);
  BEN_TRACE_LINE(2646);
  return ui__ui_build_themed(root_el, theme, win_w, win_h);
}

bool ui__save_ppm(int64_t id, const ben::String& path) {
  BEN_TRACE_FN("ui__save_ppm", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2647);
  BEN_TRACE_LINE(2647);
  return ui__ui_save_ppm(id, path);
}

ben::String ui__render_tui(const UiTree& tree, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("ui__render_tui", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2648);
  BEN_TRACE_LINE(2648);
  return ui__ui_render_tui(tree, cols, rows);
}

ben::String ui__render_html(const UiTree& tree, const ben::String& title) {
  BEN_TRACE_FN("ui__render_html", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2649);
  BEN_TRACE_LINE(2649);
  return ui__ui_render_html(tree, title);
}

ben::String ui__dump_layout_json(const UiTree& tree) {
  BEN_TRACE_FN("ui__dump_layout_json", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2650);
  BEN_TRACE_LINE(2650);
  return ui__ui_dump_layout_json(tree);
}

void ui__clip_push(int64_t id, int64_t x, int64_t y, int64_t w, int64_t h) {
  BEN_TRACE_FN("ui__clip_push", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2653);
  BEN_TRACE_LINE(2653);
  ui__ui_clip_push(id, x, y, w, h);
}

void ui__clip_pop(int64_t id) {
  BEN_TRACE_FN("ui__clip_pop", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2654);
  BEN_TRACE_LINE(2654);
  ui__ui_clip_pop(id);
}

void ui__repaint_begin_frame() {
  BEN_TRACE_FN("ui__repaint_begin_frame", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2655);
  BEN_TRACE_LINE(2655);
  ui_anim__repaint_begin_frame();
}

void ui__request_repaint_next_frame() {
  BEN_TRACE_FN("ui__request_repaint_next_frame", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2656);
  BEN_TRACE_LINE(2656);
  ui_anim__request_repaint_next_frame();
}

void ui__request_repaint_after(int64_t ms) {
  BEN_TRACE_FN("ui__request_repaint_after", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2657);
  BEN_TRACE_LINE(2657);
  ui_anim__request_repaint_after(ms);
}

double ui__animate(const ben::String& id, double target, int64_t duration_ms) {
  BEN_TRACE_FN("ui__animate", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2658);
  BEN_TRACE_LINE(2658);
  return ui_anim__animate(id, target, duration_ms);
}

double ui__spring(const ben::String& id, double target, double stiffness, double damping) {
  BEN_TRACE_FN("ui__spring", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2659);
  BEN_TRACE_LINE(2659);
  return ui_anim__spring(id, target, stiffness, damping);
}

int64_t ui__animate_i64(const ben::String& id, int64_t target, int64_t duration_ms) {
  BEN_TRACE_FN("ui__animate_i64", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2660);
  BEN_TRACE_LINE(2660);
  return ui_anim__animate_i64(id, target, duration_ms);
}

int64_t ui__spring_i64(const ben::String& id, int64_t target, double stiffness, double damping) {
  BEN_TRACE_FN("ui__spring_i64", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2661);
  BEN_TRACE_LINE(2661);
  return ui_anim__spring_i64(id, target, stiffness, damping);
}

int64_t ui__animate_alpha(const ben::String& id, bool active, int64_t on_a, int64_t off_a, int64_t duration_ms) {
  BEN_TRACE_FN("ui__animate_alpha", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2662);
  BEN_TRACE_LINE(2662);
  return ui_anim__animate_alpha(id, active, on_a, off_a, duration_ms);
}

int64_t ui__scroll_get_y(const ben::String& id) {
  BEN_TRACE_FN("ui__scroll_get_y", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2663);
  BEN_TRACE_LINE(2663);
  return ui_anim__scroll_get_y(id);
}

void ui__scroll_set_y(const ben::String& id, int64_t y) {
  BEN_TRACE_FN("ui__scroll_set_y", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2664);
  BEN_TRACE_LINE(2664);
  ui_anim__scroll_set_y(id, y);
}

int64_t ui__scroll_impulse(const ben::String& id, int64_t raw_dy, int64_t max_y) {
  BEN_TRACE_FN("ui__scroll_impulse", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2665);
  BEN_TRACE_LINE(2665);
  return ui_anim__scroll_impulse(id, raw_dy, max_y);
}

void ui__push_layer(int64_t dx, int64_t dy, int64_t alpha) {
  BEN_TRACE_FN("ui__push_layer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2667);
  BEN_TRACE_LINE(2667);
  vulkan__batch_push_layer(dx, dy, alpha);
}

void ui__pop_layer() {
  BEN_TRACE_FN("ui__pop_layer", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2668);
  BEN_TRACE_LINE(2668);
  vulkan__batch_pop_layer();
}

VisibleRange ui__uniform_visible_range(int64_t total_items, int64_t cols, int64_t row_h, int64_t scroll_y, int64_t viewport_h, int64_t overscan) {
  BEN_TRACE_FN("ui__uniform_visible_range", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2679);
  BEN_TRACE_LINE(2680);
  auto c = cols;
  BEN_TRACE_LINE(2681);
  if ((c < static_cast<int64_t>(1LL))) {
    c = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(2683);
  auto rh = row_h;
  BEN_TRACE_LINE(2684);
  if ((rh < static_cast<int64_t>(1LL))) {
    rh = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(2686);
  auto total_rows = (((total_items + c) - static_cast<int64_t>(1LL)) / c);
  BEN_TRACE_LINE(2687);
  auto sr = ((scroll_y / rh) - overscan);
  BEN_TRACE_LINE(2688);
  if ((sr < static_cast<int64_t>(0LL))) {
    sr = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(2690);
  auto vis_rows = (((viewport_h / rh) + (overscan * static_cast<int64_t>(2LL))) + static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(2691);
  auto er = (sr + vis_rows);
  BEN_TRACE_LINE(2692);
  if ((er > total_rows)) {
    er = total_rows;
  }
  BEN_TRACE_LINE(2694);
  if ((sr > er)) {
    sr = er;
  }
  BEN_TRACE_LINE(2696);
  auto si = (sr * c);
  BEN_TRACE_LINE(2697);
  auto ei = (er * c);
  BEN_TRACE_LINE(2698);
  if ((ei > total_items)) {
    ei = total_items;
  }
  BEN_TRACE_LINE(2700);
  auto top_h = (sr * rh);
  BEN_TRACE_LINE(2701);
  auto bot_h = ((total_rows - er) * rh);
  BEN_TRACE_LINE(2702);
  return VisibleRange{ben::move(sr), ben::move(er), ben::move(si), ben::move(ei), ben::move(top_h), ben::move(bot_h)};
}

void ui__notify_click(const ben::String& action) {
  BEN_TRACE_FN("ui__notify_click", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2704);
  BEN_TRACE_LINE(2704);
  ui_anim__press_trigger(action);
}

bool ui__press_active() {
  BEN_TRACE_FN("ui__press_active", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2705);
  BEN_TRACE_LINE(2705);
  return (ui_anim__next_repaint_timeout_ms() == static_cast<int64_t>(0LL));
}

void ui__wake_ui() {
  BEN_TRACE_FN("ui__wake_ui", "/home/ben/src/benos/benlang/stdlib/ui.ben", 2706);
  BEN_TRACE_LINE(2706);
  ui_anim__wake_ui();
}

