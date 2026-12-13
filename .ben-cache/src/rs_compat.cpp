#include "ben_common.hpp"

int64_t rs_compat__min_i64(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__min_i64", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 5);
  BEN_TRACE_LINE(6);
  if ((a < b)) {
    return a;
  }
  BEN_TRACE_LINE(8);
  return b;
}

int64_t rs_compat__max_i64(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__max_i64", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 10);
  BEN_TRACE_LINE(11);
  if ((a > b)) {
    return a;
  }
  BEN_TRACE_LINE(13);
  return b;
}

int64_t rs_compat__clamp_i64(int64_t v, int64_t lo, int64_t hi) {
  BEN_TRACE_FN("rs_compat__clamp_i64", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 15);
  BEN_TRACE_LINE(16);
  if ((v < lo)) {
    return lo;
  }
  BEN_TRACE_LINE(18);
  if ((v > hi)) {
    return hi;
  }
  BEN_TRACE_LINE(20);
  return v;
}

int64_t rs_compat__abs_i64(int64_t v) {
  BEN_TRACE_FN("rs_compat__abs_i64", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 22);
  BEN_TRACE_LINE(23);
  if ((v < static_cast<int64_t>(0LL))) {
    return (static_cast<int64_t>(0LL) - v);
  }
  BEN_TRACE_LINE(25);
  return v;
}

int64_t rs_compat__saturating_sub(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__saturating_sub", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 27);
  BEN_TRACE_LINE(28);
  if ((a <= b)) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(30);
  return (a - b);
}

int64_t rs_compat__saturating_add(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__saturating_add", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 32);
  BEN_TRACE_LINE(33);
  return (a + b);
}

ben::Option<int64_t> rs_compat__checked_sub(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__checked_sub", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 35);
  BEN_TRACE_LINE(36);
  if ((a < b)) {
    return ben::None;
  }
  BEN_TRACE_LINE(38);
  return ben::some((a - b));
}

int64_t rs_compat__u8_byte(const ben::String& s, int64_t idx) {
  BEN_TRACE_FN("rs_compat__u8_byte", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 40);
  BEN_TRACE_LINE(41);
  auto b = ben::str_byte_at(s, idx);
  BEN_TRACE_LINE(42);
  if ((b < static_cast<int64_t>(0LL))) {
    return (b + static_cast<int64_t>(256LL));
  }
  BEN_TRACE_LINE(44);
  return b;
}

ben::Array<ben::String> rs_compat__str_chars(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_chars", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 46);
  BEN_TRACE_LINE(47);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(48);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(49);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(50);
  while ((i < n)) {
    auto b = rs_compat__u8_byte(s, i);
    int64_t clen = static_cast<int64_t>(1LL);
    if ((b >= static_cast<int64_t>(240LL))) {
      clen = static_cast<int64_t>(4LL);
    } else {
      if ((b >= static_cast<int64_t>(224LL))) {
        clen = static_cast<int64_t>(3LL);
      } else {
        if ((b >= static_cast<int64_t>(192LL))) {
          clen = static_cast<int64_t>(2LL);
        }
      }
    }
    if (((i + clen) > n)) {
      clen = (n - i);
    }
    out.push_back(string__substr(s, i, (i + clen)));
    i = (i + clen);
  }
  BEN_TRACE_LINE(63);
  return out;
}

int64_t rs_compat__str_char_count(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_char_count", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 65);
  BEN_TRACE_LINE(66);
  return __ben_field_or_len(rs_compat__str_chars(s));
}

