#include "ben_common.hpp"

ben::String turbine_usage() {
  BEN_TRACE_FN("turbine_usage", "src/main.ben", 18);
  BEN_TRACE_LINE(19);
  return ben::String("turbine [options] [files...]\nturbine serve [--listen ADDR] [options] [files...]\n                              In a browser: serve on ADDR (127.0.0.1:8790), print\n                              its address (with the token it needs)\nturbine mcp [--socket PATH]   MCP server (stdio) driving a running Turbine\nturbine pack-extension CORE.wasm OUT.wasm\n                              Make a WebAssembly extension component (see extensions/)\n\nOptions:\n  --automation [PATH]   Agent commands (JSON lines) on this Unix socket (on by\n                        default at $XDG_RUNTIME_DIR/turbine-<pid>.sock)\n  --no-automation       No automation socket\n  --keymap NAME         Editor keys: cua (default, DOS style) or vim\n  --speed CPS           Agent typing speed in characters per second (0 = instant)\n  --demo                Start the agent demo right away\n  --headless            Run without a terminal (for tests and screenshots)\n  --size WxH            Screen size for --headless (default 100x30)\n  --listen ADDR         Where `turbine serve` listens (host:port; 0 = any port)\n  --script FILE         Run JSON-line agent commands from FILE (headless or not)\n  --screenshot FILE     Write the final screen as text to FILE (headless)\n  -h, --help            Show this help");
}

