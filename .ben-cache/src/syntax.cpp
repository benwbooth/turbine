#include "ben_common.hpp"

ben::Array<GrammarInfo> syntax__supported_grammars() {
  BEN_TRACE_FN("syntax__supported_grammars", "src/syntax.ben", 15);
  BEN_TRACE_LINE(16);
  return ben::make_arr_or_tup(GrammarInfo{ben::String("benlang"), ben::String("BenLang"), [&]() { auto _v0 = ben::String(".ben"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.ben")}, GrammarInfo{ben::String("rust"), ben::String("Rust"), [&]() { auto _v0 = ben::String(".rs"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.rust")}, GrammarInfo{ben::String("c"), ben::String("C"), ben::make_arr_or_tup(ben::String(".c"), ben::String(".h")), ben::String("source.c")}, GrammarInfo{ben::String("cpp"), ben::String("C++"), ben::make_arr_or_tup(ben::String(".cpp"), ben::String(".cc"), ben::String(".hpp"), ben::String(".hxx")), ben::String("source.cpp")}, GrammarInfo{ben::String("python"), ben::String("Python"), [&]() { auto _v0 = ben::String(".py"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.python")}, GrammarInfo{ben::String("javascript"), ben::String("JavaScript"), ben::make_arr_or_tup(ben::String(".js"), ben::String(".mjs"), ben::String(".jsx")), ben::String("source.js")}, GrammarInfo{ben::String("typescript"), ben::String("TypeScript"), ben::make_arr_or_tup(ben::String(".ts"), ben::String(".tsx")), ben::String("source.ts")}, GrammarInfo{ben::String("nix"), ben::String("Nix"), [&]() { auto _v0 = ben::String(".nix"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.nix")}, GrammarInfo{ben::String("json"), ben::String("JSON"), ben::make_arr_or_tup(ben::String(".json"), ben::String(".jsonl")), ben::String("source.json")}, GrammarInfo{ben::String("toml"), ben::String("TOML"), ben::make_arr_or_tup(ben::String(".toml"), ben::String(".lock")), ben::String("source.toml")}, GrammarInfo{ben::String("kdl"), ben::String("KDL"), [&]() { auto _v0 = ben::String(".kdl"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.kdl")}, GrammarInfo{ben::String("markdown"), ben::String("Markdown"), [&]() { auto _v0 = ben::String(".md"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("text.md")}, GrammarInfo{ben::String("bash"), ben::String("Shell"), ben::make_arr_or_tup(ben::String(".sh"), ben::String(".bash"), ben::String(".zsh")), ben::String("source.shell")}, GrammarInfo{ben::String("qml"), ben::String("QML"), [&]() { auto _v0 = ben::String(".qml"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.qml")}, GrammarInfo{ben::String("zig"), ben::String("Zig"), [&]() { auto _v0 = ben::String(".zig"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.zig")}, GrammarInfo{ben::String("go"), ben::String("Go"), [&]() { auto _v0 = ben::String(".go"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.go")}, GrammarInfo{ben::String("wit"), ben::String("WIT"), [&]() { auto _v0 = ben::String(".wit"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), ben::String("source.wit")}, GrammarInfo{ben::String("yaml"), ben::String("YAML"), ben::make_arr_or_tup(ben::String(".yml"), ben::String(".yaml")), ben::String("source.yaml")});
}

ben::String syntax__detect_language(const ben::String& path, const ben::String& first_line) {
  BEN_TRACE_FN("syntax__detect_language", "src/syntax.ben", 37);
  BEN_TRACE_LINE(38);
  auto low = path.to_lower();
  BEN_TRACE_LINE(39);
  if (ben::str_ends_with(low, ben::String(".ben"))) {
    return ben::String("BenLang");
  }
  BEN_TRACE_LINE(41);
  if (ben::str_ends_with(low, ben::String(".rs"))) {
    return ben::String("Rust");
  }
  BEN_TRACE_LINE(43);
  if (((ben::str_ends_with(low, ben::String(".cpp")) || ben::str_ends_with(low, ben::String(".cc"))) || ben::str_ends_with(low, ben::String(".hpp")))) {
    return ben::String("C++");
  }
  BEN_TRACE_LINE(45);
  if ((ben::str_ends_with(low, ben::String(".c")) || ben::str_ends_with(low, ben::String(".h")))) {
    return ben::String("C");
  }
  BEN_TRACE_LINE(47);
  if (ben::str_ends_with(low, ben::String(".py"))) {
    return ben::String("Python");
  }
  BEN_TRACE_LINE(49);
  if ((ben::str_ends_with(low, ben::String(".ts")) || ben::str_ends_with(low, ben::String(".tsx")))) {
    return ben::String("TypeScript");
  }
  BEN_TRACE_LINE(51);
  if ((ben::str_ends_with(low, ben::String(".js")) || ben::str_ends_with(low, ben::String(".jsx")))) {
    return ben::String("JavaScript");
  }
  BEN_TRACE_LINE(53);
  if (ben::str_ends_with(low, ben::String(".nix"))) {
    return ben::String("Nix");
  }
  BEN_TRACE_LINE(55);
  if ((ben::str_ends_with(low, ben::String(".json")) || ben::str_ends_with(low, ben::String(".jsonl")))) {
    return ben::String("JSON");
  }
  BEN_TRACE_LINE(57);
  if ((ben::str_ends_with(low, ben::String(".toml")) || ben::str_ends_with(low, ben::String(".lock")))) {
    return ben::String("TOML");
  }
  BEN_TRACE_LINE(59);
  if (ben::str_ends_with(low, ben::String(".md"))) {
    return ben::String("Markdown");
  }
  BEN_TRACE_LINE(61);
  if ((ben::str_ends_with(low, ben::String(".sh")) || ben::str_starts_with(first_line, ben::String("#!/")))) {
    return ben::String("Shell");
  }
  BEN_TRACE_LINE(63);
  if (ben::str_ends_with(low, ben::String(".qml"))) {
    return ben::String("QML");
  }
  BEN_TRACE_LINE(65);
  if (ben::str_ends_with(low, ben::String(".zig"))) {
    return ben::String("Zig");
  }
  BEN_TRACE_LINE(67);
  if (ben::str_ends_with(low, ben::String(".go"))) {
    return ben::String("Go");
  }
  BEN_TRACE_LINE(69);
  if (ben::str_ends_with(low, ben::String(".wit"))) {
    return ben::String("WIT");
  }
  BEN_TRACE_LINE(71);
  return ben::String("Plain Text");
}

ben::String syntax__tree_sitter_summary() {
  BEN_TRACE_FN("syntax__tree_sitter_summary", "src/syntax.ben", 73);
  BEN_TRACE_LINE(74);
  auto gs = syntax__supported_grammars();
  BEN_TRACE_LINE(75);
  return (ben::String("tree_sitter / helix_langs: ") + ben::to_str(__ben_field_or_len(gs)) + ben::String(" built-in grammars"));
}

bool syntax___is_alpha(int64_t b) {
  BEN_TRACE_FN("syntax___is_alpha", "src/syntax.ben", 77);
  BEN_TRACE_LINE(78);
  return ((((b >= static_cast<int64_t>(65LL)) && (b <= static_cast<int64_t>(90LL))) || ((b >= static_cast<int64_t>(97LL)) && (b <= static_cast<int64_t>(122LL)))) || (b == static_cast<int64_t>(95LL)));
}

bool syntax___is_digit(int64_t b) {
  BEN_TRACE_FN("syntax___is_digit", "src/syntax.ben", 80);
  BEN_TRACE_LINE(81);
  return ((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(57LL)));
}

bool syntax___is_alnum(int64_t b) {
  BEN_TRACE_FN("syntax___is_alnum", "src/syntax.ben", 83);
  BEN_TRACE_LINE(84);
  return (syntax___is_alpha(b) || syntax___is_digit(b));
}

bool syntax___is_keyword(const ben::String& lang, const ben::String& w) {
  BEN_TRACE_FN("syntax___is_keyword", "src/syntax.ben", 86);
  BEN_TRACE_LINE(87);
  if ((((((((((((((((w == ben::String("if")) || (w == ben::String("else"))) || (w == ben::String("elif"))) || (w == ben::String("while"))) || (w == ben::String("for"))) || (w == ben::String("in"))) || (w == ben::String("return"))) || (w == ben::String("break"))) || (w == ben::String("continue"))) || (w == ben::String("match"))) || (w == ben::String("true"))) || (w == ben::String("false"))) || (w == ben::String("and"))) || (w == ben::String("or"))) || (w == ben::String("not")))) {
    return true;
  }
  BEN_TRACE_LINE(89);
  if ((lang == ben::String("BenLang"))) {
    return (((((((((((((w == ben::String("def")) || (w == ben::String("struct"))) || (w == ben::String("enum"))) || (w == ben::String("impl"))) || (w == ben::String("import"))) || (w == ben::String("from"))) || (w == ben::String("mut"))) || (w == ben::String("inout"))) || (w == ben::String("unsafe"))) || (w == ben::String("exit"))) || (w == ben::String("print"))) || (w == ben::String("fail"))) || (w == ben::String("self")));
  }
  BEN_TRACE_LINE(91);
  if ((lang == ben::String("Rust"))) {
    return ((((((((((((((w == ben::String("fn")) || (w == ben::String("let"))) || (w == ben::String("mut"))) || (w == ben::String("pub"))) || (w == ben::String("struct"))) || (w == ben::String("enum"))) || (w == ben::String("impl"))) || (w == ben::String("use"))) || (w == ben::String("mod"))) || (w == ben::String("crate"))) || (w == ben::String("self"))) || (w == ben::String("where"))) || (w == ben::String("async"))) || (w == ben::String("await")));
  }
  BEN_TRACE_LINE(93);
  if ((lang == ben::String("Python"))) {
    return (((((((((((w == ben::String("def")) || (w == ben::String("class"))) || (w == ben::String("import"))) || (w == ben::String("from"))) || (w == ben::String("as"))) || (w == ben::String("with"))) || (w == ben::String("try"))) || (w == ben::String("except"))) || (w == ben::String("None"))) || (w == ben::String("True"))) || (w == ben::String("False")));
  }
  BEN_TRACE_LINE(95);
  if ((lang == ben::String("Nix"))) {
    return (((((((w == ben::String("let")) || (w == ben::String("in"))) || (w == ben::String("with"))) || (w == ben::String("inherit"))) || (w == ben::String("rec"))) || (w == ben::String("import"))) || (w == ben::String("null")));
  }
  BEN_TRACE_LINE(97);
  return ((((((((((w == ben::String("fn")) || (w == ben::String("function"))) || (w == ben::String("const"))) || (w == ben::String("let"))) || (w == ben::String("var"))) || (w == ben::String("class"))) || (w == ben::String("struct"))) || (w == ben::String("type"))) || (w == ben::String("import"))) || (w == ben::String("export")));
}

bool syntax___is_type_word(const ben::String& w) {
  BEN_TRACE_FN("syntax___is_type_word", "src/syntax.ben", 99);
  BEN_TRACE_LINE(100);
  if (((((((((((((((w == ben::String("i64")) || (w == ben::String("i32"))) || (w == ben::String("u8"))) || (w == ben::String("u32"))) || (w == ben::String("u64"))) || (w == ben::String("f64"))) || (w == ben::String("bool"))) || (w == ben::String("usize"))) || (w == ben::String("String"))) || (w == ben::String("Array"))) || (w == ben::String("Option"))) || (w == ben::String("Result"))) || (w == ben::String("Map"))) || (w == ben::String("Vec")))) {
    return true;
  }
  BEN_TRACE_LINE(102);
  if ((__ben_field_or_len(w) > static_cast<int64_t>(0LL))) {
    auto b0 = ben::str_byte_at(w, static_cast<int64_t>(0LL));
    if (((b0 >= static_cast<int64_t>(65LL)) && (b0 <= static_cast<int64_t>(90LL)))) {
      return true;
    }
  }
  BEN_TRACE_LINE(106);
  return false;
}

ben::Array<TokenSpan> syntax__highlight_line(const ben::String& lang, const ben::String& line) {
  BEN_TRACE_FN("syntax__highlight_line", "src/syntax.ben", 108);
  BEN_TRACE_LINE(109);
  ben::Array<TokenSpan> spans;
  BEN_TRACE_LINE(110);
  auto n = __ben_field_or_len(line);
  BEN_TRACE_LINE(111);
  if ((n == static_cast<int64_t>(0LL))) {
    return spans;
  }
  BEN_TRACE_LINE(113);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(114);
  while ((i < n)) {
    auto b = ben::str_byte_at(line, i);
    if (((b == static_cast<int64_t>(35LL)) && ((((((lang == ben::String("BenLang")) || (lang == ben::String("Python"))) || (lang == ben::String("Shell"))) || (lang == ben::String("TOML"))) || (lang == ben::String("Nix"))) || (lang == ben::String("YAML"))))) {
      spans.push_back(TokenSpan{i, n, ben::String("comment")});
      break;
    }
    if ((((b == static_cast<int64_t>(47LL)) && ((i + static_cast<int64_t>(1LL)) < n)) && (ben::str_byte_at(line, (i + static_cast<int64_t>(1LL))) == static_cast<int64_t>(47LL)))) {
      spans.push_back(TokenSpan{i, n, ben::String("comment")});
      break;
    }
    if (((b == static_cast<int64_t>(34LL)) || (b == static_cast<int64_t>(39LL)))) {
      auto q = b;
      auto st = i;
      i += static_cast<int64_t>(1LL);
      while ((i < n)) {
        auto cb = ben::str_byte_at(line, i);
        if (((cb == static_cast<int64_t>(92LL)) && ((i + static_cast<int64_t>(1LL)) < n))) {
          i += static_cast<int64_t>(2LL);
          continue;
        }
        i += static_cast<int64_t>(1LL);
        if ((cb == q)) {
          break;
        }
      }
      spans.push_back(TokenSpan{ben::move(st), i, ben::String("string")});
      continue;
    }
    if (syntax___is_digit(b)) {
      auto st = i;
      while (((i < n) && (syntax___is_alnum(ben::str_byte_at(line, i)) || (ben::str_byte_at(line, i) == static_cast<int64_t>(46LL))))) {
        i += static_cast<int64_t>(1LL);
      }
      spans.push_back(TokenSpan{ben::move(st), i, ben::String("number")});
      continue;
    }
    if (syntax___is_alpha(b)) {
      auto st = i;
      while (((i < n) && syntax___is_alnum(ben::str_byte_at(line, i)))) {
        i += static_cast<int64_t>(1LL);
      }
      auto word = ben::ben_slice(line, st, i);
      auto kind = ben::String("ident");
      if (syntax___is_keyword(lang, word)) {
        kind = ben::String("keyword");
      } else {
        if (syntax___is_type_word(word)) {
          kind = ben::String("type");
        } else {
          auto j = i;
          while (((j < n) && (ben::str_byte_at(line, j) == static_cast<int64_t>(32LL)))) {
            j += static_cast<int64_t>(1LL);
          }
          if (((j < n) && ((ben::str_byte_at(line, j) == static_cast<int64_t>(40LL)) || (ben::str_byte_at(line, j) == static_cast<int64_t>(58LL))))) {
            kind = ben::String("fn");
          }
        }
      }
      spans.push_back(TokenSpan{ben::move(st), i, kind});
      continue;
    }
    if (((b == static_cast<int64_t>(32LL)) || (b == static_cast<int64_t>(9LL)))) {
      auto st = i;
      while (((i < n) && ((ben::str_byte_at(line, i) == static_cast<int64_t>(32LL)) || (ben::str_byte_at(line, i) == static_cast<int64_t>(9LL))))) {
        i += static_cast<int64_t>(1LL);
      }
      spans.push_back(TokenSpan{ben::move(st), i, ben::String("ws")});
      continue;
    }
    auto st = i;
    i += static_cast<int64_t>(1LL);
    spans.push_back(TokenSpan{st, i, ben::String("op")});
  }
  BEN_TRACE_LINE(175);
  return spans;
}

