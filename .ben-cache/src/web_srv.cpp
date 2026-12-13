#include "ben_common.hpp"

ben::Array<ben::String> web_srv___parse_host_port(const ben::String& addr) {
  BEN_TRACE_FN("web_srv___parse_host_port", "src/web_srv.ben", 13);
  BEN_TRACE_LINE(14);
  auto idx = ben::str_rfind(addr, ben::String(":"));
  BEN_TRACE_LINE(15);
  if ((idx <= static_cast<int64_t>(0LL))) {
    return ben::make_arr_or_tup(ben::String("127.0.0.1"), ben::String("8790"));
  }
  BEN_TRACE_LINE(17);
  return ben::make_arr_or_tup(ben::ben_slice(addr, static_cast<int64_t>(0LL), idx), ben::ben_slice(addr, (idx + static_cast<int64_t>(1LL)), static_cast<int64_t>(addr.size())));
}

int64_t web_srv___bound_port(int64_t fd, int64_t fallback) {
  BEN_TRACE_FN("web_srv___bound_port", "src/web_srv.ben", 19);
  BEN_TRACE_LINE(20);
  auto p = fallback;
  BEN_TRACE_LINE(21);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_gsn = ben::ffi_dlsym(h, ben::String("getsockname"));
    if ((fn_gsn != static_cast<int64_t>(0LL))) {
      auto addr = ben::ffi_alloc(static_cast<int64_t>(32LL));
      auto alen = ben::ffi_alloc(static_cast<int64_t>(8LL));
      ben::ffi_write_i32(alen, static_cast<int64_t>(0LL), static_cast<int64_t>(16LL));
      auto rc = (ben::ffi_call3(fn_gsn, fd, addr, alen) & static_cast<int64_t>(4294967295LL));
      if ((rc == static_cast<int64_t>(0LL))) {
        auto hi = ben::ffi_read_u8(addr, static_cast<int64_t>(2LL));
        auto lo = ben::ffi_read_u8(addr, static_cast<int64_t>(3LL));
        p = ((hi * static_cast<int64_t>(256LL)) + lo);
      }
      ben::ffi_free(addr);
      ben::ffi_free(alen);
    }
  }
  BEN_TRACE_LINE(35);
  return p;
}

ben::String web_srv___random_token() {
  BEN_TRACE_FN("web_srv___random_token", "src/web_srv.ben", 37);
  BEN_TRACE_LINE(38);
  auto fixed = env__get_env_or(ben::String("TURBINE_WEB_TOKEN"), ben::String(""));
  BEN_TRACE_LINE(39);
  if ((!fixed.trim().empty())) {
    return fixed.trim();
  }
  BEN_TRACE_LINE(41);
  auto tok = ben::String("");
  BEN_TRACE_LINE(42);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_open = ben::ffi_dlsym(h, ben::String("open"));
    auto fn_read = ben::ffi_dlsym(h, ben::String("read"));
    auto fn_close = ben::ffi_dlsym(h, ben::String("close"));
    auto fd = ben::ffi_call3(fn_open, ben::ffi_cstr(ben::String("/dev/urandom")), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
    if ((fd >= static_cast<int64_t>(0LL))) {
      auto buf = ben::ffi_alloc(static_cast<int64_t>(16LL));
      auto n = ben::ffi_call3(fn_read, fd, buf, static_cast<int64_t>(16LL));
      (void)(ben::ffi_call1(fn_close, fd));
      if ((n == static_cast<int64_t>(16LL))) {
        auto digits = ben::String("0123456789abcdef");
        int64_t i = static_cast<int64_t>(0LL);
        while ((i < static_cast<int64_t>(16LL))) {
          auto b = ben::ffi_read_u8(buf, i);
          tok += ben::str_from_byte(ben::str_byte_at(digits, ((b >> static_cast<int64_t>(4LL)) & static_cast<int64_t>(15LL))));
          tok += ben::str_from_byte(ben::str_byte_at(digits, (b & static_cast<int64_t>(15LL))));
          i += static_cast<int64_t>(1LL);
        }
      }
      ben::ffi_free(buf);
    }
  }
  BEN_TRACE_LINE(61);
  if (tok.empty()) {
    tok = ben::String("74757262696e65303030303030303031");
  }
  BEN_TRACE_LINE(63);
  return tok;
}

