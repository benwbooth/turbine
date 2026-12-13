#include "ben_common.hpp"

ben::String workbench___default_workspace_dir() {
  BEN_TRACE_FN("workbench___default_workspace_dir", "src/workbench.ben", 57);
  BEN_TRACE_LINE(58);
  auto cwd = ben::or_else(env__current_dir(), ben::String("."));
  BEN_TRACE_LINE(59);
  if (fs__path_exists((ben::to_str(cwd) + ben::String("/src/main.ben")))) {
    return cwd;
  }
  BEN_TRACE_LINE(61);
  if (fs_is_dir(ben::String("/home/ben/src/turbine-ben"))) {
    return ben::String("/home/ben/src/turbine-ben");
  }
  BEN_TRACE_LINE(63);
  return cwd;
}

ben::String workbench___pick_initial_file(const ben::String& ws) {
  BEN_TRACE_FN("workbench___pick_initial_file", "src/workbench.ben", 65);
  BEN_TRACE_LINE(66);
  auto cands = ben::make_arr_or_tup((ben::to_str(ws) + ben::String("/src/main.ben")), (ben::to_str(ws) + ben::String("/src/workbench.ben")), (ben::to_str(ws) + ben::String("/README.md")), (ben::to_str(ws) + ben::String("/Build.toml")));
  BEN_TRACE_LINE(72);
  { auto __ben_iter = cands;
  for (const auto& c : __ben_iter) {
    if (fs__path_exists(c)) {
      return c;
    }
  } }
  BEN_TRACE_LINE(75);
  return ben::String("");
}

void workbench__wb_refresh_outline(Workbench& wb) {
  BEN_TRACE_FN("workbench__wb_refresh_outline", "src/workbench.ben", 77);
  BEN_TRACE_LINE(78);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    auto d = wb.docs[wb.active_doc];
    wb.outline = text_doc__doc_extract_outline(d);
    wb.blame_line = services__git_blame_line(wb.workspace_dir, d.path, (d.cursor_line + static_cast<int64_t>(1LL)));
  } else {
    wb.outline = {};
    wb.blame_line = ben::String("");
  }
}

