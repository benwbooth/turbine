#include "ben_common.hpp"

int64_t text_doc__str_width(const ben::String& s) {
  BEN_TRACE_FN("text_doc__str_width", "src/text_doc.ben", 29);
  BEN_TRACE_LINE(30);
  return unicode_width__width(s);
}

ben::String text_doc__detect_eol(const ben::String& raw) {
  BEN_TRACE_FN("text_doc__detect_eol", "src/text_doc.ben", 32);
  BEN_TRACE_LINE(33);
  if (ben::contains_any(raw, ben::String("\r\n"))) {
    return ben::String("CRLF");
  }
  BEN_TRACE_LINE(35);
  return ben::String("LF");
}

ben::String text_doc__detect_encoding(const ben::String& raw) {
  BEN_TRACE_FN("text_doc__detect_encoding", "src/text_doc.ben", 37);
  BEN_TRACE_LINE(38);
  if ((__ben_field_or_len(raw) >= static_cast<int64_t>(3LL))) {
    auto b0 = ben::str_byte_at(raw, static_cast<int64_t>(0LL));
    auto b1 = ben::str_byte_at(raw, static_cast<int64_t>(1LL));
    auto b2 = ben::str_byte_at(raw, static_cast<int64_t>(2LL));
    if ((((b0 == static_cast<int64_t>(239LL)) && (b1 == static_cast<int64_t>(187LL))) && (b2 == static_cast<int64_t>(191LL)))) {
      return ben::String("UTF-8 BOM");
    }
  }
  BEN_TRACE_LINE(44);
  if ((__ben_field_or_len(raw) >= static_cast<int64_t>(2LL))) {
    auto b0 = ben::str_byte_at(raw, static_cast<int64_t>(0LL));
    auto b1 = ben::str_byte_at(raw, static_cast<int64_t>(1LL));
    if ((((b0 == static_cast<int64_t>(255LL)) && (b1 == static_cast<int64_t>(254LL))) || ((b0 == static_cast<int64_t>(254LL)) && (b1 == static_cast<int64_t>(255LL))))) {
      return ben::String("UTF-16");
    }
  }
  BEN_TRACE_LINE(49);
  int64_t cp437_hits = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(50);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(51);
  auto lim = __ben_field_or_len(raw);
  BEN_TRACE_LINE(52);
  if ((lim > static_cast<int64_t>(512LL))) {
    lim = static_cast<int64_t>(512LL);
  }
  BEN_TRACE_LINE(54);
  while ((i < lim)) {
    auto b = ben::str_byte_at(raw, i);
    if (((b >= static_cast<int64_t>(128LL)) && (b <= static_cast<int64_t>(223LL)))) {
      cp437_hits += static_cast<int64_t>(1LL);
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(59);
  if (((cp437_hits > static_cast<int64_t>(8LL)) && (!ben::contains_any(raw, ben::String("xefxbfxbd"))))) {
    auto valid_utf8 = true;
    int64_t k = static_cast<int64_t>(0LL);
    while ((k < lim)) {
      auto b = ben::str_byte_at(raw, k);
      if ((b >= static_cast<int64_t>(128LL))) {
        if (((((b >= static_cast<int64_t>(194LL)) && (b <= static_cast<int64_t>(223LL))) && ((k + static_cast<int64_t>(1LL)) < lim)) && (ben::str_byte_at(raw, (k + static_cast<int64_t>(1LL))) >= static_cast<int64_t>(128LL)))) {
          k += static_cast<int64_t>(2LL);
          continue;
        }
        if (((((b >= static_cast<int64_t>(224LL)) && (b <= static_cast<int64_t>(239LL))) && ((k + static_cast<int64_t>(2LL)) < lim)) && (ben::str_byte_at(raw, (k + static_cast<int64_t>(1LL))) >= static_cast<int64_t>(128LL)))) {
          k += static_cast<int64_t>(3LL);
          continue;
        }
        if (((((b >= static_cast<int64_t>(240LL)) && (b <= static_cast<int64_t>(244LL))) && ((k + static_cast<int64_t>(3LL)) < lim)) && (ben::str_byte_at(raw, (k + static_cast<int64_t>(1LL))) >= static_cast<int64_t>(128LL)))) {
          k += static_cast<int64_t>(4LL);
          continue;
        }
        valid_utf8 = false;
        break;
      }
      k += static_cast<int64_t>(1LL);
    }
    if ((!valid_utf8)) {
      return ben::String("CP437");
    }
  }
  BEN_TRACE_LINE(80);
  return ben::String("UTF-8");
}

ben::Array<ben::String> text_doc___split_lines_keep(const ben::String& raw) {
  BEN_TRACE_FN("text_doc___split_lines_keep", "src/text_doc.ben", 82);
  BEN_TRACE_LINE(83);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(84);
  auto norm = string__replace(raw, ben::make_arr_or_tup(ben::String("\r\n"), ben::String("\n")));
  BEN_TRACE_LINE(85);
  if (norm.empty()) {
    out.push_back(ben::String(""));
    return out;
  }
  BEN_TRACE_LINE(88);
  { auto __ben_iter = string__split(norm, ben::String("\n"));
  for (const auto& l : __ben_iter) {
    out.push_back(l);
  } }
  BEN_TRACE_LINE(90);
  if ((__ben_field_or_len(out) == static_cast<int64_t>(0LL))) {
    out.push_back(ben::String(""));
  }
  BEN_TRACE_LINE(92);
  return out;
}

Document text_doc__doc_new(int64_t id, const ben::String& title) {
  BEN_TRACE_FN("text_doc__doc_new", "src/text_doc.ben", 94);
  BEN_TRACE_LINE(95);
  auto t = title;
  BEN_TRACE_LINE(96);
  if (t.empty()) {
    t = ben::String("Untitled");
  }
  BEN_TRACE_LINE(98);
  return Document{id, ben::String(""), ben::move(t), [&]() { auto _v0 = ben::String(""); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, ben::String("UTF-8"), ben::String("LF"), ben::String("Plain Text"), {}, {}, {}};
}

Document text_doc__doc_from_file(int64_t id, const ben::String& path) {
  BEN_TRACE_FN("text_doc__doc_from_file", "src/text_doc.ben", 116);
  BEN_TRACE_LINE(117);
  auto raw = ben::or_else(fs__read_text(path), ben::String(""));
  BEN_TRACE_LINE(118);
  auto ls = text_doc___split_lines_keep(raw);
  BEN_TRACE_LINE(119);
  auto first = ben::String("");
  BEN_TRACE_LINE(120);
  if ((__ben_field_or_len(ls) > static_cast<int64_t>(0LL))) {
    first = ben::get_idx<0>(ls);
  }
  BEN_TRACE_LINE(122);
  auto ttl = fs__basename(path);
  BEN_TRACE_LINE(123);
  auto lang = syntax__detect_language(path, first);
  BEN_TRACE_LINE(124);
  return Document{id, path, ben::move(ttl), ben::move(ls), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, text_doc__detect_encoding(raw), text_doc__detect_eol(raw), ben::move(lang), {}, {}, {}};
}

ben::String text_doc__doc_text(const Document& d) {
  BEN_TRACE_FN("text_doc__doc_text", "src/text_doc.ben", 142);
  BEN_TRACE_LINE(143);
  auto sep = ben::String("\n");
  BEN_TRACE_LINE(144);
  if ((d.eol == ben::String("CRLF"))) {
    sep = ben::String("\r\n");
  }
  BEN_TRACE_LINE(146);
  return ben::str_join(ben::RsValue::field_or_lines(d), sep);
}

bool text_doc__doc_save(Document& d) {
  BEN_TRACE_FN("text_doc__doc_save", "src/text_doc.ben", 148);
  BEN_TRACE_LINE(149);
  if (d.path.empty()) {
    return false;
  }
  BEN_TRACE_LINE(151);
  auto res = fs__write_text(d.path, text_doc__doc_text(d));
  BEN_TRACE_LINE(152);
  if (static_cast<bool>(res)) {
    d.dirty = false;
    return true;
  }
  BEN_TRACE_LINE(155);
  return false;
}

void text_doc___push_undo(Document& d) {
  BEN_TRACE_FN("text_doc___push_undo", "src/text_doc.ben", 157);
  BEN_TRACE_LINE(158);
  d.undo_buf.push_back(ben::str_join(ben::RsValue::field_or_lines(d), ben::String("\n")));
  BEN_TRACE_LINE(159);
  if ((__ben_field_or_len(d.undo_buf) > static_cast<int64_t>(64LL))) {
    ben::Array<ben::String> trimmed;
    int64_t i = static_cast<int64_t>(1LL);
    while ((i < __ben_field_or_len(d.undo_buf))) {
      trimmed.push_back(d.undo_buf[i]);
      i += static_cast<int64_t>(1LL);
    }
    d.undo_buf = ben::move(trimmed);
  }
  BEN_TRACE_LINE(166);
  d.redo_buf = {};
}

void text_doc__doc_clamp_cursor(Document& d) {
  BEN_TRACE_FN("text_doc__doc_clamp_cursor", "src/text_doc.ben", 168);
  BEN_TRACE_LINE(169);
  if ((__ben_field_or_len(ben::RsValue::field_or_lines(d)) == static_cast<int64_t>(0LL))) {
    ben::RsValue::field_or_lines(d).push_back(ben::String(""));
  }
  BEN_TRACE_LINE(171);
  if ((d.cursor_line < static_cast<int64_t>(0LL))) {
    d.cursor_line = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(173);
  if ((d.cursor_line >= __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
    d.cursor_line = (__ben_field_or_len(ben::RsValue::field_or_lines(d)) - static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(175);
  auto ln = ben::RsValue::field_or_lines(d)[d.cursor_line];
  BEN_TRACE_LINE(176);
  if ((d.cursor_col < static_cast<int64_t>(0LL))) {
    d.cursor_col = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(178);
  if ((d.cursor_col > __ben_field_or_len(ln))) {
    d.cursor_col = __ben_field_or_len(ln);
  }
}

void text_doc__doc_insert_char(Document& d, const ben::String& ch) {
  BEN_TRACE_FN("text_doc__doc_insert_char", "src/text_doc.ben", 181);
  BEN_TRACE_LINE(182);
  text_doc___push_undo(d);
  BEN_TRACE_LINE(183);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(184);
  auto ln = ben::RsValue::field_or_lines(d)[d.cursor_line];
  BEN_TRACE_LINE(185);
  auto left = ben::ben_slice(ln, static_cast<int64_t>(0LL), d.cursor_col);
  BEN_TRACE_LINE(186);
  auto right = ben::ben_slice(ln, d.cursor_col, static_cast<int64_t>(ln.size()));
  BEN_TRACE_LINE(187);
  ben::RsValue::field_or_lines(d).set(d.cursor_line, (ben::to_str(left) + ben::to_str(ch) + ben::to_str(right)));
  BEN_TRACE_LINE(188);
  d.cursor_col += __ben_field_or_len(ch);
  BEN_TRACE_LINE(189);
  d.dirty = true;
}

void text_doc__doc_insert_newline(Document& d) {
  BEN_TRACE_FN("text_doc__doc_insert_newline", "src/text_doc.ben", 191);
  BEN_TRACE_LINE(192);
  text_doc___push_undo(d);
  BEN_TRACE_LINE(193);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(194);
  auto ln = ben::RsValue::field_or_lines(d)[d.cursor_line];
  BEN_TRACE_LINE(195);
  auto left = ben::ben_slice(ln, static_cast<int64_t>(0LL), d.cursor_col);
  BEN_TRACE_LINE(196);
  auto right = ben::ben_slice(ln, d.cursor_col, static_cast<int64_t>(ln.size()));
  BEN_TRACE_LINE(198);
  auto indent = ben::String("");
  BEN_TRACE_LINE(199);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(200);
  while (((i < __ben_field_or_len(left)) && (ben::str_byte_at(left, i) == static_cast<int64_t>(32LL)))) {
    indent += ben::String(" ");
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(203);
  ben::RsValue::field_or_lines(d).set(d.cursor_line, left);
  BEN_TRACE_LINE(204);
  ben::Array<ben::String> next_lines;
  BEN_TRACE_LINE(205);
  int64_t k = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(206);
  while ((k < __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
    next_lines.push_back(ben::RsValue::field_or_lines(d)[k]);
    if ((k == d.cursor_line)) {
      next_lines.push_back((ben::to_str(indent) + ben::to_str(right)));
    }
    k += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(211);
  d.lines = ben::move(next_lines);
  BEN_TRACE_LINE(212);
  d.cursor_line += static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(213);
  d.cursor_col = __ben_field_or_len(indent);
  BEN_TRACE_LINE(214);
  d.dirty = true;
}

void text_doc__doc_backspace(Document& d) {
  BEN_TRACE_FN("text_doc__doc_backspace", "src/text_doc.ben", 216);
  BEN_TRACE_LINE(217);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(218);
  if (((d.cursor_col == static_cast<int64_t>(0LL)) && (d.cursor_line == static_cast<int64_t>(0LL)))) {
    return;
  }
  BEN_TRACE_LINE(220);
  text_doc___push_undo(d);
  BEN_TRACE_LINE(221);
  if ((d.cursor_col > static_cast<int64_t>(0LL))) {
    auto ln = ben::RsValue::field_or_lines(d)[d.cursor_line];
    auto left = ben::ben_slice(ln, static_cast<int64_t>(0LL), (d.cursor_col - static_cast<int64_t>(1LL)));
    auto right = ben::ben_slice(ln, d.cursor_col, static_cast<int64_t>(ln.size()));
    ben::RsValue::field_or_lines(d).set(d.cursor_line, (ben::to_str(left) + ben::to_str(right)));
    d.cursor_col -= static_cast<int64_t>(1LL);
    d.dirty = true;
    return;
  }
  BEN_TRACE_LINE(229);
  auto prev = ben::RsValue::field_or_lines(d)[(d.cursor_line - static_cast<int64_t>(1LL))];
  BEN_TRACE_LINE(230);
  auto cur = ben::RsValue::field_or_lines(d)[d.cursor_line];
  BEN_TRACE_LINE(231);
  auto new_col = __ben_field_or_len(prev);
  BEN_TRACE_LINE(232);
  ben::RsValue::field_or_lines(d).set((d.cursor_line - static_cast<int64_t>(1LL)), (ben::to_str(prev) + ben::to_str(cur)));
  BEN_TRACE_LINE(233);
  ben::Array<ben::String> next_lines;
  BEN_TRACE_LINE(234);
  int64_t k = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(235);
  while ((k < __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
    if ((k != d.cursor_line)) {
      next_lines.push_back(ben::RsValue::field_or_lines(d)[k]);
    }
    k += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(239);
  d.lines = ben::move(next_lines);
  BEN_TRACE_LINE(240);
  d.cursor_line -= static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(241);
  d.cursor_col = ben::move(new_col);
  BEN_TRACE_LINE(242);
  d.dirty = true;
}

void text_doc__doc_delete_char(Document& d) {
  BEN_TRACE_FN("text_doc__doc_delete_char", "src/text_doc.ben", 244);
  BEN_TRACE_LINE(245);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(246);
  auto ln = ben::RsValue::field_or_lines(d)[d.cursor_line];
  BEN_TRACE_LINE(247);
  if ((d.cursor_col < __ben_field_or_len(ln))) {
    text_doc___push_undo(d);
    auto left = ben::ben_slice(ln, static_cast<int64_t>(0LL), d.cursor_col);
    auto right = ben::ben_slice(ln, (d.cursor_col + static_cast<int64_t>(1LL)), static_cast<int64_t>(ln.size()));
    ben::RsValue::field_or_lines(d).set(d.cursor_line, (ben::to_str(left) + ben::to_str(right)));
    d.dirty = true;
  } else {
    if (((d.cursor_line + static_cast<int64_t>(1LL)) < __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
      text_doc___push_undo(d);
      auto nxt = ben::RsValue::field_or_lines(d)[(d.cursor_line + static_cast<int64_t>(1LL))];
      ben::RsValue::field_or_lines(d).set(d.cursor_line, (ben::to_str(ln) + ben::to_str(nxt)));
      ben::Array<ben::String> next_lines;
      int64_t k = static_cast<int64_t>(0LL);
      while ((k < __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
        if ((k != (d.cursor_line + static_cast<int64_t>(1LL)))) {
          next_lines.push_back(ben::RsValue::field_or_lines(d)[k]);
        }
        k += static_cast<int64_t>(1LL);
      }
      d.lines = ben::move(next_lines);
      d.dirty = true;
    }
  }
}

bool text_doc__doc_undo(Document& d) {
  BEN_TRACE_FN("text_doc__doc_undo", "src/text_doc.ben", 266);
  BEN_TRACE_LINE(267);
  if ((__ben_field_or_len(d.undo_buf) == static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(269);
  d.redo_buf.push_back(ben::str_join(ben::RsValue::field_or_lines(d), ben::String("\n")));
  BEN_TRACE_LINE(270);
  auto prev = d.undo_buf[(__ben_field_or_len(d.undo_buf) - static_cast<int64_t>(1LL))];
  BEN_TRACE_LINE(271);
  ben::Array<ben::String> next_u;
  BEN_TRACE_LINE(272);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(273);
  while ((i < (__ben_field_or_len(d.undo_buf) - static_cast<int64_t>(1LL)))) {
    next_u.push_back(d.undo_buf[i]);
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(276);
  d.undo_buf = ben::move(next_u);
  BEN_TRACE_LINE(277);
  d.lines = text_doc___split_lines_keep(prev);
  BEN_TRACE_LINE(278);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(279);
  d.dirty = true;
  BEN_TRACE_LINE(280);
  return true;
}

bool text_doc__doc_redo(Document& d) {
  BEN_TRACE_FN("text_doc__doc_redo", "src/text_doc.ben", 282);
  BEN_TRACE_LINE(283);
  if ((__ben_field_or_len(d.redo_buf) == static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(285);
  d.undo_buf.push_back(ben::str_join(ben::RsValue::field_or_lines(d), ben::String("\n")));
  BEN_TRACE_LINE(286);
  auto nxt = d.redo_buf[(__ben_field_or_len(d.redo_buf) - static_cast<int64_t>(1LL))];
  BEN_TRACE_LINE(287);
  ben::Array<ben::String> next_r;
  BEN_TRACE_LINE(288);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(289);
  while ((i < (__ben_field_or_len(d.redo_buf) - static_cast<int64_t>(1LL)))) {
    next_r.push_back(d.redo_buf[i]);
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(292);
  d.redo_buf = ben::move(next_r);
  BEN_TRACE_LINE(293);
  d.lines = text_doc___split_lines_keep(nxt);
  BEN_TRACE_LINE(294);
  text_doc__doc_clamp_cursor(d);
  BEN_TRACE_LINE(295);
  d.dirty = true;
  BEN_TRACE_LINE(296);
  return true;
}

void text_doc__doc_move_cursor(Document& d, int64_t dl, int64_t dc) {
  BEN_TRACE_FN("text_doc__doc_move_cursor", "src/text_doc.ben", 298);
  BEN_TRACE_LINE(299);
  d.cursor_line += dl;
  BEN_TRACE_LINE(300);
  d.cursor_col += dc;
  BEN_TRACE_LINE(301);
  text_doc__doc_clamp_cursor(d);
}

void text_doc__doc_toggle_breakpoint(Document& d, int64_t line_idx) {
  BEN_TRACE_FN("text_doc__doc_toggle_breakpoint", "src/text_doc.ben", 303);
  BEN_TRACE_LINE(304);
  ben::Array<int64_t> next_bp;
  BEN_TRACE_LINE(305);
  auto found = false;
  BEN_TRACE_LINE(306);
  { auto __ben_iter = d.breakpoints;
  for (const auto& b : __ben_iter) {
    if ((b == line_idx)) {
      found = true;
    } else {
      next_bp.push_back(b);
    }
  } }
  BEN_TRACE_LINE(311);
  if ((!found)) {
    next_bp.push_back(line_idx);
  }
  BEN_TRACE_LINE(313);
  d.breakpoints = ben::move(next_bp);
}

bool text_doc__doc_has_breakpoint(const Document& d, int64_t line_idx) {
  BEN_TRACE_FN("text_doc__doc_has_breakpoint", "src/text_doc.ben", 315);
  BEN_TRACE_LINE(316);
  { auto __ben_iter = d.breakpoints;
  for (const auto& b : __ben_iter) {
    if ((b == line_idx)) {
      return true;
    }
  } }
  BEN_TRACE_LINE(319);
  return false;
}

ben::Array<OutlineSymbol> text_doc__doc_extract_outline(const Document& d) {
  BEN_TRACE_FN("text_doc__doc_extract_outline", "src/text_doc.ben", 321);
  BEN_TRACE_LINE(322);
  ben::Array<OutlineSymbol> syms;
  BEN_TRACE_LINE(323);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(324);
  while ((i < __ben_field_or_len(ben::RsValue::field_or_lines(d)))) {
    auto t = ben::RsValue::field_or_lines(d)[i].trim();
    auto kind = ben::String("");
    auto rest = ben::String("");
    if (ben::str_starts_with(t, ben::String("def "))) {
      kind = ben::String("f");
      rest = ben::ben_slice(t, static_cast<int64_t>(4LL), static_cast<int64_t>(t.size()));
    } else {
      if (ben::str_starts_with(t, ben::String("fn "))) {
        kind = ben::String("f");
        rest = ben::ben_slice(t, static_cast<int64_t>(3LL), static_cast<int64_t>(t.size()));
      } else {
        if (ben::str_starts_with(t, ben::String("pub fn "))) {
          kind = ben::String("f");
          rest = ben::ben_slice(t, static_cast<int64_t>(7LL), static_cast<int64_t>(t.size()));
        } else {
          if (ben::str_starts_with(t, ben::String("struct "))) {
            kind = ben::String("s");
            rest = ben::ben_slice(t, static_cast<int64_t>(7LL), static_cast<int64_t>(t.size()));
          } else {
            if (ben::str_starts_with(t, ben::String("pub struct "))) {
              kind = ben::String("s");
              rest = ben::ben_slice(t, static_cast<int64_t>(11LL), static_cast<int64_t>(t.size()));
            } else {
              if (ben::str_starts_with(t, ben::String("enum "))) {
                kind = ben::String("e");
                rest = ben::ben_slice(t, static_cast<int64_t>(5LL), static_cast<int64_t>(t.size()));
              } else {
                if (ben::str_starts_with(t, ben::String("impl "))) {
                  kind = ben::String("m");
                  rest = ben::ben_slice(t, static_cast<int64_t>(5LL), static_cast<int64_t>(t.size()));
                } else {
                  if (ben::str_starts_with(t, ben::String("class "))) {
                    kind = ben::String("c");
                    rest = ben::ben_slice(t, static_cast<int64_t>(6LL), static_cast<int64_t>(t.size()));
                  }
                }
              }
            }
          }
        }
      }
    }
    if ((!kind.empty())) {
      auto name = ben::String("");
      int64_t k = static_cast<int64_t>(0LL);
      while ((k < __ben_field_or_len(rest))) {
        auto b = ben::str_byte_at(rest, k);
        if ((((((b == static_cast<int64_t>(32LL)) || (b == static_cast<int64_t>(40LL))) || (b == static_cast<int64_t>(58LL))) || (b == static_cast<int64_t>(123LL))) || (b == static_cast<int64_t>(60LL)))) {
          break;
        }
        name += ben::str_from_byte(b);
        k += static_cast<int64_t>(1LL);
      }
      if ((!name.empty())) {
        syms.push_back(OutlineSymbol{kind, name, (i + static_cast<int64_t>(1LL))});
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(364);
  return syms;
}

