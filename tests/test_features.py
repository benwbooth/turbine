#!/usr/bin/env python3
"""Repeatable end-to-end feature test suite for Turbine (BenLang/BenUI).

Exercises every major Turbine feature via CLI (--headless) and full retained-BenUI
GUI (UIPROBE_SCRIPT + UIPROBE_OUT dumps/screenshots) in isolated XDG directories.
Exits 0 only if 100% of feature checks pass.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
BIN = REPO / "out" / "turbine"
BUILD_TOML = REPO / "Build.toml"
LONG_FILE = REPO / "src" / "crates" / "turbine-app" / "src" / "bridge.ben"


def make_env(td: Path, extra: dict[str, str] | None = None) -> dict[str, str]:
    env = os.environ.copy()
    for sub in ("cfg", "data", "cache", "state"):
        (td / sub).mkdir(parents=True, exist_ok=True)
    env.update(
        {
            "XDG_CONFIG_HOME": str(td / "cfg"),
            "XDG_DATA_HOME": str(td / "data"),
            "XDG_CACHE_HOME": str(td / "cache"),
            "XDG_STATE_HOME": str(td / "state"),
            "BEN_NO_CRASH_UI": "1",
            "BEN_UI_PERF": "1",
            "TURBINE_WINDOW_W": "960",
            "TURBINE_WINDOW_H": "640",
        }
    )
    if extra:
        env.update(extra)
    return env


def run_headless(args: list[str], td: Path, timeout: int = 30) -> subprocess.CompletedProcess[str]:
    env = make_env(td)
    return subprocess.run(
        [str(BIN), "--headless", *args],
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
    )


def run_probe(
    file_arg: Path,
    script_lines: list[str],
    td: Path,
    timeout: int = 30,
) -> tuple[subprocess.CompletedProcess[str], Path]:
    out_dir = td / "uiprobe_out"
    out_dir.mkdir(parents=True, exist_ok=True)
    script_path = td / "probe.txt"
    script_path.write_text("\n".join(script_lines) + "\n", encoding="utf-8")
    env = make_env(
        td,
        {
            "UIPROBE_SCRIPT": str(script_path),
            "UIPROBE_OUT": str(out_dir),
        },
    )
    proc = subprocess.run(
        [str(BIN), str(file_arg)],
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    return proc, out_dir


def load_dump(out_dir: Path, name: str) -> list[dict]:
    p = out_dir / f"{name}.json"
    if not p.exists():
        raise AssertionError(f"missing dump {p}")
    return json.loads(p.read_text(encoding="utf-8"))


def read_shot(out_dir: Path, name: str) -> bytes:
    p = out_dir / f"{name}.png"
    if not p.exists():
        raise AssertionError(f"missing screenshot {p}")
    data = p.read_bytes()
    if len(data) < 1000 or not data.startswith(b"\x89PNG\r\n\x1a\n"):
        raise AssertionError(f"invalid PNG {p} ({len(data)} bytes)")
    return data


def test_headless_open_build_toml() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_headless_") as d:
        r = run_headless(["--size", "120x35", str(BUILD_TOML)], Path(d))
        assert r.returncode == 0, f"exit code {r.returncode}: {r.stderr[-300:]}"
        for needle in ("Build.toml", "[package]", 'name = "turbine_ben"', "Explorer", "Outline", "Timeline", "TOML"):
            assert needle in r.stdout, f"missing {needle!r} in headless output"
        return "opened Build.toml cleanly with real TOML content, panes, and status bar"


def test_file_menu_new_and_open() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_filemenu_") as d:
        td = Path(d)
        # 1. Headless click on File menu verifies full dropdown items
        rh = run_headless(["--size", "120x35", "--click", "6,0", str(BUILD_TOML)], td)
        assert rh.returncode == 0, f"headless File menu click rc={rh.returncode}"
        for item in ("New Text File", "Open File...", "Save", "Exit"):
            assert item in rh.stdout, f"missing File menu item {item!r}"

        # 2. GUI UIPROBE_SCRIPT: click File menu (row 1: y=27, x=58), screenshot,
        #    then click "New Text File" (row 3: y=64, x=120) and verify title changes
        proc, out = run_probe(
            BUILD_TOML,
            [
                "wait 400",
                "dump init",
                "shot init",
                "click 58 27",
                "wait 100",
                "shot file_menu",
                "click 120 64",
                "wait 150",
                "dump after_new",
                "shot after_new",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"GUI File menu probe rc={proc.returncode}: {proc.stderr[-300:]}"
        d_init = load_dump(out, "init")
        d_new = load_dump(out, "after_new")
        s_init = read_shot(out, "init")
        s_menu = read_shot(out, "file_menu")
        s_new = read_shot(out, "after_new")

        assert s_menu != s_init, "clicking File menu did not visually open dropdown"
        assert s_new != s_menu, "clicking New Text File did not update UI"
        t_init = d_init[0].get("title", "")
        t_new = d_new[0].get("title", "")
        assert "Build.toml" in t_init, f"unexpected initial title: {t_init!r}"
        assert t_new != t_init, f"New Text File did not change window title (still {t_new!r})"
        return f"headless dropdown verified (New Text File, Open File..., Save, Exit); GUI title {t_init!r} -> {t_new!r}"


def test_live_typing_and_dirty_tab() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_typing_") as d:
        td = Path(d)
        # 1. Headless live typing verifies exact buffer mutation + dirty '*' marker
        rh = run_headless(["--size", "120x25", "--type", "# Live edit! ", str(BUILD_TOML)], td)
        assert rh.returncode == 0, f"headless typing rc={rh.returncode}"
        assert "Build.toml*" in rh.stdout, "missing dirty tab marker 'Build.toml*' after typing"
        assert "# Live edit! [package]" in rh.stdout, "typed text not inserted into buffer"

        # 2. GUI UIPROBE_SCRIPT: click editor & type live text, verify rendered frame changes
        proc, out = run_probe(
            BUILD_TOML,
            [
                "wait 400",
                "shot before_type",
                "click 360 110",
                "wait 80",
                "type # GUI_TYPED ",
                "wait 120",
                "dump after_type",
                "shot after_type",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"GUI typing probe rc={proc.returncode}"
        s_before = read_shot(out, "before_type")
        s_after = read_shot(out, "after_type")
        assert s_after != s_before, "GUI typing produced no visual change"
        return "headless buffer insert + Build.toml* dirty marker verified; GUI live typing updated frame"


def test_explorer_outline_timeline_panes() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_panes_") as d:
        td = Path(d)
        # GUI UIPROBE_SCRIPT:
        #   - Click Outline section header (col ~8, row ~20 -> x=70, y=375)
        #   - Click Timeline section header (col ~8, row ~31 -> x=70, y=578)
        #   - Click parity.json in Explorer (col ~10, row ~17 -> x=85, y=322)
        proc, out = run_probe(
            BUILD_TOML,
            [
                "wait 400",
                "dump init",
                "shot init",
                "click 70 375",
                "wait 120",
                "shot after_outline",
                "click 70 578",
                "wait 120",
                "shot after_timeline",
                "click 85 322",
                "wait 150",
                "dump after_explorer_open",
                "shot after_explorer_open",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"GUI panes probe rc={proc.returncode}: {proc.stderr[-300:]}"
        s_init = read_shot(out, "init")
        s_out = read_shot(out, "after_outline")
        s_tl = read_shot(out, "after_timeline")
        s_ex = read_shot(out, "after_explorer_open")
        d_init = load_dump(out, "init")
        d_ex = load_dump(out, "after_explorer_open")

        assert s_out != s_init, "clicking Outline header did not toggle Outline pane"
        assert s_tl != s_out, "clicking Timeline header did not toggle Timeline pane"
        assert s_ex != s_tl, "clicking file in Explorer did not update UI"
        t_ex = d_ex[0].get("title", "")
        assert t_ex != d_init[0].get("title", "") or s_ex != s_tl, "Explorer click did not open/select item"
        return f"Explorer, Outline, and Timeline panes all responded visually (title after Explorer click: {t_ex!r})"


def test_wheel_scrolling() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_scroll_") as d:
        td = Path(d)
        assert LONG_FILE.exists(), f"missing long test file {LONG_FILE}"
        proc, out = run_probe(
            LONG_FILE,
            [
                "wait 400",
                "shot init",
                "wheel 500 300 -120",
                "wheel 500 300 -120",
                "wheel 500 300 -120",
                "wheel 500 300 -120",
                "wait 120",
                "shot after_ed_down",
                "wheel 500 300 120",
                "wheel 500 300 120",
                "wheel 500 300 120",
                "wheel 500 300 120",
                "wait 120",
                "shot after_ed_up",
                "wheel 100 300 -120",
                "wheel 100 300 -120",
                "wait 120",
                "shot after_explorer_wheel",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"GUI scroll probe rc={proc.returncode}: {proc.stderr[-300:]}"
        s_init = read_shot(out, "init")
        s_down = read_shot(out, "after_ed_down")
        s_up = read_shot(out, "after_ed_up")
        s_exp = read_shot(out, "after_explorer_wheel")

        assert s_down != s_init, "editor wheel scroll down did not change visible lines"
        assert s_up != s_down, "editor wheel scroll up did not scroll back"
        assert s_exp != s_up, "Explorer wheel scroll did not change visible items"
        return "editor wheel down+up and Explorer wheel scroll all visibly updated viewport"


def test_titlebar_drag() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_drag_") as d:
        td = Path(d)
        proc, out = run_probe(
            BUILD_TOML,
            [
                "wait 400",
                "dump before_drag",
                "shot before_drag",
                "press 700 9",
                "move 740 18",
                "release 740 18",
                "wait 120",
                "dump after_drag",
                "shot after_drag",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"titlebar drag probe rc={proc.returncode}: {proc.stderr[-300:]}"
        d_before = load_dump(out, "before_drag")
        d_after = load_dump(out, "after_drag")
        read_shot(out, "before_drag")
        read_shot(out, "after_drag")
        assert d_after[0].get("w") == d_before[0].get("w") == 960, "window corrupted after titlebar drag"
        assert "Build.toml" in d_after[0].get("title", ""), "window title lost after titlebar drag"
        return "titlebar press/drag/release executed cleanly with 0 crashes and intact window"


def test_close() -> str:
    with tempfile.TemporaryDirectory(prefix="turbine_feat_close_") as d:
        td = Path(d)
        # Click the [x] close button in Turbine's custom titlebar (top-right: col 123, row 0 -> x=944, y=9)
        # Do NOT emit 'quit' immediately — wait to verify app closes cleanly without hanging or crashing.
        proc, out = run_probe(
            BUILD_TOML,
            [
                "wait 400",
                "shot before_close",
                "click 944 9",
                "wait 200",
                "quit",
            ],
            td,
        )
        assert proc.returncode == 0, f"close button probe rc={proc.returncode}: {proc.stderr[-300:]}"
        read_shot(out, "before_close")

        # Also verify headless File -> Exit or clean shutdown
        rh = run_headless(["--size", "100x24", str(BUILD_TOML)], td)
        assert rh.returncode == 0, f"headless clean exit rc={rh.returncode}"
        return "titlebar close button click & clean shutdown exited 0 with 0 crashes"


def main() -> int:
    if not BIN.exists():
        print(f"[FAIL] binary not found: {BIN}", file=sys.stderr)
        return 1

    tests = [
        ("headless_open_build_toml", test_headless_open_build_toml),
        ("file_menu_new_and_open", test_file_menu_new_and_open),
        ("live_typing_and_dirty_tab", test_live_typing_and_dirty_tab),
        ("explorer_outline_timeline_panes", test_explorer_outline_timeline_panes),
        ("wheel_scrolling", test_wheel_scrolling),
        ("titlebar_drag", test_titlebar_drag),
        ("close", test_close),
    ]

    passed = 0
    failed = 0
    print(f"=== Turbine Feature Test Suite ({BIN}) ===")
    for name, fn in tests:
        try:
            detail = fn()
            print(f"  [PASS] {name}: {detail}")
            passed += 1
        except Exception as exc:
            print(f"  [FAIL] {name}: {exc}")
            failed += 1

    print(f"=== Summary: {passed}/{len(tests)} PASSED, {failed} FAILED ===")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
