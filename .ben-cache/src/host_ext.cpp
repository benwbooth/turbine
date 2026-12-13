#include "ben_common.hpp"

HostLayer host_ext__host_local(const ben::String& root_dir) {
  BEN_TRACE_FN("host_ext__host_local", "src/host_ext.ben", 27);
  BEN_TRACE_LINE(28);
  return HostLayer{ben::String("Local"), root_dir, true};
}

HostLayer host_ext__host_sftp(const ben::String& target) {
  BEN_TRACE_FN("host_ext__host_sftp", "src/host_ext.ben", 30);
  BEN_TRACE_LINE(31);
  return HostLayer{ben::String("Sftp"), target, false};
}

HostLayer host_ext__host_container(const ben::String& name) {
  BEN_TRACE_FN("host_ext__host_container", "src/host_ext.ben", 33);
  BEN_TRACE_LINE(34);
  return HostLayer{ben::String("Container"), name, false};
}

ben::Array<FileEntry> host_ext__list_workspace_entries(const ben::String& dir, int64_t depth) {
  BEN_TRACE_FN("host_ext__list_workspace_entries", "src/host_ext.ben", 36);
  BEN_TRACE_LINE(37);
  ben::Array<FileEntry> dirs;
  BEN_TRACE_LINE(38);
  ben::Array<FileEntry> files;
  BEN_TRACE_LINE(39);
  if ((!fs_is_dir(dir))) {
    return dirs;
  }
  BEN_TRACE_LINE(41);
  { auto __ben_iter = fs__list_dir(dir);
  for (const auto& name : __ben_iter) {
    if ((((name == ben::String(".git")) || (name == ben::String("target"))) || (name == ben::String(".direnv")))) {
      continue;
    }
    auto full = (ben::to_str(dir) + ben::String("/") + ben::to_str(name));
    if (fs_is_dir(full)) {
      dirs.push_back(FileEntry{name, full, true, depth, false});
    } else {
      files.push_back(FileEntry{name, full, false, depth, false});
    }
  } }
  BEN_TRACE_LINE(49);
  ben::Array<FileEntry> out;
  BEN_TRACE_LINE(50);
  { auto __ben_iter = dirs;
  for (const auto& d : __ben_iter) {
    out.push_back(d);
  } }
  BEN_TRACE_LINE(52);
  { auto __ben_iter = files;
  for (const auto& f : __ben_iter) {
    out.push_back(f);
  } }
  BEN_TRACE_LINE(54);
  return out;
}

ben::Array<ExtensionInfo> host_ext__scan_extensions() {
  BEN_TRACE_FN("host_ext__scan_extensions", "src/host_ext.ben", 56);
  BEN_TRACE_LINE(57);
  ben::Array<ExtensionInfo> exts;
  BEN_TRACE_LINE(58);
  auto home = env__get_env_or(ben::String("HOME"), ben::String(""));
  BEN_TRACE_LINE(59);
  if (home.empty()) {
    return exts;
  }
  BEN_TRACE_LINE(61);
  auto dir = (ben::to_str(home) + ben::String("/.local/share/turbine/extensions"));
  BEN_TRACE_LINE(62);
  if (fs_is_dir(dir)) {
    { auto __ben_iter = fs__list_dir(dir);
    for (const auto& name : __ben_iter) {
      if (ben::str_ends_with(name, ben::String(".wasm"))) {
        exts.push_back(ExtensionInfo{name, (ben::to_str(dir) + ben::String("/") + ben::to_str(name)), true});
      }
    } }
  }
  BEN_TRACE_LINE(66);
  return exts;
}

