//! The rest of the session, so a restart looks as if Turbine never quit:
//! every window in its order with its place (floating ones' rectangles,
//! zoom, editor group), the editor groups' layout, each editor's folds and
//! word wrap; previews, Help and guide pages, hover windows (their pages
//! and Back/Forward), diffs, images and file managers; every terminal (its
//! command or profile, its folder now, where it was, its title, and its
//! output shown again above a fresh shell); the Output panel's text; and
//! the views: Search's query and options (run again), the commit message,
//! the Problems filter.

use super::*;
use groups::GNode;

/// Terminal output kept: rows of scrollback.
const TERM_ROWS: usize = 2000;

fn rect_json(r: Rect) -> Value {
    json!([r.x, r.y, r.w, r.h])
}

fn rect_from(v: &Value) -> Option<Rect> {
    let a = v.as_array()?;
    let n = |i: usize| a.get(i).and_then(Value::as_i64).map(|x| x as i32);
    Some(Rect::new(n(0)?, n(1)?, n(2)?.max(1), n(3)?.max(1)))
}

fn side_name(s: Side) -> &'static str {
    match s {
        Side::Left => "left",
        Side::Right => "right",
        Side::Bottom => "bottom",
    }
}

fn side_from(v: &Value) -> Option<Side> {
    match v.as_str()? {
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        "bottom" => Some(Side::Bottom),
        _ => None,
    }
}

fn gnode_json(g: &GNode) -> Value {
    match g {
        GNode::Leaf(id) => json!(id),
        GNode::Split { across, kids } => json!({"across": across, "kids": kids.iter().map(|(k, w)| json!([gnode_json(k), w])).collect::<Vec<_>>()}),
    }
}

fn gnode_from(v: &Value) -> Option<GNode> {
    if let Some(id) = v.as_u64() {
        return Some(GNode::Leaf(id as u32));
    }
    let kids: Vec<(GNode, u32)> = v["kids"].as_array()?.iter().filter_map(|k| Some((gnode_from(&k[0])?, k[1].as_u64()? as u32))).collect();
    (!kids.is_empty()).then(|| GNode::Split { across: v["across"].as_bool().unwrap_or(true), kids })
}

fn page_kind_name(k: preview::PageKind) -> Value {
    use preview::PageKind as K;
    match k {
        K::Markdown => json!("markdown"),
        K::Help => json!("help"),
        K::Doc { .. } => json!("doc"),
        K::Diff { side_by_side } => json!({"diff": side_by_side}),
        K::Log => json!("log"),
    }
}

fn page_kind_from(v: &Value) -> preview::PageKind {
    use preview::PageKind as K;
    match v.as_str() {
        Some("markdown") => K::Markdown,
        Some("doc") => K::Doc { back: false, forward: false, browser: false },
        Some("log") => K::Log,
        Some(_) => K::Help,
        None => v["diff"].as_bool().map_or(K::Help, |s| K::Diff { side_by_side: s }),
    }
}

