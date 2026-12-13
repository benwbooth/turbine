#include "ben_common.hpp"

VimState vim__vim_new(const ben::String& keymap) {
  BEN_TRACE_FN("vim__vim_new", "src/vim.ben", 18);
  BEN_TRACE_LINE(19);
  auto km = keymap.to_lower();
  BEN_TRACE_LINE(20);
  if (((km != ben::String("vim")) && (km != ben::String("vscode")))) {
    km = ben::String("cua");
  }
  BEN_TRACE_LINE(22);
  auto md = ben::String("CUA");
  BEN_TRACE_LINE(23);
  if ((km == ben::String("vim"))) {
    md = ben::String("NORMAL");
  }
  BEN_TRACE_LINE(25);
  return VimState{ben::move(km), ben::move(md), ben::String(""), ben::String(""), ben::String(""), ben::String(""), ben::String("")};
}

ben::String vim__vim_parse_keymap(const ben::String& name) {
  BEN_TRACE_FN("vim__vim_parse_keymap", "src/vim.ben", 35);
  BEN_TRACE_LINE(36);
  auto low = name.trim().to_lower();
  BEN_TRACE_LINE(37);
  if (((low == ben::String("vim")) || (low == ben::String("vi")))) {
    return ben::String("vim");
  }
  BEN_TRACE_LINE(39);
  if (((low == ben::String("vscode")) || (low == ben::String("vs")))) {
    return ben::String("vscode");
  }
  BEN_TRACE_LINE(41);
  if (((low == ben::String("cua")) || (low == ben::String("dos")))) {
    return ben::String("cua");
  }
  BEN_TRACE_LINE(43);
  return ben::String("");
}

ben::String vim__vim_mode_badge(const VimState& v) {
  BEN_TRACE_FN("vim__vim_mode_badge", "src/vim.ben", 45);
  BEN_TRACE_LINE(46);
  if ((v.keymap != ben::String("vim"))) {
    if ((v.keymap == ben::String("vscode"))) {
      return ben::String("VSCode");
    }
    return ben::String("CUA");
  }
  BEN_TRACE_LINE(50);
  if ((v.mode == ben::String("INSERT"))) {
    return ben::String("-- INSERT --");
  }
  BEN_TRACE_LINE(52);
  if ((v.mode == ben::String("VISUAL"))) {
    return ben::String("-- VISUAL --");
  }
  BEN_TRACE_LINE(54);
  if ((v.mode == ben::String("COMMAND"))) {
    return (ben::String(":") + ben::to_str(v.cmd_line));
  }
  BEN_TRACE_LINE(56);
  return ben::String("-- NORMAL --");
}

ExAction vim__vim_eval_ex(const ben::String& cmd) {
  BEN_TRACE_FN("vim__vim_eval_ex", "src/vim.ben", 58);
  BEN_TRACE_LINE(59);
  auto t = cmd.trim();
  BEN_TRACE_LINE(60);
  if (((t == ben::String("q")) || (t == ben::String("quit")))) {
    return ExAction{ben::String("quit"), ben::String("")};
  }
  BEN_TRACE_LINE(62);
  if (((t == ben::String("w")) || (t == ben::String("write")))) {
    return ExAction{ben::String("save"), ben::String("")};
  }
  BEN_TRACE_LINE(64);
  if (((t == ben::String("wq")) || (t == ben::String("x")))) {
    return ExAction{ben::String("save_quit"), ben::String("")};
  }
  BEN_TRACE_LINE(66);
  if (ben::str_starts_with(t, ben::String("e "))) {
    return ExAction{ben::String("open"), ben::ben_slice(t, static_cast<int64_t>(2LL), static_cast<int64_t>(t.size())).trim()};
  }
  BEN_TRACE_LINE(68);
  if (((t == ben::String("bn")) || (t == ben::String("bnext")))) {
    return ExAction{ben::String("next_tab"), ben::String("")};
  }
  BEN_TRACE_LINE(70);
  if (((t == ben::String("bp")) || (t == ben::String("bprev")))) {
    return ExAction{ben::String("prev_tab"), ben::String("")};
  }
  BEN_TRACE_LINE(72);
  if (((t == ben::String("sp")) || (t == ben::String("split")))) {
    return ExAction{ben::String("split"), ben::String("")};
  }
  BEN_TRACE_LINE(74);
  auto ln = string__parse_i64(t, (-static_cast<int64_t>(1LL)));
  BEN_TRACE_LINE(75);
  if ((ln > static_cast<int64_t>(0LL))) {
    return ExAction{ben::String("goto_line"), ben::to_str(ln)};
  }
  BEN_TRACE_LINE(77);
  return ExAction{ben::String("unknown"), ben::move(t)};
}

