#include "ben_common.hpp"

ben::Array<int64_t> unicode_width__decode_cp(const ben::String& s, int64_t pos) {
  BEN_TRACE_FN("unicode_width__decode_cp", "/home/ben/src/benos/benlang/stdlib/unicode_width.ben", 6);
  BEN_TRACE_LINE(7);
  auto b0 = rs_compat__u8_byte(s, pos);
  BEN_TRACE_LINE(8);
  if ((b0 < static_cast<int64_t>(128LL))) {
    return ben::make_arr_or_tup(b0, static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(10);
  if ((((b0 >= static_cast<int64_t>(192LL)) && (b0 < static_cast<int64_t>(224LL))) && ((pos + static_cast<int64_t>(1LL)) < __ben_field_or_len(s)))) {
    auto b1 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(1LL)));
    return ben::make_arr_or_tup((((b0 & static_cast<int64_t>(31LL)) << static_cast<int64_t>(6LL)) | (b1 & static_cast<int64_t>(63LL))), static_cast<int64_t>(2LL));
  }
  BEN_TRACE_LINE(13);
  if ((((b0 >= static_cast<int64_t>(224LL)) && (b0 < static_cast<int64_t>(240LL))) && ((pos + static_cast<int64_t>(2LL)) < __ben_field_or_len(s)))) {
    auto b1 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(1LL)));
    auto b2 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(2LL)));
    return ben::make_arr_or_tup(((((b0 & static_cast<int64_t>(15LL)) << static_cast<int64_t>(12LL)) | ((b1 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(6LL))) | (b2 & static_cast<int64_t>(63LL))), static_cast<int64_t>(3LL));
  }
  BEN_TRACE_LINE(17);
  if (((b0 >= static_cast<int64_t>(240LL)) && ((pos + static_cast<int64_t>(3LL)) < __ben_field_or_len(s)))) {
    auto b1 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(1LL)));
    auto b2 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(2LL)));
    auto b3 = rs_compat__u8_byte(s, (pos + static_cast<int64_t>(3LL)));
    return ben::make_arr_or_tup((((((b0 & static_cast<int64_t>(7LL)) << static_cast<int64_t>(18LL)) | ((b1 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(12LL))) | ((b2 & static_cast<int64_t>(63LL)) << static_cast<int64_t>(6LL))) | (b3 & static_cast<int64_t>(63LL))), static_cast<int64_t>(4LL));
  }
  BEN_TRACE_LINE(22);
  return ben::make_arr_or_tup(ben::move(b0), static_cast<int64_t>(1LL));
}

int64_t unicode_width__cp_width(int64_t cp) {
  BEN_TRACE_FN("unicode_width__cp_width", "/home/ben/src/benos/benlang/stdlib/unicode_width.ben", 24);
  BEN_TRACE_LINE(25);
  if ((cp == static_cast<int64_t>(0LL))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(27);
  if (((cp < static_cast<int64_t>(32LL)) || ((cp >= static_cast<int64_t>(127LL)) && (cp < static_cast<int64_t>(160LL))))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(30);
  if (((((cp >= static_cast<int64_t>(768LL)) && (cp <= static_cast<int64_t>(879LL))) || ((cp >= static_cast<int64_t>(65024LL)) && (cp <= static_cast<int64_t>(65039LL)))) || (cp == static_cast<int64_t>(8205LL)))) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(33);
  if (((((((((cp >= static_cast<int64_t>(4352LL)) && (cp <= static_cast<int64_t>(4447LL))) || ((cp >= static_cast<int64_t>(11904LL)) && (cp <= static_cast<int64_t>(42191LL)))) || ((cp >= static_cast<int64_t>(44032LL)) && (cp <= static_cast<int64_t>(55203LL)))) || ((cp >= static_cast<int64_t>(63744LL)) && (cp <= static_cast<int64_t>(64255LL)))) || ((cp >= static_cast<int64_t>(65040LL)) && (cp <= static_cast<int64_t>(65131LL)))) || ((cp >= static_cast<int64_t>(65281LL)) && (cp <= static_cast<int64_t>(65376LL)))) || ((cp >= static_cast<int64_t>(127744LL)) && (cp <= static_cast<int64_t>(129791LL))))) {
    return static_cast<int64_t>(2LL);
  }
  BEN_TRACE_LINE(35);
  return static_cast<int64_t>(1LL);
}

int64_t unicode_width__char_width(const ben::String& ch) {
  BEN_TRACE_FN("unicode_width__char_width", "/home/ben/src/benos/benlang/stdlib/unicode_width.ben", 37);
  BEN_TRACE_LINE(38);
  if (ch.empty()) {
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(40);
  auto d = unicode_width__decode_cp(ch, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(41);
  return unicode_width__cp_width(ben::get_idx<0>(d));
}

ben::Option<int64_t> unicode_width__char_width_opt(const ben::String& ch) {
  BEN_TRACE_FN("unicode_width__char_width_opt", "/home/ben/src/benos/benlang/stdlib/unicode_width.ben", 43);
  BEN_TRACE_LINE(44);
  if (ch.empty()) {
    return ben::None;
  }
  BEN_TRACE_LINE(46);
  auto d = unicode_width__decode_cp(ch, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(47);
  if (((ben::get_idx<0>(d) < static_cast<int64_t>(32LL)) || ((ben::get_idx<0>(d) >= static_cast<int64_t>(127LL)) && (ben::get_idx<0>(d) < static_cast<int64_t>(160LL))))) {
    return ben::None;
  }
  BEN_TRACE_LINE(49);
  return ben::some(unicode_width__cp_width(ben::get_idx<0>(d)));
}

int64_t unicode_width__width(const ben::String& s) {
  BEN_TRACE_FN("unicode_width__width", "/home/ben/src/benos/benlang/stdlib/unicode_width.ben", 51);
  BEN_TRACE_LINE(52);
  int64_t total = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(53);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(54);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(55);
  while ((i < n)) {
    auto d = unicode_width__decode_cp(s, i);
    total += unicode_width__cp_width(ben::get_idx<0>(d));
    i += ben::get_idx<1>(d);
  }
  BEN_TRACE_LINE(59);
  return total;
}