impl Workbench {
    /// Every window, front last: its kind and what brings it back.
    pub(super) fn windows_json(&self) -> Value {
        let mut out = Vec::new();
        for w in &self.windows {
            // (A tooltip's popup is gone with the moment: not kept.)
            if self.is_tip_window(w.win.id) {
                continue;
            }
            let mut v = json!({
                "id": w.win.id,
                "rect": rect_json(w.win.rect),
                "zoomed": w.win.zoomed,
                "title": w.win.title,
                "dock": w.dock.map(side_name),
            });
            if let Some(g) = self.groups.of.get(&w.win.id) {
                v["group"] = json!(g);
            }
            if let Some(t) = &w.term {
                let s = t.spawn_info();
                v["kind"] = json!("terminal");
                v["argv"] = json!(s.argv);
                v["shell"] = json!(s.shell);
                v["cwd"] = json!(t.cwd().or_else(|| s.cwd.clone()).map(|p| p.display().to_string()));
            } else if let Some(p) = self.preview.previews.get(&w.win.id) {
                v["kind"] = json!("page");
                v["page"] = page_kind_name(p.kind);
                v["line"] = json!(w.ed.scroll_y);
                v["base"] = json!(p.base.as_ref().map(|b| b.display().to_string()));
                v["root"] = json!(p.root.display().to_string());
                match &p.source {
                    preview::Source::Text(md) => v["md"] = json!(md),
                    preview::Source::Window(src) => v["of"] = json!(src),
                    preview::Source::Pending => continue,
                }
                if let Some(n) = self.docwins.nav.get(&w.win.id) {
                    v["pages"] = json!(n.pages.iter().map(|p| json!({"url": p.url, "md": p.md, "title": p.title, "line": p.line})).collect::<Vec<_>>());
                    v["at"] = json!(n.at);
                }
            } else if let Some(img) = self.viewers.get(&w.win.id) {
                v["kind"] = json!("image");
                v["path"] = json!(img.path.display().to_string());
            } else if let Some(x) = self.xtrees.get(&w.win.id) {
                v["kind"] = json!("xtree");
                v["path"] = json!(x.root.display().to_string());
            } else {
                match w.special {
                    // (A split file's second view: of the first.)
                    None if w.mirror.is_some_and(|m| m != w.win.id) => {
                        v["kind"] = json!("mirror");
                        v["of"] = json!(w.mirror);
                    }
                    None => {
                        v["kind"] = json!("file");
                        v["folds"] = json!(w.ed.folds.iter().map(|(a, b)| [a, b]).collect::<Vec<_>>());
                        v["wrap"] = json!(w.ed.wrap);
                    }
                    Some("output") => {
                        v["kind"] = json!("output");
                        let t = w.ed.doc.rope.to_string();
                        let keep = t.len().saturating_sub(256 * 1024);
                        v["text"] = json!(&t[t.ceil_char_boundary(keep)..]);
                    }
                    // (The chat is its own: session.rs.)
                    _ => continue,
                }
            }
            out.push(v);
        }
        json!({
            "windows": out,
            "groups": {"tree": gnode_json(&self.groups.tree), "active": self.groups.active},
            "views": {
                "search": {
                    "query": self.shell.search.query.text, "replace": self.shell.search.replace.text,
                    "include": self.shell.search.include.text, "exclude": self.shell.search.exclude.text,
                    "case": self.shell.search.case, "word": self.shell.search.word, "regex": self.shell.search.regex,
                },
                "commit": self.shell.scm.message.text,
                "problems": {"filter": self.shell.pfilter.input.text, "show": self.shell.pfilter.show},
            },
        })
    }