int64_t web_srv___hex_val(int64_t b) {
  BEN_TRACE_FN("web_srv___hex_val", "src/web_srv.ben", 65);
  BEN_TRACE_LINE(66);
  if (((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(57LL)))) {
    return (b - static_cast<int64_t>(48LL));
  }
  BEN_TRACE_LINE(68);
  if (((b >= static_cast<int64_t>(65LL)) && (b <= static_cast<int64_t>(70LL)))) {
    return (b - static_cast<int64_t>(55LL));
  }
  BEN_TRACE_LINE(70);
  return ([&]() { if (((b >= static_cast<int64_t>(97LL)) && (b <= static_cast<int64_t>(102LL)))) { return (b - static_cast<int64_t>(87LL));
} }() - static_cast<int64_t>(1LL));
}

ben::String web_srv___url_decode(const ben::String& s) {
  BEN_TRACE_FN("web_srv___url_decode", "src/web_srv.ben", 74);
  BEN_TRACE_LINE(75);
  auto out = ben::String("");
  BEN_TRACE_LINE(76);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(77);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(78);
  while ((i < n)) {
    auto b = ben::str_byte_at(s, i);
    if ((b == static_cast<int64_t>(43LL))) {
      out += ben::String(" ");
      i += static_cast<int64_t>(1LL);
    } else {
      if (((b == static_cast<int64_t>(37LL)) && ((i + static_cast<int64_t>(2LL)) < n))) {
        auto hi = web_srv___hex_val(ben::str_byte_at(s, (i + static_cast<int64_t>(1LL))));
        auto lo = web_srv___hex_val(ben::str_byte_at(s, (i + static_cast<int64_t>(2LL))));
        if (((hi >= static_cast<int64_t>(0LL)) && (lo >= static_cast<int64_t>(0LL)))) {
          out += ben::str_from_byte(((hi * static_cast<int64_t>(16LL)) + lo));
          i += static_cast<int64_t>(3LL);
        } else {
          out += ben::String("%");
          i += static_cast<int64_t>(1LL);
        }
      } else {
        out += ben::ben_slice(s, i, (i + static_cast<int64_t>(1LL)));
        i += static_cast<int64_t>(1LL);
      }
    }
  }
  BEN_TRACE_LINE(95);
  return out;
}

