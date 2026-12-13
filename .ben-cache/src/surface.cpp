#include "ben_common.hpp"

Rgb surface__rgb(int64_t r, int64_t g, int64_t b) {
  BEN_TRACE_FN("surface__rgb", "src/surface.ben", 10);
  BEN_TRACE_LINE(11);
  return Rgb{r, g, b};
}

Cell surface__cell_blank(const Rgb& fg, const Rgb& bg) {
  BEN_TRACE_FN("surface__cell_blank", "src/surface.ben", 21);
  BEN_TRACE_LINE(22);
  return Cell{ben::String(" "), fg, bg, false, false, false};
}

Surface surface__surface_new(int64_t cols, int64_t rows) {
  BEN_TRACE_FN("surface__surface_new", "src/surface.ben", 29);
  BEN_TRACE_LINE(30);
  auto w = cols;
  BEN_TRACE_LINE(31);
  auto h = rows;
  BEN_TRACE_LINE(32);
  if ((w < static_cast<int64_t>(1LL))) {
    w = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(34);
  if ((h < static_cast<int64_t>(1LL))) {
    h = static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(36);
  auto fg = surface__rgb(static_cast<int64_t>(212LL), static_cast<int64_t>(212LL), static_cast<int64_t>(212LL));
  BEN_TRACE_LINE(37);
  auto bg = surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(38);
  auto total = (w * h);
  BEN_TRACE_LINE(39);
  ben::Array<Cell> arr;
  BEN_TRACE_LINE(40);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(41);
  while ((i < total)) {
    arr.push_back(surface__cell_blank(fg, bg));
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(44);
  return Surface{ben::move(w), ben::move(h), ben::move(arr)};
}

void surface__surface_clear(Surface& s, const Rgb& fg, const Rgb& bg) {
  BEN_TRACE_FN("surface__surface_clear", "src/surface.ben", 46);
  BEN_TRACE_LINE(47);
  auto total = (s.cols * s.rows);
  BEN_TRACE_LINE(48);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(49);
  while ((i < total)) {
    s.cells.set(i, surface__cell_blank(fg, bg));
    i += static_cast<int64_t>(1LL);
  }
}

void surface__surface_set(Surface& s, int64_t x, int64_t y, const ben::String& ch, const Rgb& fg, const Rgb& bg, bool bold, bool underline) {
  BEN_TRACE_FN("surface__surface_set", "src/surface.ben", 53);
  BEN_TRACE_LINE(54);
  if (((((x < static_cast<int64_t>(0LL)) || (y < static_cast<int64_t>(0LL))) || (x >= s.cols)) || (y >= s.rows))) {
    return;
  }
  BEN_TRACE_LINE(56);
  auto idx = ((y * s.cols) + x);
  BEN_TRACE_LINE(57);
  auto glyph = ch;
  BEN_TRACE_LINE(58);
  if (glyph.empty()) {
    glyph = ben::String(" ");
  }
  BEN_TRACE_LINE(60);
  s.cells.set(idx, Cell{ben::move(glyph), fg, bg, bold, false, underline});
}

void surface__surface_fill_rect(Surface& s, int64_t x, int64_t y, int64_t w, int64_t h, const ben::String& ch, const Rgb& fg, const Rgb& bg) {
  BEN_TRACE_FN("surface__surface_fill_rect", "src/surface.ben", 62);
  BEN_TRACE_LINE(63);
  auto ry = y;
  BEN_TRACE_LINE(64);
  while ((ry < (y + h))) {
    auto rx = x;
    while ((rx < (x + w))) {
      surface__surface_set(s, rx, ry, ch, fg, bg, false, false);
      rx += static_cast<int64_t>(1LL);
    }
    ry += static_cast<int64_t>(1LL);
  }
}

void surface__surface_put_str(Surface& s, int64_t x, int64_t y, int64_t max_w, const ben::String& txt, const Rgb& fg, const Rgb& bg, bool bold) {
  BEN_TRACE_FN("surface__surface_put_str", "src/surface.ben", 71);
  BEN_TRACE_LINE(72);
  if ((((y < static_cast<int64_t>(0LL)) || (y >= s.rows)) || (max_w <= static_cast<int64_t>(0LL)))) {
    return;
  }
  BEN_TRACE_LINE(74);
  auto n = __ben_field_or_len(txt);
  BEN_TRACE_LINE(75);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(76);
  auto col = x;
  BEN_TRACE_LINE(77);
  auto limit = (x + max_w);
  BEN_TRACE_LINE(78);
  while (((i < n) && (col < limit))) {
    auto d = unicode_width__decode_cp(txt, i);
    auto cp = ben::get_idx<0>(d);
    auto blen = ben::get_idx<1>(d);
    if ((blen <= static_cast<int64_t>(0LL))) {
      break;
    }
    auto slice_end = (i + blen);
    if ((slice_end > n)) {
      slice_end = n;
    }
    auto ch = ben::ben_slice(txt, i, slice_end);
    auto cw = unicode_width__cp_width(cp);
    if ((cw <= static_cast<int64_t>(0LL))) {
      i += blen;
      continue;
    }
    if (((col >= static_cast<int64_t>(0LL)) && (col < s.cols))) {
      surface__surface_set(s, col, y, ch, fg, bg, bold, false);
    }
    if ((((cw == static_cast<int64_t>(2LL)) && ((col + static_cast<int64_t>(1LL)) < limit)) && ((col + static_cast<int64_t>(1LL)) < s.cols))) {
      if (((col + static_cast<int64_t>(1LL)) >= static_cast<int64_t>(0LL))) {
        surface__surface_set(s, (col + static_cast<int64_t>(1LL)), y, ben::String(""), fg, bg, bold, false);
      }
    }
    col += cw;
    i += blen;
  }
}

void surface__surface_draw_box(Surface& s, int64_t x, int64_t y, int64_t w, int64_t h, bool double_line, const Rgb& fg, const Rgb& bg) {
  BEN_TRACE_FN("surface__surface_draw_box", "src/surface.ben", 100);
  BEN_TRACE_LINE(101);
  if (((w < static_cast<int64_t>(2LL)) || (h < static_cast<int64_t>(2LL)))) {
    return;
  }
  BEN_TRACE_LINE(103);
  auto tl = ben::String("┌");
  BEN_TRACE_LINE(104);
  auto tr = ben::String("┐");
  BEN_TRACE_LINE(105);
  auto bl = ben::String("└");
  BEN_TRACE_LINE(106);
  auto br = ben::String("┘");
  BEN_TRACE_LINE(107);
  auto hz = ben::String("─");
  BEN_TRACE_LINE(108);
  auto vt = ben::String("│");
  BEN_TRACE_LINE(109);
  if (double_line) {
    tl = ben::String("╔");
    tr = ben::String("╗");
    bl = ben::String("╚");
    br = ben::String("╝");
    hz = ben::String("═");
    vt = ben::String("║");
  }
  BEN_TRACE_LINE(116);
  surface__surface_set(s, x, y, tl, fg, bg, false, false);
  BEN_TRACE_LINE(117);
  surface__surface_set(s, ((x + w) - static_cast<int64_t>(1LL)), y, tr, fg, bg, false, false);
  BEN_TRACE_LINE(118);
  surface__surface_set(s, x, ((y + h) - static_cast<int64_t>(1LL)), bl, fg, bg, false, false);
  BEN_TRACE_LINE(119);
  surface__surface_set(s, ((x + w) - static_cast<int64_t>(1LL)), ((y + h) - static_cast<int64_t>(1LL)), br, fg, bg, false, false);
  BEN_TRACE_LINE(120);
  auto cx = (x + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(121);
  while ((cx < ((x + w) - static_cast<int64_t>(1LL)))) {
    surface__surface_set(s, cx, y, hz, fg, bg, false, false);
    surface__surface_set(s, cx, ((y + h) - static_cast<int64_t>(1LL)), hz, fg, bg, false, false);
    cx += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(125);
  auto cy = (y + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(126);
  while ((cy < ((y + h) - static_cast<int64_t>(1LL)))) {
    surface__surface_set(s, x, cy, vt, fg, bg, false, false);
    surface__surface_set(s, ((x + w) - static_cast<int64_t>(1LL)), cy, vt, fg, bg, false, false);
    cy += static_cast<int64_t>(1LL);
  }
}

ben::String surface__surface_to_text(const Surface& s) {
  BEN_TRACE_FN("surface__surface_to_text", "src/surface.ben", 131);
  BEN_TRACE_LINE(132);
  ben::Array<ben::String> lines;
  BEN_TRACE_LINE(133);
  int64_t y = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(134);
  while ((y < s.rows)) {
    auto row_str = ben::String("");
    int64_t x = static_cast<int64_t>(0LL);
    while ((x < s.cols)) {
      auto c = s.cells[((y * s.cols) + x)];
      if ((!c.ch.empty())) {
        row_str += c.ch;
      }
      x += static_cast<int64_t>(1LL);
    }
    lines.push_back(row_str);
    y += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(144);
  return ben::str_join(lines, ben::String("\n"));
}

MenuItemDef surface__menu_item(const ben::String& id, const ben::String& label, const ben::String& shortcut) {
  BEN_TRACE_FN("surface__menu_item", "src/surface.ben", 157);
  BEN_TRACE_LINE(158);
  return MenuItemDef{id, label, shortcut, false};
}

MenuItemDef surface__menu_sep() {
  BEN_TRACE_FN("surface__menu_sep", "src/surface.ben", 160);
  BEN_TRACE_LINE(161);
  return MenuItemDef{ben::String(""), ben::String(""), ben::String(""), true};
}

ben::Array<MenuDef> surface__build_menus() {
  BEN_TRACE_FN("surface__build_menus", "src/surface.ben", 163);
  BEN_TRACE_LINE(164);
  return ben::make_arr_or_tup(MenuDef{ben::String("sys"), ben::String("≡"), ben::make_arr_or_tup(surface__menu_item(ben::String("view.palette"), ben::String("Command Palette..."), ben::String("Ctrl+Shift+P")), surface__menu_item(ben::String("ai.demo"), ben::String("Agent Demo"), ben::String("")), surface__menu_sep(), surface__menu_item(ben::String("window.zoom"), ben::String("Zoom Window"), ben::String("F5")), surface__menu_item(ben::String("window.next"), ben::String("Next Window"), ben::String("F6")), surface__menu_sep(), surface__menu_item(ben::String("file.quit"), ben::String("Quit Turbine"), ben::String("Alt+X")))}, MenuDef{ben::String("file"), ben::String("File"), ben::make_arr_or_tup(surface__menu_item(ben::String("file.new"), ben::String("New File"), ben::String("Ctrl+N")), surface__menu_item(ben::String("file.open"), ben::String("Open File..."), ben::String("F3")), surface__menu_item(ben::String("file.save"), ben::String("Save"), ben::String("F2")), surface__menu_item(ben::String("file.close"), ben::String("Close Editor"), ben::String("Alt+F3")), surface__menu_sep(), surface__menu_item(ben::String("term.dos_shell"), ben::String("DOS Shell"), ben::String("")), surface__menu_sep(), surface__menu_item(ben::String("file.quit"), ben::String("Exit"), ben::String("Alt+X")))}, MenuDef{ben::String("edit"), ben::String("Edit"), ben::make_arr_or_tup(surface__menu_item(ben::String("edit.undo"), ben::String("Undo"), ben::String("Ctrl+Z")), surface__menu_item(ben::String("edit.redo"), ben::String("Redo"), ben::String("Ctrl+Y")), surface__menu_sep(), surface__menu_item(ben::String("edit.cut"), ben::String("Cut"), ben::String("Ctrl+X")), surface__menu_item(ben::String("edit.copy"), ben::String("Copy"), ben::String("Ctrl+C")), surface__menu_item(ben::String("edit.paste"), ben::String("Paste"), ben::String("Ctrl+V")), surface__menu_sep(), surface__menu_item(ben::String("edit.find"), ben::String("Find in File"), ben::String("Ctrl+F")))}, MenuDef{ben::String("selection"), ben::String("Selection"), ben::make_arr_or_tup(surface__menu_item(ben::String("sel.all"), ben::String("Select All"), ben::String("Ctrl+A")), surface__menu_item(ben::String("sel.line"), ben::String("Select Line"), ben::String("Ctrl+L")), surface__menu_item(ben::String("sel.dup"), ben::String("Duplicate Line"), ben::String("Shift+Alt+Down")))}, MenuDef{ben::String("view"), ben::String("View"), ben::make_arr_or_tup(surface__menu_item(ben::String("view.explorer"), ben::String("Toggle Explorer"), ben::String("Ctrl+B")), surface__menu_item(ben::String("view.panel"), ben::String("Toggle Bottom Panel"), ben::String("Ctrl+J")), surface__menu_item(ben::String("view.ai"), ben::String("Toggle AI Chat"), ben::String("Ctrl+Alt+B")), surface__menu_sep(), surface__menu_item(ben::String("view.problems"), ben::String("Problems"), ben::String("Ctrl+Shift+M")), surface__menu_item(ben::String("view.output"), ben::String("Output"), ben::String("")), surface__menu_item(ben::String("view.terminal"), ben::String("Terminal"), ben::String("Ctrl+`")))}, MenuDef{ben::String("go"), ben::String("Go"), ben::make_arr_or_tup(surface__menu_item(ben::String("go.line"), ben::String("Go to Line..."), ben::String("Ctrl+G")), surface__menu_item(ben::String("go.symbol"), ben::String("Go to Symbol..."), ben::String("Ctrl+Shift+O")), surface__menu_item(ben::String("go.def"), ben::String("Go to Definition"), ben::String("F12")), surface__menu_sep(), surface__menu_item(ben::String("go.next_prob"), ben::String("Next Problem"), ben::String("F8")), surface__menu_item(ben::String("go.prev_prob"), ben::String("Previous Problem"), ben::String("Shift+F8")))}, MenuDef{ben::String("run"), ben::String("Run"), ben::make_arr_or_tup(surface__menu_item(ben::String("run.check"), ben::String("Run Typecheck (ben lang check)"), ben::String("F9")), surface__menu_item(ben::String("run.debug"), ben::String("Start Debugging"), ben::String("Ctrl+F9")), surface__menu_item(ben::String("run.step_over"), ben::String("Step Over"), ben::String("F8")), surface__menu_item(ben::String("run.step_into"), ben::String("Step Into"), ben::String("F7")), surface__menu_item(ben::String("run.breakpoint"), ben::String("Toggle Breakpoint"), ben::String("Ctrl+F8")), surface__menu_sep(), surface__menu_item(ben::String("run.tests"), ben::String("Run Test Explorer"), ben::String("")))}, MenuDef{ben::String("terminal"), ben::String("Terminal"), ben::make_arr_or_tup(surface__menu_item(ben::String("term.new"), ben::String("New Terminal"), ben::String("Ctrl+`")), surface__menu_item(ben::String("term.dos_shell"), ben::String("DOS Shell"), ben::String("")), surface__menu_item(ben::String("term.clear"), ben::String("Clear Terminal"), ben::String("")))}, MenuDef{ben::String("ai"), ben::String("AI"), ben::make_arr_or_tup(surface__menu_item(ben::String("ai.new_chat"), ben::String("New Chat"), ben::String("Ctrl+L")), surface__menu_item(ben::String("ai.agent"), ben::String("Agent Mode"), ben::String("Ctrl+I")), surface__menu_item(ben::String("ai.demo"), ben::String("Agent Demo"), ben::String("")), surface__menu_sep(), surface__menu_item(ben::String("ai.attach_file"), ben::String("Attach Active File (@file)"), ben::String("")))}, MenuDef{ben::String("tools"), ben::String("Tools"), ben::make_arr_or_tup(surface__menu_item(ben::String("options.keymap"), ben::String("Toggle Keymap (CUA / Vim)"), ben::String("")), surface__menu_item(ben::String("options.theme"), ben::String("Cycle Color Scheme"), ben::String("")), surface__menu_sep(), surface__menu_item(ben::String("tools.extensions"), ben::String("Extensions (WASI)"), ben::String("Ctrl+Shift+X")))}, MenuDef{ben::String("help"), ben::String("Help"), ben::make_arr_or_tup(surface__menu_item(ben::String("help.guide"), ben::String("Language Guide"), ben::String("F1")), surface__menu_item(ben::String("help.shortcuts"), ben::String("Keyboard Shortcuts"), ben::String("Shift+F1")), surface__menu_item(ben::String("help.about"), ben::String("About Turbine"), ben::String("")))});
}

ColorScheme surface__scheme_by_name(const ben::String& name) {
  BEN_TRACE_FN("surface__scheme_by_name", "src/surface.ben", 309);
  BEN_TRACE_LINE(310);
  if ((name == ben::String("Turbo"))) {
    return ColorScheme{ben::String("Turbo"), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(170LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(170LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(85LL)), surface__rgb(static_cast<int64_t>(170LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(170LL), static_cast<int64_t>(170LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL))};
  } else {
    if ((name == ben::String("QBasic"))) {
      return ColorScheme{ben::String("QBasic"), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(136LL)), surface__rgb(static_cast<int64_t>(180LL), static_cast<int64_t>(180LL), static_cast<int64_t>(180LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(220LL), static_cast<int64_t>(220LL), static_cast<int64_t>(220LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)), surface__rgb(static_cast<int64_t>(245LL), static_cast<int64_t>(245LL), static_cast<int64_t>(245LL)), surface__rgb(static_cast<int64_t>(165LL), static_cast<int64_t>(180LL), static_cast<int64_t>(205LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(130LL), static_cast<int64_t>(180LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(120LL), static_cast<int64_t>(170LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(150LL), static_cast<int64_t>(160LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL))};
    } else {
      if ((name == ben::String("Amber"))) {
        return ColorScheme{ben::String("Amber"), surface__rgb(static_cast<int64_t>(14LL), static_cast<int64_t>(10LL), static_cast<int64_t>(4LL)), surface__rgb(static_cast<int64_t>(36LL), static_cast<int64_t>(24LL), static_cast<int64_t>(8LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(190LL), static_cast<int64_t>(70LL)), surface__rgb(static_cast<int64_t>(140LL), static_cast<int64_t>(90LL), static_cast<int64_t>(20LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(185LL), static_cast<int64_t>(55LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(196LL), static_cast<int64_t>(80LL)), surface__rgb(static_cast<int64_t>(175LL), static_cast<int64_t>(120LL), static_cast<int64_t>(40LL)), surface__rgb(static_cast<int64_t>(180LL), static_cast<int64_t>(105LL), static_cast<int64_t>(15LL)), surface__rgb(static_cast<int64_t>(16LL), static_cast<int64_t>(10LL), static_cast<int64_t>(2LL)), surface__rgb(static_cast<int64_t>(85LL), static_cast<int64_t>(52LL), static_cast<int64_t>(12LL)), surface__rgb(static_cast<int64_t>(28LL), static_cast<int64_t>(18LL), static_cast<int64_t>(6LL)), surface__rgb(static_cast<int64_t>(245LL), static_cast<int64_t>(180LL), static_cast<int64_t>(65LL))};
      }
    }
  }
  BEN_TRACE_LINE(358);
  return ColorScheme{ben::String("Turbine Dark"), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(216LL), static_cast<int64_t>(220LL), static_cast<int64_t>(228LL)), surface__rgb(static_cast<int64_t>(92LL), static_cast<int64_t>(98LL), static_cast<int64_t>(112LL)), surface__rgb(static_cast<int64_t>(148LL), static_cast<int64_t>(164LL), static_cast<int64_t>(196LL)), surface__rgb(static_cast<int64_t>(226LL), static_cast<int64_t>(230LL), static_cast<int64_t>(236LL)), surface__rgb(static_cast<int64_t>(128LL), static_cast<int64_t>(134LL), static_cast<int64_t>(148LL)), surface__rgb(static_cast<int64_t>(24LL), static_cast<int64_t>(118LL), static_cast<int64_t>(220LL)), surface__rgb(static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL)), surface__rgb(static_cast<int64_t>(32LL), static_cast<int64_t>(54LL), static_cast<int64_t>(88LL)), surface__rgb(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)), surface__rgb(static_cast<int64_t>(195LL), static_cast<int64_t>(202LL), static_cast<int64_t>(214LL))};
}

