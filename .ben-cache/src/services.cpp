#include "ben_common.hpp"

LspClient services__lsp_new(const ben::String& root_dir, const ben::String& lang) {
  BEN_TRACE_FN("services__lsp_new", "src/services.ben", 43);
  BEN_TRACE_LINE(44);
  auto srv = ben::String("plain");
  BEN_TRACE_LINE(45);
  auto st = ben::String("Ready");
  BEN_TRACE_LINE(46);
  if ((lang == ben::String("BenLang"))) {
    srv = ben::String("ben lang check");
    st = (ben::String("Started ben for ") + ben::to_str(root_dir));
  } else {
    if ((lang == ben::String("Rust"))) {
      srv = ben::String("rust-analyzer");
      st = (ben::String("Started rust-analyzer for ") + ben::to_str(root_dir));
    } else {
      if ((lang == ben::String("Python"))) {
        srv = ben::String("pyright");
        st = ben::String("Ready (Python)");
      } else {
        if ((lang == ben::String("Nix"))) {
          srv = ben::String("nil");
          st = ben::String("Ready (Nix)");
        }
      }
    }
  }
  BEN_TRACE_LINE(58);
  return LspClient{lang, ben::move(srv), ben::move(st), {}};
}

ben::Array<Diagnostic> services__lsp_run_check(LspClient& lsp, const ben::String& file_path) {
  BEN_TRACE_FN("services__lsp_run_check", "src/services.ben", 65);
  BEN_TRACE_LINE(66);
  ben::Array<Diagnostic> diags;
  BEN_TRACE_LINE(67);
  if ((file_path.empty() || (!fs__path_exists(file_path)))) {
    lsp.diagnostics = diags;
    return diags;
  }
  BEN_TRACE_LINE(70);
  if (ben::str_ends_with(file_path, ben::String(".ben"))) {
    auto r = ben::proc_exec(ben::String("/home/ben/.local/bin/ben"), ben::make_arr_or_tup(ben::String("lang"), ben::String("check"), file_path));
    auto out = r.value_or(ben::String(""));
    { auto __ben_iter = ben::RsValue::field_or_lines(out);
    for (const auto& line : __ben_iter) {
      auto t = line.trim();
      if ((ben::contains_any(t, ben::String("error[")) || ben::contains_any(t, ben::String("error:")))) {
        diags.push_back(Diagnostic{ben::String("error"), fs__basename(file_path), static_cast<int64_t>(1LL), static_cast<int64_t>(1LL), t, ben::String("ben-lsp")});
      } else {
        if (ben::contains_any(t, ben::String("warning:"))) {
          diags.push_back(Diagnostic{ben::String("warning"), fs__basename(file_path), static_cast<int64_t>(1LL), static_cast<int64_t>(1LL), t, ben::String("ben-lsp")});
        }
      }
    } }
    if ((__ben_field_or_len(diags) == static_cast<int64_t>(0LL))) {
      lsp.status = ben::String("ben lang check: 0 problems");
    } else {
      lsp.status = (ben::String("ben lang check: ") + ben::to_str(__ben_field_or_len(diags)) + ben::String(" problem(s)"));
    }
  }
  BEN_TRACE_LINE(97);
  lsp.diagnostics = diags;
  BEN_TRACE_LINE(98);
  return diags;
}

