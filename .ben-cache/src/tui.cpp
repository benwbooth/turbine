#include "ben_common.hpp"

ColorDepth tui__detect_color_depth() {
  BEN_TRACE_FN("tui__detect_color_depth", "src/tui.ben", 14);
  BEN_TRACE_LINE(15);
  auto ct = env__get_env_or(ben::String("COLORTERM"), ben::String(""));
  BEN_TRACE_LINE(16);
  if (((ct == ben::String("truecolor")) || (ct == ben::String("24bit")))) {
    return ColorDepth::TrueColor;
  }
  BEN_TRACE_LINE(18);
  auto term = env__get_env_or(ben::String("TERM"), ben::String(""));
  BEN_TRACE_LINE(19);
  if (((ben::contains_any(term, ben::String("direct")) || ben::contains_any(term, ben::String("kitty"))) || ben::contains_any(term, ben::String("ghostty")))) {
    return ColorDepth::TrueColor;
  }
  BEN_TRACE_LINE(21);
  return ColorDepth::Ansi16;
}

ben::String tui___render_tui_frame(const Surface& surf, const ColorDepth& depth) {
  BEN_TRACE_FN("tui___render_tui_frame", "src/tui.ben", 23);
  BEN_TRACE_LINE(24);
  auto out = (ben::to_str(ansi__esc()) + ben::String("[H"));
  BEN_TRACE_LINE(25);
  int64_t y = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(26);
  while ((y < surf.rows)) {
    out += (ben::to_str(ansi__esc()) + ben::String("[") + ben::to_str((y + static_cast<int64_t>(1LL))) + ben::String(";1H"));
    int64_t x = static_cast<int64_t>(0LL);
    while ((x < surf.cols)) {
      auto c = surf.cells[((y * surf.cols) + x)];
      if ((!c.ch.empty())) {
        out += (ben::to_str(ansi__esc()) + ben::String("[38;2;") + ben::to_str(c.fg.r) + ben::String(";") + ben::to_str(c.fg.g) + ben::String(";") + ben::to_str(c.fg.b) + ben::String(";48;2;") + ben::to_str(c.bg.r) + ben::String(";") + ben::to_str(c.bg.g) + ben::String(";") + ben::to_str(c.bg.b) + ben::String("m") + ben::to_str(c.ch));
      }
      x += static_cast<int64_t>(1LL);
    }
    y += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(35);
  out += (ben::to_str(ansi__esc()) + ben::String("[0m"));
  BEN_TRACE_LINE(36);
  return out;
}

int64_t tui__tui_run(Workbench& wb) {
  BEN_TRACE_FN("tui__tui_run", "src/tui.ben", 38);
  BEN_TRACE_LINE(39);
  auto depth = tui__detect_color_depth();
  BEN_TRACE_LINE(40);
  (void)(crossterm__enable_raw_mode());
  BEN_TRACE_LINE(41);
  crossterm__enter_alternate_screen();
  BEN_TRACE_LINE(42);
  crossterm__hide_cursor();
  BEN_TRACE_LINE(43);
  (void)(crossterm__set_mouse(true));
  BEN_TRACE_LINE(44);
  while ((!wb.should_quit)) {
    auto sz = crossterm__size();
    auto cols = ben::get_idx<0>(sz);
    auto rows = ben::get_idx<1>(sz);
    auto surf = workbench__wb_render_surface(wb, cols, rows);
    ben::os_write_stdout(tui___render_tui_frame(surf, depth));
    auto ev_opt = crossterm__event_read();
    if (ev_opt.is_some()) {
      auto ev = ev_opt.unwrap();
      { auto __m = (ev); bool __matched = false;
      if (!__matched) if (const auto* __v = std::get_if<Event::Key>(&__m.data)) {
        __matched = true;
        auto ke = __v->_0;
        { auto __m = (ke.code); bool __matched = false;
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Esc>(&__m.data)) {
          __matched = true;
          if (((ke.modifiers.bits & static_cast<int64_t>(4LL)) != static_cast<int64_t>(0LL))) {
            wb.should_quit = true;
          } else {
            workbench__wb_handle_key(wb, ben::String("Esc"));
          }
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Enter>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Enter"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Backspace>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Backspace"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Delete>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Delete"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Tab>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Tab"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Up>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Up"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Down>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Down"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Left>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Left"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Right>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Right"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Home>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("Home"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::End>(&__m.data)) {
          __matched = true;
          workbench__wb_handle_key(wb, ben::String("End"));
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::F>(&__m.data)) {
          __matched = true;
          auto n = __v->_0;
          if ((n == static_cast<int64_t>(1LL))) {
            workbench__wb_exec_command(wb, ben::String("help.guide"));
          } else {
            if ((n == static_cast<int64_t>(2LL))) {
              workbench__wb_exec_command(wb, ben::String("file.save"));
            } else {
              if ((n == static_cast<int64_t>(5LL))) {
                workbench__wb_exec_command(wb, ben::String("window.zoom"));
              } else {
                if ((n == static_cast<int64_t>(6LL))) {
                  workbench__wb_exec_command(wb, ben::String("window.next"));
                } else {
                  if ((n == static_cast<int64_t>(9LL))) {
                    workbench__wb_exec_command(wb, ben::String("run.check"));
                  } else {
                    if ((n == static_cast<int64_t>(10LL))) {
                      wb.should_quit = true;
                    }
                  }
                }
              }
            }
          }
        }
        if (!__matched) if (const auto* __v = std::get_if<KeyCode::Char>(&__m.data)) {
          __matched = true;
          auto ch = __v->_0;
          if ((((ke.modifiers.bits & static_cast<int64_t>(2LL)) != static_cast<int64_t>(0LL)) && ((ch == ben::String("q")) || (ch == ben::String("Q"))))) {
            wb.should_quit = true;
          } else {
            workbench__wb_handle_key(wb, ch);
          }
        }
        if (!__matched) {
          __matched = true;
          auto _noop = static_cast<int64_t>(0LL);
        }
        }
      }
      if (!__matched) {
        __matched = true;
        auto _noop = static_cast<int64_t>(0LL);
      }
      }
    }
  }
  BEN_TRACE_LINE(93);
  (void)(crossterm__set_mouse(false));
  BEN_TRACE_LINE(94);
  crossterm__show_cursor();
  BEN_TRACE_LINE(95);
  crossterm__leave_alternate_screen();
  BEN_TRACE_LINE(96);
  (void)(crossterm__disable_raw_mode());
  BEN_TRACE_LINE(97);
  return static_cast<int64_t>(0LL);
}