int64_t host_ext__pack_extension_wasm(const ben::String& input_path, const ben::String& output_path) {
  BEN_TRACE_FN("host_ext__pack_extension_wasm", "src/host_ext.ben", 68);
  BEN_TRACE_LINE(69);
  if ((!fs__path_exists(input_path))) {
    ben::print((ben::String("turbine: cannot read ") + ben::to_str(input_path)));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(72);
  auto sz = ben::fs_file_size(input_path);
  BEN_TRACE_LINE(73);
  if ((sz < static_cast<int64_t>(8LL))) {
    ben::print((ben::String("turbine: ") + ben::to_str(input_path) + ben::String(" is not a valid WASM module (") + ben::to_str(sz) + ben::String(" bytes)")));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(76);
  auto valid_magic = false;
  BEN_TRACE_LINE(77);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_open = ben::ffi_dlsym(h, ben::String("open"));
    auto fn_read = ben::ffi_dlsym(h, ben::String("read"));
    auto fn_close = ben::ffi_dlsym(h, ben::String("close"));
    auto fd = ben::ffi_call3(fn_open, ben::ffi_cstr(input_path), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL));
    if ((fd >= static_cast<int64_t>(0LL))) {
      auto hdr = ben::ffi_alloc(static_cast<int64_t>(8LL));
      auto n = ben::ffi_call3(fn_read, fd, hdr, static_cast<int64_t>(8LL));
      (void)(ben::ffi_call1(fn_close, fd));
      if ((n >= static_cast<int64_t>(4LL))) {
        auto b0 = ben::ffi_read_u8(hdr, static_cast<int64_t>(0LL));
        auto b1 = ben::ffi_read_u8(hdr, static_cast<int64_t>(1LL));
        auto b2 = ben::ffi_read_u8(hdr, static_cast<int64_t>(2LL));
        auto b3 = ben::ffi_read_u8(hdr, static_cast<int64_t>(3LL));
        if (((((b0 == static_cast<int64_t>(0LL)) && (b1 == static_cast<int64_t>(97LL))) && (b2 == static_cast<int64_t>(115LL))) && (b3 == static_cast<int64_t>(109LL)))) {
          valid_magic = true;
        }
      }
      ben::ffi_free(hdr);
    }
  }
  BEN_TRACE_LINE(95);
  if ((!valid_magic)) {
    ben::print((ben::String("turbine: ") + ben::to_str(input_path) + ben::String(" missing \\0asm magic")));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(98);
  auto r = fs__copy_file(input_path, output_path);
  BEN_TRACE_LINE(99);
  if ((!static_cast<bool>(r))) {
    ben::print((ben::String("turbine: ") + ben::to_str(__ben_field_or_msg(ben::RsValue::field_or_error(r)))));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(102);
  return static_cast<int64_t>(0LL);
}

ben::String host_ext__resolve_mcp_socket(const ben::String& explicit_sock) {
  BEN_TRACE_FN("host_ext__resolve_mcp_socket", "src/host_ext.ben", 104);
  BEN_TRACE_LINE(105);
  if ((!explicit_sock.empty())) {
    return explicit_sock;
  }
  BEN_TRACE_LINE(107);
  auto env_sock = env__get_env_or(ben::String("TURBINE_SOCKET"), ben::String(""));
  BEN_TRACE_LINE(108);
  if ((!env_sock.empty())) {
    return env_sock;
  }
  BEN_TRACE_LINE(110);
  auto xdg = env__get_env_or(ben::String("XDG_RUNTIME_DIR"), ben::String("/tmp"));
  BEN_TRACE_LINE(111);
  { auto __ben_iter = fs__list_dir(xdg);
  for (const auto& name : __ben_iter) {
    if ((ben::str_starts_with(name, ben::String("turbine-")) && ben::str_ends_with(name, ben::String(".sock")))) {
      return (ben::to_str(xdg) + ben::String("/") + ben::to_str(name));
    }
  } }
  BEN_TRACE_LINE(114);
  return (ben::to_str(xdg) + ben::String("/turbine.sock"));
}

ben::String host_ext___read_stdin_line() {
  BEN_TRACE_FN("host_ext___read_stdin_line", "src/host_ext.ben", 116);
  BEN_TRACE_LINE(117);
  auto line = ben::String("");
  BEN_TRACE_LINE(118);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_read = ben::ffi_dlsym(h, ben::String("read"));
    auto buf = ben::ffi_alloc(static_cast<int64_t>(2LL));
    while (true) {
      auto n = ben::ffi_call3(fn_read, static_cast<int64_t>(0LL), buf, static_cast<int64_t>(1LL));
      if ((n <= static_cast<int64_t>(0LL))) {
        break;
      }
      auto b = ben::ffi_read_u8(buf, static_cast<int64_t>(0LL));
      if ((b == static_cast<int64_t>(10LL))) {
        break;
      }
      line += ben::str_from_byte(b);
    }
    ben::ffi_free(buf);
  }
  BEN_TRACE_LINE(131);
  return line;
}

int64_t host_ext__run_mcp_stdio(const ben::String& explicit_sock) {
  BEN_TRACE_FN("host_ext__run_mcp_stdio", "src/host_ext.ben", 133);
  BEN_TRACE_LINE(134);
  auto sock_path = host_ext__resolve_mcp_socket(explicit_sock);
  BEN_TRACE_LINE(135);
  if ((!fs__path_exists(sock_path))) {
    ben::print((ben::String("turbine mcp: automation socket not found at ") + ben::to_str(sock_path)));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(138);
  auto fd = net__unix_connect(sock_path, static_cast<int64_t>(1000LL));
  BEN_TRACE_LINE(139);
  if ((fd < static_cast<int64_t>(0LL))) {
    ben::print((ben::String("turbine mcp: could not connect to socket ") + ben::to_str(sock_path)));
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(142);
  net__net_close(fd);
  BEN_TRACE_LINE(144);
  auto running = true;
  BEN_TRACE_LINE(145);
  while (running) {
    auto raw = host_ext___read_stdin_line();
    if (raw.empty()) {
      running = false;
      break;
    }
    auto req = json__parse(raw);
    auto id_tok = ben::or_else(Json__as_str(Json__get(req, ben::String("id"))), ben::String("1"));
    auto method = ben::or_else(Json__as_str(Json__get(req, ben::String("method"))), ben::String(""));
    if ((method == ben::String("initialize"))) {
      ben::print((ben::String("{\"jsonrpc\":\"2.0\",\"id\":") + ben::to_str(id_tok) + ben::String(",\"result\":{\"protocolVersion\":\"2024-11-05\",\"serverInfo\":{\"name\":\"turbine-mcp\",\"version\":\"0.1.0\"},\"capabilities\":{\"tools\":{}}}}")));
    } else {
      if ((method == ben::String("tools/list"))) {
        ben::print((ben::String("{\"jsonrpc\":\"2.0\",\"id\":") + ben::to_str(id_tok) + ben::String(",\"result\":{\"tools\":[{\"name\":\"snapshot\",\"description\":\"Get screen text and widget tree\"},{\"name\":\"menu\",\"description\":\"Trigger a menu item\"},{\"name\":\"type\",\"description\":\"Type text into editor\"},{\"name\":\"key\",\"description\":\"Press key\"}]}}")));
      } else {
        if ((method == ben::String("tools/call"))) {
          auto cfd = net__unix_connect(sock_path, static_cast<int64_t>(1500LL));
          if ((cfd < static_cast<int64_t>(0LL))) {
            ben::print((ben::String("{\"jsonrpc\":\"2.0\",\"id\":") + ben::to_str(id_tok) + ben::String(",\"error\":{\"code\":-32000,\"message\":\"socket disconnected\"}}")));
          } else {
            (void)(net__unix_write(cfd, (ben::to_str(raw) + ben::String("\n"))));
            auto resp = net__net_read(cfd, static_cast<int64_t>(65536LL));
            net__net_close(cfd);
            ben::print((ben::String("{\"jsonrpc\":\"2.0\",\"id\":") + ben::to_str(id_tok) + ben::String(",\"result\":{\"content\":[{\"type\":\"text\",\"text\":") + ben::to_str(json__quote(resp)) + ben::String("}]}}")));
          }
        } else {
          ben::print((ben::String("{\"jsonrpc\":\"2.0\",\"id\":") + ben::to_str(id_tok) + ben::String(",\"result\":{}}")));
        }
      }
    }
  }
  BEN_TRACE_LINE(168);
  return static_cast<int64_t>(0LL);
}