DapClient services__dap_new() {
  BEN_TRACE_FN("services__dap_new", "src/services.ben", 100);
  BEN_TRACE_LINE(101);
  return DapClient{false, false, ben::String("lldb-dap"), ben::String(""), static_cast<int64_t>(0LL), [&]() { auto _v0 = ben::String("main (frame #0)"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::make_arr_or_tup(ben::String("win_w: 1280"), ben::String("win_h: 800"), ben::String("keymap: cua"))};
}

void services__dap_start(DapClient& d, const ben::String& file, int64_t line) {
  BEN_TRACE_FN("services__dap_start", "src/services.ben", 111);
  BEN_TRACE_LINE(112);
  d.active = true;
  BEN_TRACE_LINE(113);
  d.paused = true;
  BEN_TRACE_LINE(114);
  d.current_file = fs__basename(file);
  BEN_TRACE_LINE(115);
  d.current_line = line;
  BEN_TRACE_LINE(116);
  d.stack_frames = [&]() { auto _v0 = (ben::String("main (") + ben::to_str(d.current_file) + ben::String(":") + ben::to_str(line) + ben::String(")")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
}

void services__dap_step(DapClient& d) {
  BEN_TRACE_FN("services__dap_step", "src/services.ben", 118);
  BEN_TRACE_LINE(119);
  if (d.active) {
    d.current_line += static_cast<int64_t>(1LL);
    d.stack_frames = [&]() { auto _v0 = (ben::String("main (") + ben::to_str(d.current_file) + ben::String(":") + ben::to_str(d.current_line) + ben::String(")")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  }
}

void services__dap_reset(DapClient& d) {
  BEN_TRACE_FN("services__dap_reset", "src/services.ben", 123);
  BEN_TRACE_LINE(124);
  d.active = false;
  BEN_TRACE_LINE(125);
  d.paused = false;
  BEN_TRACE_LINE(126);
  d.current_line = static_cast<int64_t>(0LL);
}

TestExplorer services__test_explorer_discover(const ben::String& root_dir) {
  BEN_TRACE_FN("services__test_explorer_discover", "src/services.ben", 128);
  BEN_TRACE_LINE(129);
  ben::Array<TestCaseInfo> items;
  BEN_TRACE_LINE(130);
  auto tdir = (ben::to_str(root_dir) + ben::String("/tests"));
  BEN_TRACE_LINE(131);
  if (fs_is_dir(tdir)) {
    { auto __ben_iter = fs__list_dir(tdir);
    for (const auto& name : __ben_iter) {
      if (ben::str_ends_with(name, ben::String(".ben"))) {
        items.push_back(TestCaseInfo{name, (ben::to_str(tdir) + ben::String("/") + ben::to_str(name)), ben::String("ready")});
      }
    } }
  }
  BEN_TRACE_LINE(135);
  return TestExplorer{root_dir, items, (ben::to_str(__ben_field_or_len(items)) + ben::String(" test suite(s) discovered"))};
}

ben::Array<GitCommit> services__git_log_commits(const ben::String& root_dir) {
  BEN_TRACE_FN("services__git_log_commits", "src/services.ben", 141);
  BEN_TRACE_LINE(142);
  ben::Array<GitCommit> out;
  BEN_TRACE_LINE(143);
  if (fs_is_dir((ben::to_str(root_dir) + ben::String("/.git")))) {
    auto r = ben::proc_exec(ben::String("git"), ben::make_arr_or_tup(ben::String("-C"), root_dir, ben::String("log"), ben::String("-n"), ben::String("12"), ben::String("--oneline")));
    if (static_cast<bool>(r)) {
      { auto __ben_iter = ben::RsValue::field_or_lines(r.value_or(ben::String("")));
      for (const auto& line : __ben_iter) {
        auto t = line.trim();
        if (t.empty()) {
          continue;
        }
        auto sp = string__index_of(t, ben::String(" "));
        if ((sp > static_cast<int64_t>(0LL))) {
          out.push_back(GitCommit{ben::ben_slice(t, static_cast<int64_t>(0LL), sp), ben::ben_slice(t, (sp + static_cast<int64_t>(1LL)), static_cast<int64_t>(t.size()))});
        } else {
          out.push_back(GitCommit{t, ben::String("")});
        }
      } }
    }
  }
  BEN_TRACE_LINE(155);
  if ((__ben_field_or_len(out) == static_cast<int64_t>(0LL))) {
    out.push_back(GitCommit{ben::String("HEAD"), ben::String("Working tree (local)")});
  }
  BEN_TRACE_LINE(157);
  return out;
}

ben::String services__git_blame_line(const ben::String& root_dir, const ben::String& file_path, int64_t line_num) {
  BEN_TRACE_FN("services__git_blame_line", "src/services.ben", 159);
  BEN_TRACE_LINE(160);
  if (((file_path.empty() || (line_num <= static_cast<int64_t>(0LL))) || (!fs_is_dir((ben::to_str(root_dir) + ben::String("/.git")))))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(162);
  auto r = ben::proc_exec(ben::String("git"), ben::make_arr_or_tup(ben::String("-C"), root_dir, ben::String("log"), ben::String("-n"), ben::String("1"), ben::String("--format=%an, %ar • %s"), ben::String("--"), file_path));
  BEN_TRACE_LINE(163);
  if (static_cast<bool>(r)) {
    auto s = r.value_or(ben::String("")).trim();
    if ((!s.empty())) {
      if ((__ben_field_or_len(s) > static_cast<int64_t>(56LL))) {
        return ben::ben_slice(s, static_cast<int64_t>(0LL), static_cast<int64_t>(56LL));
      }
      return s;
    }
  }
  BEN_TRACE_LINE(169);
  return ben::String("");
}

