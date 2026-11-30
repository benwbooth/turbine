#!/usr/bin/env python3
"""Digest Helix's languages.toml into crates/turbine-syntax/src/helix_languages.json.

Usage: scripts/helix-languages.py path/to/helix/languages.toml

Helix (https://github.com/helix-editor/helix) is MPL-2.0; this keeps, per
language, what Turbine falls back on where its own tables say nothing:
language servers (commands resolved), comment tokens, the indent unit,
auto-pairs, file types, project roots, a formatter and a debugger.
"""
import json, sys, tomllib

d = tomllib.load(open(sys.argv[1], "rb"))
servers = d.get("language-server", {})
out = {}
for l in d["language"]:
    e = {}
    cmds = []
    for s in l.get("language-servers", []):
        name = s if isinstance(s, str) else s.get("name")
        srv = servers.get(name)
        if srv and "command" in srv:
            cmds.append([srv["command"], *srv.get("args", [])])
    if cmds:
        e["servers"] = cmds
    c = l.get("comment-token") or (l.get("comment-tokens") or [None])[0]
    if c:
        e["comment"] = c
    b = l.get("block-comment-tokens")
    if isinstance(b, list):
        b = b[0] if b else None
    if isinstance(b, dict):
        e["block"] = [b["start"], b["end"]]
    if "indent" in l:
        e["indent"] = l["indent"]["unit"]
    p = l.get("auto-pairs")
    if isinstance(p, dict):
        e["pairs"] = [[k, v] for k, v in p.items()]
    ft = [f if isinstance(f, str) else f.get("glob") for f in l.get("file-types", [])]
    if ft:
        e["files"] = [f for f in ft if f]
    if l.get("roots"):
        e["roots"] = l["roots"]
    if "formatter" in l:
        e["formatter"] = [l["formatter"]["command"], *l["formatter"].get("args", [])]
    dbg = l.get("debugger")
    if dbg and dbg.get("command"):
        e["debugger"] = {"command": dbg["command"], "args": dbg.get("args", []), "transport": dbg.get("transport", "stdio")}
    out[l["name"]] = e
json.dump(out, open(sys.argv[2] if len(sys.argv) > 2 else "crates/turbine-syntax/src/helix_languages.json", "w"), indent=0, sort_keys=True, separators=(",", ":"))
print(len(out), "languages")