ExAction vim__vim_handle_key(VimState& v, Document& doc, const ben::String& key) {
  BEN_TRACE_FN("vim__vim_handle_key", "src/vim.ben", 79);
  BEN_TRACE_LINE(80);
  if ((v.keymap != ben::String("vim"))) {
    if ((key == ben::String("Up"))) {
      text_doc__doc_move_cursor(doc, (-static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL));
    } else {
      if ((key == ben::String("Down"))) {
        text_doc__doc_move_cursor(doc, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL));
      } else {
        if ((key == ben::String("Left"))) {
          text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), (-static_cast<int64_t>(1LL)));
        } else {
          if ((key == ben::String("Right"))) {
            text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), static_cast<int64_t>(1LL));
          } else {
            if ((key == ben::String("Home"))) {
              doc.cursor_col = static_cast<int64_t>(0LL);
            } else {
              if ((key == ben::String("End"))) {
                doc.cursor_col = __ben_field_or_len(ben::RsValue::field_or_lines(doc)[doc.cursor_line]);
              } else {
                if ((key == ben::String("PageUp"))) {
                  text_doc__doc_move_cursor(doc, (-static_cast<int64_t>(20LL)), static_cast<int64_t>(0LL));
                } else {
                  if ((key == ben::String("PageDown"))) {
                    text_doc__doc_move_cursor(doc, static_cast<int64_t>(20LL), static_cast<int64_t>(0LL));
                  } else {
                    if ((key == ben::String("Enter"))) {
                      text_doc__doc_insert_newline(doc);
                    } else {
                      if ((key == ben::String("Backspace"))) {
                        text_doc__doc_backspace(doc);
                      } else {
                        if ((key == ben::String("Delete"))) {
                          text_doc__doc_delete_char(doc);
                        } else {
                          if ((key == ben::String("Tab"))) {
                            text_doc__doc_insert_char(doc, ben::String("  "));
                          } else {
                            if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
                              text_doc__doc_insert_char(doc, key);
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
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(110);
  if ((key == ben::String("Esc"))) {
    v.mode = ben::String("NORMAL");
    v.cmd_line = ben::String("");
    v.pending_op = ben::String("");
    v.count_buf = ben::String("");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(117);
  if ((v.mode == ben::String("COMMAND"))) {
    if ((key == ben::String("Enter"))) {
      auto act = vim__vim_eval_ex(v.cmd_line);
      v.mode = ben::String("NORMAL");
      v.cmd_line = ben::String("");
      return act;
    } else {
      if ((key == ben::String("Backspace"))) {
        if ((__ben_field_or_len(v.cmd_line) > static_cast<int64_t>(0LL))) {
          v.cmd_line = ben::ben_slice(v.cmd_line, static_cast<int64_t>(0LL), (__ben_field_or_len(v.cmd_line) - static_cast<int64_t>(1LL)));
        } else {
          v.mode = ben::String("NORMAL");
        }
      } else {
        if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
          v.cmd_line += key;
        }
      }
    }
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(132);
  if ((v.mode == ben::String("INSERT"))) {
    if ((key == ben::String("Enter"))) {
      text_doc__doc_insert_newline(doc);
    } else {
      if ((key == ben::String("Backspace"))) {
        text_doc__doc_backspace(doc);
      } else {
        if ((key == ben::String("Delete"))) {
          text_doc__doc_delete_char(doc);
        } else {
          if ((key == ben::String("Up"))) {
            text_doc__doc_move_cursor(doc, (-static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL));
          } else {
            if ((key == ben::String("Down"))) {
              text_doc__doc_move_cursor(doc, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL));
            } else {
              if ((key == ben::String("Left"))) {
                text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), (-static_cast<int64_t>(1LL)));
              } else {
                if ((key == ben::String("Right"))) {
                  text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), static_cast<int64_t>(1LL));
                } else {
                  if ((key == ben::String("Tab"))) {
                    text_doc__doc_insert_char(doc, ben::String("  "));
                  } else {
                    if ((__ben_field_or_len(key) == static_cast<int64_t>(1LL))) {
                      text_doc__doc_insert_char(doc, key);
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(154);
  if ((key == ben::String(":"))) {
    v.mode = ben::String("COMMAND");
    v.cmd_line = ben::String("");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(158);
  if ((key == ben::String("i"))) {
    v.mode = ben::String("INSERT");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(161);
  if ((key == ben::String("a"))) {
    text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), static_cast<int64_t>(1LL));
    v.mode = ben::String("INSERT");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(165);
  if ((key == ben::String("A"))) {
    doc.cursor_col = __ben_field_or_len(ben::RsValue::field_or_lines(doc)[doc.cursor_line]);
    v.mode = ben::String("INSERT");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(169);
  if ((key == ben::String("I"))) {
    doc.cursor_col = static_cast<int64_t>(0LL);
    v.mode = ben::String("INSERT");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(173);
  if ((key == ben::String("o"))) {
    doc.cursor_col = __ben_field_or_len(ben::RsValue::field_or_lines(doc)[doc.cursor_line]);
    text_doc__doc_insert_newline(doc);
    v.mode = ben::String("INSERT");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(178);
  if ((key == ben::String("v"))) {
    v.mode = ben::String("VISUAL");
    return ExAction{ben::String("none"), ben::String("")};
  }
  BEN_TRACE_LINE(181);
  if (((key == ben::String("h")) || (key == ben::String("Left")))) {
    text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), (-static_cast<int64_t>(1LL)));
  } else {
    if (((key == ben::String("j")) || (key == ben::String("Down")))) {
      text_doc__doc_move_cursor(doc, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL));
    } else {
      if (((key == ben::String("k")) || (key == ben::String("Up")))) {
        text_doc__doc_move_cursor(doc, (-static_cast<int64_t>(1LL)), static_cast<int64_t>(0LL));
      } else {
        if (((key == ben::String("l")) || (key == ben::String("Right")))) {
          text_doc__doc_move_cursor(doc, static_cast<int64_t>(0LL), static_cast<int64_t>(1LL));
        } else {
          if (((key == ben::String("0")) || (key == ben::String("Home")))) {
            doc.cursor_col = static_cast<int64_t>(0LL);
          } else {
            if (((key == ben::String("$")) || (key == ben::String("End")))) {
              doc.cursor_col = __ben_field_or_len(ben::RsValue::field_or_lines(doc)[doc.cursor_line]);
            } else {
              if ((key == ben::String("g"))) {
                if ((v.pending_op == ben::String("g"))) {
                  doc.cursor_line = static_cast<int64_t>(0LL);
                  doc.cursor_col = static_cast<int64_t>(0LL);
                  v.pending_op = ben::String("");
                } else {
                  v.pending_op = ben::String("g");
                }
                return ExAction{ben::String("none"), ben::String("")};
              } else {
                if ((key == ben::String("G"))) {
                  doc.cursor_line = (__ben_field_or_len(ben::RsValue::field_or_lines(doc)) - static_cast<int64_t>(1LL));
                  text_doc__doc_clamp_cursor(doc);
                } else {
                  if ((key == ben::String("x"))) {
                    text_doc__doc_delete_char(doc);
                  } else {
                    if ((key == ben::String("u"))) {
                      (void)(text_doc__doc_undo(doc));
                    } else {
                      if ((key == ben::String("d"))) {
                        if ((v.pending_op == ben::String("d"))) {
                          v.yank_reg = ben::RsValue::field_or_lines(doc)[doc.cursor_line];
                          ben::RsValue::field_or_lines(doc).set(doc.cursor_line, ben::String(""));
                          doc.cursor_col = static_cast<int64_t>(0LL);
                          doc.dirty = true;
                          v.pending_op = ben::String("");
                        } else {
                          v.pending_op = ben::String("d");
                        }
                        return ExAction{ben::String("none"), ben::String("")};
                      } else {
                        if ((key == ben::String("y"))) {
                          if ((v.pending_op == ben::String("y"))) {
                            v.yank_reg = ben::RsValue::field_or_lines(doc)[doc.cursor_line];
                            v.status_note = ben::String("Yanked line");
                            v.pending_op = ben::String("");
                          } else {
                            v.pending_op = ben::String("y");
                          }
                          return ExAction{ben::String("none"), ben::String("")};
                        } else {
                          if ((key == ben::String("p"))) {
                            if ((!v.yank_reg.empty())) {
                              doc.cursor_col = __ben_field_or_len(ben::RsValue::field_or_lines(doc)[doc.cursor_line]);
                              text_doc__doc_insert_newline(doc);
                              ben::RsValue::field_or_lines(doc).set(doc.cursor_line, v.yank_reg);
                              doc.dirty = true;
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
  BEN_TRACE_LINE(232);
  v.pending_op = ben::String("");
  BEN_TRACE_LINE(233);
  return ExAction{ben::String("none"), ben::String("")};
}

