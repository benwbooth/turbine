#include "ben_common.hpp"

void ui_workbench___add_hit(ben::Array<HitBox>& hits, int64_t x, int64_t y, int64_t w, int64_t h, const ben::String& action) {
  BEN_TRACE_FN("ui_workbench___add_hit", "src/ui_workbench.ben", 20);
  BEN_TRACE_LINE(21);
  if ((((w > static_cast<int64_t>(0LL)) && (h > static_cast<int64_t>(0LL))) && (!action.empty()))) {
    hits.push_back(HitBox{x, y, w, h, action});
  }
}

ben::String ui_workbench__ui_hit_find(const ben::Array<HitBox>& hits, int64_t mx, int64_t my) {
  BEN_TRACE_FN("ui_workbench__ui_hit_find", "src/ui_workbench.ben", 24);
  BEN_TRACE_LINE(25);
  auto i = (__ben_field_or_len(hits) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(26);
  while ((i >= static_cast<int64_t>(0LL))) {
    auto hb = hits[i];
    if (((((mx >= hb.x) && (mx < (hb.x + hb.w))) && (my >= hb.y)) && (my < (hb.y + hb.h)))) {
      return hb.action;
    }
    i -= static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(31);
  return ben::String("");
}

void ui_workbench___draw_mono(int64_t c, int64_t x, int64_t y, const ben::String& txt, int64_t px, bool bold, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui_workbench___draw_mono", "src/ui_workbench.ben", 33);
  BEN_TRACE_LINE(34);
  if ((!txt.empty())) {
    ui__ui_draw_text_mono(c, x, y, txt, px, bold, r, g, b, a);
  }
}

void ui_workbench___draw_ui(int64_t c, int64_t x, int64_t y, const ben::String& txt, int64_t px, bool bold, int64_t r, int64_t g, int64_t b, int64_t a) {
  BEN_TRACE_FN("ui_workbench___draw_ui", "src/ui_workbench.ben", 37);
  BEN_TRACE_LINE(38);
  if ((!txt.empty())) {
    ui__ui_draw_text(c, x, y, txt, px, bold, r, g, b, a);
  }
}

void ui_workbench___draw_pill(int64_t c, int64_t x, int64_t y, int64_t w, int64_t h, int64_t rad, int64_t br, int64_t bg, int64_t bb, int64_t ba, int64_t sr, int64_t sg, int64_t sb, int64_t sa, bool hovered) {
  BEN_TRACE_FN("ui_workbench___draw_pill", "src/ui_workbench.ben", 41);
  BEN_TRACE_LINE(42);
  auto fill_a = ba;
  BEN_TRACE_LINE(43);
  if (hovered) {
    fill_a = (ba + static_cast<int64_t>(35LL));
    if ((fill_a > static_cast<int64_t>(255LL))) {
      fill_a = static_cast<int64_t>(255LL);
    }
  }
  BEN_TRACE_LINE(47);
  if ((fill_a > static_cast<int64_t>(0LL))) {
    ui__ui_fill_rect(c, x, y, w, h, rad, br, bg, bb, fill_a);
  }
  BEN_TRACE_LINE(49);
  if ((sa > static_cast<int64_t>(0LL))) {
    ui__ui_stroke_rect(c, x, y, w, h, rad, sr, sg, sb, sa);
  }
}

void ui_workbench___draw_token_line(int64_t c, int64_t x, int64_t y, int64_t max_x, const ben::String& line, const ben::String& lang, int64_t px) {
  BEN_TRACE_FN("ui_workbench___draw_token_line", "src/ui_workbench.ben", 52);
  BEN_TRACE_LINE(53);
  auto spans = syntax__highlight_line(lang, line);
  BEN_TRACE_LINE(54);
  auto cx = x;
  BEN_TRACE_LINE(55);
  { auto __ben_iter = spans;
  for (const auto& sp : __ben_iter) {
    if ((cx >= max_x)) {
      break;
    }
    auto end_c = sp.end_col;
    if ((end_c > __ben_field_or_len(line))) {
      end_c = __ben_field_or_len(line);
    }
    if ((sp.start_col >= end_c)) {
      continue;
    }
    auto seg = ben::ben_slice(line, sp.start_col, end_c);
    auto seg_w = ui__ui_measure_text_mono(seg, px);
    int64_t rr = static_cast<int64_t>(216LL);
    int64_t gg = static_cast<int64_t>(220LL);
    int64_t bb = static_cast<int64_t>(228LL);
    auto is_bold = false;
    if ((sp.kind == ben::String("keyword"))) {
      rr = static_cast<int64_t>(86LL);
      gg = static_cast<int64_t>(156LL);
      bb = static_cast<int64_t>(214LL);
      is_bold = true;
    } else {
      if ((sp.kind == ben::String("type"))) {
        rr = static_cast<int64_t>(78LL);
        gg = static_cast<int64_t>(201LL);
        bb = static_cast<int64_t>(176LL);
      } else {
        if ((sp.kind == ben::String("string"))) {
          rr = static_cast<int64_t>(206LL);
          gg = static_cast<int64_t>(145LL);
          bb = static_cast<int64_t>(120LL);
        } else {
          if ((sp.kind == ben::String("comment"))) {
            rr = static_cast<int64_t>(106LL);
            gg = static_cast<int64_t>(153LL);
            bb = static_cast<int64_t>(85LL);
          } else {
            if ((sp.kind == ben::String("number"))) {
              rr = static_cast<int64_t>(181LL);
              gg = static_cast<int64_t>(206LL);
              bb = static_cast<int64_t>(168LL);
            } else {
              if ((sp.kind == ben::String("fn"))) {
                rr = static_cast<int64_t>(220LL);
                gg = static_cast<int64_t>(220LL);
                bb = static_cast<int64_t>(170LL);
              } else {
                if ((sp.kind == ben::String("op"))) {
                  rr = static_cast<int64_t>(168LL);
                  gg = static_cast<int64_t>(176LL);
                  bb = static_cast<int64_t>(192LL);
                }
              }
            }
          }
        }
      }
    }
    if ((sp.kind != ben::String("ws"))) {
      auto shown = ui__ui_elide_text(seg, px, is_bold, (max_x - cx), true);
      ui_workbench___draw_mono(c, cx, y, shown, px, is_bold, rr, gg, bb, static_cast<int64_t>(255LL));
    }
    cx += seg_w;
  } }
}

void ui_workbench___render_glass_menu(int64_t c, ben::Array<HitBox>& hits, const MenuDef& m, int64_t mx, int64_t my, int64_t win_w, int64_t win_h, const ben::String& hover_act) {
  BEN_TRACE_FN("ui_workbench___render_glass_menu", "src/ui_workbench.ben", 103);
  BEN_TRACE_LINE(104);
  int64_t pw = static_cast<int64_t>(256LL);
  BEN_TRACE_LINE(105);
  auto px = mx;
  BEN_TRACE_LINE(106);
  if (((px + pw) > (win_w - static_cast<int64_t>(8LL)))) {
    px = ((win_w - pw) - static_cast<int64_t>(8LL));
  }
  BEN_TRACE_LINE(108);
  if ((px < static_cast<int64_t>(8LL))) {
    px = static_cast<int64_t>(8LL);
  }
  BEN_TRACE_LINE(110);
  int64_t ph = static_cast<int64_t>(16LL);
  BEN_TRACE_LINE(111);
  { auto __ben_iter = m.items;
  for (const auto& it : __ben_iter) {
    if (it.separator) {
      ph += static_cast<int64_t>(9LL);
    } else {
      ph += static_cast<int64_t>(28LL);
    }
  } }
  BEN_TRACE_LINE(116);
  if (((my + ph) > (win_h - static_cast<int64_t>(8LL)))) {
    ph = ((win_h - my) - static_cast<int64_t>(8LL));
  }
  BEN_TRACE_LINE(119);
  ui_workbench___add_hit(hits, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), win_w, win_h, ben::String("menu:close"));
  BEN_TRACE_LINE(121);
  ui__ui_fill_shadow(c, px, my, pw, ph, static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(130LL));
  BEN_TRACE_LINE(122);
  ui__ui_fill_rect(c, px, my, pw, ph, static_cast<int64_t>(14LL), static_cast<int64_t>(26LL), static_cast<int64_t>(28LL), static_cast<int64_t>(36LL), static_cast<int64_t>(236LL));
  BEN_TRACE_LINE(123);
  ui__ui_fill_rect(c, (px + static_cast<int64_t>(14LL)), (my + static_cast<int64_t>(1LL)), (pw - static_cast<int64_t>(28LL)), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(44LL));
  BEN_TRACE_LINE(124);
  ui__ui_stroke_rect(c, px, my, pw, ph, static_cast<int64_t>(14LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(38LL));
  BEN_TRACE_LINE(125);
  ui_workbench___add_hit(hits, px, my, pw, ph, ben::String("menu:noop"));
  BEN_TRACE_LINE(127);
  auto cy = (my + static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(128);
  { auto __ben_iter = m.items;
  for (const auto& it : __ben_iter) {
    if (it.separator) {
      ui__ui_fill_rect(c, (px + static_cast<int64_t>(12LL)), (cy + static_cast<int64_t>(4LL)), (pw - static_cast<int64_t>(24LL)), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(24LL));
      cy += static_cast<int64_t>(9LL);
      continue;
    }
    auto act = (ben::String("cmd:") + ben::to_str(it.id));
    auto is_hov = (hover_act == act);
    if (is_hov) {
      ui__ui_fill_rect(c, (px + static_cast<int64_t>(6LL)), cy, (pw - static_cast<int64_t>(12LL)), static_cast<int64_t>(26LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(185LL));
    } else {
      ui__ui_fill_rect(c, (px + static_cast<int64_t>(6LL)), cy, (pw - static_cast<int64_t>(12LL)), static_cast<int64_t>(26LL), static_cast<int64_t>(8LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(6LL));
    }
    ui_workbench___draw_ui(c, (px + static_cast<int64_t>(16LL)), (cy + static_cast<int64_t>(6LL)), it.label, static_cast<int64_t>(13LL), false, static_cast<int64_t>(242LL), static_cast<int64_t>(244LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
    if ((!it.shortcut.empty())) {
      auto sw = ui__ui_measure_text(it.shortcut, static_cast<int64_t>(11LL));
      ui_workbench___draw_ui(c, (((px + pw) - sw) - static_cast<int64_t>(16LL)), (cy + static_cast<int64_t>(7LL)), it.shortcut, static_cast<int64_t>(11LL), false, static_cast<int64_t>(156LL), static_cast<int64_t>(164LL), static_cast<int64_t>(178LL), static_cast<int64_t>(220LL));
    }
    ui_workbench___add_hit(hits, (px + static_cast<int64_t>(6LL)), cy, (pw - static_cast<int64_t>(12LL)), static_cast<int64_t>(26LL), act);
    cy += static_cast<int64_t>(28LL);
  } }
}

ben::Array<HitBox> ui_workbench__render_workbench_canvas(int64_t c, const Workbench& wb, int64_t win_w, int64_t win_h) {
  BEN_TRACE_FN("ui_workbench__render_workbench_canvas", "src/ui_workbench.ben", 146);
  BEN_TRACE_LINE(147);
  ben::Array<HitBox> hits;
  BEN_TRACE_LINE(148);
  auto sc = wb.scheme;
  BEN_TRACE_LINE(149);
  auto hov = wb.hover_action;
  BEN_TRACE_LINE(152);
  ui__ui_clip_clear(c);
  BEN_TRACE_LINE(153);
  ui__ui_fill_rect(c, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), win_w, win_h, static_cast<int64_t>(0LL), sc.desktop_bg.r, sc.desktop_bg.g, sc.desktop_bg.b, static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(156);
  int64_t top_h = static_cast<int64_t>(32LL);
  BEN_TRACE_LINE(157);
  ui__ui_fill_rect(c, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), win_w, top_h, static_cast<int64_t>(0LL), sc.bar_bg.r, sc.bar_bg.g, sc.bar_bg.b, static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(158);
  ui__ui_fill_rect(c, static_cast<int64_t>(0LL), (top_h - static_cast<int64_t>(1LL)), win_w, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(42LL), static_cast<int64_t>(46LL), static_cast<int64_t>(56LL), static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(160);
  int64_t mx = static_cast<int64_t>(8LL);
  BEN_TRACE_LINE(161);
  ben::Array<int64_t> menu_xs;
  BEN_TRACE_LINE(162);
  int64_t mi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(163);
  while ((mi < __ben_field_or_len(wb.menus))) {
    auto m = wb.menus[mi];
    menu_xs.push_back(mx);
    auto tw = ui__ui_measure_text(m.label, static_cast<int64_t>(13LL));
    auto bw = (tw + static_cast<int64_t>(14LL));
    auto act = (ben::String("menu:open:") + ben::to_str(mi));
    auto is_open = (wb.open_menu_idx == mi);
    auto is_hov = (hov == act);
    if (is_open) {
      ui_workbench___draw_pill(c, mx, static_cast<int64_t>(4LL), bw, static_cast<int64_t>(24LL), static_cast<int64_t>(7LL), static_cast<int64_t>(10LL), static_cast<int64_t>(132LL), static_cast<int64_t>(255LL), static_cast<int64_t>(155LL), static_cast<int64_t>(120LL), static_cast<int64_t>(185LL), static_cast<int64_t>(255LL), static_cast<int64_t>(180LL), is_hov);
    } else {
      if (is_hov) {
        ui_workbench___draw_pill(c, mx, static_cast<int64_t>(4LL), bw, static_cast<int64_t>(24LL), static_cast<int64_t>(7LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(22LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(30LL), true);
      }
    }
    ui_workbench___draw_ui(c, (mx + static_cast<int64_t>(7LL)), static_cast<int64_t>(9LL), m.label, static_cast<int64_t>(13LL), (m.id == ben::String("sys")), sc.bar_fg.r, sc.bar_fg.g, sc.bar_fg.b, static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, mx, static_cast<int64_t>(4LL), bw, static_cast<int64_t>(24LL), act);
    mx += (bw + static_cast<int64_t>(2LL));
    mi += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(181);
  auto active_title = ben::String("Turbine");
  BEN_TRACE_LINE(182);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    auto d = wb.docs[wb.active_doc];
    auto dirty_m = ben::String("");
    if (d.dirty) {
      dirty_m = ben::String("*");
    }
    active_title = (ben::to_str(d.title) + ben::to_str(dirty_m) + ben::String(" — Turbine"));
  }
  BEN_TRACE_LINE(188);
  auto ttl_w = ui__ui_measure_text(active_title, static_cast<int64_t>(12LL));
  BEN_TRACE_LINE(189);
  auto ttl_x = ((win_w - ttl_w) / static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(190);
  if (((ttl_x > (mx + static_cast<int64_t>(8LL))) && ((ttl_x + ttl_w) < (win_w - static_cast<int64_t>(200LL))))) {
    ui_workbench___draw_ui(c, ttl_x, static_cast<int64_t>(9LL), active_title, static_cast<int64_t>(12LL), false, static_cast<int64_t>(176LL), static_cast<int64_t>(184LL), static_cast<int64_t>(198LL), static_cast<int64_t>(220LL));
  }
  BEN_TRACE_LINE(194);
  auto rx = (win_w - static_cast<int64_t>(196LL));
  BEN_TRACE_LINE(195);
  if ((rx > (mx + static_cast<int64_t>(4LL)))) {
    ui_workbench___add_hit(hits, mx, static_cast<int64_t>(0LL), (rx - mx), top_h, ben::String("window:drag"));
    auto ex_bg = static_cast<int64_t>(38LL);
    auto ex_g = static_cast<int64_t>(42LL);
    auto ex_b = static_cast<int64_t>(50LL);
    if (wb.show_explorer) {
      ex_bg = static_cast<int64_t>(10LL);
      ex_g = static_cast<int64_t>(122LL);
      ex_b = static_cast<int64_t>(235LL);
    }
    ui_workbench___draw_pill(c, rx, static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), ex_bg, ex_g, ex_b, static_cast<int64_t>(150LL), static_cast<int64_t>(90LL), static_cast<int64_t>(120LL), static_cast<int64_t>(170LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:view.explorer")));
    ui__ui_stroke_rect(c, (rx + static_cast<int64_t>(6LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(14LL), static_cast<int64_t>(12LL), static_cast<int64_t>(2LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(235LL));
    ui__ui_fill_rect(c, (rx + static_cast<int64_t>(7LL)), static_cast<int64_t>(11LL), static_cast<int64_t>(4LL), static_cast<int64_t>(10LL), static_cast<int64_t>(1LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(220LL));
    ui_workbench___add_hit(hits, rx, static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("cmd:view.explorer"));
    auto pn_r = static_cast<int64_t>(38LL);
    auto pn_g = static_cast<int64_t>(42LL);
    auto pn_b = static_cast<int64_t>(50LL);
    if (wb.show_panel) {
      pn_r = static_cast<int64_t>(10LL);
      pn_g = static_cast<int64_t>(122LL);
      pn_b = static_cast<int64_t>(235LL);
    }
    ui_workbench___draw_pill(c, (rx + static_cast<int64_t>(30LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), pn_r, pn_g, pn_b, static_cast<int64_t>(150LL), static_cast<int64_t>(90LL), static_cast<int64_t>(120LL), static_cast<int64_t>(170LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:view.panel")));
    ui__ui_stroke_rect(c, (rx + static_cast<int64_t>(36LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(14LL), static_cast<int64_t>(12LL), static_cast<int64_t>(2LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(235LL));
    ui__ui_fill_rect(c, (rx + static_cast<int64_t>(37LL)), static_cast<int64_t>(17LL), static_cast<int64_t>(12LL), static_cast<int64_t>(4LL), static_cast<int64_t>(1LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(220LL));
    ui_workbench___add_hit(hits, (rx + static_cast<int64_t>(30LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("cmd:view.panel"));
    auto ai_r = static_cast<int64_t>(38LL);
    auto ai_g = static_cast<int64_t>(42LL);
    auto ai_b = static_cast<int64_t>(50LL);
    if (wb.show_ai) {
      ai_r = static_cast<int64_t>(10LL);
      ai_g = static_cast<int64_t>(122LL);
      ai_b = static_cast<int64_t>(235LL);
    }
    ui_workbench___draw_pill(c, (rx + static_cast<int64_t>(60LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), ai_r, ai_g, ai_b, static_cast<int64_t>(150LL), static_cast<int64_t>(90LL), static_cast<int64_t>(120LL), static_cast<int64_t>(170LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:view.ai")));
    ui__ui_stroke_rect(c, (rx + static_cast<int64_t>(66LL)), static_cast<int64_t>(10LL), static_cast<int64_t>(14LL), static_cast<int64_t>(12LL), static_cast<int64_t>(2LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(235LL));
    ui__ui_fill_rect(c, (rx + static_cast<int64_t>(75LL)), static_cast<int64_t>(11LL), static_cast<int64_t>(4LL), static_cast<int64_t>(10LL), static_cast<int64_t>(1LL), static_cast<int64_t>(228LL), static_cast<int64_t>(234LL), static_cast<int64_t>(244LL), static_cast<int64_t>(220LL));
    ui_workbench___add_hit(hits, (rx + static_cast<int64_t>(60LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("cmd:view.ai"));
    auto cx0 = (win_w - static_cast<int64_t>(96LL));
    ui_workbench___draw_pill(c, cx0, static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(11LL), static_cast<int64_t>(46LL), static_cast<int64_t>(50LL), static_cast<int64_t>(58LL), static_cast<int64_t>(175LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(24LL), (hov == ben::String("window:minimize")));
    ui_workbench___draw_ui(c, (cx0 + static_cast<int64_t>(9LL)), static_cast<int64_t>(8LL), ben::String("─"), static_cast<int64_t>(12LL), false, static_cast<int64_t>(210LL), static_cast<int64_t>(216LL), static_cast<int64_t>(226LL), static_cast<int64_t>(235LL));
    ui_workbench___add_hit(hits, cx0, static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("window:minimize"));
    ui_workbench___draw_pill(c, (cx0 + static_cast<int64_t>(30LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(11LL), static_cast<int64_t>(46LL), static_cast<int64_t>(50LL), static_cast<int64_t>(58LL), static_cast<int64_t>(175LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(24LL), (hov == ben::String("window:maximize")));
    ui_workbench___draw_ui(c, (cx0 + static_cast<int64_t>(39LL)), static_cast<int64_t>(8LL), ben::String("□"), static_cast<int64_t>(12LL), false, static_cast<int64_t>(210LL), static_cast<int64_t>(216LL), static_cast<int64_t>(226LL), static_cast<int64_t>(235LL));
    ui_workbench___add_hit(hits, (cx0 + static_cast<int64_t>(30LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("window:maximize"));
    auto cl_r = static_cast<int64_t>(56LL);
    auto cl_g = static_cast<int64_t>(58LL);
    auto cl_b = static_cast<int64_t>(66LL);
    auto cl_a = static_cast<int64_t>(185LL);
    if ((hov == ben::String("window:close"))) {
      cl_r = static_cast<int64_t>(218LL);
      cl_g = static_cast<int64_t>(68LL);
      cl_b = static_cast<int64_t>(83LL);
      cl_a = static_cast<int64_t>(240LL);
    }
    ui_workbench___draw_pill(c, (cx0 + static_cast<int64_t>(60LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), static_cast<int64_t>(11LL), cl_r, cl_g, cl_b, cl_a, static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(28LL), (hov == ben::String("window:close")));
    ui_workbench___draw_ui(c, (cx0 + static_cast<int64_t>(69LL)), static_cast<int64_t>(8LL), ben::String("×"), static_cast<int64_t>(13LL), true, static_cast<int64_t>(242LL), static_cast<int64_t>(244LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (cx0 + static_cast<int64_t>(60LL)), static_cast<int64_t>(5LL), static_cast<int64_t>(26LL), static_cast<int64_t>(22LL), ben::String("window:close"));
  }
  BEN_TRACE_LINE(259);
  int64_t status_h = static_cast<int64_t>(24LL);
  BEN_TRACE_LINE(260);
  auto body_y = (top_h + static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(261);
  auto body_h = (((win_h - body_y) - status_h) - static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(262);
  int64_t left_w = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(263);
  if (((wb.show_explorer && (!wb.zoomed)) && (win_w >= static_cast<int64_t>(720LL)))) {
    left_w = static_cast<int64_t>(248LL);
  }
  BEN_TRACE_LINE(265);
  int64_t right_w = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(266);
  if (((wb.show_ai && (!wb.zoomed)) && (win_w >= static_cast<int64_t>(960LL)))) {
    right_w = static_cast<int64_t>(286LL);
  }
  BEN_TRACE_LINE(268);
  auto center_x = (left_w + static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(269);
  auto center_w = (((win_w - left_w) - right_w) - static_cast<int64_t>(4LL));
  BEN_TRACE_LINE(270);
  int64_t panel_h = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(271);
  if (((wb.show_panel && (!wb.zoomed)) && (body_h >= static_cast<int64_t>(340LL)))) {
    panel_h = static_cast<int64_t>(186LL);
  }
  BEN_TRACE_LINE(273);
  auto editor_h = ((body_h - panel_h) - static_cast<int64_t>(2LL));
  BEN_TRACE_LINE(276);
  if ((left_w > static_cast<int64_t>(0LL))) {
    int64_t sx = static_cast<int64_t>(2LL);
    auto sw = (left_w - static_cast<int64_t>(2LL));
    ui__ui_fill_rect(c, sx, body_y, sw, body_h, static_cast<int64_t>(4LL), static_cast<int64_t>(6LL), static_cast<int64_t>(7LL), static_cast<int64_t>(10LL), static_cast<int64_t>(255LL));
    ui__ui_stroke_rect(c, sx, body_y, sw, body_h, static_cast<int64_t>(4LL), sc.border_fg.r, sc.border_fg.g, sc.border_fg.b, static_cast<int64_t>(210LL));
    ui__ui_clip_set(c, (sx + static_cast<int64_t>(2LL)), (body_y + static_cast<int64_t>(2LL)), (sw - static_cast<int64_t>(4LL)), (body_h - static_cast<int64_t>(4LL)));
    ui__ui_fill_rect(c, (sx + static_cast<int64_t>(1LL)), (body_y + static_cast<int64_t>(1LL)), (sw - static_cast<int64_t>(2LL)), static_cast<int64_t>(24LL), static_cast<int64_t>(2LL), static_cast<int64_t>(14LL), static_cast<int64_t>(17LL), static_cast<int64_t>(24LL), static_cast<int64_t>(255LL));
    ui_workbench___draw_ui(c, (sx + static_cast<int64_t>(10LL)), (body_y + static_cast<int64_t>(6LL)), ben::String("Explorer"), static_cast<int64_t>(12LL), true, static_cast<int64_t>(220LL), static_cast<int64_t>(226LL), static_cast<int64_t>(238LL), static_cast<int64_t>(255LL));
    ui_workbench___draw_pill(c, ((sx + sw) - static_cast<int64_t>(54LL)), (body_y + static_cast<int64_t>(3LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), static_cast<int64_t>(40LL), static_cast<int64_t>(46LL), static_cast<int64_t>(58LL), static_cast<int64_t>(170LL), static_cast<int64_t>(90LL), static_cast<int64_t>(100LL), static_cast<int64_t>(120LL), static_cast<int64_t>(90LL), (hov == ben::String("cmd:run.check")));
    ui_workbench___draw_mono(c, ((sx + sw) - static_cast<int64_t>(47LL)), (body_y + static_cast<int64_t>(5LL)), ben::String("✓"), static_cast<int64_t>(11LL), true, static_cast<int64_t>(125LL), static_cast<int64_t>(215LL), static_cast<int64_t>(160LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((sx + sw) - static_cast<int64_t>(54LL)), (body_y + static_cast<int64_t>(3LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(18LL), ben::String("cmd:run.check"));
    ui_workbench___draw_pill(c, ((sx + sw) - static_cast<int64_t>(28LL)), (body_y + static_cast<int64_t>(3LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(18LL), static_cast<int64_t>(5LL), static_cast<int64_t>(40LL), static_cast<int64_t>(46LL), static_cast<int64_t>(58LL), static_cast<int64_t>(170LL), static_cast<int64_t>(90LL), static_cast<int64_t>(100LL), static_cast<int64_t>(120LL), static_cast<int64_t>(90LL), (hov == ben::String("cmd:file.new")));
    ui_workbench___draw_mono(c, ((sx + sw) - static_cast<int64_t>(21LL)), (body_y + static_cast<int64_t>(5LL)), ben::String("+"), static_cast<int64_t>(12LL), true, static_cast<int64_t>(160LL), static_cast<int64_t>(205LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((sx + sw) - static_cast<int64_t>(28LL)), (body_y + static_cast<int64_t>(3LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(18LL), ben::String("cmd:file.new"));
    auto ey = (body_y + static_cast<int64_t>(28LL));
    auto oe_arr = ben::String("▸");
    if (wb.explorer_open_sec) {
      oe_arr = ben::String("▾");
    }
    ui__ui_fill_rect(c, (sx + static_cast<int64_t>(2LL)), ey, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(3LL), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), static_cast<int64_t>(30LL), static_cast<int64_t>(220LL));
    ui_workbench___draw_ui(c, (sx + static_cast<int64_t>(8LL)), (ey + static_cast<int64_t>(3LL)), (ben::to_str(oe_arr) + ben::String(" Open Editors")), static_cast<int64_t>(11LL), true, static_cast<int64_t>(172LL), static_cast<int64_t>(180LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(2LL)), ey, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), ben::String("sec:open_editors"));
    ey += static_cast<int64_t>(22LL);
    if (wb.explorer_open_sec) {
      int64_t di = static_cast<int64_t>(0LL);
      while (((di < __ben_field_or_len(wb.docs)) && (ey < (body_y + static_cast<int64_t>(150LL))))) {
        auto doc_i = wb.docs[di];
        auto is_act = (di == wb.active_doc);
        auto dact = (ben::String("tab:select:") + ben::to_str(di));
        if (is_act) {
          ui__ui_fill_rect(c, (sx + static_cast<int64_t>(4LL)), ey, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(4LL), static_cast<int64_t>(24LL), static_cast<int64_t>(44LL), static_cast<int64_t>(74LL), static_cast<int64_t>(235LL));
        } else {
          if ((hov == dact)) {
            ui__ui_fill_rect(c, (sx + static_cast<int64_t>(4LL)), ey, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(4LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(14LL));
          }
        }
        ui_workbench___draw_mono(c, (sx + static_cast<int64_t>(10LL)), (ey + static_cast<int64_t>(3LL)), ben::String("×"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(140LL), static_cast<int64_t>(148LL), static_cast<int64_t>(164LL), static_cast<int64_t>(220LL));
        ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(8LL)), ey, static_cast<int64_t>(16LL), static_cast<int64_t>(20LL), (ben::String("tab:close:") + ben::to_str(di)));
        auto dttl = doc_i.title;
        if ((__ben_field_or_len(dttl) > static_cast<int64_t>(22LL))) {
          dttl = ben::ben_slice(dttl, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL));
        }
        ui_workbench___draw_mono(c, (sx + static_cast<int64_t>(24LL)), (ey + static_cast<int64_t>(3LL)), dttl, static_cast<int64_t>(11LL), is_act, static_cast<int64_t>(225LL), static_cast<int64_t>(230LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL));
        ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(24LL)), ey, (sw - static_cast<int64_t>(30LL)), static_cast<int64_t>(20LL), dact);
        ey += static_cast<int64_t>(20LL);
        di += static_cast<int64_t>(1LL);
      }
    }
    auto ws_name = fs__basename(wb.workspace_dir);
    auto wf_arr = ben::String("▸");
    if (wb.explorer_files_sec) {
      wf_arr = ben::String("▾");
    }
    ui__ui_fill_rect(c, (sx + static_cast<int64_t>(2LL)), ey, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(3LL), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), static_cast<int64_t>(30LL), static_cast<int64_t>(220LL));
    ui_workbench___draw_ui(c, (sx + static_cast<int64_t>(8LL)), (ey + static_cast<int64_t>(3LL)), (ben::to_str(wf_arr) + ben::String(" ") + ben::to_str(ws_name)), static_cast<int64_t>(11LL), true, static_cast<int64_t>(172LL), static_cast<int64_t>(180LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(2LL)), ey, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), ben::String("sec:files"));
    ey += static_cast<int64_t>(22LL);
    int64_t outline_reserve = static_cast<int64_t>(150LL);
    if ((!wb.explorer_outline_sec)) {
      outline_reserve = static_cast<int64_t>(54LL);
    }
    auto tree_max_y = ((body_y + body_h) - outline_reserve);
    if (wb.explorer_files_sec) {
      int64_t ei = static_cast<int64_t>(0LL);
      while (((ei < __ben_field_or_len(wb.explorer_entries)) && ((ey + static_cast<int64_t>(19LL)) <= tree_max_y))) {
        auto ent = wb.explorer_entries[ei];
        auto eact = (ben::String("exp:entry:") + ben::to_str(ei));
        auto indent = (static_cast<int64_t>(10LL) + (ent.depth * static_cast<int64_t>(12LL)));
        auto is_cur_f = false;
        if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
          is_cur_f = (wb.docs[wb.active_doc].path == ent.path);
        }
        if (is_cur_f) {
          ui__ui_fill_rect(c, (sx + static_cast<int64_t>(4LL)), ey, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(4LL), static_cast<int64_t>(28LL), static_cast<int64_t>(36LL), static_cast<int64_t>(52LL), static_cast<int64_t>(240LL));
        } else {
          if ((hov == eact)) {
            ui__ui_fill_rect(c, (sx + static_cast<int64_t>(4LL)), ey, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(4LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(14LL));
          }
        }
        if (ent.is_dir) {
          auto da = ben::String("▸");
          if (ent.expanded) {
            da = ben::String("▾");
          }
          ui_workbench___draw_mono(c, (sx + indent), (ey + static_cast<int64_t>(2LL)), (ben::to_str(da) + ben::String(" ") + ben::to_str(ent.name)), static_cast<int64_t>(11LL), true, static_cast<int64_t>(135LL), static_cast<int64_t>(178LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
        } else {
          int64_t fg_r = static_cast<int64_t>(202LL);
          int64_t fg_g = static_cast<int64_t>(148LL);
          int64_t fg_b = static_cast<int64_t>(216LL);
          if ((!ben::str_ends_with(ent.name, ben::String(".ben")))) {
            fg_r = static_cast<int64_t>(165LL);
            fg_g = static_cast<int64_t>(195LL);
            fg_b = static_cast<int64_t>(225LL);
          }
          ui_workbench___draw_mono(c, (sx + indent), (ey + static_cast<int64_t>(2LL)), (ben::String("  ") + ben::to_str(ent.name)), static_cast<int64_t>(11LL), false, fg_r, fg_g, fg_b, static_cast<int64_t>(255LL));
        }
        ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(4LL)), ey, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(18LL), eact);
        ey += static_cast<int64_t>(19LL);
        ei += static_cast<int64_t>(1LL);
      }
    }
    auto oy = (tree_max_y + static_cast<int64_t>(2LL));
    auto ol_arr = ben::String("▸");
    if (wb.explorer_outline_sec) {
      ol_arr = ben::String("▾");
    }
    ui__ui_fill_rect(c, (sx + static_cast<int64_t>(2LL)), oy, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(3LL), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), static_cast<int64_t>(30LL), static_cast<int64_t>(220LL));
    ui_workbench___draw_ui(c, (sx + static_cast<int64_t>(8LL)), (oy + static_cast<int64_t>(3LL)), (ben::to_str(ol_arr) + ben::String(" Outline (") + ben::to_str(__ben_field_or_len(wb.outline)) + ben::String(")")), static_cast<int64_t>(11LL), true, static_cast<int64_t>(172LL), static_cast<int64_t>(180LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(2LL)), oy, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), ben::String("sec:outline"));
    oy += static_cast<int64_t>(22LL);
    if (wb.explorer_outline_sec) {
      int64_t oi = static_cast<int64_t>(0LL);
      while (((oi < __ben_field_or_len(wb.outline)) && ((oy + static_cast<int64_t>(18LL)) <= ((body_y + body_h) - static_cast<int64_t>(28LL))))) {
        auto sym = wb.outline[oi];
        auto oact = (ben::String("outline:goto:") + ben::to_str(sym.line));
        if ((hov == oact)) {
          ui__ui_fill_rect(c, (sx + static_cast<int64_t>(4LL)), oy, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(4LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(16LL));
        }
        int64_t sr = static_cast<int64_t>(79LL);
        int64_t sg = static_cast<int64_t>(193LL);
        int64_t sb = static_cast<int64_t>(255LL);
        if ((sym.kind == ben::String("s"))) {
          sr = static_cast<int64_t>(78LL);
          sg = static_cast<int64_t>(201LL);
          sb = static_cast<int64_t>(176LL);
        }
        ui_workbench___draw_mono(c, (sx + static_cast<int64_t>(10LL)), (oy + static_cast<int64_t>(2LL)), sym.kind, static_cast<int64_t>(11LL), true, sr, sg, sb, static_cast<int64_t>(255LL));
        auto ln_s = ben::to_str(sym.line);
        auto ln_w = ui__ui_measure_text_mono(ln_s, static_cast<int64_t>(11LL));
        auto sname = ui__ui_elide_text(sym.name, static_cast<int64_t>(11LL), false, ((sw - static_cast<int64_t>(44LL)) - ln_w), true);
        ui_workbench___draw_mono(c, (sx + static_cast<int64_t>(24LL)), (oy + static_cast<int64_t>(2LL)), sname, static_cast<int64_t>(11LL), false, static_cast<int64_t>(216LL), static_cast<int64_t>(222LL), static_cast<int64_t>(232LL), static_cast<int64_t>(255LL));
        ui_workbench___draw_mono(c, (((sx + sw) - static_cast<int64_t>(12LL)) - ln_w), (oy + static_cast<int64_t>(2LL)), ln_s, static_cast<int64_t>(11LL), false, static_cast<int64_t>(126LL), static_cast<int64_t>(134LL), static_cast<int64_t>(148LL), static_cast<int64_t>(255LL));
        ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(4LL)), oy, (sw - static_cast<int64_t>(8LL)), static_cast<int64_t>(18LL), oact);
        oy += static_cast<int64_t>(18LL);
        oi += static_cast<int64_t>(1LL);
      }
    }
    auto ty = ((body_y + body_h) - static_cast<int64_t>(24LL));
    auto tl_arr = ben::String("▸");
    if (wb.explorer_timeline_sec) {
      tl_arr = ben::String("▾");
    }
    ui__ui_fill_rect(c, (sx + static_cast<int64_t>(2LL)), ty, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), static_cast<int64_t>(3LL), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), static_cast<int64_t>(30LL), static_cast<int64_t>(220LL));
    ui_workbench___draw_ui(c, (sx + static_cast<int64_t>(8LL)), (ty + static_cast<int64_t>(3LL)), (ben::to_str(tl_arr) + ben::String(" Timeline (") + ben::to_str(__ben_field_or_len(wb.timeline)) + ben::String(")")), static_cast<int64_t>(11LL), true, static_cast<int64_t>(172LL), static_cast<int64_t>(180LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (sx + static_cast<int64_t>(2LL)), ty, (sw - static_cast<int64_t>(4LL)), static_cast<int64_t>(20LL), ben::String("sec:timeline"));
    ui__ui_clip_clear(c);
  }
  BEN_TRACE_LINE(411);
  if (((center_w >= static_cast<int64_t>(200LL)) && (editor_h >= static_cast<int64_t>(120LL)))) {
    ui__ui_fill_rect(c, center_x, body_y, center_w, editor_h, static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(5LL), static_cast<int64_t>(8LL), static_cast<int64_t>(255LL));
    ui__ui_stroke_rect(c, center_x, body_y, center_w, editor_h, static_cast<int64_t>(4LL), sc.active_border_fg.r, sc.active_border_fg.g, sc.active_border_fg.b, static_cast<int64_t>(225LL));
    ui__ui_stroke_rect(c, (center_x + static_cast<int64_t>(2LL)), (body_y + static_cast<int64_t>(2LL)), (center_w - static_cast<int64_t>(4LL)), (editor_h - static_cast<int64_t>(4LL)), static_cast<int64_t>(3LL), sc.border_fg.r, sc.border_fg.g, sc.border_fg.b, static_cast<int64_t>(140LL));
    ui__ui_clip_set(c, (center_x + static_cast<int64_t>(3LL)), (body_y + static_cast<int64_t>(3LL)), (center_w - static_cast<int64_t>(6LL)), (editor_h - static_cast<int64_t>(6LL)));
    auto tab_y = (body_y + static_cast<int64_t>(4LL));
    ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(3LL)), tab_y, (center_w - static_cast<int64_t>(6LL)), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(12LL), static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(255LL));
    auto tx = (center_x + static_cast<int64_t>(8LL));
    int64_t ti = static_cast<int64_t>(0LL);
    while (((ti < __ben_field_or_len(wb.docs)) && (tx < ((center_x + center_w) - static_cast<int64_t>(70LL))))) {
      auto td = wb.docs[ti];
      auto is_act = (ti == wb.active_doc);
      auto ttl = td.title;
      if (td.dirty) {
        ttl = (ben::to_str(ttl) + ben::String("*"));
      }
      auto ttl_px = ui__ui_measure_text_mono(ttl, static_cast<int64_t>(11LL));
      auto tw = (ttl_px + static_cast<int64_t>(28LL));
      auto tact = (ben::String("tab:select:") + ben::to_str(ti));
      if (is_act) {
        ui_workbench___draw_pill(c, tx, (tab_y + static_cast<int64_t>(1LL)), tw, static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(24LL), static_cast<int64_t>(34LL), static_cast<int64_t>(52LL), static_cast<int64_t>(245LL), static_cast<int64_t>(72LL), static_cast<int64_t>(132LL), static_cast<int64_t>(215LL), static_cast<int64_t>(190LL), (hov == tact));
        ui__ui_fill_rect(c, (tx + static_cast<int64_t>(6LL)), (tab_y + static_cast<int64_t>(1LL)), (tw - static_cast<int64_t>(12LL)), static_cast<int64_t>(2LL), static_cast<int64_t>(1LL), static_cast<int64_t>(56LL), static_cast<int64_t>(152LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
      } else {
        ui_workbench___draw_pill(c, tx, (tab_y + static_cast<int64_t>(1LL)), tw, static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(20LL), static_cast<int64_t>(22LL), static_cast<int64_t>(30LL), static_cast<int64_t>(160LL), static_cast<int64_t>(56LL), static_cast<int64_t>(62LL), static_cast<int64_t>(76LL), static_cast<int64_t>(110LL), (hov == tact));
      }
      ui_workbench___draw_mono(c, (tx + static_cast<int64_t>(8LL)), (tab_y + static_cast<int64_t>(5LL)), ttl, static_cast<int64_t>(11LL), is_act, static_cast<int64_t>(232LL), static_cast<int64_t>(236LL), static_cast<int64_t>(244LL), static_cast<int64_t>(255LL));
      ui_workbench___add_hit(hits, tx, (tab_y + static_cast<int64_t>(1LL)), (tw - static_cast<int64_t>(16LL)), static_cast<int64_t>(21LL), tact);
      ui_workbench___draw_mono(c, ((tx + tw) - static_cast<int64_t>(14LL)), (tab_y + static_cast<int64_t>(4LL)), ben::String("×"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(156LL), static_cast<int64_t>(164LL), static_cast<int64_t>(180LL), static_cast<int64_t>(230LL));
      ui_workbench___add_hit(hits, ((tx + tw) - static_cast<int64_t>(16LL)), (tab_y + static_cast<int64_t>(1LL)), static_cast<int64_t>(16LL), static_cast<int64_t>(21LL), (ben::String("tab:close:") + ben::to_str(ti)));
      tx += (tw + static_cast<int64_t>(4LL));
      ti += static_cast<int64_t>(1LL);
    }
    auto zx = ((center_x + center_w) - static_cast<int64_t>(36LL));
    ui_workbench___draw_pill(c, zx, (tab_y + static_cast<int64_t>(1LL)), static_cast<int64_t>(28LL), static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(38LL), static_cast<int64_t>(42LL), static_cast<int64_t>(52LL), static_cast<int64_t>(180LL), static_cast<int64_t>(96LL), static_cast<int64_t>(112LL), static_cast<int64_t>(140LL), static_cast<int64_t>(130LL), (hov == ben::String("cmd:window.zoom")));
    ui_workbench___draw_mono(c, (zx + static_cast<int64_t>(5LL)), (tab_y + static_cast<int64_t>(4LL)), ben::String("[↕]"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(200LL), static_cast<int64_t>(210LL), static_cast<int64_t>(228LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, zx, (tab_y + static_cast<int64_t>(1LL)), static_cast<int64_t>(28LL), static_cast<int64_t>(21LL), ben::String("cmd:window.zoom"));
    if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
      auto doc = wb.docs[wb.active_doc];
      auto bc_y = (tab_y + static_cast<int64_t>(25LL));
      ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(3LL)), bc_y, (center_w - static_cast<int64_t>(6LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(8LL), static_cast<int64_t>(10LL), static_cast<int64_t>(14LL), static_cast<int64_t>(255LL));
      auto bc_txt = (ben::to_str(fs__basename(wb.workspace_dir)) + ben::String("  ›  ") + ben::to_str(doc.title));
      if ((__ben_field_or_len(wb.outline) > static_cast<int64_t>(0LL))) {
        bc_txt = (ben::to_str(bc_txt) + ben::String("  ›  ") + ben::to_str(ben::get_idx<0>(wb.outline).kind) + ben::String(" ") + ben::to_str(ben::get_idx<0>(wb.outline).name));
      }
      ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), (bc_y + static_cast<int64_t>(2LL)), bc_txt, static_cast<int64_t>(11LL), false, static_cast<int64_t>(138LL), static_cast<int64_t>(148LL), static_cast<int64_t>(166LL), static_cast<int64_t>(255LL));
      auto code_y = (bc_y + static_cast<int64_t>(20LL));
      auto code_h = (editor_h - static_cast<int64_t>(62LL));
      int64_t minimap_w = static_cast<int64_t>(64LL);
      int64_t sb_w = static_cast<int64_t>(12LL);
      auto code_right = ((((center_x + center_w) - minimap_w) - sb_w) - static_cast<int64_t>(6LL));
      int64_t gutter_w = static_cast<int64_t>(48LL);
      auto text_x = ((center_x + gutter_w) + static_cast<int64_t>(4LL));
      int64_t line_h = static_cast<int64_t>(17LL);
      int64_t char_w = static_cast<int64_t>(7LL);
      auto vis_lines = (code_h / line_h);
      auto guide_x = (text_x + (static_cast<int64_t>(80LL) * char_w));
      if ((guide_x < code_right)) {
        ui__ui_fill_rect(c, guide_x, code_y, static_cast<int64_t>(1LL), code_h, static_cast<int64_t>(0LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(20LL));
      }
      int64_t ly = static_cast<int64_t>(0LL);
      while ((ly < vis_lines)) {
        auto li = (wb.editor_scroll_y + ly);
        if ((li >= __ben_field_or_len(ben::RsValue::field_or_lines(doc)))) {
          break;
        }
        auto ry = (code_y + (ly * line_h));
        auto is_cur = (li == doc.cursor_line);
        if (is_cur) {
          ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(4LL)), ry, ((code_right - center_x) - static_cast<int64_t>(4LL)), line_h, static_cast<int64_t>(2LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(16LL));
        }
        if (text_doc__doc_has_breakpoint(doc, li)) {
          ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(8LL)), (ry + static_cast<int64_t>(4LL)), static_cast<int64_t>(7LL), static_cast<int64_t>(7LL), static_cast<int64_t>(3LL), static_cast<int64_t>(228LL), static_cast<int64_t>(72LL), static_cast<int64_t>(82LL), static_cast<int64_t>(255LL));
        }
        auto lnum = ben::to_str((li + static_cast<int64_t>(1LL)));
        int64_t nr = static_cast<int64_t>(96LL);
        int64_t ng = static_cast<int64_t>(104LL);
        int64_t nb = static_cast<int64_t>(120LL);
        if (is_cur) {
          nr = static_cast<int64_t>(228LL);
          ng = static_cast<int64_t>(232LL);
          nb = static_cast<int64_t>(242LL);
        }
        ui_workbench___draw_mono(c, (((center_x + gutter_w) - ui__ui_measure_text_mono(lnum, static_cast<int64_t>(12LL))) - static_cast<int64_t>(6LL)), (ry + static_cast<int64_t>(2LL)), lnum, static_cast<int64_t>(12LL), is_cur, nr, ng, nb, static_cast<int64_t>(255LL));
        ui_workbench___draw_token_line(c, text_x, (ry + static_cast<int64_t>(2LL)), code_right, ben::RsValue::field_or_lines(doc)[li], doc.language, static_cast<int64_t>(12LL));
        if (is_cur) {
          auto before_cur = ben::ben_slice(ben::RsValue::field_or_lines(doc)[li], static_cast<int64_t>(0LL), doc.cursor_col);
          auto caret_x = (text_x + ui__ui_measure_text_mono(before_cur, static_cast<int64_t>(12LL)));
          if ((caret_x < code_right)) {
            ui__ui_fill_rect(c, caret_x, (ry + static_cast<int64_t>(1LL)), static_cast<int64_t>(2LL), (line_h - static_cast<int64_t>(2LL)), static_cast<int64_t>(1LL), static_cast<int64_t>(88LL), static_cast<int64_t>(166LL), static_cast<int64_t>(255LL), static_cast<int64_t>(245LL));
          }
          if ((!wb.blame_line.empty())) {
            auto line_px = ui__ui_measure_text_mono(ben::RsValue::field_or_lines(doc)[li], static_cast<int64_t>(12LL));
            auto blame_x = ((text_x + line_px) + static_cast<int64_t>(20LL));
            if (((blame_x + static_cast<int64_t>(80LL)) < code_right)) {
              ui_workbench___draw_mono(c, blame_x, (ry + static_cast<int64_t>(2LL)), wb.blame_line, static_cast<int64_t>(11LL), false, static_cast<int64_t>(92LL), static_cast<int64_t>(100LL), static_cast<int64_t>(116LL), static_cast<int64_t>(220LL));
            }
          }
        }
        ui_workbench___add_hit(hits, (center_x + static_cast<int64_t>(4LL)), ry, ((code_right - center_x) - static_cast<int64_t>(4LL)), line_h, (ben::String("editor:line:") + ben::to_str(li)));
        ly += static_cast<int64_t>(1LL);
      }
      auto mm_x = (code_right + static_cast<int64_t>(2LL));
      ui__ui_fill_rect(c, mm_x, code_y, minimap_w, code_h, static_cast<int64_t>(0LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(16LL), static_cast<int64_t>(255LL));
      auto total_l = __ben_field_or_len(ben::RsValue::field_or_lines(doc));
      if ((total_l < static_cast<int64_t>(1LL))) {
        total_l = static_cast<int64_t>(1LL);
      }
      int64_t mmi = static_cast<int64_t>(0LL);
      auto max_mm = (code_h / static_cast<int64_t>(3LL));
      while (((mmi < max_mm) && (mmi < __ben_field_or_len(ben::RsValue::field_or_lines(doc))))) {
        auto ml = ben::RsValue::field_or_lines(doc)[mmi];
        auto mw = (__ben_field_or_len(ml) / static_cast<int64_t>(2LL));
        if ((mw > (minimap_w - static_cast<int64_t>(8LL)))) {
          mw = (minimap_w - static_cast<int64_t>(8LL));
        }
        if ((mw > static_cast<int64_t>(0LL))) {
          ui__ui_fill_rect(c, (mm_x + static_cast<int64_t>(4LL)), (code_y + (mmi * static_cast<int64_t>(3LL))), mw, static_cast<int64_t>(2LL), static_cast<int64_t>(0LL), static_cast<int64_t>(120LL), static_cast<int64_t>(146LL), static_cast<int64_t>(185LL), static_cast<int64_t>(170LL));
        }
        mmi += static_cast<int64_t>(1LL);
      }
      auto vp_y = (code_y + (wb.editor_scroll_y * static_cast<int64_t>(3LL)));
      auto vp_h = (vis_lines * static_cast<int64_t>(3LL));
      if (((vp_y + vp_h) > (code_y + code_h))) {
        vp_h = ((code_y + code_h) - vp_y);
      }
      if ((vp_h > static_cast<int64_t>(4LL))) {
        ui__ui_fill_rect(c, mm_x, vp_y, minimap_w, vp_h, static_cast<int64_t>(2LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL), static_cast<int64_t>(18LL));
      }
      auto sbx = (((center_x + center_w) - sb_w) - static_cast<int64_t>(4LL));
      ui__ui_fill_rect(c, sbx, code_y, sb_w, code_h, static_cast<int64_t>(3LL), static_cast<int64_t>(16LL), static_cast<int64_t>(18LL), static_cast<int64_t>(24LL), static_cast<int64_t>(255LL));
      ui_workbench___draw_mono(c, (sbx + static_cast<int64_t>(2LL)), code_y, ben::String("▲"), static_cast<int64_t>(9LL), false, static_cast<int64_t>(140LL), static_cast<int64_t>(148LL), static_cast<int64_t>(164LL), static_cast<int64_t>(255LL));
      ui_workbench___draw_mono(c, (sbx + static_cast<int64_t>(2LL)), ((code_y + code_h) - static_cast<int64_t>(12LL)), ben::String("▼"), static_cast<int64_t>(9LL), false, static_cast<int64_t>(140LL), static_cast<int64_t>(148LL), static_cast<int64_t>(164LL), static_cast<int64_t>(255LL));
      auto thumb_y = ((code_y + static_cast<int64_t>(14LL)) + ((wb.editor_scroll_y * (code_h - static_cast<int64_t>(36LL))) / total_l));
      ui__ui_fill_rect(c, (sbx + static_cast<int64_t>(2LL)), thumb_y, (sb_w - static_cast<int64_t>(4LL)), static_cast<int64_t>(24LL), static_cast<int64_t>(3LL), static_cast<int64_t>(92LL), static_cast<int64_t>(108LL), static_cast<int64_t>(134LL), static_cast<int64_t>(235LL));
      auto eb_y = ((body_y + editor_h) - static_cast<int64_t>(16LL));
      ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(4LL)), eb_y, (center_w - static_cast<int64_t>(8LL)), static_cast<int64_t>(12LL), static_cast<int64_t>(2LL), static_cast<int64_t>(14LL), static_cast<int64_t>(16LL), static_cast<int64_t>(22LL), static_cast<int64_t>(255LL));
      ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), eb_y, (ben::to_str((doc.cursor_line + static_cast<int64_t>(1LL))) + ben::String(":") + ben::to_str((doc.cursor_col + static_cast<int64_t>(1LL)))), static_cast<int64_t>(10LL), false, static_cast<int64_t>(156LL), static_cast<int64_t>(164LL), static_cast<int64_t>(180LL), static_cast<int64_t>(255LL));
      ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(70LL)), (eb_y + static_cast<int64_t>(3LL)), (center_w - static_cast<int64_t>(110LL)), static_cast<int64_t>(6LL), static_cast<int64_t>(3LL), static_cast<int64_t>(44LL), static_cast<int64_t>(50LL), static_cast<int64_t>(64LL), static_cast<int64_t>(220LL));
    }
    ui__ui_clip_clear(c);
  }
  BEN_TRACE_LINE(552);
  if (((panel_h > static_cast<int64_t>(0LL)) && (center_w >= static_cast<int64_t>(200LL)))) {
    auto py = ((body_y + editor_h) + static_cast<int64_t>(2LL));
    ui__ui_fill_rect(c, center_x, py, center_w, panel_h, static_cast<int64_t>(4LL), static_cast<int64_t>(6LL), static_cast<int64_t>(7LL), static_cast<int64_t>(10LL), static_cast<int64_t>(255LL));
    ui__ui_stroke_rect(c, center_x, py, center_w, panel_h, static_cast<int64_t>(4LL), sc.border_fg.r, sc.border_fg.g, sc.border_fg.b, static_cast<int64_t>(210LL));
    ui__ui_clip_set(c, (center_x + static_cast<int64_t>(2LL)), (py + static_cast<int64_t>(2LL)), (center_w - static_cast<int64_t>(4LL)), (panel_h - static_cast<int64_t>(4LL)));
    ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(1LL)), (py + static_cast<int64_t>(1LL)), (center_w - static_cast<int64_t>(2LL)), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(12LL), static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(255LL));
    auto ptabs = ben::make_arr_or_tup(ben::String("problems"), ben::String("output"), ben::String("debug"), ben::String("terminal"));
    auto plabels = ben::make_arr_or_tup(ben::String("Problems"), ben::String("Output"), ben::String("Debug Console"), ben::String("Terminal"));
    auto ptx = (center_x + static_cast<int64_t>(10LL));
    int64_t pti = static_cast<int64_t>(0LL);
    while ((pti < __ben_field_or_len(ptabs))) {
      auto tid = ptabs[pti];
      auto tlb = plabels[pti];
      auto pact = (ben::String("panel:tab:") + ben::to_str(tid));
      auto is_p_act = (wb.panel_tab == tid);
      auto pw_t = (ui__ui_measure_text(tlb, static_cast<int64_t>(11LL)) + static_cast<int64_t>(22LL));
      if (is_p_act) {
        ui_workbench___draw_pill(c, ptx, (py + static_cast<int64_t>(3LL)), pw_t, static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(24LL), static_cast<int64_t>(44LL), static_cast<int64_t>(74LL), static_cast<int64_t>(235LL), static_cast<int64_t>(66LL), static_cast<int64_t>(130LL), static_cast<int64_t>(220LL), static_cast<int64_t>(190LL), (hov == pact));
      } else {
        ui_workbench___draw_pill(c, ptx, (py + static_cast<int64_t>(3LL)), pw_t, static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(22LL), static_cast<int64_t>(26LL), static_cast<int64_t>(34LL), static_cast<int64_t>(150LL), static_cast<int64_t>(56LL), static_cast<int64_t>(62LL), static_cast<int64_t>(76LL), static_cast<int64_t>(90LL), (hov == pact));
      }
      ui_workbench___draw_ui(c, (ptx + static_cast<int64_t>(11LL)), (py + static_cast<int64_t>(7LL)), tlb, static_cast<int64_t>(11LL), is_p_act, static_cast<int64_t>(226LL), static_cast<int64_t>(232LL), static_cast<int64_t>(242LL), static_cast<int64_t>(255LL));
      ui_workbench___add_hit(hits, ptx, (py + static_cast<int64_t>(3LL)), pw_t, static_cast<int64_t>(21LL), pact);
      ptx += (pw_t + static_cast<int64_t>(6LL));
      pti += static_cast<int64_t>(1LL);
    }
    ui_workbench___draw_pill(c, ((center_x + center_w) - static_cast<int64_t>(92LL)), (py + static_cast<int64_t>(3LL)), static_cast<int64_t>(54LL), static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(38LL), static_cast<int64_t>(46LL), static_cast<int64_t>(62LL), static_cast<int64_t>(185LL), static_cast<int64_t>(88LL), static_cast<int64_t>(112LL), static_cast<int64_t>(148LL), static_cast<int64_t>(120LL), (hov == ben::String("cmd:run.check")));
    ui_workbench___draw_ui(c, ((center_x + center_w) - static_cast<int64_t>(83LL)), (py + static_cast<int64_t>(7LL)), ben::String("Check"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(175LL), static_cast<int64_t>(215LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((center_x + center_w) - static_cast<int64_t>(92LL)), (py + static_cast<int64_t>(3LL)), static_cast<int64_t>(54LL), static_cast<int64_t>(21LL), ben::String("cmd:run.check"));
    ui_workbench___draw_pill(c, ((center_x + center_w) - static_cast<int64_t>(32LL)), (py + static_cast<int64_t>(3LL)), static_cast<int64_t>(24LL), static_cast<int64_t>(21LL), static_cast<int64_t>(6LL), static_cast<int64_t>(44LL), static_cast<int64_t>(46LL), static_cast<int64_t>(54LL), static_cast<int64_t>(185LL), static_cast<int64_t>(90LL), static_cast<int64_t>(96LL), static_cast<int64_t>(112LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:view.panel")));
    ui_workbench___draw_ui(c, ((center_x + center_w) - static_cast<int64_t>(23LL)), (py + static_cast<int64_t>(6LL)), ben::String("×"), static_cast<int64_t>(12LL), false, static_cast<int64_t>(200LL), static_cast<int64_t>(206LL), static_cast<int64_t>(218LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((center_x + center_w) - static_cast<int64_t>(32LL)), (py + static_cast<int64_t>(3LL)), static_cast<int64_t>(24LL), static_cast<int64_t>(21LL), ben::String("cmd:view.panel"));
    auto body_py = (py + static_cast<int64_t>(30LL));
    if ((wb.panel_tab == ben::String("problems"))) {
      auto diag_txt = (ben::String("■ ") + ben::to_str(__ben_field_or_len(wb.lsp.diagnostics)) + ben::String("  ▲ 0  i 0"));
      auto diag_w = ui__ui_measure_text_mono(diag_txt, static_cast<int64_t>(11LL));
      ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(10LL)), body_py, ((center_w - diag_w) - static_cast<int64_t>(36LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(5LL), static_cast<int64_t>(18LL), static_cast<int64_t>(20LL), static_cast<int64_t>(28LL), static_cast<int64_t>(240LL));
      ui__ui_stroke_rect(c, (center_x + static_cast<int64_t>(10LL)), body_py, ((center_w - diag_w) - static_cast<int64_t>(36LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(5LL), static_cast<int64_t>(54LL), static_cast<int64_t>(60LL), static_cast<int64_t>(76LL), static_cast<int64_t>(160LL));
      ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(18LL)), (body_py + static_cast<int64_t>(4LL)), ben::String("Filter (text, !exclude)"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(116LL), static_cast<int64_t>(124LL), static_cast<int64_t>(140LL), static_cast<int64_t>(255LL));
      ui_workbench___draw_mono(c, (((center_x + center_w) - diag_w) - static_cast<int64_t>(14LL)), (body_py + static_cast<int64_t>(4LL)), diag_txt, static_cast<int64_t>(11LL), false, static_cast<int64_t>(186LL), static_cast<int64_t>(194LL), static_cast<int64_t>(210LL), static_cast<int64_t>(255LL));
      if ((__ben_field_or_len(wb.lsp.diagnostics) == static_cast<int64_t>(0LL))) {
        ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), (body_py + static_cast<int64_t>(30LL)), ben::String("No problems have been detected."), static_cast<int64_t>(12LL), false, static_cast<int64_t>(176LL), static_cast<int64_t>(184LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
      } else {
        int64_t dli = static_cast<int64_t>(0LL);
        while (((dli < __ben_field_or_len(wb.lsp.diagnostics)) && (dli < static_cast<int64_t>(6LL)))) {
          auto diag = wb.lsp.diagnostics[dli];
          ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), ((body_py + static_cast<int64_t>(28LL)) + (dli * static_cast<int64_t>(17LL))), (ben::String("■ ") + ben::to_str(diag.file) + ben::String(":") + ben::to_str(diag.line) + ben::String(": ") + ben::to_str(__ben_field_or_msg(diag))), static_cast<int64_t>(11LL), false, static_cast<int64_t>(244LL), static_cast<int64_t>(114LL), static_cast<int64_t>(114LL), static_cast<int64_t>(255LL));
          dli += static_cast<int64_t>(1LL);
        }
      }
    } else {
      if ((wb.panel_tab == ben::String("terminal"))) {
        int64_t t_start = static_cast<int64_t>(0LL);
        if ((__ben_field_or_len(ben::RsValue::field_or_lines(wb.term)) > static_cast<int64_t>(6LL))) {
          t_start = (__ben_field_or_len(ben::RsValue::field_or_lines(wb.term)) - static_cast<int64_t>(6LL));
        }
        int64_t tli = static_cast<int64_t>(0LL);
        while (((t_start + tli) < __ben_field_or_len(ben::RsValue::field_or_lines(wb.term)))) {
          ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(10LL)), (body_py + (tli * static_cast<int64_t>(17LL))), ben::RsValue::field_or_lines(wb.term)[(t_start + tli)], static_cast<int64_t>(11LL), false, static_cast<int64_t>(198LL), static_cast<int64_t>(214LL), static_cast<int64_t>(232LL), static_cast<int64_t>(255LL));
          tli += static_cast<int64_t>(1LL);
        }
        auto in_y = ((py + panel_h) - static_cast<int64_t>(28LL));
        ui__ui_fill_rect(c, (center_x + static_cast<int64_t>(10LL)), in_y, (center_w - static_cast<int64_t>(20LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), static_cast<int64_t>(16LL), static_cast<int64_t>(20LL), static_cast<int64_t>(28LL), static_cast<int64_t>(245LL));
        int64_t t_bd_a = static_cast<int64_t>(120LL);
        if ((wb.focus_target == ben::String("terminal"))) {
          t_bd_a = static_cast<int64_t>(230LL);
        }
        ui__ui_stroke_rect(c, (center_x + static_cast<int64_t>(10LL)), in_y, (center_w - static_cast<int64_t>(20LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), static_cast<int64_t>(64LL), static_cast<int64_t>(136LL), static_cast<int64_t>(225LL), t_bd_a);
        ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(18LL)), (in_y + static_cast<int64_t>(4LL)), (ben::String("$ ") + ben::to_str(wb.term.input_buf)), static_cast<int64_t>(11LL), false, static_cast<int64_t>(232LL), static_cast<int64_t>(238LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
        ui_workbench___add_hit(hits, (center_x + static_cast<int64_t>(10LL)), in_y, (center_w - static_cast<int64_t>(20LL)), static_cast<int64_t>(22LL), ben::String("focus:terminal"));
      } else {
        if ((wb.panel_tab == ben::String("debug"))) {
          ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), body_py, (ben::String("DAP Adapter: ") + ben::to_str(wb.dap.adapter) + ben::String(" (active=") + ben::to_str(wb.dap.active) + ben::String(")")), static_cast<int64_t>(11LL), false, static_cast<int64_t>(130LL), static_cast<int64_t>(205LL), static_cast<int64_t>(245LL), static_cast<int64_t>(255LL));
          ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), (body_py + static_cast<int64_t>(20LL)), (ben::String("Stack: ") + ben::to_str(ben::get_idx<0>(wb.dap.stack_frames))), static_cast<int64_t>(11LL), false, static_cast<int64_t>(210LL), static_cast<int64_t>(218LL), static_cast<int64_t>(232LL), static_cast<int64_t>(255LL));
          ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(12LL)), (body_py + static_cast<int64_t>(38LL)), (ben::String("Locals: ") + ben::to_str(ben::str_join(wb.dap.variables, ben::String(", ")))), static_cast<int64_t>(11LL), false, static_cast<int64_t>(176LL), static_cast<int64_t>(184LL), static_cast<int64_t>(198LL), static_cast<int64_t>(255LL));
          ui_workbench___draw_pill(c, (center_x + static_cast<int64_t>(12LL)), (body_py + static_cast<int64_t>(64LL)), static_cast<int64_t>(96LL), static_cast<int64_t>(24LL), static_cast<int64_t>(7LL), static_cast<int64_t>(18LL), static_cast<int64_t>(110LL), static_cast<int64_t>(210LL), static_cast<int64_t>(210LL), static_cast<int64_t>(100LL), static_cast<int64_t>(180LL), static_cast<int64_t>(255LL), static_cast<int64_t>(180LL), (hov == ben::String("cmd:run.debug")));
          ui_workbench___draw_ui(c, (center_x + static_cast<int64_t>(24LL)), (body_py + static_cast<int64_t>(69LL)), ben::String("Start Debug"), static_cast<int64_t>(11LL), true, static_cast<int64_t>(242LL), static_cast<int64_t>(246LL), static_cast<int64_t>(252LL), static_cast<int64_t>(255LL));
          ui_workbench___add_hit(hits, (center_x + static_cast<int64_t>(12LL)), (body_py + static_cast<int64_t>(64LL)), static_cast<int64_t>(96LL), static_cast<int64_t>(24LL), ben::String("cmd:run.debug"));
        } else {
          int64_t o_start = static_cast<int64_t>(0LL);
          if ((__ben_field_or_len(wb.output_lines) > static_cast<int64_t>(7LL))) {
            o_start = (__ben_field_or_len(wb.output_lines) - static_cast<int64_t>(7LL));
          }
          int64_t oli = static_cast<int64_t>(0LL);
          while (((o_start + oli) < __ben_field_or_len(wb.output_lines))) {
            ui_workbench___draw_mono(c, (center_x + static_cast<int64_t>(10LL)), (body_py + (oli * static_cast<int64_t>(17LL))), wb.output_lines[(o_start + oli)], static_cast<int64_t>(11LL), false, static_cast<int64_t>(198LL), static_cast<int64_t>(206LL), static_cast<int64_t>(220LL), static_cast<int64_t>(255LL));
            oli += static_cast<int64_t>(1LL);
          }
        }
      }
    }
    ui__ui_clip_clear(c);
  }
  BEN_TRACE_LINE(639);
  if ((right_w > static_cast<int64_t>(0LL))) {
    auto ax = (win_w - right_w);
    auto aw = (right_w - static_cast<int64_t>(2LL));
    ui__ui_fill_rect(c, ax, body_y, aw, body_h, static_cast<int64_t>(4LL), static_cast<int64_t>(6LL), static_cast<int64_t>(7LL), static_cast<int64_t>(10LL), static_cast<int64_t>(255LL));
    ui__ui_stroke_rect(c, ax, body_y, aw, body_h, static_cast<int64_t>(4LL), sc.border_fg.r, sc.border_fg.g, sc.border_fg.b, static_cast<int64_t>(210LL));
    ui__ui_clip_set(c, (ax + static_cast<int64_t>(2LL)), (body_y + static_cast<int64_t>(2LL)), (aw - static_cast<int64_t>(4LL)), (body_h - static_cast<int64_t>(4LL)));
    ui__ui_fill_rect(c, (ax + static_cast<int64_t>(1LL)), (body_y + static_cast<int64_t>(1LL)), (aw - static_cast<int64_t>(2LL)), static_cast<int64_t>(30LL), static_cast<int64_t>(0LL), static_cast<int64_t>(12LL), static_cast<int64_t>(14LL), static_cast<int64_t>(20LL), static_cast<int64_t>(255LL));
    auto nc_lbl = ben::String("+ New Chat ▾");
    auto nc_w = (ui__ui_measure_text(nc_lbl, static_cast<int64_t>(11LL)) + static_cast<int64_t>(22LL));
    ui_workbench___draw_pill(c, (ax + static_cast<int64_t>(10LL)), (body_y + static_cast<int64_t>(4LL)), nc_w, static_cast<int64_t>(23LL), static_cast<int64_t>(8LL), static_cast<int64_t>(24LL), static_cast<int64_t>(120LL), static_cast<int64_t>(224LL), static_cast<int64_t>(235LL), static_cast<int64_t>(90LL), static_cast<int64_t>(175LL), static_cast<int64_t>(255LL), static_cast<int64_t>(180LL), (hov == ben::String("cmd:ai.new_chat")));
    ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(21LL)), (body_y + static_cast<int64_t>(9LL)), nc_lbl, static_cast<int64_t>(11LL), true, static_cast<int64_t>(248LL), static_cast<int64_t>(250LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (ax + static_cast<int64_t>(10LL)), (body_y + static_cast<int64_t>(4LL)), nc_w, static_cast<int64_t>(23LL), ben::String("cmd:ai.new_chat"));
    ui_workbench___draw_pill(c, ((ax + aw) - static_cast<int64_t>(76LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), static_cast<int64_t>(38LL), static_cast<int64_t>(42LL), static_cast<int64_t>(52LL), static_cast<int64_t>(175LL), static_cast<int64_t>(80LL), static_cast<int64_t>(90LL), static_cast<int64_t>(108LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:ai.demo")));
    ui_workbench___draw_mono(c, ((ax + aw) - static_cast<int64_t>(69LL)), (body_y + static_cast<int64_t>(8LL)), ben::String("▶"), static_cast<int64_t>(10LL), false, static_cast<int64_t>(160LL), static_cast<int64_t>(215LL), static_cast<int64_t>(170LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((ax + aw) - static_cast<int64_t>(76LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), ben::String("cmd:ai.demo"));
    ui_workbench___draw_pill(c, ((ax + aw) - static_cast<int64_t>(50LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), static_cast<int64_t>(38LL), static_cast<int64_t>(42LL), static_cast<int64_t>(52LL), static_cast<int64_t>(175LL), static_cast<int64_t>(80LL), static_cast<int64_t>(90LL), static_cast<int64_t>(108LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:ai.attach_file")));
    ui_workbench___draw_mono(c, ((ax + aw) - static_cast<int64_t>(43LL)), (body_y + static_cast<int64_t>(8LL)), ben::String("@"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(175LL), static_cast<int64_t>(205LL), static_cast<int64_t>(245LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((ax + aw) - static_cast<int64_t>(50LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(22LL), static_cast<int64_t>(22LL), ben::String("cmd:ai.attach_file"));
    ui_workbench___draw_pill(c, ((ax + aw) - static_cast<int64_t>(24LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), static_cast<int64_t>(6LL), static_cast<int64_t>(38LL), static_cast<int64_t>(42LL), static_cast<int64_t>(52LL), static_cast<int64_t>(175LL), static_cast<int64_t>(80LL), static_cast<int64_t>(90LL), static_cast<int64_t>(108LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:view.ai")));
    ui_workbench___draw_mono(c, ((ax + aw) - static_cast<int64_t>(19LL)), (body_y + static_cast<int64_t>(7LL)), ben::String("×"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(195LL), static_cast<int64_t>(202LL), static_cast<int64_t>(216LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((ax + aw) - static_cast<int64_t>(24LL)), (body_y + static_cast<int64_t>(4LL)), static_cast<int64_t>(18LL), static_cast<int64_t>(22LL), ben::String("cmd:view.ai"));
    ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(12LL)), (body_y + static_cast<int64_t>(38LL)), ben::String("AI Chat"), static_cast<int64_t>(13LL), true, static_cast<int64_t>(230LL), static_cast<int64_t>(234LL), static_cast<int64_t>(242LL), static_cast<int64_t>(255LL));
    auto cy = (body_y + static_cast<int64_t>(62LL));
    int64_t comp_h = static_cast<int64_t>(96LL);
    auto max_cy = (((body_y + body_h) - comp_h) - static_cast<int64_t>(10LL));
    { auto __ben_iter = wb.ai.messages;
    for (const auto& msg : __ben_iter) {
      if (((cy + static_cast<int64_t>(36LL)) > max_cy)) {
        break;
      }
      auto lines = ui__ui_wrap_lines(msg.text, static_cast<int64_t>(11LL), false, (aw - static_cast<int64_t>(34LL)));
      auto bh = (static_cast<int64_t>(16LL) + (__ben_field_or_len(lines) * static_cast<int64_t>(16LL)));
      if ((msg.role == ben::String("user"))) {
        ui__ui_fill_rect(c, (ax + static_cast<int64_t>(10LL)), cy, (aw - static_cast<int64_t>(20LL)), bh, static_cast<int64_t>(10LL), static_cast<int64_t>(26LL), static_cast<int64_t>(52LL), static_cast<int64_t>(88LL), static_cast<int64_t>(220LL));
        ui__ui_stroke_rect(c, (ax + static_cast<int64_t>(10LL)), cy, (aw - static_cast<int64_t>(20LL)), bh, static_cast<int64_t>(10LL), static_cast<int64_t>(68LL), static_cast<int64_t>(128LL), static_cast<int64_t>(210LL), static_cast<int64_t>(140LL));
      } else {
        ui__ui_fill_rect(c, (ax + static_cast<int64_t>(10LL)), cy, (aw - static_cast<int64_t>(20LL)), bh, static_cast<int64_t>(10LL), static_cast<int64_t>(20LL), static_cast<int64_t>(24LL), static_cast<int64_t>(32LL), static_cast<int64_t>(220LL));
        ui__ui_stroke_rect(c, (ax + static_cast<int64_t>(10LL)), cy, (aw - static_cast<int64_t>(20LL)), bh, static_cast<int64_t>(10LL), static_cast<int64_t>(56LL), static_cast<int64_t>(64LL), static_cast<int64_t>(80LL), static_cast<int64_t>(140LL));
      }
      auto mly = (cy + static_cast<int64_t>(8LL));
      { auto __ben_iter = lines;
      for (const auto& wl : __ben_iter) {
        if (((mly + static_cast<int64_t>(14LL)) > max_cy)) {
          break;
        }
        ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(18LL)), mly, wl, static_cast<int64_t>(11LL), false, static_cast<int64_t>(222LL), static_cast<int64_t>(228LL), static_cast<int64_t>(238LL), static_cast<int64_t>(255LL));
        mly += static_cast<int64_t>(16LL);
      } }
      cy += (bh + static_cast<int64_t>(8LL));
    } }
    auto comp_y = (((body_y + body_h) - comp_h) - static_cast<int64_t>(6LL));
    ui__ui_fill_rect(c, (ax + static_cast<int64_t>(8LL)), comp_y, (aw - static_cast<int64_t>(16LL)), comp_h, static_cast<int64_t>(10LL), static_cast<int64_t>(16LL), static_cast<int64_t>(18LL), static_cast<int64_t>(24LL), static_cast<int64_t>(245LL));
    int64_t comp_bd_a = static_cast<int64_t>(150LL);
    if ((wb.focus_target == ben::String("ai_input"))) {
      comp_bd_a = static_cast<int64_t>(240LL);
    }
    ui__ui_stroke_rect(c, (ax + static_cast<int64_t>(8LL)), comp_y, (aw - static_cast<int64_t>(16LL)), comp_h, static_cast<int64_t>(10LL), static_cast<int64_t>(66LL), static_cast<int64_t>(132LL), static_cast<int64_t>(225LL), comp_bd_a);
    auto mod_lbl = ben::String("hearth: Qwen3");
    if (ben::contains_any(wb.ai.model, ben::String("llama"))) {
      mod_lbl = ben::String("ollama: llama3.2");
    } else {
      if (ben::contains_any(wb.ai.model, ben::String("claude"))) {
        mod_lbl = ben::String("claude-cli");
      } else {
        if (ben::contains_any(wb.ai.model, ben::String("gemini"))) {
          mod_lbl = ben::String("gemini-cli");
        }
      }
    }
    auto mod_txt = (ben::String("◆ ") + ben::to_str(mod_lbl) + ben::String(" ▾"));
    auto mod_w = (ui__ui_measure_text(mod_txt, static_cast<int64_t>(10LL)) + static_cast<int64_t>(16LL));
    ui_workbench___draw_pill(c, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(8LL)), mod_w, static_cast<int64_t>(22LL), static_cast<int64_t>(7LL), static_cast<int64_t>(32LL), static_cast<int64_t>(36LL), static_cast<int64_t>(46LL), static_cast<int64_t>(220LL), static_cast<int64_t>(76LL), static_cast<int64_t>(86LL), static_cast<int64_t>(106LL), static_cast<int64_t>(130LL), (hov == ben::String("ai:cycle_model")));
    ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(22LL)), (comp_y + static_cast<int64_t>(13LL)), mod_txt, static_cast<int64_t>(10LL), false, static_cast<int64_t>(200LL), static_cast<int64_t>(212LL), static_cast<int64_t>(232LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(8LL)), mod_w, static_cast<int64_t>(22LL), ben::String("ai:cycle_model"));
    auto thk_txt = (ben::String("Think: ") + ben::to_str(wb.ai.thinking) + ben::String(" ▾"));
    auto thk_w = (ui__ui_measure_text(thk_txt, static_cast<int64_t>(10LL)) + static_cast<int64_t>(16LL));
    ui_workbench___draw_pill(c, (((ax + static_cast<int64_t>(14LL)) + mod_w) + static_cast<int64_t>(6LL)), (comp_y + static_cast<int64_t>(8LL)), thk_w, static_cast<int64_t>(22LL), static_cast<int64_t>(7LL), static_cast<int64_t>(32LL), static_cast<int64_t>(36LL), static_cast<int64_t>(46LL), static_cast<int64_t>(220LL), static_cast<int64_t>(76LL), static_cast<int64_t>(86LL), static_cast<int64_t>(106LL), static_cast<int64_t>(130LL), (hov == ben::String("ai:cycle_think")));
    ui_workbench___draw_ui(c, (((ax + static_cast<int64_t>(22LL)) + mod_w) + static_cast<int64_t>(6LL)), (comp_y + static_cast<int64_t>(13LL)), thk_txt, static_cast<int64_t>(10LL), false, static_cast<int64_t>(186LL), static_cast<int64_t>(202LL), static_cast<int64_t>(224LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (((ax + static_cast<int64_t>(14LL)) + mod_w) + static_cast<int64_t>(6LL)), (comp_y + static_cast<int64_t>(8LL)), thk_w, static_cast<int64_t>(22LL), ben::String("ai:cycle_think"));
    ui__ui_fill_rect(c, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(36LL)), (aw - static_cast<int64_t>(28LL)), static_cast<int64_t>(28LL), static_cast<int64_t>(7LL), static_cast<int64_t>(10LL), static_cast<int64_t>(12LL), static_cast<int64_t>(16LL), static_cast<int64_t>(255LL));
    ui__ui_stroke_rect(c, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(36LL)), (aw - static_cast<int64_t>(28LL)), static_cast<int64_t>(28LL), static_cast<int64_t>(7LL), static_cast<int64_t>(52LL), static_cast<int64_t>(58LL), static_cast<int64_t>(72LL), static_cast<int64_t>(180LL));
    if (wb.ai.input_buf.empty()) {
      ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(22LL)), (comp_y + static_cast<int64_t>(43LL)), ben::String("Ask, or tell it what to do... (Enter)"), static_cast<int64_t>(11LL), false, static_cast<int64_t>(126LL), static_cast<int64_t>(134LL), static_cast<int64_t>(150LL), static_cast<int64_t>(255LL));
    } else {
      ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(22LL)), (comp_y + static_cast<int64_t>(43LL)), wb.ai.input_buf, static_cast<int64_t>(11LL), false, static_cast<int64_t>(236LL), static_cast<int64_t>(240LL), static_cast<int64_t>(248LL), static_cast<int64_t>(255LL));
    }
    ui_workbench___add_hit(hits, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(36LL)), (aw - static_cast<int64_t>(28LL)), static_cast<int64_t>(28LL), ben::String("focus:ai_input"));
    ui_workbench___draw_pill(c, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(70LL)), static_cast<int64_t>(114LL), static_cast<int64_t>(20LL), static_cast<int64_t>(6LL), static_cast<int64_t>(30LL), static_cast<int64_t>(34LL), static_cast<int64_t>(44LL), static_cast<int64_t>(210LL), static_cast<int64_t>(68LL), static_cast<int64_t>(78LL), static_cast<int64_t>(96LL), static_cast<int64_t>(110LL), (hov == ben::String("cmd:ai.attach_file")));
    auto ctx_lbl = ben::String("@ adds context");
    if ((!wb.ai.attached_context.empty())) {
      ctx_lbl = wb.ai.attached_context;
    }
    ui_workbench___draw_ui(c, (ax + static_cast<int64_t>(20LL)), (comp_y + static_cast<int64_t>(74LL)), ctx_lbl, static_cast<int64_t>(10LL), false, static_cast<int64_t>(162LL), static_cast<int64_t>(174LL), static_cast<int64_t>(194LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, (ax + static_cast<int64_t>(14LL)), (comp_y + static_cast<int64_t>(70LL)), static_cast<int64_t>(114LL), static_cast<int64_t>(20LL), ben::String("cmd:ai.attach_file"));
    ui_workbench___draw_pill(c, ((ax + aw) - static_cast<int64_t>(74LL)), (comp_y + static_cast<int64_t>(70LL)), static_cast<int64_t>(60LL), static_cast<int64_t>(20LL), static_cast<int64_t>(8LL), static_cast<int64_t>(24LL), static_cast<int64_t>(120LL), static_cast<int64_t>(224LL), static_cast<int64_t>(235LL), static_cast<int64_t>(90LL), static_cast<int64_t>(175LL), static_cast<int64_t>(255LL), static_cast<int64_t>(180LL), (hov == ben::String("ai:send")));
    ui_workbench___draw_ui(c, ((ax + aw) - static_cast<int64_t>(60LL)), (comp_y + static_cast<int64_t>(74LL)), ben::String("Send ↵"), static_cast<int64_t>(10LL), true, static_cast<int64_t>(248LL), static_cast<int64_t>(250LL), static_cast<int64_t>(255LL), static_cast<int64_t>(255LL));
    ui_workbench___add_hit(hits, ((ax + aw) - static_cast<int64_t>(74LL)), (comp_y + static_cast<int64_t>(70LL)), static_cast<int64_t>(60LL), static_cast<int64_t>(20LL), ben::String("ai:send"));
    ui__ui_clip_clear(c);
  }
  BEN_TRACE_LINE(743);
  auto st_y = (win_h - status_h);
  BEN_TRACE_LINE(744);
  ui__ui_fill_rect(c, static_cast<int64_t>(0LL), st_y, win_w, status_h, static_cast<int64_t>(0LL), sc.status_bg.r, sc.status_bg.g, sc.status_bg.b, static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(745);
  ui__ui_fill_rect(c, static_cast<int64_t>(0LL), st_y, win_w, static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), static_cast<int64_t>(42LL), static_cast<int64_t>(46LL), static_cast<int64_t>(56LL), static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(746);
  ui_workbench___draw_mono(c, static_cast<int64_t>(10LL), (st_y + static_cast<int64_t>(5LL)), wb.status_msg, static_cast<int64_t>(11LL), false, static_cast<int64_t>(176LL), static_cast<int64_t>(186LL), static_cast<int64_t>(204LL), static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(748);
  int64_t cur_line = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(749);
  int64_t cur_col = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(750);
  auto cur_enc = ben::String("UTF-8");
  BEN_TRACE_LINE(751);
  auto cur_eol = ben::String("LF");
  BEN_TRACE_LINE(752);
  auto cur_lang = ben::String("Plain Text");
  BEN_TRACE_LINE(753);
  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
    auto cd = wb.docs[wb.active_doc];
    cur_line = (cd.cursor_line + static_cast<int64_t>(1LL));
    cur_col = (cd.cursor_col + static_cast<int64_t>(1LL));
    cur_enc = cd.encoding;
    cur_eol = cd.eol;
    cur_lang = cd.language;
  }
  BEN_TRACE_LINE(761);
  auto mode_b = vim__vim_mode_badge(wb.vim);
  BEN_TRACE_LINE(762);
  auto right_txt = (ben::to_str(mode_b) + ben::String("   Ln ") + ben::to_str(cur_line) + ben::String(", Col ") + ben::to_str(cur_col) + ben::String("   ") + ben::to_str(cur_enc) + ben::String("   ") + ben::to_str(cur_eol) + ben::String("   ") + ben::to_str(cur_lang) + ben::String("   INS"));
  BEN_TRACE_LINE(763);
  auto rw = (ui__ui_measure_text_mono(right_txt, static_cast<int64_t>(11LL)) + static_cast<int64_t>(20LL));
  BEN_TRACE_LINE(764);
  ui_workbench___draw_pill(c, ((win_w - rw) - static_cast<int64_t>(6LL)), (st_y + static_cast<int64_t>(2LL)), rw, static_cast<int64_t>(20LL), static_cast<int64_t>(6LL), static_cast<int64_t>(24LL), static_cast<int64_t>(28LL), static_cast<int64_t>(38LL), static_cast<int64_t>(190LL), static_cast<int64_t>(56LL), static_cast<int64_t>(64LL), static_cast<int64_t>(80LL), static_cast<int64_t>(120LL), (hov == ben::String("cmd:options.keymap")));
  BEN_TRACE_LINE(765);
  ui_workbench___draw_mono(c, ((win_w - rw) + static_cast<int64_t>(4LL)), (st_y + static_cast<int64_t>(5LL)), right_txt, static_cast<int64_t>(11LL), false, static_cast<int64_t>(216LL), static_cast<int64_t>(224LL), static_cast<int64_t>(238LL), static_cast<int64_t>(255LL));
  BEN_TRACE_LINE(766);
  ui_workbench___add_hit(hits, ((win_w - rw) - static_cast<int64_t>(6LL)), (st_y + static_cast<int64_t>(2LL)), rw, static_cast<int64_t>(20LL), ben::String("cmd:options.keymap"));
  BEN_TRACE_LINE(769);
  if (((wb.open_menu_idx >= static_cast<int64_t>(0LL)) && (wb.open_menu_idx < __ben_field_or_len(wb.menus)))) {
    ui_workbench___render_glass_menu(c, hits, wb.menus[wb.open_menu_idx], menu_xs[wb.open_menu_idx], (top_h + static_cast<int64_t>(2LL)), win_w, win_h, hov);
  }
  BEN_TRACE_LINE(772);
  return hits;
}

void ui_workbench__dispatch_ui_action(Workbench& wb, const ben::String& act) {
  BEN_TRACE_FN("ui_workbench__dispatch_ui_action", "src/ui_workbench.ben", 774);
  BEN_TRACE_LINE(775);
  if ((act.empty() || (act == ben::String("menu:noop")))) {
    return;
  }
  BEN_TRACE_LINE(777);
  if ((act == ben::String("menu:close"))) {
    wb.open_menu_idx = (-static_cast<int64_t>(1LL));
    return;
  }
  BEN_TRACE_LINE(780);
  if (ben::str_starts_with(act, ben::String("menu:open:"))) {
    auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(10LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
    if ((wb.open_menu_idx == idx)) {
      wb.open_menu_idx = (-static_cast<int64_t>(1LL));
    } else {
      wb.open_menu_idx = ben::move(idx);
    }
    return;
  }
  BEN_TRACE_LINE(787);
  if (ben::str_starts_with(act, ben::String("cmd:"))) {
    workbench__wb_exec_command(wb, ben::ben_slice(act, static_cast<int64_t>(4LL), static_cast<int64_t>(act.size())));
    return;
  }
  BEN_TRACE_LINE(790);
  if ((act == ben::String("sec:open_editors"))) {
    wb.explorer_open_sec = (!wb.explorer_open_sec);
  } else {
    if ((act == ben::String("sec:files"))) {
      wb.explorer_files_sec = (!wb.explorer_files_sec);
    } else {
      if ((act == ben::String("sec:outline"))) {
        wb.explorer_outline_sec = (!wb.explorer_outline_sec);
      } else {
        if ((act == ben::String("sec:timeline"))) {
          wb.explorer_timeline_sec = (!wb.explorer_timeline_sec);
        } else {
          if (ben::str_starts_with(act, ben::String("tab:select:"))) {
            auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(11LL), static_cast<int64_t>(act.size())), static_cast<int64_t>(0LL));
            if (((idx >= static_cast<int64_t>(0LL)) && (idx < __ben_field_or_len(wb.docs)))) {
              wb.active_doc = ben::move(idx);
              wb.editor_scroll_y = static_cast<int64_t>(0LL);
              workbench__wb_refresh_outline(wb);
            }
          } else {
            if (ben::str_starts_with(act, ben::String("tab:close:"))) {
              auto idx = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(10LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
              workbench__wb_close_doc(wb, idx);
            } else {
              if (ben::str_starts_with(act, ben::String("exp:entry:"))) {
                auto ei = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(10LL), static_cast<int64_t>(act.size())), (-static_cast<int64_t>(1LL)));
                if (((ei >= static_cast<int64_t>(0LL)) && (ei < __ben_field_or_len(wb.explorer_entries)))) {
                  auto ent = wb.explorer_entries[ei];
                  if (ent.is_dir) {
                    workbench__wb_toggle_dir(wb, ent.path);
                  } else {
                    workbench__wb_open_file(wb, ent.path);
                  }
                }
              } else {
                if (ben::str_starts_with(act, ben::String("outline:goto:"))) {
                  auto ln = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(13LL), static_cast<int64_t>(act.size())), static_cast<int64_t>(1LL));
                  if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                    auto d = wb.docs[wb.active_doc];
                    d.cursor_line = (ln - static_cast<int64_t>(1LL));
                    text_doc__doc_clamp_cursor(d);
                    wb.docs.set(wb.active_doc, d);
                    if ((d.cursor_line < wb.editor_scroll_y)) {
                      wb.editor_scroll_y = d.cursor_line;
                    }
                    workbench__wb_refresh_outline(wb);
                  }
                } else {
                  if (ben::str_starts_with(act, ben::String("panel:tab:"))) {
                    wb.panel_tab = ben::ben_slice(act, static_cast<int64_t>(10LL), static_cast<int64_t>(act.size()));
                    wb.show_panel = true;
                  } else {
                    if (ben::str_starts_with(act, ben::String("editor:line:"))) {
                      auto li = string__parse_i64(ben::ben_slice(act, static_cast<int64_t>(12LL), static_cast<int64_t>(act.size())), static_cast<int64_t>(0LL));
                      wb.focus_target = ben::String("editor");
                      if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                        auto d = wb.docs[wb.active_doc];
                        d.cursor_line = ben::move(li);
                        text_doc__doc_clamp_cursor(d);
                        wb.docs.set(wb.active_doc, d);
                        workbench__wb_refresh_outline(wb);
                      }
                    } else {
                      if ((act == ben::String("focus:ai_input"))) {
                        wb.focus_target = ben::String("ai_input");
                      } else {
                        if ((act == ben::String("focus:terminal"))) {
                          wb.focus_target = ben::String("terminal");
                        } else {
                          if ((act == ben::String("ai:cycle_model"))) {
                            ai_agent__ai_cycle_model(wb.ai);
                          } else {
                            if ((act == ben::String("ai:cycle_think"))) {
                              ai_agent__ai_cycle_thinking(wb.ai);
                            } else {
                              if ((act == ben::String("ai:send"))) {
                                auto ctx = ben::String("");
                                if (((wb.active_doc >= static_cast<int64_t>(0LL)) && (wb.active_doc < __ben_field_or_len(wb.docs)))) {
                                  ctx = ben::str_join(ben::RsValue::field_or_lines(wb.docs[wb.active_doc]), ben::String("\n"));
                                  if ((__ben_field_or_len(ctx) > static_cast<int64_t>(1500LL))) {
                                    ctx = ben::ben_slice(ctx, static_cast<int64_t>(0LL), static_cast<int64_t>(1500LL));
                                  }
                                }
                                (void)(ai_agent__ai_submit_prompt(wb.ai, ben::String(""), ctx));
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

int64_t ui_workbench__run_benui_desktop(Workbench& wb) {
  BEN_TRACE_FN("ui_workbench__run_benui_desktop", "src/ui_workbench.ben", 853);
  BEN_TRACE_LINE(854);
  int64_t win_w = static_cast<int64_t>(1280LL);
  BEN_TRACE_LINE(855);
  int64_t win_h = static_cast<int64_t>(800LL);
  BEN_TRACE_LINE(856);
  if ((!ui__ui_window_open_app(ben::String("Turbine"), ben::String("turbine"), true))) {
    return static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(858);
  auto init_w = ui__ui_window_width();
  BEN_TRACE_LINE(859);
  auto init_h = ui__ui_window_height();
  BEN_TRACE_LINE(860);
  if (((init_w >= static_cast<int64_t>(640LL)) && (init_h >= static_cast<int64_t>(400LL)))) {
    win_w = ben::move(init_w);
    win_h = ben::move(init_h);
  }
  BEN_TRACE_LINE(863);
  auto canvas = ui__ui_canvas_new(win_w, win_h);
  BEN_TRACE_LINE(864);
  ben::Array<HitBox> hits;
  BEN_TRACE_LINE(865);
  while ((!wb.should_quit)) {
    hits = ui_workbench__render_workbench_canvas(canvas, wb, win_w, win_h);
    (void)(ui__ui_window_present(canvas));
    auto ev = ui__ui_window_wait_event();
    if ((ev < static_cast<int64_t>(0LL))) {
      wb.should_quit = true;
    } else {
      if ((ev == static_cast<int64_t>(1LL))) {
        auto act = ui_workbench__ui_hit_find(hits, ui__ui_mouse_x(), ui__ui_mouse_y());
        if ((act == ben::String("window:drag"))) {
          ui__ui_window_start_move();
        } else {
          if ((act == ben::String("window:minimize"))) {
            ui__ui_window_minimize();
          } else {
            if ((act == ben::String("window:maximize"))) {
              ui__ui_window_toggle_maximize();
            } else {
              if ((act == ben::String("window:close"))) {
                wb.should_quit = true;
              } else {
                ui_workbench__dispatch_ui_action(wb, act);
              }
            }
          }
        }
      } else {
        if ((ev == static_cast<int64_t>(5LL))) {
          wb.hover_action = ui_workbench__ui_hit_find(hits, ui__ui_mouse_x(), ui__ui_mouse_y());
        } else {
          if ((ev == static_cast<int64_t>(2LL))) {
            auto nw = ui__ui_window_width();
            auto nh = ui__ui_window_height();
            if (((nw >= static_cast<int64_t>(640LL)) && (nh >= static_cast<int64_t>(400LL)))) {
              win_w = nw;
              win_h = nh;
              ui__ui_canvas_resize(canvas, win_w, win_h);
            }
          } else {
            if ((ev == static_cast<int64_t>(3LL))) {
              auto dy = ui__ui_scroll_dy();
              wb.editor_scroll_y += dy;
              if ((wb.editor_scroll_y < static_cast<int64_t>(0LL))) {
                wb.editor_scroll_y = static_cast<int64_t>(0LL);
              }
            } else {
              if ((ev == static_cast<int64_t>(4LL))) {
                auto kc = ui__ui_key_code();
                auto ch = ui__ui_key_char();
                if ((kc == static_cast<int64_t>(1LL))) {
                  workbench__wb_handle_key(wb, ben::String("Esc"));
                } else {
                  if ((kc == static_cast<int64_t>(14LL))) {
                    workbench__wb_handle_key(wb, ben::String("Backspace"));
                  } else {
                    if ((kc == static_cast<int64_t>(28LL))) {
                      workbench__wb_handle_key(wb, ben::String("Enter"));
                    } else {
                      if ((kc == static_cast<int64_t>(15LL))) {
                        workbench__wb_handle_key(wb, ben::String("Tab"));
                      } else {
                        if ((kc == static_cast<int64_t>(103LL))) {
                          workbench__wb_handle_key(wb, ben::String("Up"));
                        } else {
                          if ((kc == static_cast<int64_t>(108LL))) {
                            workbench__wb_handle_key(wb, ben::String("Down"));
                          } else {
                            if ((kc == static_cast<int64_t>(105LL))) {
                              workbench__wb_handle_key(wb, ben::String("Left"));
                            } else {
                              if ((kc == static_cast<int64_t>(106LL))) {
                                workbench__wb_handle_key(wb, ben::String("Right"));
                              } else {
                                if ((kc == static_cast<int64_t>(102LL))) {
                                  workbench__wb_handle_key(wb, ben::String("Home"));
                                } else {
                                  if ((kc == static_cast<int64_t>(107LL))) {
                                    workbench__wb_handle_key(wb, ben::String("End"));
                                  } else {
                                    if ((kc == static_cast<int64_t>(111LL))) {
                                      workbench__wb_handle_key(wb, ben::String("Delete"));
                                    } else {
                                      if ((!ch.empty())) {
                                        workbench__wb_handle_key(wb, ch);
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
  BEN_TRACE_LINE(924);
  return static_cast<int64_t>(0LL);
}