ben::String web_srv___query_param(const ben::String& query, const ben::String& key) {
  BEN_TRACE_FN("web_srv___query_param", "src/web_srv.ben", 97);
  BEN_TRACE_LINE(98);
  if (query.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(100);
  auto parts = string__split(query, ben::String("&"));
  BEN_TRACE_LINE(101);
  auto prefix = (ben::to_str(key) + ben::String("="));
  BEN_TRACE_LINE(102);
  { auto __ben_iter = parts;
  for (const auto& kv : __ben_iter) {
    if (ben::str_starts_with(kv, prefix)) {
      return web_srv___url_decode(ben::ben_slice(kv, __ben_field_or_len(prefix), static_cast<int64_t>(kv.size())));
    }
  } }
  BEN_TRACE_LINE(105);
  return ben::String("");
}

ben::String web_srv___cookie_token(const ben::String& req) {
  BEN_TRACE_FN("web_srv___cookie_token", "src/web_srv.ben", 107);
  BEN_TRACE_LINE(108);
  { auto __ben_iter = ben::RsValue::field_or_lines(req);
  for (const auto& line : __ben_iter) {
    auto t = line.trim();
    auto lo = string__to_ascii_lower(t);
    if (ben::str_starts_with(lo, ben::String("cookie:"))) {
      auto rest = ben::ben_slice(t, static_cast<int64_t>(7LL), static_cast<int64_t>(t.size())).trim();
      auto pairs = string__split(rest, ben::String(";"));
      { auto __ben_iter = pairs;
      for (const auto& p : __ben_iter) {
        auto kv = p.trim();
        if (ben::str_starts_with(kv, ben::String("turbine_token="))) {
          return ben::ben_slice(kv, static_cast<int64_t>(14LL), static_cast<int64_t>(kv.size())).trim();
        }
      } }
    }
  } }
  BEN_TRACE_LINE(118);
  return ben::String("");
}

ben::Array<ben::String> web_srv___parse_req_target(const ben::String& req) {
  BEN_TRACE_FN("web_srv___parse_req_target", "src/web_srv.ben", 120);
  BEN_TRACE_LINE(121);
  auto method = ben::String("GET");
  BEN_TRACE_LINE(122);
  auto target = ben::String("/");
  BEN_TRACE_LINE(123);
  { auto __ben_iter = ben::RsValue::field_or_lines(req);
  for (const auto& line : __ben_iter) {
    auto t = line.trim();
    if ((!t.empty())) {
      auto sp1 = string__index_of(t, ben::String(" "));
      if ((sp1 > static_cast<int64_t>(0LL))) {
        method = ben::ben_slice(t, static_cast<int64_t>(0LL), sp1);
        auto rest = ben::ben_slice(t, (sp1 + static_cast<int64_t>(1LL)), static_cast<int64_t>(t.size()));
        auto sp2 = string__index_of(rest, ben::String(" "));
        if ((sp2 > static_cast<int64_t>(0LL))) {
          target = ben::ben_slice(rest, static_cast<int64_t>(0LL), sp2);
        } else {
          target = rest;
        }
      }
      break;
    }
  } }
  BEN_TRACE_LINE(136);
  auto qpos = string__index_of(target, ben::String("?"));
  BEN_TRACE_LINE(137);
  if ((qpos >= static_cast<int64_t>(0LL))) {
    return ben::make_arr_or_tup(method, ben::ben_slice(target, static_cast<int64_t>(0LL), qpos), ben::ben_slice(target, (qpos + static_cast<int64_t>(1LL)), static_cast<int64_t>(target.size())));
  }
  BEN_TRACE_LINE(139);
  return ben::make_arr_or_tup(ben::move(method), ben::move(target), ben::String(""));
}

ben::String web_srv___html_esc(const ben::String& s) {
  BEN_TRACE_FN("web_srv___html_esc", "src/web_srv.ben", 141);
  BEN_TRACE_LINE(142);
  auto out = s;
  BEN_TRACE_LINE(143);
  out = string__replace_all(out, ben::make_arr_or_tup(ben::String("&"), ben::String("&amp;"), ben::String("<"), ben::String("&lt;"), ben::String(">"), ben::String("&gt;"), ben::String("\""), ben::String("&quot;")));
  BEN_TRACE_LINE(144);
  return out;
}

ben::String web_srv___build_signin_html(bool wrong) {
  BEN_TRACE_FN("web_srv___build_signin_html", "src/web_srv.ben", 146);
  BEN_TRACE_LINE(147);
  auto note = ben::String("");
  BEN_TRACE_LINE(148);
  if (wrong) {
    note = ben::String("<p class=wrong>That isn't the token.</p>");
  }
  BEN_TRACE_LINE(150);
  return (ben::String("<!doctype html><html lang=en><head><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>Turbine</title><style>body{background:#0000aa;color:#fff;font:16px monospace;display:flex;min-height:100vh;margin:0;align-items:center;justify-content:center}form{background:#aaa;color:#000;padding:20px 28px;border:3px double #fff;box-shadow:8px 8px #000}h1{font-size:16px;margin:0 0 12px}input{font:16px monospace;width:22em;padding:4px}button{font:16px monospace;margin-top:12px;padding:2px 14px}.wrong{color:#a00}</style></head><body><form method=get action=/><h1>Turbine</h1>") + ben::to_str(note) + ben::String("<label>Token<br><input name=token type=password autofocus></label><br><button>Sign in</button><p>Enter the token printed by <code>turbine serve</code> or <code>TURBINE_WEB_TOKEN</code>.</p></form></body></html>"));
}

ben::String web_srv___build_ui_tree_html(const Workbench& wb) {
  BEN_TRACE_FN("web_srv___build_ui_tree_html", "src/web_srv.ben", 152);
  BEN_TRACE_LINE(153);
  auto active_title = ben::String("Untitled");
  BEN_TRACE_LINE(154);
  auto active_lang = ben::String("Plain Text");
  BEN_TRACE_LINE(155);
  int64_t line_cnt = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(156);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    auto d = wb.docs[wb.active_doc];
    active_title = d.title;
    active_lang = d.language;
    line_cnt = __ben_field_or_len(ben::RsValue::field_or_lines(d));
  }
  BEN_TRACE_LINE(161);
  ben::Array<El> doc_btns;
  BEN_TRACE_LINE(162);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(163);
  { auto __ben_iter = wb.docs;
  for (const auto& d : __ben_iter) {
    doc_btns.push_back(ui__Button(ben::to_str(d.title), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, (i == wb.active_doc), true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, (ben::String("open:") + ben::to_str(i))));
    i += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(166);
  auto root = ui__Column(static_cast<int64_t>(12LL), static_cast<int64_t>(16LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::make_arr_or_tup(ui__Row(static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("Turbine Web IDE"), static_cast<int64_t>(18LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("")), ui__Label((ben::String("Workspace: ") + ben::to_str(wb.workspace_dir)), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("")))), ui__Card(static_cast<int64_t>(12LL), static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), Color{static_cast<int64_t>(36LL), static_cast<int64_t>(36LL), static_cast<int64_t>(39LL), static_cast<int64_t>(255LL)}, Color{static_cast<int64_t>(56LL), static_cast<int64_t>(56LL), static_cast<int64_t>(60LL), static_cast<int64_t>(255LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label((ben::String("Active: ") + ben::to_str(active_title) + ben::String(" (") + ben::to_str(active_lang) + ben::String(", ") + ben::to_str(line_cnt) + ben::String(" lines)")), static_cast<int64_t>(14LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("")), ui__Label((ben::String("Status: ") + ben::to_str(wb.status_msg) + ben::String(" | Keymap: ") + ben::to_str(vim__vim_mode_badge(wb.vim)) + ben::String(" | Diagnostics: ") + ben::to_str(__ben_field_or_len(wb.lsp.diagnostics))), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("")), ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), doc_btns))), ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Button(ben::String("Run Check"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, true, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("cmd:run.check")), ui__Button(ben::String("AI Demo"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("cmd:ai.demo")), ui__Button(ben::String("New File"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("cmd:file.new")), ui__Button(ben::String("Toggle Explorer"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("cmd:view.explorer"))))));
  BEN_TRACE_LINE(183);
  auto tree = ui__build(root, static_cast<int64_t>(960LL), static_cast<int64_t>(640LL));
  BEN_TRACE_LINE(184);
  return ui__render_html(tree, ben::String("Turbine Web UI"));
}

ben::String web_srv___build_state_json(const Workbench& wb, int64_t cols, int64_t rows) {
  BEN_TRACE_FN("web_srv___build_state_json", "src/web_srv.ben", 186);
  BEN_TRACE_LINE(187);
  auto title = ben::String("Untitled");
  BEN_TRACE_LINE(188);
  auto lang = ben::String("Plain Text");
  BEN_TRACE_LINE(189);
  int64_t cur_line = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(190);
  int64_t cur_col = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(191);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    auto d = wb.docs[wb.active_doc];
    title = d.title;
    lang = d.language;
    cur_line = (d.cursor_line + static_cast<int64_t>(1LL));
    cur_col = (d.cursor_col + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(197);
  ben::Array<ben::String> doc_items;
  BEN_TRACE_LINE(198);
  int64_t di = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(199);
  { auto __ben_iter = wb.docs;
  for (const auto& d : __ben_iter) {
    doc_items.push_back(json__obj(ben::make_arr_or_tup(json__kv_int(ben::String("idx"), di), json__kv(ben::String("title"), d.title), json__kv(ben::String("lang"), d.language), json__kv_bool(ben::String("dirty"), d.dirty))));
    di += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(207);
  ben::Array<ben::String> ai_items;
  BEN_TRACE_LINE(208);
  { auto __ben_iter = wb.ai.messages;
  for (const auto& m : __ben_iter) {
    ai_items.push_back(json__obj(ben::make_arr_or_tup(json__kv(ben::String("role"), m.role), json__kv(ben::String("text"), m.text))));
  } }
  BEN_TRACE_LINE(213);
  auto surf = workbench__wb_render_surface(wb, cols, rows);
  BEN_TRACE_LINE(214);
  auto scr = surface__surface_to_text(surf);
  BEN_TRACE_LINE(215);
  return json__obj(ben::make_arr_or_tup(json__kv_bool(ben::String("ok"), true), json__kv(ben::String("title"), title), json__kv(ben::String("lang"), lang), json__kv(ben::String("keymap"), wb.vim.keymap), json__kv(ben::String("mode"), vim__vim_mode_badge(wb.vim)), json__kv(ben::String("status"), wb.status_msg), json__kv_int(ben::String("cursor_line"), cur_line), json__kv_int(ben::String("cursor_col"), cur_col), json__kv_int(ben::String("active_doc"), wb.active_doc), json__kv(ben::String("panel_tab"), wb.panel_tab), json__kv_bool(ben::String("show_explorer"), wb.show_explorer), json__kv_bool(ben::String("show_panel"), wb.show_panel), json__kv_bool(ben::String("show_ai"), wb.show_ai), json__kv_int(ben::String("diagnostics"), __ben_field_or_len(wb.lsp.diagnostics)), (ben::String("\"docs\":") + ben::to_str(json__arr(doc_items))), (ben::String("\"ai_messages\":") + ben::to_str(json__arr(ai_items))), json__kv(ben::String("screen"), scr)));
}

ben::String web_srv___build_web_html(const Workbench& wb, const ben::String& tok) {
  BEN_TRACE_FN("web_srv___build_web_html", "src/web_srv.ben", 235);
  BEN_TRACE_LINE(236);
  auto surf = workbench__wb_render_surface(wb, static_cast<int64_t>(120LL), static_cast<int64_t>(34LL));
  BEN_TRACE_LINE(237);
  auto txt = web_srv___html_esc(surface__surface_to_text(surf));
  BEN_TRACE_LINE(238);
  auto st_json = web_srv___build_state_json(wb, static_cast<int64_t>(120LL), static_cast<int64_t>(34LL));
  BEN_TRACE_LINE(239);
  auto html = ben::String("<!doctype html><html lang='en'><head><meta charset='utf-8'><title>Turbine Web</title><style>");
  BEN_TRACE_LINE(240);
  html += ben::String("html,body{margin:0;height:100%;background:#0e1116;color:#d8dce4;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;display:flex;flex-direction:column}");
  BEN_TRACE_LINE(241);
  html += ben::String(".menubar{display:flex;gap:8px;align-items:center;background:#161b24;border-bottom:1px solid #2b3240;padding:6px 10px;font-size:12px}");
  BEN_TRACE_LINE(242);
  html += ben::String(".mbtn{background:#212836;color:#d8dce4;border:1px solid #343d4f;border-radius:6px;padding:3px 9px;cursor:pointer;font:inherit}");
  BEN_TRACE_LINE(243);
  html += ben::String(".mbtn:hover{background:#2c3649}.mbtn.pri{background:#1878e0;border-color:#3a92f5;color:#fff}");
  BEN_TRACE_LINE(244);
  html += ben::String(".tabs{display:flex;gap:4px;background:#12161e;border-bottom:1px solid #242a36;padding:4px 10px;overflow-x:auto}");
  BEN_TRACE_LINE(245);
  html += ben::String(".tab{background:#1a202b;color:#9aa6bc;border:1px solid #293140;border-radius:6px;padding:3px 10px;cursor:pointer;font-size:12px}");
  BEN_TRACE_LINE(246);
  html += ben::String(".tab.act{background:#232b3a;color:#fff;border-color:#4989e8}");
  BEN_TRACE_LINE(247);
  html += ben::String(".main{flex:1;display:flex;min-height:0;padding:8px;gap:8px}");
  BEN_TRACE_LINE(248);
  html += ben::String(".screen-wrap{flex:1;background:#0b0d12;border:1px solid #2b3240;border-radius:8px;padding:10px;overflow:auto;outline:none}");
  BEN_TRACE_LINE(249);
  html += ben::String("pre#screen{margin:0;font-size:13px;line-height:1.25;white-space:pre;color:#d8dce4}");
  BEN_TRACE_LINE(250);
  html += ben::String(".side{width:280px;background:#131720;border:1px solid #2b3240;border-radius:8px;padding:10px;display:flex;flex-direction:column;gap:8px;font-size:12px}");
  BEN_TRACE_LINE(251);
  html += ben::String(".msg{background:#1b212e;border:1px solid #2c3547;border-radius:6px;padding:6px 8px;white-space:pre-wrap}");
  BEN_TRACE_LINE(252);
  html += ben::String(".status{display:flex;justify-content:space-between;background:#161b24;border-top:1px solid #2b3240;padding:4px 10px;font-size:12px;color:#9cb0ce}");
  BEN_TRACE_LINE(253);
  html += ben::String("</style></head><body>");
  BEN_TRACE_LINE(254);
  html += ben::String("<div class='menubar'><strong>Turbine</strong>");
  BEN_TRACE_LINE(255);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('file.new')\">New</button>");
  BEN_TRACE_LINE(256);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('file.save')\">Save</button>");
  BEN_TRACE_LINE(257);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('view.explorer')\">Explorer</button>");
  BEN_TRACE_LINE(258);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('view.terminal')\">Terminal</button>");
  BEN_TRACE_LINE(259);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('view.ai')\">AI Chat</button>");
  BEN_TRACE_LINE(260);
  html += ben::String("<button class='mbtn' onclick=\"runCmd('options.keymap')\">Keymap</button>");
  BEN_TRACE_LINE(261);
  html += ben::String("<button class='mbtn pri' onclick=\"runCmd('run.check')\">Check</button>");
  BEN_TRACE_LINE(262);
  html += ben::String("<button class='mbtn pri' onclick=\"runCmd('ai.demo')\">AI Demo</button>");
  BEN_TRACE_LINE(263);
  html += (ben::String("<a class='mbtn' style='text-decoration:none' href='/api/ui?token=") + ben::to_str(tok) + ben::String("'>BenUI HTML</a>"));
  BEN_TRACE_LINE(264);
  html += ben::String("</div><div class='tabs' id='tabs'></div>");
  BEN_TRACE_LINE(265);
  html += (ben::String("<div class='main'><div class='screen-wrap' tabindex='0' id='stage'><pre id='screen'>") + ben::to_str(txt) + ben::String("</pre></div>"));
  BEN_TRACE_LINE(266);
  html += ben::String("<div class='side'><strong>AI Assistant &amp; Diagnostics</strong><div id='ailog' style='flex:1;overflow:auto;display:flex;flex-direction:column;gap:6px'></div></div></div>");
  BEN_TRACE_LINE(267);
  html += ben::String("<div class='status'><span id='st-left'>Ready</span><span id='st-right'>CUA</span></div>");
  BEN_TRACE_LINE(268);
  html += ben::String("<script>");
  BEN_TRACE_LINE(269);
  html += (ben::String("var TOK='") + ben::to_str(tok) + ben::String("';var INIT=") + ben::to_str(st_json) + ben::String(";"));
  BEN_TRACE_LINE(270);
  html += ben::String("function applyState(s){if(!s||!s.ok)return;document.getElementById('screen').textContent=s.screen;");
  BEN_TRACE_LINE(271);
  html += ben::String("document.getElementById('st-left').textContent=s.status+' | Diagnostics: '+s.diagnostics;");
  BEN_TRACE_LINE(272);
  html += ben::String("document.getElementById('st-right').textContent=s.mode+' | Ln '+s.cursor_line+', Col '+s.cursor_col+' | '+s.lang;");
  BEN_TRACE_LINE(273);
  html += ben::String("var tabs=document.getElementById('tabs');tabs.innerHTML='';");
  BEN_TRACE_LINE(274);
  html += ben::String("for(var i=0;i<s.docs.length;i++){(function(d){var b=document.createElement('button');b.className='tab'+(d.idx===s.active_doc?' act':'');");
  BEN_TRACE_LINE(275);
  html += ben::String("b.textContent=d.title+(d.dirty?' *':'');b.onclick=function(){openTab(d.idx);};tabs.appendChild(b);})(s.docs[i]);}");
  BEN_TRACE_LINE(276);
  html += ben::String("var ai=document.getElementById('ailog');ai.innerHTML='';");
  BEN_TRACE_LINE(277);
  html += ben::String("for(var j=0;j<s.ai_messages.length;j++){var m=document.createElement('div');m.className='msg';m.textContent=s.ai_messages[j].role+': '+s.ai_messages[j].text;ai.appendChild(m);}}");
  BEN_TRACE_LINE(278);
  html += ben::String("function runCmd(c){fetch('/api/cmd?token='+encodeURIComponent(TOK)+'&c='+encodeURIComponent(c)).then(function(r){return r.json();}).then(applyState);}");
  BEN_TRACE_LINE(279);
  html += ben::String("function openTab(idx){fetch('/api/open?token='+encodeURIComponent(TOK)+'&idx='+idx).then(function(r){return r.json();}).then(applyState);}");
  BEN_TRACE_LINE(280);
  html += ben::String("function sendKey(k){fetch('/api/key?token='+encodeURIComponent(TOK)+'&k='+encodeURIComponent(k)).then(function(r){return r.json();}).then(applyState);}");
  BEN_TRACE_LINE(281);
  html += ben::String("document.getElementById('stage').addEventListener('keydown',function(e){if(e.ctrlKey||e.metaKey||e.altKey)return;var k=e.key;");
  BEN_TRACE_LINE(282);
  html += ben::String("if(k==='ArrowUp')k='Up';else if(k==='ArrowDown')k='Down';else if(k==='ArrowLeft')k='Left';else if(k==='ArrowRight')k='Right';else if(k==='Escape')k='Esc';");
  BEN_TRACE_LINE(283);
  html += ben::String("if(k.length===1||k==='Enter'||k==='Backspace'||k==='Delete'||k==='Tab'||k==='Up'||k==='Down'||k==='Left'||k==='Right'||k==='Esc'||k==='Home'||k==='End'){e.preventDefault();sendKey(k);}});");
  BEN_TRACE_LINE(284);
  html += ben::String("applyState(INIT);</script></body></html>");
  BEN_TRACE_LINE(285);
  return html;
}

void web_srv___send_http(int64_t fd, const ben::String& status, const ben::String& ctype, const ben::String& body, const ben::String& cookie) {
  BEN_TRACE_FN("web_srv___send_http", "src/web_srv.ben", 287);
  BEN_TRACE_LINE(288);
  auto extra = ben::String("");
  BEN_TRACE_LINE(289);
  if ((!cookie.empty())) {
    extra = (ben::String("Set-Cookie: ") + ben::to_str(cookie) + ben::String("\r\n"));
  }
  BEN_TRACE_LINE(291);
  auto hdr = (ben::String("HTTP/1.1 ") + ben::to_str(status) + ben::String("\r\nContent-Type: ") + ben::to_str(ctype) + ben::String("\r\nContent-Length: ") + ben::to_str(__ben_field_or_len(body)) + ben::String("\r\nCache-Control: no-store\r\n") + ben::to_str(extra) + ben::String("Connection: close\r\n\r\n"));
  BEN_TRACE_LINE(292);
  (void)(net__net_write(fd, (ben::to_str(hdr) + ben::to_str(body))));
}

int64_t web_srv__web_serve(const ben::String& addr, Workbench& wb) {
  BEN_TRACE_FN("web_srv__web_serve", "src/web_srv.ben", 294);
  BEN_TRACE_LINE(295);
  auto hp = web_srv___parse_host_port(addr);
  BEN_TRACE_LINE(296);
  auto host = ben::get_idx<0>(hp);
  BEN_TRACE_LINE(297);
  auto req_port = string__parse_i64(ben::get_idx<1>(hp), static_cast<int64_t>(8790LL));
  BEN_TRACE_LINE(298);
  auto lr = net__net_listen(host, req_port);
  BEN_TRACE_LINE(299);
  if ((!static_cast<bool>(lr))) {
    ben::print((ben::String("turbine: failed to bind ") + ben::to_str(addr) + ben::String(": ") + ben::to_str(__ben_field_or_msg(ben::RsValue::field_or_error(lr)))));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(302);
  auto lfd = lr.value_or((-static_cast<int64_t>(1LL)));
  BEN_TRACE_LINE(303);
  auto port = web_srv___bound_port(lfd, req_port);
  BEN_TRACE_LINE(304);
  auto tok = web_srv___random_token();
  BEN_TRACE_LINE(305);
  auto show_host = ben::move(host);
  BEN_TRACE_LINE(306);
  if (((show_host == ben::String("0.0.0.0")) || show_host.empty())) {
    show_host = ben::String("localhost");
  }
  BEN_TRACE_LINE(308);
  ben::print((ben::String("turbine: serving on http://") + ben::to_str(show_host) + ben::String(":") + ben::to_str(port) + ben::String("/?token=") + ben::to_str(tok)));
  BEN_TRACE_LINE(309);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_fflush = ben::ffi_dlsym(h, ben::String("fflush"));
    if ((fn_fflush != static_cast<int64_t>(0LL))) {
      (void)(ben::ffi_call1(fn_fflush, static_cast<int64_t>(0LL)));
    }
  }
  BEN_TRACE_LINE(314);
  while ((!wb.should_quit)) {
    auto ar = net__net_accept(lfd);
    if ((!static_cast<bool>(ar))) {
      break;
    }
    auto cfd = ar.value_or((-static_cast<int64_t>(1LL)));
    if ((cfd >= static_cast<int64_t>(0LL))) {
      auto req = net__net_read(cfd, static_cast<int64_t>(16384LL));
      auto rt = web_srv___parse_req_target(req);
      auto path = ben::get_idx<1>(rt);
      auto query = ben::get_idx<2>(rt);
      auto q_tok = web_srv___query_param(query, ben::String("token"));
      auto c_tok = web_srv___cookie_token(req);
      auto authorized = ((q_tok == tok) || (c_tok == tok));
      if ((!authorized)) {
        web_srv___send_http(cfd, ben::String("401 Unauthorized"), ben::String("text/html; charset=utf-8"), web_srv___build_signin_html((!q_tok.empty())), ben::String(""));
      } else {
        if (((path == ben::String("/")) || (path == ben::String("/index.html")))) {
          auto cookie = (ben::String("turbine_token=") + ben::to_str(tok) + ben::String("; Path=/; HttpOnly; SameSite=Strict"));
          web_srv___send_http(cfd, ben::String("200 OK"), ben::String("text/html; charset=utf-8"), web_srv___build_web_html(wb, tok), cookie);
        } else {
          if ((path == ben::String("/api/ui"))) {
            web_srv___send_http(cfd, ben::String("200 OK"), ben::String("text/html; charset=utf-8"), web_srv___build_ui_tree_html(wb), ben::String(""));
          } else {
            if ((path == ben::String("/api/state"))) {
              auto cols = string__parse_i64(web_srv___query_param(query, ben::String("cols")), static_cast<int64_t>(120LL));
              auto rows = string__parse_i64(web_srv___query_param(query, ben::String("rows")), static_cast<int64_t>(34LL));
              web_srv___send_http(cfd, ben::String("200 OK"), ben::String("application/json; charset=utf-8"), web_srv___build_state_json(wb, cols, rows), ben::String(""));
            } else {
              if ((path == ben::String("/api/cmd"))) {
                auto cmd = web_srv___query_param(query, ben::String("c"));
                if ((!cmd.empty())) {
                  workbench__wb_exec_command(wb, cmd);
                }
                web_srv___send_http(cfd, ben::String("200 OK"), ben::String("application/json; charset=utf-8"), web_srv___build_state_json(wb, static_cast<int64_t>(120LL), static_cast<int64_t>(34LL)), ben::String(""));
              } else {
                if ((path == ben::String("/api/key"))) {
                  auto key = web_srv___query_param(query, ben::String("k"));
                  if ((!key.empty())) {
                    workbench__wb_handle_key(wb, key);
                  }
                  web_srv___send_http(cfd, ben::String("200 OK"), ben::String("application/json; charset=utf-8"), web_srv___build_state_json(wb, static_cast<int64_t>(120LL), static_cast<int64_t>(34LL)), ben::String(""));
                } else {
                  if ((path == ben::String("/api/open"))) {
                    auto idx_s = web_srv___query_param(query, ben::String("idx"));
                    auto fpath = web_srv___query_param(query, ben::String("path"));
                    if ((!fpath.empty())) {
                      workbench__wb_open_file(wb, fpath);
                    } else {
                      if ((!idx_s.empty())) {
                        auto idx = string__parse_i64(idx_s, (-static_cast<int64_t>(1LL)));
                        if (((idx >= static_cast<int64_t>(0LL)) && (idx < __ben_field_or_len(wb.docs)))) {
                          wb.active_doc = idx;
                          wb.editor_scroll_y = static_cast<int64_t>(0LL);
                          workbench__wb_refresh_outline(wb);
                        }
                      }
                    }
                    web_srv___send_http(cfd, ben::String("200 OK"), ben::String("application/json; charset=utf-8"), web_srv___build_state_json(wb, static_cast<int64_t>(120LL), static_cast<int64_t>(34LL)), ben::String(""));
                  } else {
                    if ((path == ben::String("/api/quit"))) {
                      wb.should_quit = true;
                      web_srv___send_http(cfd, ben::String("200 OK"), ben::String("application/json; charset=utf-8"), ben::String("{\"ok\":true,\"quit\":true}"), ben::String(""));
                    } else {
                      web_srv___send_http(cfd, ben::String("404 Not Found"), ben::String("text/plain"), ben::String("404 Not Found"), ben::String(""));
                    }
                  }
                }
              }
            }
          }
        }
      }
      net__net_close(cfd);
    }
  }
  BEN_TRACE_LINE(366);
  net__net_close(lfd);
  BEN_TRACE_LINE(367);
  return static_cast<int64_t>(0LL);
}

