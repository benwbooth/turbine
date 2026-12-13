#include "ben_common.hpp"

ben::String terminal__strip_ansi(const ben::String& s) {
  BEN_TRACE_FN("terminal__strip_ansi", "src/terminal.ben", 15);
  BEN_TRACE_LINE(16);
  auto out = ben::String("");
  BEN_TRACE_LINE(17);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(18);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(19);
  while ((i < n)) {
    auto b = ben::str_byte_at(s, i);
    if ((b == static_cast<int64_t>(27LL))) {
      i += static_cast<int64_t>(1LL);
      if (((i < n) && (ben::str_byte_at(s, i) == static_cast<int64_t>(91LL)))) {
        i += static_cast<int64_t>(1LL);
        while ((i < n)) {
          auto c = ben::str_byte_at(s, i);
          i += static_cast<int64_t>(1LL);
          if (((c >= static_cast<int64_t>(64LL)) && (c <= static_cast<int64_t>(126LL)))) {
            break;
          }
        }
      }
      continue;
    }
    if ((b != static_cast<int64_t>(13LL))) {
      out += ben::str_from_byte(b);
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(34);
  return out;
}

TerminalView terminal__term_new(const ben::String& cwd) {
  BEN_TRACE_FN("terminal__term_new", "src/terminal.ben", 36);
  BEN_TRACE_LINE(37);
  auto d = cwd;
  BEN_TRACE_LINE(38);
  if (d.empty()) {
    d = ben::String(".");
  }
  BEN_TRACE_LINE(40);
  return TerminalView{ben::String("DOS Shell"), d, ben::make_arr_or_tup(ben::String("Turbine DOS Shell (ghostty-vt compatible cell terminal)"), (ben::String("Working directory: ") + ben::to_str(d)), ben::String("Type a command below and press Enter (e.g. 'ben lang check src/main.ben', 'git status -s').")), ben::String(""), {}, static_cast<int64_t>(0LL), true};
}

void terminal__term_append_line(TerminalView& t, const ben::String& line) {
  BEN_TRACE_FN("terminal__term_append_line", "src/terminal.ben", 54);
  BEN_TRACE_LINE(55);
  ben::RsValue::field_or_lines(t).push_back(line);
  BEN_TRACE_LINE(56);
  if ((__ben_field_or_len(ben::RsValue::field_or_lines(t)) > static_cast<int64_t>(400LL))) {
    ben::Array<ben::String> trimmed;
    auto i = (__ben_field_or_len(ben::RsValue::field_or_lines(t)) - static_cast<int64_t>(400LL));
    while ((i < __ben_field_or_len(ben::RsValue::field_or_lines(t)))) {
      trimmed.push_back(ben::RsValue::field_or_lines(t)[i]);
      i += static_cast<int64_t>(1LL);
    }
    t.lines = ben::move(trimmed);
  }
}

void terminal__term_exec(TerminalView& t, const ben::String& cmd) {
  BEN_TRACE_FN("terminal__term_exec", "src/terminal.ben", 64);
  BEN_TRACE_LINE(65);
  auto trimmed = cmd.trim();
  BEN_TRACE_LINE(66);
  if (trimmed.empty()) {
    return;
  }
  BEN_TRACE_LINE(68);
  t.history.push_back(trimmed);
  BEN_TRACE_LINE(69);
  terminal__term_append_line(t, (ben::to_str(t.cwd) + ben::String("> ") + ben::to_str(trimmed)));
  BEN_TRACE_LINE(70);
  if (((trimmed == ben::String("clear")) || (trimmed == ben::String("cls")))) {
    t.lines = {};
    return;
  }
  BEN_TRACE_LINE(73);
  if (ben::str_starts_with(trimmed, ben::String("cd "))) {
    auto target = ben::ben_slice(trimmed, static_cast<int64_t>(3LL), static_cast<int64_t>(trimmed.size())).trim();
    auto next_dir = target;
    if ((!ben::str_starts_with(target, ben::String("/")))) {
      next_dir = (ben::to_str(t.cwd) + ben::String("/") + ben::to_str(target));
    }
    if (fs_is_dir(next_dir)) {
      t.cwd = ben::move(next_dir);
      terminal__term_append_line(t, (ben::String("Changed directory to ") + ben::to_str(t.cwd)));
    } else {
      terminal__term_append_line(t, (ben::String("cd: no such directory: ") + ben::to_str(target)));
    }
    return;
  }
  BEN_TRACE_LINE(84);
  auto wrapped = (ben::String("cd '") + ben::to_str(t.cwd) + ben::String("' && (") + ben::to_str(trimmed) + ben::String(") 2>&1"));
  BEN_TRACE_LINE(85);
  auto r = ben::proc_exec(ben::String("/bin/sh"), ben::make_arr_or_tup(ben::String("-c"), ben::move(wrapped)));
  BEN_TRACE_LINE(86);
  if (static_cast<bool>(r)) {
    auto out = terminal__strip_ansi(r.value_or(ben::String("")));
    { auto __ben_iter = ben::RsValue::field_or_lines(out);
    for (const auto& line : __ben_iter) {
      terminal__term_append_line(t, line);
    } }
  } else {
    terminal__term_append_line(t, (ben::String("error: ") + ben::to_str(__ben_field_or_msg(ben::RsValue::field_or_error(r)))));
  }
}