CliArgs parse_cli(const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("parse_cli", "src/main.ben", 38);
  BEN_TRACE_LINE(39);
  auto res = CliArgs{{}, ben::String(""), false, static_cast<int64_t>(0LL), ben::String("cua"), false, false, static_cast<int64_t>(100LL), static_cast<int64_t>(30LL), ben::String(""), ben::String(""), ben::String(""), false, ben::String(""), false};
  BEN_TRACE_LINE(56);
  int64_t i = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(57);
  if (((i < __ben_field_or_len(args)) && (args[i] == ben::String("serve")))) {
    res.is_serve = true;
    res.serve_addr = ben::String("127.0.0.1:8790");
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(61);
  while ((i < __ben_field_or_len(args))) {
    auto a = args[i];
    if (((a == ben::String("-h")) || (a == ben::String("--help")))) {
      res.help_exit = true;
      return res;
    } else {
      if ((a == ben::String("--automation"))) {
        if ((((i + static_cast<int64_t>(1LL)) < __ben_field_or_len(args)) && (!ben::str_starts_with(args[(i + static_cast<int64_t>(1LL))], ben::String("-"))))) {
          res.automation_path = args[(i + static_cast<int64_t>(1LL))];
          i += static_cast<int64_t>(1LL);
        }
      } else {
        if ((a == ben::String("--no-automation"))) {
          res.no_automation = true;
        } else {
          if ((a == ben::String("--speed"))) {
            if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
              res.err_msg = ben::String("--speed needs a value");
              return res;
            }
            res.speed_cps = string__parse_i64(args[(i + static_cast<int64_t>(1LL))], static_cast<int64_t>(0LL));
            i += static_cast<int64_t>(1LL);
          } else {
            if ((a == ben::String("--keymap"))) {
              if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
                res.err_msg = ben::String("--keymap needs a value");
                return res;
              }
              auto km = vim__vim_parse_keymap(args[(i + static_cast<int64_t>(1LL))]);
              if (km.empty()) {
                res.err_msg = (ben::String("unknown keymap ") + ben::to_str(args[(i + static_cast<int64_t>(1LL))]) + ben::String(" (cua, vscode, vim)"));
                return res;
              }
              res.keymap = km;
              i += static_cast<int64_t>(1LL);
            } else {
              if ((a == ben::String("--demo"))) {
                res.demo = true;
              } else {
                if ((a == ben::String("--headless"))) {
                  res.headless = true;
                } else {
                  if ((a == ben::String("--size"))) {
                    if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
                      res.err_msg = ben::String("--size needs a value");
                      return res;
                    }
                    auto v = args[(i + static_cast<int64_t>(1LL))];
                    auto xpos = string__index_of(v, ben::String("x"));
                    if ((xpos <= static_cast<int64_t>(0LL))) {
                      res.err_msg = ben::String("--size wants WxH");
                      return res;
                    }
                    res.cols = string__parse_i64(ben::ben_slice(v, static_cast<int64_t>(0LL), xpos), static_cast<int64_t>(100LL));
                    res.rows = string__parse_i64(ben::ben_slice(v, (xpos + static_cast<int64_t>(1LL)), static_cast<int64_t>(v.size())), static_cast<int64_t>(30LL));
                    i += static_cast<int64_t>(1LL);
                  } else {
                    if ((a == ben::String("--listen"))) {
                      if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
                        res.err_msg = ben::String("--listen needs a value");
                        return res;
                      }
                      res.is_serve = true;
                      res.serve_addr = args[(i + static_cast<int64_t>(1LL))];
                      i += static_cast<int64_t>(1LL);
                    } else {
                      if ((a == ben::String("--script"))) {
                        if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
                          res.err_msg = ben::String("--script needs a value");
                          return res;
                        }
                        res.script_path = args[(i + static_cast<int64_t>(1LL))];
                        i += static_cast<int64_t>(1LL);
                      } else {
                        if ((a == ben::String("--screenshot"))) {
                          if (((i + static_cast<int64_t>(1LL)) >= __ben_field_or_len(args))) {
                            res.err_msg = ben::String("--screenshot needs a value");
                            return res;
                          }
                          res.screenshot_path = args[(i + static_cast<int64_t>(1LL))];
                          i += static_cast<int64_t>(1LL);
                        } else {
                          if (ben::str_starts_with(a, ben::String("-"))) {
                            res.err_msg = (ben::String("unknown option ") + ben::to_str(a));
                            return res;
                          } else {
                            res.files.push_back(a);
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
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(129);
  return res;
}

ben::String _surface_architecture_check() {
  BEN_TRACE_FN("_surface_architecture_check", "src/main.ben", 131);
  BEN_TRACE_LINE(136);
  return syntax__tree_sitter_summary();
}

int64_t run_turbine(const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("run_turbine", "src/main.ben", 138);
  BEN_TRACE_LINE(139);
  (void)(_surface_architecture_check());
  BEN_TRACE_LINE(140);
  if (((__ben_field_or_len(args) >= static_cast<int64_t>(2LL)) && (ben::get_idx<1>(args) == ben::String("pack-extension")))) {
    if ((__ben_field_or_len(args) < static_cast<int64_t>(4LL))) {
      ben::print(ben::String("usage: turbine pack-extension CORE.wasm OUT.wasm"));
      return static_cast<int64_t>(2LL);
    }
    return host_ext__pack_extension_wasm(ben::get_idx<2>(args), ben::get_idx<3>(args));
  }
  BEN_TRACE_LINE(145);
  if (((__ben_field_or_len(args) >= static_cast<int64_t>(2LL)) && (ben::get_idx<1>(args) == ben::String("mcp")))) {
    auto sock = ben::String("");
    int64_t mi = static_cast<int64_t>(2LL);
    while (((mi + static_cast<int64_t>(1LL)) < __ben_field_or_len(args))) {
      if ((args[mi] == ben::String("--socket"))) {
        sock = args[(mi + static_cast<int64_t>(1LL))];
        break;
      }
      mi += static_cast<int64_t>(1LL);
    }
    return host_ext__run_mcp_stdio(sock);
  }
  BEN_TRACE_LINE(155);
  auto parsed = parse_cli(args);
  BEN_TRACE_LINE(156);
  if (parsed.help_exit) {
    ben::print(turbine_usage());
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(159);
  if ((!parsed.err_msg.empty())) {
    ben::print((ben::String("turbine: ") + ben::to_str(parsed.err_msg) + ben::String("\n\n") + ben::to_str(turbine_usage())));
    return static_cast<int64_t>(2LL);
  }
  BEN_TRACE_LINE(163);
  auto wb = workbench__wb_new(parsed.files, parsed.keymap, parsed.speed_cps);
  BEN_TRACE_LINE(164);
  auto open_menu_env = env__get_env_or(ben::String("TURBINE_OPEN_MENU"), ben::String(""));
  BEN_TRACE_LINE(165);
  if ((!open_menu_env.empty())) {
    wb.open_menu_idx = string__parse_i64(open_menu_env, (-static_cast<int64_t>(1LL)));
  }
  BEN_TRACE_LINE(167);
  if (parsed.demo) {
    workbench__wb_exec_command(wb, ben::String("ai.demo"));
  }
  BEN_TRACE_LINE(170);
  if (((!parsed.script_path.empty()) && fs__path_exists(parsed.script_path))) {
    auto scr_txt = ben::or_else(fs__read_text(parsed.script_path), ben::String(""));
    { auto __ben_iter = ben::RsValue::field_or_lines(scr_txt);
    for (const auto& line : __ben_iter) {
      auto resp = workbench__wb_exec_script_line(wb, line, parsed.cols, parsed.rows);
      if ((!resp.empty())) {
        ben::print(resp);
      }
    } }
  }
  BEN_TRACE_LINE(177);
  if (parsed.headless) {
    auto surf = workbench__wb_render_surface(wb, parsed.cols, parsed.rows);
    auto frame = surface__surface_to_text(surf);
    if ((!parsed.screenshot_path.empty())) {
      auto wr = fs__write_text(parsed.screenshot_path, frame);
      if ((!static_cast<bool>(wr))) {
        ben::print((ben::String("turbine: can't write ") + ben::to_str(parsed.screenshot_path) + ben::String(": ") + ben::to_str(__ben_field_or_msg(ben::RsValue::field_or_error(wr)))));
        return static_cast<int64_t>(1LL);
      }
    } else {
      if (parsed.script_path.empty()) {
        ben::print(frame);
      }
    }
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(189);
  if (parsed.is_serve) {
    return web_srv__web_serve(parsed.serve_addr, wb);
  }
  BEN_TRACE_LINE(192);
  auto has_display = (((env__has_env(ben::String("WAYLAND_DISPLAY")) || env__has_env(ben::String("DISPLAY"))) || env__has_env(ben::String("BENUI_SCREENSHOT"))) || env__has_env(ben::String("SHEAF_SCREENSHOT")));
  BEN_TRACE_LINE(193);
  if (has_display) {
    return ui_workbench__run_benui_desktop(wb);
  }
  BEN_TRACE_LINE(195);
  return tui__tui_run(wb);
}