ben::String rs_compat__str_repeat(const ben::String& s, int64_t n) {
  BEN_TRACE_FN("rs_compat__str_repeat", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 68);
  BEN_TRACE_LINE(69);
  if ((n <= static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(71);
  auto out = ben::String("");
  BEN_TRACE_LINE(72);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(73);
  while ((i < n)) {
    out = (out + s);
    i = (i + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(76);
  return out;
}

ben::String rs_compat__str_slice_range(const ben::String& s, int64_t start, int64_t end_idx) {
  BEN_TRACE_FN("rs_compat__str_slice_range", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 78);
  BEN_TRACE_LINE(79);
  auto a = start;
  BEN_TRACE_LINE(80);
  auto b = end_idx;
  BEN_TRACE_LINE(81);
  if ((a < static_cast<int64_t>(0LL))) {
    a = static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(83);
  if ((b > __ben_field_or_len(s))) {
    b = __ben_field_or_len(s);
  }
  BEN_TRACE_LINE(85);
  if ((b <= a)) {
    return ben::String("");
  }
  BEN_TRACE_LINE(87);
  return string__substr(s, a, b);
}

ben::Option<int64_t> rs_compat__str_find(const ben::String& s, const ben::String& needle) {
  BEN_TRACE_FN("rs_compat__str_find", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 89);
  BEN_TRACE_LINE(90);
  if (needle.empty()) {
    return ben::some(static_cast<int64_t>(0LL));
  }
  BEN_TRACE_LINE(92);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(93);
  auto m = __ben_field_or_len(needle);
  BEN_TRACE_LINE(94);
  if ((m > n)) {
    return ben::None;
  }
  BEN_TRACE_LINE(96);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(97);
  while (((i + m) <= n)) {
    if ((string__substr(s, i, (i + m)) == needle)) {
      return ben::some(i);
    }
    i = (i + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(101);
  return ben::None;
}

ben::Option<int64_t> rs_compat__str_rfind(const ben::String& s, const ben::String& needle) {
  BEN_TRACE_FN("rs_compat__str_rfind", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 103);
  BEN_TRACE_LINE(104);
  if (needle.empty()) {
    return ben::some(__ben_field_or_len(s));
  }
  BEN_TRACE_LINE(106);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(107);
  auto m = __ben_field_or_len(needle);
  BEN_TRACE_LINE(108);
  if ((m > n)) {
    return ben::None;
  }
  BEN_TRACE_LINE(110);
  auto i = (n - m);
  BEN_TRACE_LINE(111);
  while ((i >= static_cast<int64_t>(0LL))) {
    if ((string__substr(s, i, (i + m)) == needle)) {
      return ben::some(i);
    }
    i = (i - static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(115);
  return ben::None;
}

ben::Option<ben::String> rs_compat__str_strip_prefix(const ben::String& s, const ben::String& pre) {
  BEN_TRACE_FN("rs_compat__str_strip_prefix", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 117);
  BEN_TRACE_LINE(118);
  if (ben::str_starts_with(s, pre)) {
    return ben::some(string__substr(s, __ben_field_or_len(pre), __ben_field_or_len(s)));
  }
  BEN_TRACE_LINE(120);
  return ben::None;
}

ben::Option<ben::String> rs_compat__str_strip_suffix(const ben::String& s, const ben::String& suf) {
  BEN_TRACE_FN("rs_compat__str_strip_suffix", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 122);
  BEN_TRACE_LINE(123);
  if (ben::str_ends_with(s, suf)) {
    return ben::some(string__substr(s, static_cast<int64_t>(0LL), (__ben_field_or_len(s) - __ben_field_or_len(suf))));
  }
  BEN_TRACE_LINE(125);
  return ben::None;
}

ben::Array<ben::String> rs_compat__str_split_lines(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_split_lines", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 127);
  BEN_TRACE_LINE(128);
  return ben::str_lines(s);
}

ben::String rs_compat__str_replace_one(const ben::String& s, const ben::String& pat, const ben::String& repl) {
  BEN_TRACE_FN("rs_compat__str_replace_one", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 130);
  BEN_TRACE_LINE(131);
  if (pat.empty()) {
    return s;
  }
  BEN_TRACE_LINE(133);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(134);
  auto m = __ben_field_or_len(pat);
  BEN_TRACE_LINE(135);
  auto out = ben::String("");
  BEN_TRACE_LINE(136);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(137);
  while ((i < n)) {
    if ((((i + m) <= n) && (string__substr(s, i, (i + m)) == pat))) {
      out = (out + repl);
      i = (i + m);
    } else {
      out = (out + string__substr(s, i, (i + static_cast<int64_t>(1LL))));
      i = (i + static_cast<int64_t>(1LL));
    }
  }
  BEN_TRACE_LINE(144);
  return out;
}

ben::String rs_compat__str_to_lower(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_to_lower", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 146);
  BEN_TRACE_LINE(147);
  auto out = ben::String("");
  BEN_TRACE_LINE(148);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(149);
  while ((i < __ben_field_or_len(s))) {
    auto b = rs_compat__u8_byte(s, i);
    if (((b >= static_cast<int64_t>(65LL)) && (b <= static_cast<int64_t>(90LL)))) {
      out = (out + ben::str_from_byte((b + static_cast<int64_t>(32LL))));
    } else {
      out = (out + string__substr(s, i, (i + static_cast<int64_t>(1LL))));
    }
    i = (i + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(156);
  return out;
}

ben::String rs_compat__str_to_upper(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_to_upper", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 158);
  BEN_TRACE_LINE(159);
  auto out = ben::String("");
  BEN_TRACE_LINE(160);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(161);
  while ((i < __ben_field_or_len(s))) {
    auto b = rs_compat__u8_byte(s, i);
    if (((b >= static_cast<int64_t>(97LL)) && (b <= static_cast<int64_t>(122LL)))) {
      out = (out + ben::str_from_byte((b - static_cast<int64_t>(32LL))));
    } else {
      out = (out + string__substr(s, i, (i + static_cast<int64_t>(1LL))));
    }
    i = (i + static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(168);
  return out;
}

bool rs_compat__is_ascii_digit(int64_t b) {
  BEN_TRACE_FN("rs_compat__is_ascii_digit", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 170);
  BEN_TRACE_LINE(171);
  return ((b >= static_cast<int64_t>(48LL)) && (b <= static_cast<int64_t>(57LL)));
}

bool rs_compat__is_ascii_alpha(int64_t b) {
  BEN_TRACE_FN("rs_compat__is_ascii_alpha", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 173);
  BEN_TRACE_LINE(174);
  return (((b >= static_cast<int64_t>(65LL)) && (b <= static_cast<int64_t>(90LL))) || ((b >= static_cast<int64_t>(97LL)) && (b <= static_cast<int64_t>(122LL))));
}

bool rs_compat__is_ascii_alnum(int64_t b) {
  BEN_TRACE_FN("rs_compat__is_ascii_alnum", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 176);
  BEN_TRACE_LINE(177);
  return (rs_compat__is_ascii_digit(b) || rs_compat__is_ascii_alpha(b));
}

bool rs_compat__is_ascii_space(int64_t b) {
  BEN_TRACE_FN("rs_compat__is_ascii_space", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 179);
  BEN_TRACE_LINE(180);
  return ((((b == static_cast<int64_t>(32LL)) || (b == static_cast<int64_t>(9LL))) || (b == static_cast<int64_t>(10LL))) || (b == static_cast<int64_t>(13LL)));
}

int64_t rs_compat__if_else(bool cond, int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__if_else", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 182);
  BEN_TRACE_LINE(183);
  if (cond) {
    return a;
  }
  BEN_TRACE_LINE(185);
  return b;
}

ben::String rs_compat__if_else_str(bool cond, const ben::String& a, const ben::String& b) {
  BEN_TRACE_FN("rs_compat__if_else_str", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 187);
  BEN_TRACE_LINE(188);
  if (cond) {
    return a;
  }
  BEN_TRACE_LINE(190);
  return b;
}

ben::String rs_compat__str_from(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__str_from", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 192);
  BEN_TRACE_LINE(193);
  return s;
}

int64_t rs_compat__range_from(int64_t start) {
  BEN_TRACE_FN("rs_compat__range_from", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 195);
  BEN_TRACE_LINE(196);
  return start;
}

ben::String rs_compat__String_from(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__String_from", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 198);
  BEN_TRACE_LINE(199);
  return s;
}

ben::String rs_compat__stdout() {
  BEN_TRACE_FN("rs_compat__stdout", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 201);
  BEN_TRACE_LINE(202);
  return ben::String("");
}

ben::String rs_compat__stdin() {
  BEN_TRACE_FN("rs_compat__stdin", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 204);
  BEN_TRACE_LINE(205);
  return ben::String("");
}

int64_t rs_compat__Instant_now() {
  BEN_TRACE_FN("rs_compat__Instant_now", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 207);
  BEN_TRACE_LINE(208);
  return ben::os_monotonic_ms(ben::Unit{});
}

int64_t rs_compat__Duration_from_millis(int64_t ms) {
  BEN_TRACE_FN("rs_compat__Duration_from_millis", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 210);
  BEN_TRACE_LINE(211);
  return ms;
}

int64_t rs_compat__Duration_from_secs(int64_t s) {
  BEN_TRACE_FN("rs_compat__Duration_from_secs", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 213);
  BEN_TRACE_LINE(214);
  return (s * static_cast<int64_t>(1000LL));
}

int64_t rs_compat__now() {
  BEN_TRACE_FN("rs_compat__now", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 216);
  BEN_TRACE_LINE(217);
  return ben::os_monotonic_ms(ben::Unit{});
}

int64_t rs_compat__unix_epoch() {
  BEN_TRACE_FN("rs_compat__unix_epoch", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 219);
  BEN_TRACE_LINE(220);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__UNIX_EPOCH() {
  BEN_TRACE_FN("rs_compat__UNIX_EPOCH", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 222);
  BEN_TRACE_LINE(223);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__null() {
  BEN_TRACE_FN("rs_compat__null", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 225);
  BEN_TRACE_LINE(226);
  return static_cast<int64_t>(0LL);
}

ben::String rs_compat__String_new() {
  BEN_TRACE_FN("rs_compat__String_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 228);
  BEN_TRACE_LINE(229);
  return ben::String("");
}

bool rs_compat__char_is_whitespace(const ben::String& c) {
  BEN_TRACE_FN("rs_compat__char_is_whitespace", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 231);
  BEN_TRACE_LINE(232);
  return ((((c == ben::String(" ")) || (c == ben::String("\t"))) || (c == ben::String("\n"))) || (c == ben::String("\r")));
}

int64_t rs_compat__into(int64_t v) {
  BEN_TRACE_FN("rs_compat__into", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 234);
  BEN_TRACE_LINE(235);
  return v;
}

ben::String rs_compat__PathBuf_new() {
  BEN_TRACE_FN("rs_compat__PathBuf_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 237);
  BEN_TRACE_LINE(238);
  return ben::String("");
}

ben::String rs_compat__String_as_str(const ben::String& s) {
  BEN_TRACE_FN("rs_compat__String_as_str", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 240);
  BEN_TRACE_LINE(241);
  return s;
}

ben::Array<ben::Array<ben::String>> rs_compat__vars() {
  BEN_TRACE_FN("rs_compat__vars", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 243);
  BEN_TRACE_LINE(244);
  return {};
}

ben::Array<ben::Array<ben::String>> rs_compat__windows(const ben::Array<ben::String>& a, int64_t n) {
  BEN_TRACE_FN("rs_compat__windows", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 246);
  BEN_TRACE_LINE(247);
  return {};
}

int64_t rs_compat__open_options_new() {
  BEN_TRACE_FN("rs_compat__open_options_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 249);
  BEN_TRACE_LINE(250);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__default_new() {
  BEN_TRACE_FN("rs_compat__default_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 252);
  BEN_TRACE_LINE(253);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__zeroed() {
  BEN_TRACE_FN("rs_compat__zeroed", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 255);
  BEN_TRACE_LINE(256);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__Value_null() {
  BEN_TRACE_FN("rs_compat__Value_null", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 258);
  BEN_TRACE_LINE(259);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__Value() {
  BEN_TRACE_FN("rs_compat__Value", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 261);
  BEN_TRACE_LINE(262);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__char_len_utf8(const ben::String& c) {
  BEN_TRACE_FN("rs_compat__char_len_utf8", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 264);
  BEN_TRACE_LINE(265);
  return __ben_field_or_len(c);
}

int64_t rs_compat__Equal() {
  BEN_TRACE_FN("rs_compat__Equal", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 267);
  BEN_TRACE_LINE(268);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__Less() {
  BEN_TRACE_FN("rs_compat__Less", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 270);
  BEN_TRACE_LINE(271);
  return (-static_cast<int64_t>(1LL));
}

int64_t rs_compat__Greater() {
  BEN_TRACE_FN("rs_compat__Greater", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 273);
  BEN_TRACE_LINE(274);
  return static_cast<int64_t>(1LL);
}

ben::String rs_compat__TAB_MARK() {
  BEN_TRACE_FN("rs_compat__TAB_MARK", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 276);
  BEN_TRACE_LINE(277);
  return ben::String("\t");
}

ben::Array<ben::String> rs_compat__viewer_types() {
  BEN_TRACE_FN("rs_compat__viewer_types", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 279);
  BEN_TRACE_LINE(280);
  return {};
}

ben::String rs_compat__help_guide() {
  BEN_TRACE_FN("rs_compat__help_guide", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 282);
  BEN_TRACE_LINE(283);
  return ben::String("");
}

ben::String rs_compat__help_advanced_guide() {
  BEN_TRACE_FN("rs_compat__help_advanced_guide", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 285);
  BEN_TRACE_LINE(286);
  return ben::String("");
}

int64_t rs_compat__piped() {
  BEN_TRACE_FN("rs_compat__piped", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 288);
  BEN_TRACE_LINE(289);
  return static_cast<int64_t>(0LL);
}

ben::Option<ben::String> rs_compat__var(const ben::String& k) {
  BEN_TRACE_FN("rs_compat__var", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 291);
  BEN_TRACE_LINE(292);
  return ben::env_get(k);
}

ben::String rs_compat__temp_dir() {
  BEN_TRACE_FN("rs_compat__temp_dir", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 299);
  BEN_TRACE_LINE(300);
  return ben::String("/tmp");
}

int64_t rs_compat__mutex_new(int64_t v) {
  BEN_TRACE_FN("rs_compat__mutex_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 302);
  BEN_TRACE_LINE(303);
  return v;
}

int64_t rs_compat__default_val() {
  BEN_TRACE_FN("rs_compat__default_val", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 305);
  BEN_TRACE_LINE(306);
  return static_cast<int64_t>(0LL);
}

int64_t rs_compat__range_full() {
  BEN_TRACE_FN("rs_compat__range_full", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 308);
  BEN_TRACE_LINE(309);
  return static_cast<int64_t>(0LL);
}

void rs_compat__assert_macro(bool cond) {
  BEN_TRACE_FN("rs_compat__assert_macro", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 311);
  BEN_TRACE_LINE(312);
  ben::Unit{};
}

void rs_compat__assert_eq_macro(int64_t a, int64_t b) {
  BEN_TRACE_FN("rs_compat__assert_eq_macro", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 314);
  BEN_TRACE_LINE(315);
  ben::Unit{};
}

int64_t rs_compat__atomic_new(int64_t v) {
  BEN_TRACE_FN("rs_compat__atomic_new", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 317);
  BEN_TRACE_LINE(318);
  return v;
}

int64_t rs_compat__Relaxed() {
  BEN_TRACE_FN("rs_compat__Relaxed", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 320);
  BEN_TRACE_LINE(321);
  return static_cast<int64_t>(0LL);
}

bool rs_compat__matches_pat(int64_t v) {
  BEN_TRACE_FN("rs_compat__matches_pat", "/home/ben/src/benos/benlang/stdlib/rs_compat.ben", 323);
  BEN_TRACE_LINE(324);
  return true;
}