Workbench workbench__wb_new(const ben::Array<ben::String>& files, const ben::String& keymap, int64_t speed_cps) {
  BEN_TRACE_FN("workbench__wb_new", "src/workbench.ben", 86);
  BEN_TRACE_LINE(87);
  auto ws = workbench___default_workspace_dir();
  BEN_TRACE_LINE(88);
  ben::Array<Document> docs;
  BEN_TRACE_LINE(89);
  int64_t nid = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(90);
  { auto __ben_iter = files;
  for (const auto& fp : __ben_iter) {
    if ((!fp.empty())) {
      if ((fs__path_exists(fp) && (!fs_is_dir(fp)))) {
        docs.push_back(text_doc__doc_from_file(nid, fp));
      } else {
        auto nd = text_doc__doc_new(nid, fs__basename(fp));
        nd.path = fp;
        nd.language = syntax__detect_language(fp, ben::String(""));
        docs.push_back(nd);
      }
      nid += static_cast<int64_t>(1LL);
    }
  } }
  BEN_TRACE_LINE(100);
  if ((__ben_field_or_len(docs) == static_cast<int64_t>(0LL))) {
    auto init_f = workbench___pick_initial_file(ws);
    if ((!init_f.empty())) {
      docs.push_back(text_doc__doc_from_file(nid, init_f));
      nid += static_cast<int64_t>(1LL);
      { auto __ben_iter = ben::make_arr_or_tup((ben::to_str(ws) + ben::String("/Build.toml")), (ben::to_str(ws) + ben::String("/src/ui_workbench.ben")));
      for (const auto& extra : __ben_iter) {
        if (((extra != init_f) && fs__path_exists(extra))) {
          docs.push_back(text_doc__doc_from_file(nid, extra));
          nid += static_cast<int64_t>(1LL);
        }
      } }
    } else {
      docs.push_back(text_doc__doc_new(nid, ben::String("Untitled")));
      nid += static_cast<int64_t>(1LL);
    }
  }
  BEN_TRACE_LINE(114);
  auto active0 = ben::get_idx<0>(docs);
  BEN_TRACE_LINE(115);
  auto entries = host_ext__list_workspace_entries(ws, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(116);
  auto lsp_c = services__lsp_new(ws, active0.language);
  BEN_TRACE_LINE(117);
  (void)(services__lsp_run_check(lsp_c, active0.path));
  BEN_TRACE_LINE(118);
  auto timeline = services__git_log_commits(ws);
  BEN_TRACE_LINE(119);
  auto test_exp = services__test_explorer_discover(ws);
  BEN_TRACE_LINE(120);
  auto exts = host_ext__scan_extensions();
  BEN_TRACE_LINE(121);
  auto term_v = terminal__term_new(ws);
  BEN_TRACE_LINE(122);
  auto wb = Workbench{ws, ben::move(docs), static_cast<int64_t>(0LL), nid, entries, true, true, true, false, {}, ben::move(timeline), ben::String(""), lsp_c, services__dap_new(), ben::move(test_exp), exts, host_ext__host_local(ws), ben::move(term_v), ai_agent__ai_new(speed_cps), vim__vim_new(keymap), surface__scheme_by_name(ben::String("Turbine Dark")), surface__build_menus(), (-static_cast<int64_t>(1LL)), ben::String(""), true, true, true, false, ben::String("problems"), ben::String(""), ben::make_arr_or_tup((ben::String("Turbine BenLang IDE initialized in ") + ben::to_str(ws)), syntax__tree_sitter_summary(), (ben::String("Loaded ") + ben::to_str(__ben_field_or_len(entries)) + ben::String(" workspace entries, ") + ben::to_str(__ben_field_or_len(exts)) + ben::String(" WASI extension(s)"))), ben::String("editor"), ben::RsValue::field_or_status(lsp_c), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false};
  BEN_TRACE_LINE(167);
  workbench__wb_refresh_outline(wb);
  BEN_TRACE_LINE(169);
  if (fs_is_dir((ben::to_str(ws) + ben::String("/src")))) {
    workbench__wb_toggle_dir(wb, (ben::to_str(ws) + ben::String("/src")));
  }
  BEN_TRACE_LINE(171);
  return wb;
}

void workbench__wb_log_output(Workbench& wb, const ben::String& msg) {
  BEN_TRACE_FN("workbench__wb_log_output", "src/workbench.ben", 173);
  BEN_TRACE_LINE(174);
  wb.output_lines.push_back(msg);
  BEN_TRACE_LINE(175);
  if ((__ben_field_or_len(wb.output_lines) > static_cast<int64_t>(200LL))) {
    ben::Array<ben::String> trimmed;
    auto i = (__ben_field_or_len(wb.output_lines) - static_cast<int64_t>(200LL));
    while ((i < __ben_field_or_len(wb.output_lines))) {
      trimmed.push_back(wb.output_lines[i]);
      i += static_cast<int64_t>(1LL);
    }
    wb.output_lines = ben::move(trimmed);
  }
}

void workbench__wb_open_file(Workbench& wb, const ben::String& path) {
  BEN_TRACE_FN("workbench__wb_open_file", "src/workbench.ben", 183);
  BEN_TRACE_LINE(184);
  if (path.empty()) {
    return;
  }
  BEN_TRACE_LINE(186);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(187);
  while ((i < __ben_field_or_len(wb.docs))) {
    if ((wb.docs[i].path == path)) {
      wb.active_doc = i;
      wb.editor_scroll_y = static_cast<int64_t>(0LL);
      workbench__wb_refresh_outline(wb);
      wb.status_msg = (ben::String("Switched to ") + ben::to_str(wb.docs[i].title));
      return;
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(195);
  if ((fs__path_exists(path) && (!fs_is_dir(path)))) {
    auto d = text_doc__doc_from_file(wb.next_doc_id, path);
    wb.next_doc_id += static_cast<int64_t>(1LL);
    wb.docs.push_back(d);
    wb.active_doc = (__ben_field_or_len(wb.docs) - static_cast<int64_t>(1LL));
    wb.editor_scroll_y = static_cast<int64_t>(0LL);
    wb.lsp = services__lsp_new(wb.workspace_dir, d.language);
    (void)(services__lsp_run_check(wb.lsp, d.path));
    workbench__wb_refresh_outline(wb);
    wb.status_msg = (ben::String("Opened ") + ben::to_str(d.title) + ben::String(" (") + ben::to_str(d.encoding) + ben::String(", ") + ben::to_str(d.eol) + ben::String(")"));
    workbench__wb_log_output(wb, (ben::String("Opened ") + ben::to_str(path)));
  }
}

void workbench__wb_new_untitled(Workbench& wb) {
  BEN_TRACE_FN("workbench__wb_new_untitled", "src/workbench.ben", 207);
  BEN_TRACE_LINE(208);
  auto d = text_doc__doc_new(wb.next_doc_id, (ben::String("Untitled-") + ben::to_str(wb.next_doc_id)));
  BEN_TRACE_LINE(209);
  wb.next_doc_id += static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(210);
  wb.docs.push_back(d);
  BEN_TRACE_LINE(211);
  wb.active_doc = (__ben_field_or_len(wb.docs) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(212);
  wb.editor_scroll_y = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(213);
  workbench__wb_refresh_outline(wb);
  BEN_TRACE_LINE(214);
  wb.status_msg = (ben::String("Created ") + ben::to_str(d.title));
}

void workbench__wb_close_doc(Workbench& wb, int64_t idx) {
  BEN_TRACE_FN("workbench__wb_close_doc", "src/workbench.ben", 216);
  BEN_TRACE_LINE(217);
  if (((idx < static_cast<int64_t>(0LL)) || (idx >= __ben_field_or_len(wb.docs)))) {
    return;
  }
  BEN_TRACE_LINE(219);
  if ((__ben_field_or_len(wb.docs) == static_cast<int64_t>(1LL))) {
    wb.docs.set(static_cast<int64_t>(0LL), text_doc__doc_new(wb.next_doc_id, ben::String("Untitled")));
    wb.next_doc_id += static_cast<int64_t>(1LL);
    wb.active_doc = static_cast<int64_t>(0LL);
    workbench__wb_refresh_outline(wb);
    return;
  }
  BEN_TRACE_LINE(225);
  ben::Array<Document> next_docs;
  BEN_TRACE_LINE(226);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(227);
  while ((i < __ben_field_or_len(wb.docs))) {
    if ((i != idx)) {
      next_docs.push_back(wb.docs[i]);
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(231);
  wb.docs = ben::move(next_docs);
  BEN_TRACE_LINE(232);
  if ((wb.active_doc >= __ben_field_or_len(wb.docs))) {
    wb.active_doc = (__ben_field_or_len(wb.docs) - static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(234);
  workbench__wb_refresh_outline(wb);
}

void workbench__wb_toggle_dir(Workbench& wb, const ben::String& path) {
  BEN_TRACE_FN("workbench__wb_toggle_dir", "src/workbench.ben", 236);
  BEN_TRACE_LINE(237);
  ben::Array<FileEntry> next_entries;
  BEN_TRACE_LINE(238);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(239);
  while ((i < __ben_field_or_len(wb.explorer_entries))) {
    auto e = wb.explorer_entries[i];
    if (((e.path == path) && e.is_dir)) {
      if (e.expanded) {
        next_entries.push_back(FileEntry{e.name, e.path, true, e.depth, false});
        auto j = (i + static_cast<int64_t>(1LL));
        while (((j < __ben_field_or_len(wb.explorer_entries)) && (wb.explorer_entries[j].depth > e.depth))) {
          j += static_cast<int64_t>(1LL);
        }
        i = j;
        continue;
      } else {
        next_entries.push_back(FileEntry{e.name, e.path, true, e.depth, true});
        auto children = host_ext__list_workspace_entries(e.path, (e.depth + static_cast<int64_t>(1LL)));
        { auto __ben_iter = children;
        for (const auto& ch : __ben_iter) {
          next_entries.push_back(ch);
        } }
      }
    } else {
      next_entries.push_back(e);
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(258);
  wb.explorer_entries = ben::move(next_entries);
}

void workbench__wb_save_active(Workbench& wb) {
  BEN_TRACE_FN("workbench__wb_save_active", "src/workbench.ben", 260);
  BEN_TRACE_LINE(261);
  if (((wb.active_doc < static_cast<int64_t>(0LL)) || (wb.active_doc >= __ben_field_or_len(wb.docs)))) {
    return;
  }
  BEN_TRACE_LINE(263);
  auto d = wb.docs[wb.active_doc];
  BEN_TRACE_LINE(264);
  if (d.path.empty()) {
    d.path = (ben::to_str(wb.workspace_dir) + ben::String("/untitled-") + ben::to_str(d.id) + ben::String(".txt"));
    d.title = fs__basename(d.path);
  }
  BEN_TRACE_LINE(267);
  auto ok = text_doc__doc_save(d);
  BEN_TRACE_LINE(268);
  wb.docs.set(wb.active_doc, d);
  BEN_TRACE_LINE(269);
  if (ok) {
    (void)(services__lsp_run_check(wb.lsp, d.path));
    wb.status_msg = (ben::String("Saved ") + ben::to_str(d.title));
    workbench__wb_log_output(wb, (ben::String("Saved ") + ben::to_str(d.path)));
  } else {
    wb.status_msg = (ben::String("Failed to save ") + ben::to_str(d.title));
  }
}

void workbench__wb_exec_command(Workbench& wb, const ben::String& cmd) {
  BEN_TRACE_FN("workbench__wb_exec_command", "src/workbench.ben", 276);
  BEN_TRACE_LINE(277);
  wb.open_menu_idx = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(278);
  wb.open_popup = ben::String("");
  BEN_TRACE_LINE(279);
  if ((cmd == ben::String("file.new"))) {
    workbench__wb_new_untitled(wb);
  } else {
    if ((cmd == ben::String("file.save"))) {
      workbench__wb_save_active(wb);
    } else {
      if ((cmd == ben::String("file.close"))) {
        workbench__wb_close_doc(wb, wb.active_doc);
      } else {
        if ((cmd == ben::String("file.quit"))) {
          wb.should_quit = true;
        } else {
          if ((cmd == ben::String("edit.undo"))) {
            if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
              auto d = wb.docs[wb.active_doc];
              (void)(text_doc__doc_undo(d));
              wb.docs.set(wb.active_doc, d);
              workbench__wb_refresh_outline(wb);
            }
          } else {
            if ((cmd == ben::String("edit.redo"))) {
              if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                auto d = wb.docs[wb.active_doc];
                (void)(text_doc__doc_redo(d));
                wb.docs.set(wb.active_doc, d);
                workbench__wb_refresh_outline(wb);
              }
            } else {
              if ((cmd == ben::String("view.explorer"))) {
                wb.show_explorer = (!wb.show_explorer);
              } else {
                if ((cmd == ben::String("view.panel"))) {
                  wb.show_panel = (!wb.show_panel);
                } else {
                  if ((cmd == ben::String("view.ai"))) {
                    wb.show_ai = (!wb.show_ai);
                  } else {
                    if ((cmd == ben::String("view.problems"))) {
                      wb.show_panel = true;
                      wb.panel_tab = ben::String("problems");
                    } else {
                      if ((cmd == ben::String("view.output"))) {
                        wb.show_panel = true;
                        wb.panel_tab = ben::String("output");
                      } else {
                        if ((((cmd == ben::String("view.terminal")) || (cmd == ben::String("term.new"))) || (cmd == ben::String("term.dos_shell")))) {
                          wb.show_panel = true;
                          wb.panel_tab = ben::String("terminal");
                          wb.focus_target = ben::String("terminal");
                          wb.status_msg = ben::String("DOS Shell ready");
                        } else {
                          if ((cmd == ben::String("term.clear"))) {
                            wb.term.lines = {};
                          } else {
                            if ((cmd == ben::String("run.check"))) {
                              if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                                auto d = wb.docs[wb.active_doc];
                                (void)(services__lsp_run_check(wb.lsp, d.path));
                                wb.show_panel = true;
                                wb.panel_tab = ben::String("problems");
                                wb.status_msg = ben::RsValue::field_or_status(wb.lsp);
                                workbench__wb_log_output(wb, ben::RsValue::field_or_status(wb.lsp));
                              }
                            } else {
                              if ((cmd == ben::String("run.debug"))) {
                                if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                                  auto d = wb.docs[wb.active_doc];
                                  services__dap_start(wb.dap, d.path, (d.cursor_line + static_cast<int64_t>(1LL)));
                                  wb.show_panel = true;
                                  wb.panel_tab = ben::String("debug");
                                  wb.status_msg = (ben::String("DAP active (") + ben::to_str(wb.dap.adapter) + ben::String(") at line ") + ben::to_str(wb.dap.current_line));
                                }
                              } else {
                                if (((cmd == ben::String("run.step_over")) || (cmd == ben::String("run.step_into")))) {
                                  services__dap_step(wb.dap);
                                  wb.status_msg = (ben::String("DAP stepped to line ") + ben::to_str(wb.dap.current_line));
                                } else {
                                  if ((cmd == ben::String("run.breakpoint"))) {
                                    if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                                      auto d = wb.docs[wb.active_doc];
                                      text_doc__doc_toggle_breakpoint(d, d.cursor_line);
                                      wb.docs.set(wb.active_doc, d);
                                      wb.status_msg = (ben::String("Toggled breakpoint at line ") + ben::to_str((d.cursor_line + static_cast<int64_t>(1LL))));
                                    }
                                  } else {
                                    if ((cmd == ben::String("run.tests"))) {
                                      wb.test_exp = services__test_explorer_discover(wb.workspace_dir);
                                      wb.show_panel = true;
                                      wb.panel_tab = ben::String("output");
                                      workbench__wb_log_output(wb, wb.test_exp.last_summary);
                                      wb.status_msg = wb.test_exp.last_summary;
                                    } else {
                                      if ((cmd == ben::String("ai.new_chat"))) {
                                        wb.show_ai = true;
                                        wb.ai = ai_agent__ai_new(wb.ai.driver.speed_cps);
                                        wb.focus_target = ben::String("ai_input");
                                        wb.status_msg = ben::String("Started new AI chat");
                                      } else {
                                        if (((cmd == ben::String("ai.demo")) || (cmd == ben::String("agent.demo")))) {
                                          wb.show_ai = true;
                                          wb.ai.agent_running = true;
                                          (void)(ai_agent__ai_submit_prompt(wb.ai, ben::String("Inspect workspace and summarize active file"), wb.docs[wb.active_doc].title));
                                          wb.ai.agent_running = false;
                                          wb.status_msg = ben::String("Agent demo completed");
                                        } else {
                                          if ((cmd == ben::String("ai.attach_file"))) {
                                            if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                                              auto d = wb.docs[wb.active_doc];
                                              wb.ai.attached_context = (ben::String("@") + ben::to_str(d.title));
                                              wb.show_ai = true;
                                              wb.focus_target = ben::String("ai_input");
                                            }
                                          } else {
                                            if ((cmd == ben::String("options.keymap"))) {
                                              if ((wb.vim.keymap == ben::String("cua"))) {
                                                wb.vim = vim__vim_new(ben::String("vim"));
                                              } else {
                                                if ((wb.vim.keymap == ben::String("vim"))) {
                                                  wb.vim = vim__vim_new(ben::String("vscode"));
                                                } else {
                                                  wb.vim = vim__vim_new(ben::String("cua"));
                                                }
                                              }
                                              wb.status_msg = (ben::String("Keymap: ") + ben::to_str(wb.vim.keymap));
                                            } else {
                                              if ((cmd == ben::String("options.theme"))) {
                                                if ((wb.scheme.name == ben::String("Turbine Dark"))) {
                                                  wb.scheme = surface__scheme_by_name(ben::String("Turbo"));
                                                } else {
                                                  if ((wb.scheme.name == ben::String("Turbo"))) {
                                                    wb.scheme = surface__scheme_by_name(ben::String("QBasic"));
                                                  } else {
                                                    if ((wb.scheme.name == ben::String("QBasic"))) {
                                                      wb.scheme = surface__scheme_by_name(ben::String("Amber"));
                                                    } else {
                                                      wb.scheme = surface__scheme_by_name(ben::String("Turbine Dark"));
                                                    }
                                                  }
                                                }
                                                wb.status_msg = (ben::String("Theme: ") + ben::to_str(wb.scheme.name));
                                              } else {
                                                if ((cmd == ben::String("window.zoom"))) {
                                                  wb.zoomed = (!wb.zoomed);
                                                } else {
                                                  if ((cmd == ben::String("window.next"))) {
                                                    if ((__ben_field_or_len(wb.docs) > static_cast<int64_t>(0LL))) {
                                                      wb.active_doc = ((wb.active_doc + static_cast<int64_t>(1LL)) % __ben_field_or_len(wb.docs));
                                                      workbench__wb_refresh_outline(wb);
                                                    }
                                                  } else {
                                                    if ((((cmd == ben::String("help.about")) || (cmd == ben::String("help.guide"))) || (cmd == ben::String("help.shortcuts")))) {
                                                      wb.show_panel = true;
                                                      wb.panel_tab = ben::String("output");
                                                      workbench__wb_log_output(wb, ben::String("Turbine IDE (Pure BenLang) — F1 Help | F2 Save | F3 Open | F5 Zoom | F6 Next | F9 Check | F10 Menu"));
                                                      wb.status_msg = ben::String("Turbine Help shown in Output");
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
            }
          }
        }
      }
    }
  }
}

void workbench__wb_handle_key(Workbench& wb, const ben::String& key) {
  BEN_TRACE_FN("workbench__wb_handle_key", "src/workbench.ben", 395);
  BEN_TRACE_LINE(396);
  if (key.empty()) {
    return;
  }
  BEN_TRACE_LINE(398);
  if ((wb.focus_target == ben::String("ai_input"))) {
    if ((key == ben::String("Esc"))) {
      wb.focus_target = ben::String("editor");
      return;
    }
    if ((key == ben::String("Enter"))) {
      auto ctx = ben::String("");
      if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
        ctx = ben::str_join(ben::RsValue::field_or_lines(wb.docs[wb.active_doc]), ben::String("\n"));
        if ((__ben_field_or_len(ctx) > static_cast<int64_t>(1500LL))) {
          ctx = ben::ben_slice(ctx, static_cast<int64_t>(0LL), static_cast<int64_t>(1500LL));
        }
      }
      (void)(ai_agent__ai_submit_prompt(wb.ai, ben::String(""), ctx));
      return;
    }
    if ((key == ben::String("Backspace"))) {
      if ((__ben_field_or_len(wb.ai.input_buf) > static_cast<int64_t>(0LL))) {
        wb.ai.input_buf = ben::ben_slice(wb.ai.input_buf, static_cast<int64_t>(0LL), (__ben_field_or_len(wb.ai.input_buf) - static_cast<int64_t>(1LL)));
      }
      return;
    }
    if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
      wb.ai.input_buf += key;
    }
    return;
  }
  BEN_TRACE_LINE(417);
  if ((wb.focus_target == ben::String("terminal"))) {
    if ((key == ben::String("Esc"))) {
      wb.focus_target = ben::String("editor");
      return;
    }
    if ((key == ben::String("Enter"))) {
      auto cmd = wb.term.input_buf;
      wb.term.input_buf = ben::String("");
      terminal__term_exec(wb.term, cmd);
      return;
    }
    if ((key == ben::String("Backspace"))) {
      if ((__ben_field_or_len(wb.term.input_buf) > static_cast<int64_t>(0LL))) {
        wb.term.input_buf = ben::ben_slice(wb.term.input_buf, static_cast<int64_t>(0LL), (__ben_field_or_len(wb.term.input_buf) - static_cast<int64_t>(1LL)));
      }
      return;
    }
    if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
      wb.term.input_buf += key;
    }
    return;
  }
  BEN_TRACE_LINE(433);
  if (((wb.active_doc < static_cast<int64_t>(0LL)) || (wb.active_doc >= __ben_field_or_len(wb.docs)))) {
    return;
  }
  BEN_TRACE_LINE(435);
  auto d = wb.docs[wb.active_doc];
  BEN_TRACE_LINE(436);
  auto ex = vim__vim_handle_key(wb.vim, d, key);
  BEN_TRACE_LINE(437);
  wb.docs.set(wb.active_doc, d);
  BEN_TRACE_LINE(438);
  if ((ex.kind == ben::String("quit"))) {
    wb.should_quit = true;
  } else {
    if ((ex.kind == ben::String("save"))) {
      workbench__wb_save_active(wb);
    } else {
      if ((ex.kind == ben::String("save_quit"))) {
        workbench__wb_save_active(wb);
        wb.should_quit = true;
      } else {
        if ((ex.kind == ben::String("open"))) {
          workbench__wb_open_file(wb, ex.arg);
        } else {
          if ((ex.kind == ben::String("next_tab"))) {
            workbench__wb_exec_command(wb, ben::String("window.next"));
          } else {
            if ((ex.kind == ben::String("goto_line"))) {
              auto ln = string__parse_i64(ex.arg, static_cast<int64_t>(1LL));
              auto d2 = wb.docs[wb.active_doc];
              d2.cursor_line = (ln - static_cast<int64_t>(1LL));
              text_doc__doc_clamp_cursor(d2);
              wb.docs.set(wb.active_doc, d2);
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(455);
  workbench__wb_refresh_outline(wb);
}

Surface workbench__wb_render_surface(const Workbench& wb, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("workbench__wb_render_surface", "src/workbench.ben", 457);
  BEN_TRACE_LINE(458);
  auto s = surface__surface_new(cols, rows);
  BEN_TRACE_LINE(459);
  auto sc = wb.scheme;
  BEN_TRACE_LINE(460);
  surface__surface_clear(s, sc.text_fg, sc.desktop_bg);
  BEN_TRACE_LINE(463);
  surface__surface_fill_rect(s, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), cols, static_cast<int64_t>(1LL), ben::String(" "), sc.bar_fg, sc.bar_bg);
  BEN_TRACE_LINE(464);
  surface__surface_put_str(s, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), (cols - static_cast<int64_t>(12LL)), ben::String("≡  File  Edit  Selection  View  Go  Run  Terminal  AI  Tools  Help"), sc.bar_fg, sc.bar_bg, false);
  BEN_TRACE_LINE(465);
  if ((cols >= static_cast<int64_t>(30LL))) {
    surface__surface_put_str(s, (cols - static_cast<int64_t>(10LL)), static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), ben::String("[▌][▄][▐]"), sc.muted_fg, sc.bar_bg, false);
  }
  BEN_TRACE_LINE(468);
  if ((rows < static_cast<int64_t>(4LL))) {
    return s;
  }
  BEN_TRACE_LINE(471);
  int64_t body_y = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(472);
  auto body_h = (rows - static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(473);
  int64_t left_w = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(474);
  if (((wb.show_explorer && (!wb.zoomed)) && (cols >= static_cast<int64_t>(64LL)))) {
    left_w = static_cast<int64_t>(28LL);
  }
  BEN_TRACE_LINE(476);
  int64_t right_w = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(477);
  if (((wb.show_ai && (!wb.zoomed)) && (cols >= static_cast<int64_t>(96LL)))) {
    right_w = static_cast<int64_t>(28LL);
  }
  BEN_TRACE_LINE(479);
  auto center_x = left_w;
  BEN_TRACE_LINE(480);
  auto center_w = ((cols - left_w) - right_w);
  BEN_TRACE_LINE(481);
  int64_t panel_h = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(482);
  if (((wb.show_panel && (!wb.zoomed)) && (body_h >= static_cast<int64_t>(14LL)))) {
    panel_h = static_cast<int64_t>(6LL);
  }
  BEN_TRACE_LINE(484);
  auto editor_h = (body_h - panel_h);
  BEN_TRACE_LINE(487);
  if ((left_w > static_cast<int64_t>(0LL))) {
    surface__surface_draw_box(s, static_cast<int64_t>(0LL), body_y, left_w, body_h, false, sc.border_fg, sc.desktop_bg);
    surface__surface_put_str(s, static_cast<int64_t>(2LL), body_y, (left_w - static_cast<int64_t>(4LL)), ben::String(" Explorer "), sc.active_border_fg, sc.desktop_bg, true);
    auto ry = (body_y + static_cast<int64_t>(1LL));
    if ((ry < ((body_y + body_h) - static_cast<int64_t>(1LL)))) {
      surface__surface_put_str(s, static_cast<int64_t>(1LL), ry, (left_w - static_cast<int64_t>(2LL)), ben::String("▾ Open Editors"), sc.text_fg, sc.desktop_bg, false);
      ry += static_cast<int64_t>(1LL);
    }
    { auto __ben_iter = wb.docs;
    for (const auto& d : __ben_iter) {
      if ((ry >= ((body_y + body_h) - static_cast<int64_t>(4LL)))) {
        break;
      }
      surface__surface_put_str(s, static_cast<int64_t>(2LL), ry, (left_w - static_cast<int64_t>(4LL)), (ben::String("  ") + ben::to_str(d.title)), sc.muted_fg, sc.desktop_bg, false);
      ry += static_cast<int64_t>(1LL);
    } }
    if ((ry < ((body_y + body_h) - static_cast<int64_t>(1LL)))) {
      auto ws_name = fs__basename(wb.workspace_dir);
      surface__surface_put_str(s, static_cast<int64_t>(1LL), ry, (left_w - static_cast<int64_t>(2LL)), (ben::String("▾ ") + ben::to_str(ws_name)), sc.text_fg, sc.desktop_bg, false);
      ry += static_cast<int64_t>(1LL);
    }
    { auto __ben_iter = wb.explorer_entries;
    for (const auto& e : __ben_iter) {
      if ((ry >= ((body_y + body_h) - static_cast<int64_t>(3LL)))) {
        break;
      }
      auto pfx = ben::String("  ");
      if (e.is_dir) {
        pfx = ben::String("▸ ");
      }
      surface__surface_put_str(s, static_cast<int64_t>(2LL), ry, (left_w - static_cast<int64_t>(4LL)), (ben::to_str(pfx) + ben::to_str(e.name)), sc.text_fg, sc.desktop_bg, false);
      ry += static_cast<int64_t>(1LL);
    } }
  }
  BEN_TRACE_LINE(513);
  if (((center_w >= static_cast<int64_t>(10LL)) && (editor_h >= static_cast<int64_t>(4LL)))) {
    surface__surface_draw_box(s, center_x, body_y, center_w, editor_h, true, sc.active_border_fg, sc.desktop_bg);
    if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
      auto doc = wb.docs[wb.active_doc];
      surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), body_y, (center_w - static_cast<int64_t>(8LL)), (ben::String(" ") + ben::to_str(doc.title) + ben::String(" ")), sc.active_border_fg, sc.desktop_bg, true);
      surface__surface_put_str(s, ((center_x + center_w) - static_cast<int64_t>(5LL)), body_y, static_cast<int64_t>(4LL), ben::String("[↕]"), sc.muted_fg, sc.desktop_bg, false);
      int64_t ly = static_cast<int64_t>(0LL);
      auto max_vis = (editor_h - static_cast<int64_t>(2LL));
      while ((ly < max_vis)) {
        auto li = (doc.scroll_line + ly);
        if ((li >= __ben_field_or_len(ben::RsValue::field_or_lines(doc)))) {
          break;
        }
        auto lnum = ben::to_str((li + static_cast<int64_t>(1LL)));
        surface__surface_put_str(s, (center_x + static_cast<int64_t>(1LL)), ((body_y + static_cast<int64_t>(1LL)) + ly), static_cast<int64_t>(4LL), lnum, sc.muted_fg, sc.desktop_bg, false);
        surface__surface_put_str(s, (center_x + static_cast<int64_t>(6LL)), ((body_y + static_cast<int64_t>(1LL)) + ly), (center_w - static_cast<int64_t>(8LL)), ben::RsValue::field_or_lines(doc)[li], sc.text_fg, sc.desktop_bg, false);
        ly += static_cast<int64_t>(1LL);
      }
      auto pos_lbl = (ben::String(" ") + ben::to_str((doc.cursor_line + static_cast<int64_t>(1LL))) + ben::String(":") + ben::to_str((doc.cursor_col + static_cast<int64_t>(1LL))) + ben::String(" "));
      surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), ((body_y + editor_h) - static_cast<int64_t>(1LL)), (center_w - static_cast<int64_t>(4LL)), pos_lbl, sc.muted_fg, sc.desktop_bg, false);
    }
  }
  BEN_TRACE_LINE(533);
  if (((panel_h > static_cast<int64_t>(0LL)) && (center_w >= static_cast<int64_t>(10LL)))) {
    auto py = (body_y + editor_h);
    surface__surface_draw_box(s, center_x, py, center_w, panel_h, false, sc.border_fg, sc.desktop_bg);
    surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), py, (center_w - static_cast<int64_t>(4LL)), ben::String(" Problems  Output  Debug  Terminal "), sc.active_border_fg, sc.desktop_bg, true);
    if ((wb.panel_tab == ben::String("problems"))) {
      if ((__ben_field_or_len(wb.lsp.diagnostics) == static_cast<int64_t>(0LL))) {
        surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), (py + static_cast<int64_t>(1LL)), (center_w - static_cast<int64_t>(4LL)), ben::String("No problems have been detected."), sc.muted_fg, sc.desktop_bg, false);
      } else {
        int64_t pi = static_cast<int64_t>(0LL);
        while (((pi < __ben_field_or_len(wb.lsp.diagnostics)) && ((pi + static_cast<int64_t>(1LL)) < (panel_h - static_cast<int64_t>(1LL))))) {
          surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), ((py + static_cast<int64_t>(1LL)) + pi), (center_w - static_cast<int64_t>(4LL)), __ben_field_or_msg(wb.lsp.diagnostics[pi]), sc.text_fg, sc.desktop_bg, false);
          pi += static_cast<int64_t>(1LL);
        }
      }
    } else {
      if ((wb.panel_tab == ben::String("terminal"))) {
        int64_t ti = static_cast<int64_t>(0LL);
        while (((ti < __ben_field_or_len(ben::RsValue::field_or_lines(wb.term))) && ((ti + static_cast<int64_t>(1LL)) < (panel_h - static_cast<int64_t>(1LL))))) {
          surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), ((py + static_cast<int64_t>(1LL)) + ti), (center_w - static_cast<int64_t>(4LL)), ben::RsValue::field_or_lines(wb.term)[ti], sc.text_fg, sc.desktop_bg, false);
          ti += static_cast<int64_t>(1LL);
        }
      } else {
        int64_t oi = static_cast<int64_t>(0LL);
        while (((oi < __ben_field_or_len(wb.output_lines)) && ((oi + static_cast<int64_t>(1LL)) < (panel_h - static_cast<int64_t>(1LL))))) {
          surface__surface_put_str(s, (center_x + static_cast<int64_t>(2LL)), ((py + static_cast<int64_t>(1LL)) + oi), (center_w - static_cast<int64_t>(4LL)), wb.output_lines[oi], sc.text_fg, sc.desktop_bg, false);
          oi += static_cast<int64_t>(1LL);
        }
      }
    }
  }
  BEN_TRACE_LINE(557);
  if ((right_w > static_cast<int64_t>(0LL))) {
    auto ax = (cols - right_w);
    surface__surface_draw_box(s, ax, body_y, right_w, body_h, false, sc.border_fg, sc.desktop_bg);
    surface__surface_put_str(s, (ax + static_cast<int64_t>(2LL)), body_y, (right_w - static_cast<int64_t>(4LL)), ben::String(" New Chat ▾ "), sc.accent_fg, sc.accent_bg, true);
    surface__surface_put_str(s, (ax + static_cast<int64_t>(2LL)), (body_y + static_cast<int64_t>(1LL)), (right_w - static_cast<int64_t>(4LL)), ben::String("AI Chat"), sc.text_fg, sc.desktop_bg, true);
    auto my = (body_y + static_cast<int64_t>(3LL));
    { auto __ben_iter = wb.ai.messages;
    for (const auto& m : __ben_iter) {
      if ((my >= ((body_y + body_h) - static_cast<int64_t>(3LL)))) {
        break;
      }
      surface__surface_put_str(s, (ax + static_cast<int64_t>(2LL)), my, (right_w - static_cast<int64_t>(4LL)), (ben::to_str(m.role) + ben::String(": ") + ben::to_str(m.text)), sc.muted_fg, sc.desktop_bg, false);
      my += static_cast<int64_t>(1LL);
    } }
    surface__surface_put_str(s, (ax + static_cast<int64_t>(2LL)), ((body_y + body_h) - static_cast<int64_t>(2LL)), (right_w - static_cast<int64_t>(4LL)), ben::String("Ask, or tell it what to do..."), sc.muted_fg, sc.desktop_bg, false);
  }
  BEN_TRACE_LINE(571);
  auto sy = (rows - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(572);
  surface__surface_fill_rect(s, static_cast<int64_t>(0LL), sy, cols, static_cast<int64_t>(1LL), ben::String(" "), sc.status_fg, sc.status_bg);
  BEN_TRACE_LINE(573);
  auto d_cur = text_doc__doc_new(static_cast<int64_t>(0LL), ben::String("Untitled"));
  BEN_TRACE_LINE(574);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    d_cur = wb.docs[wb.active_doc];
  }
  BEN_TRACE_LINE(576);
  auto left_s = (ben::String(" ■ ") + ben::to_str(__ben_field_or_len(wb.lsp.diagnostics)) + ben::String(" ▲ 0  ") + ben::to_str(wb.status_msg));
  BEN_TRACE_LINE(577);
  auto right_s = (ben::to_str(vim__vim_mode_badge(wb.vim)) + ben::String("  Ln ") + ben::to_str((d_cur.cursor_line + static_cast<int64_t>(1LL))) + ben::String(", Col ") + ben::to_str((d_cur.cursor_col + static_cast<int64_t>(1LL))) + ben::String("  ") + ben::to_str(d_cur.encoding) + ben::String("  ") + ben::to_str(d_cur.eol) + ben::String("  ") + ben::to_str(d_cur.language) + ben::String("  INS "));
  BEN_TRACE_LINE(578);
  surface__surface_put_str(s, static_cast<int64_t>(0LL), sy, (cols / static_cast<int64_t>(2LL)), left_s, sc.status_fg, sc.status_bg, false);
  BEN_TRACE_LINE(579);
  auto rx = (cols - __ben_field_or_len(right_s));
  BEN_TRACE_LINE(580);
  if ((rx < (cols / static_cast<int64_t>(2LL)))) {
    rx = (cols / static_cast<int64_t>(2LL));
  }
  BEN_TRACE_LINE(582);
  surface__surface_put_str(s, rx, sy, (cols - rx), right_s, sc.status_fg, sc.status_bg, false);
  BEN_TRACE_LINE(583);
  return s;
}

ben::String workbench__wb_snapshot_json(const Workbench& wb, int64_t cols, int64_t rows, bool include_screen) {
  BEN_TRACE_FN("workbench__wb_snapshot_json", "src/workbench.ben", 585);
  BEN_TRACE_LINE(586);
  auto title = ben::String("Untitled");
  BEN_TRACE_LINE(587);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    title = wb.docs[wb.active_doc].title;
  }
  BEN_TRACE_LINE(589);
  if (include_screen) {
    auto surf = workbench__wb_render_surface(wb, cols, rows);
    auto scr = surface__surface_to_text(surf);
    return (ben::String("{\"ok\":true,\"title\":") + ben::to_str(json__quote(title)) + ben::String(",\"keymap\":") + ben::to_str(json__quote(wb.vim.keymap)) + ben::String(",\"screen\":") + ben::to_str(json__quote(scr)) + ben::String("}"));
  }
  BEN_TRACE_LINE(593);
  return (ben::String("{\"ok\":true,\"title\":") + ben::to_str(json__quote(title)) + ben::String(",\"keymap\":") + ben::to_str(json__quote(wb.vim.keymap)) + ben::String("}"));
}

ben::String workbench__wb_exec_script_line(Workbench& wb, const ben::String& line, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("workbench__wb_exec_script_line", "src/workbench.ben", 595);
  BEN_TRACE_LINE(596);
  auto t = line.trim();
  BEN_TRACE_LINE(597);
  if (t.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(599);
  auto j = json__parse(t);
  BEN_TRACE_LINE(600);
  auto cmd = ben::or_else(Json__as_str(Json__get(j, ben::String("cmd"))), ben::String(""));
  BEN_TRACE_LINE(601);
  if ((cmd == ben::String("snapshot"))) {
    auto scr_flag = ben::or_else(Json__as_bool(Json__get(j, ben::String("screen"))), false);
    return workbench__wb_snapshot_json(wb, cols, rows, scr_flag);
  } else {
    if ((cmd == ben::String("menu"))) {
      auto path = ben::or_else(Json__as_str(Json__get(j, ben::String("path"))), ben::String("")).to_lower();
      if ((path == ben::String("file/new"))) {
        workbench__wb_exec_command(wb, ben::String("file.new"));
      } else {
        if ((path == ben::String("file/save"))) {
          workbench__wb_exec_command(wb, ben::String("file.save"));
        } else {
          if ((path == ben::String("file/close"))) {
            workbench__wb_exec_command(wb, ben::String("file.close"));
          } else {
            if ((path == ben::String("ai/agent demo"))) {
              workbench__wb_exec_command(wb, ben::String("ai.demo"));
            } else {
              if ((path == ben::String("run/check"))) {
                workbench__wb_exec_command(wb, ben::String("run.check"));
              }
            }
          }
        }
      }
      return (ben::String("{\"ok\":true,\"menu\":") + ben::to_str(json__quote(path)) + ben::String("}"));
    } else {
      if ((cmd == ben::String("type"))) {
        auto txt = ben::or_else(Json__as_str(Json__get(j, ben::String("text"))), ben::String(""));
        if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
          auto d = wb.docs[wb.active_doc];
          int64_t i = static_cast<int64_t>(0LL);
          while ((i < __ben_field_or_len(txt))) {
            auto ch = ben::ben_slice(txt, i, (i + static_cast<int64_t>(1LL)));
            if ((ch == ben::String("\n"))) {
              text_doc__doc_insert_newline(d);
            } else {
              text_doc__doc_insert_char(d, ch);
            }
            i += static_cast<int64_t>(1LL);
          }
          wb.docs.set(wb.active_doc, d);
          workbench__wb_refresh_outline(wb);
        }
        return ben::String("{\"ok\":true}");
      } else {
        if ((cmd == ben::String("key"))) {
          auto k = ben::or_else(Json__as_str(Json__get(j, ben::String("key"))), ben::String(""));
          workbench__wb_handle_key(wb, k);
          return ben::String("{\"ok\":true}");
        } else {
          if ((cmd == ben::String("open"))) {
            auto p = ben::or_else(Json__as_str(Json__get(j, ben::String("path"))), ben::String(""));
            workbench__wb_open_file(wb, p);
            return ben::String("{\"ok\":true}");
          } else {
            if ((cmd == ben::String("command"))) {
              auto c = ben::or_else(Json__as_str(Json__get(j, ben::String("id"))), ben::String(""));
              workbench__wb_exec_command(wb, c);
              return ben::String("{\"ok\":true}");
            } else {
              if ((cmd == ben::String("stop"))) {
                wb.should_quit = true;
                return ben::String("{\"ok\":true}");
              }
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(647);
  return ben::String("{\"ok\":true}");
}