    /// Terminals' output to keep: (file, VT text) for each that changed
    /// since it was last kept (`all`: every one, the last moment).
    pub(super) fn terminal_writes(&mut self, dir: &Path, all: bool) -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        // (Formatting the scrollback costs: every few seconds at most.)
        if !all && self.session_terms_at.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return out;
        }
        self.session_terms_at = Some(Instant::now());
        let mut seen = HashSet::new();
        for w in &self.windows {
            let Some(t) = &w.term else { continue };
            seen.insert(w.win.id);
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&w.term_text, &mut h);
            let hash = std::hash::Hasher::finish(&h);
            if !all && self.session_terms.get(&w.win.id) == Some(&hash) {
                continue;
            }
            self.session_terms.insert(w.win.id, hash);
            out.push((dir.join(format!("term-{}.vt", w.win.id)), t.history(TERM_ROWS)));
        }
        self.session_terms.retain(|id, _| seen.contains(id));
        out
    }

    /// Everything else back, once the files are open again (`ids`: their
    /// ids last time → now). `dir`: the session's folder (terminals' output).
    pub(super) fn restore_more(&mut self, v: &Value, ids: &HashMap<u32, u32>, dir: &Path) {
        let mut ids = ids.clone();
        let Some(list) = v["windows"].as_array() else { return };
        // A split file's other views first (the groups want them).
        for w in list.iter().filter(|w| w["kind"] == "mirror") {
            let (Some(old), Some(of)) = (w["id"].as_u64(), w["of"].as_u64()) else { continue };
            let Some(i) = ids.get(&(of as u32)).and_then(|src| self.windows.iter().position(|x| x.win.id == *src)) else { continue };
            let id = self.mirror_window(i);
            ids.insert(old as u32, id);
        }
        // The editor groups' layout, and each file's group.
        if let Some(tree) = gnode_from(&v["groups"]["tree"]) {
            let mut of = HashMap::new();
            for w in list {
                if let (Some(old), Some(g)) = (w["id"].as_u64(), w["group"].as_u64()) {
                    if let Some(new) = ids.get(&(old as u32)) {
                        of.insert(*new, g as u32);
                    }
                }
            }
            if !of.is_empty() {
                self.groups.restore(tree, of, v["groups"]["active"].as_u64().unwrap_or(0) as u32);
            }
        }
        for w in list {
            let old = w["id"].as_u64().unwrap_or(0) as u32;
            let kind = w["kind"].as_str().unwrap_or("");
            let made = match kind {
                // (Made above, before the groups.)
                "mirror" => ids.get(&old).copied(),
                "file" => {
                    let Some(&id) = ids.get(&old) else { continue };
                    if let Some(e) = self.windows.iter_mut().find(|x| x.win.id == id) {
                        e.ed.wrap = w["wrap"].as_bool().unwrap_or(e.ed.wrap);
                        let n = e.ed.doc.len_lines();
                        e.ed.folds = w["folds"].as_array().into_iter().flatten().filter_map(|f| Some((f[0].as_u64()? as usize, f[1].as_u64()? as usize))).filter(|(a, b)| a < b && *b < n).collect();
                    }
                    Some(id)
                }
                "terminal" => {
                    let argv: Vec<String> = w["argv"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_string)).collect();
                    let cwd = w["cwd"].as_str().map(PathBuf::from).filter(|p| p.is_dir());
                    self.new_terminal_with(argv, Vec::new(), cwd, w["shell"].as_bool().unwrap_or(false));
                    let hist = std::fs::read_to_string(dir.join(format!("term-{old}.vt"))).unwrap_or_default();
                    let t = self.windows.last_mut().unwrap();
                    if !hist.trim().is_empty() {
                        if let Some(view) = &mut t.term {
                            view.replay(&hist);
                        }
                    }
                    if let Some(title) = w["title"].as_str().filter(|s| !s.is_empty() && *s != "Terminal") {
                        t.win.title = title.to_string();
                    }
                    Some(t.win.id)
                }
                "page" => {
                    let title = w["title"].as_str().unwrap_or("Page").to_string();
                    let kind = page_kind_from(&w["page"]);
                    if let Some(src) = w["of"].as_u64().and_then(|s| ids.get(&(s as u32)).copied()) {
                        // (A file's live preview: in front of its file, then opened.)
                        if let Some(i) = self.windows.iter().position(|x| x.win.id == src) {
                            let x = self.windows.remove(i);
                            self.windows.push(x);
                            self.open_preview();
                        }
                        self.windows.last().filter(|x| x.special == Some("preview")).map(|x| x.win.id)
                    } else if let Some(md) = w["md"].as_str() {
                        let base = w["base"].as_str().map(PathBuf::from);
                        self.show_rendered(&title, md, base);
                        let id = self.windows.last().unwrap().win.id;
                        if let Some(p) = self.preview.previews.get_mut(&id) {
                            p.kind = kind;
                            p.root = w["root"].as_str().map(PathBuf::from).unwrap_or_default();
                            p.jump = w["line"].as_u64().map(|l| format!("@{l}"));
                        }
                        if let Some(pages) = w["pages"].as_array() {
                            let pages: Vec<docwin::DocPage> = pages
                                .iter()
                                .map(|p| docwin::DocPage { url: p["url"].as_str().map(str::to_string), md: p["md"].as_str().unwrap_or("").to_string(), title: p["title"].as_str().unwrap_or("").to_string(), line: p["line"].as_u64().unwrap_or(0) as usize })
                                .collect();
                            let at = (w["at"].as_u64().unwrap_or(0) as usize).min(pages.len().saturating_sub(1));
                            if !pages.is_empty() {
                                self.docwins.nav.insert(id, docwin::DocNav { pages, at });
                                if let Some(x) = self.windows.last_mut() {
                                    x.win.closable = true;
                                }
                            }
                        }
                        self.windows.last_mut().unwrap().win.title = title;
                        Some(id)
                    } else {
                        None
                    }
                }
                "image" => {
                    let p = PathBuf::from(w["path"].as_str().unwrap_or(""));
                    if !p.is_file() {
                        continue;
                    }
                    self.open_image(&p);
                    self.windows.last().map(|x| x.win.id)
                }
                "xtree" => {
                    let p = PathBuf::from(w["path"].as_str().unwrap_or(""));
                    if !p.is_dir() {
                        continue;
                    }
                    self.show_plain("File Manager", "");
                    let x = self.windows.last_mut().unwrap();
                    x.win.title = "File Manager".into();
                    x.special = Some("xtree");
                    x.ed.help_look = false;
                    let id = x.win.id;
                    self.xtrees.insert(id, crate::xtree::XTree::new(&p));
                    Some(id)
                }
                "output" => {
                    let text = w["text"].as_str().unwrap_or("");
                    if !text.is_empty() && !self.windows.iter().any(|x| x.special == Some("output")) {
                        self.append_output(text);
                    }
                    self.windows.iter().find(|x| x.special == Some("output")).map(|x| x.win.id)
                }
                _ => None,
            };
            let Some(id) = made else { continue };
            ids.insert(old, id);
            // (In its editor group, when the group is there.)
            if let Some(g) = w["group"].as_u64().map(|g| g as u32) {
                let mut leaves = Vec::new();
                self.groups.tree.leaves(&mut leaves);
                if leaves.contains(&g) {
                    self.groups.of.insert(id, g);
                }
            }
            // Its place: docked where it was, or floating where it was.
            if let Some(x) = self.windows.iter_mut().find(|x| x.win.id == id) {
                let dock = side_from(&w["dock"]);
                if kind != "file" {
                    x.dock = dock;
                }
                if x.dock.is_none() {
                    if let Some(r) = rect_from(&w["rect"]) {
                        x.win.rect = r;
                    }
                    x.win.zoomed = w["zoomed"].as_bool().unwrap_or(x.win.zoomed);
                }
            }
        }
        // Front to back as they were.
        let order: Vec<u32> = list.iter().filter_map(|w| ids.get(&(w["id"].as_u64()? as u32)).copied()).collect();
        let rank = |id: u32| order.iter().position(|o| *o == id).map_or(0, |p| p + 1);
        self.windows.sort_by_key(|x| rank(x.win.id));
        self.renumber();
        // The views.
        let vs = &v["views"];
        let s = &vs["search"];
        if let Some(q) = s["query"].as_str().filter(|q| !q.is_empty()) {
            let se = &mut self.shell.search;
            se.query.set(q);
            se.replace.set(s["replace"].as_str().unwrap_or(""));
            se.include.set(s["include"].as_str().unwrap_or(""));
            se.exclude.set(s["exclude"].as_str().unwrap_or(""));
            se.case = s["case"].as_bool().unwrap_or(false);
            se.word = s["word"].as_bool().unwrap_or(false);
            se.regex = s["regex"].as_bool().unwrap_or(false);
            let mut roots = vec![self.shell.explorer.root.clone()];
            roots.extend(self.shell.explorer.extra.iter().cloned());
            self.shell.search.run(&roots);
        }
        if let Some(m) = vs["commit"].as_str() {
            self.shell.scm.message.set(m);
        }
        if let Some(f) = vs["problems"]["filter"].as_str() {
            self.shell.pfilter.input.set(f);
        }
        if let Some(show) = vs["problems"]["show"].as_array().filter(|a| a.len() == 3) {
            for (i, b) in show.iter().enumerate() {
                self.shell.pfilter.show[i] = b.as_bool().unwrap_or(true);
            }
        }
        self.layout_dock();
    }
}
