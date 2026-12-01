//! File > New Project: a page of languages to start in (each with what
//! it makes), then a name and a place. Turbine writes the project itself —
//! no tools needed, nothing downloaded — off the UI thread: a program
//! that runs, its build file, a README and a .gitignore (git initialized
//! when git's here). Several languages at once each get a folder.

use super::*;

/// A project template: (key, label, kind, what it makes, files, the file
/// to open). In files, {name} is the project's name, {ident} it as an
/// identifier (lower_snake), {Class} as a type (UpperCamel).
type Template = (&'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)], &'static str);

const GITIGNORE_NATIVE: &str = "build/\n*.o\n*.exe\n";

pub(super) const TEMPLATES: &[Template] = &[
    ("rust", "Rust", "Systems", "a Cargo binary crate", &[
        ("Cargo.toml", "[package]\nname = \"{ident}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n"),
        ("src/main.rs", "fn main() {\n    println!(\"Hello from {name}!\");\n}\n"),
        (".gitignore", "/target\n"),
    ], "src/main.rs"),
    ("c", "C", "Systems", "a program with a Makefile", &[
        ("Makefile", "CFLAGS ?= -g -O0 -Wall -Wextra -std=c17\n\n{ident}: main.c\n\t$(CC) $(CFLAGS) -o $@ $^\n\nrun: {ident}\n\t./{ident}\n\nclean:\n\trm -f {ident}\n\n.PHONY: run clean\n"),
        ("main.c", "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hello from {name}!\\n\");\n    return 0;\n}\n"),
        (".gitignore", "/{ident}\n*.o\n"),
    ], "main.c"),
    ("cpp", "C++", "Systems", "a CMake project (C++23)", &[
        ("CMakeLists.txt", "cmake_minimum_required(VERSION 3.20)\nproject({ident} CXX)\nset(CMAKE_CXX_STANDARD 23)\nset(CMAKE_EXPORT_COMPILE_COMMANDS ON)\nadd_executable({ident} src/main.cpp)\n"),
        ("src/main.cpp", "#include <print>\n\nint main() {\n    std::println(\"Hello from {name}!\");\n}\n"),
        (".gitignore", "/build\n"),
    ], "src/main.cpp"),
    ("go", "Go", "Systems", "a module with a main package", &[
        ("go.mod", "module {ident}\n\ngo 1.22\n"),
        ("main.go", "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello from {name}!\")\n}\n"),
        (".gitignore", "/{ident}\n"),
    ], "main.go"),
    ("zig", "Zig", "Systems", "a build.zig executable", &[
        ("build.zig", "const std = @import(\"std\");\n\npub fn build(b: *std.Build) void {\n    const exe = b.addExecutable(.{\n        .name = \"{ident}\",\n        .root_module = b.createModule(.{\n            .root_source_file = b.path(\"src/main.zig\"),\n            .target = b.standardTargetOptions(.{}),\n            .optimize = b.standardOptimizeOption(.{}),\n        }),\n    });\n    b.installArtifact(exe);\n    const run = b.addRunArtifact(exe);\n    b.step(\"run\", \"Run it\").dependOn(&run.step);\n}\n"),
        ("src/main.zig", "const std = @import(\"std\");\n\npub fn main() void {\n    std.debug.print(\"Hello from {name}!\\n\", .{});\n}\n"),
        (".gitignore", "/zig-out\n/.zig-cache\n"),
    ], "src/main.zig"),
    ("nim", "Nim", "Systems", "a Nimble package", &[
        ("{ident}.nimble", "version = \"0.1.0\"\nauthor = \"you\"\ndescription = \"{name}\"\nlicense = \"MIT\"\nsrcDir = \"src\"\nbin = @[\"{ident}\"]\n\nrequires \"nim >= 2.0.0\"\n"),
        ("src/{ident}.nim", "echo \"Hello from {name}!\"\n"),
        (".gitignore", "/{ident}\n"),
    ], "src/{ident}.nim"),
    ("fortran", "Fortran", "Systems", "a program with a Makefile (gfortran)", &[
        ("Makefile", "{ident}: main.f90\n\tgfortran -g -O0 -Wall -o $@ $^\n"),
        ("main.f90", "program {ident}\n  implicit none\n  print *, 'Hello from {name}!'\nend program {ident}\n"),
        (".gitignore", "/{ident}\n*.mod\n"),
    ], "main.f90"),
    ("pascal", "Pascal", "Systems", "a Free Pascal program", &[
        ("{ident}.pas", "program {Class};\nbegin\n  writeln('Hello from {name}!');\nend.\n"),
        (".gitignore", "*.o\n*.ppu\n/{ident}\n"),
    ], "{ident}.pas"),
    ("python", "Python", "Scripting", "a pyproject package with a main module", &[
        ("pyproject.toml", "[project]\nname = \"{ident}\"\nversion = \"0.1.0\"\nrequires-python = \">=3.11\"\ndependencies = []\n\n[project.scripts]\n{ident} = \"{ident}.main:main\"\n"),
        ("src/{ident}/__init__.py", ""),
        ("src/{ident}/main.py", "def main() -> None:\n    print(\"Hello from {name}!\")\n\n\nif __name__ == \"__main__\":\n    main()\n"),
        (".gitignore", "__pycache__/\n.venv/\n*.egg-info/\n"),
    ], "src/{ident}/main.py"),
    ("javascript", "JavaScript (Node.js)", "Scripting", "a Node.js package", &[
        ("package.json", "{\n  \"name\": \"{ident}\",\n  \"version\": \"0.1.0\",\n  \"type\": \"module\",\n  \"main\": \"index.js\",\n  \"scripts\": { \"start\": \"node index.js\" }\n}\n"),
        ("index.js", "console.log(\"Hello from {name}!\");\n"),
        (".gitignore", "node_modules/\n"),
    ], "index.js"),
    ("typescript", "TypeScript (Node.js)", "Scripting", "a Node.js package in TypeScript", &[
        ("package.json", "{\n  \"name\": \"{ident}\",\n  \"version\": \"0.1.0\",\n  \"type\": \"module\",\n  \"scripts\": { \"start\": \"node --experimental-strip-types src/main.ts\", \"check\": \"tsc --noEmit\" },\n  \"devDependencies\": { \"typescript\": \"^5\" }\n}\n"),
        ("tsconfig.json", "{\n  \"compilerOptions\": { \"target\": \"ES2022\", \"module\": \"NodeNext\", \"strict\": true, \"noEmit\": true, \"allowImportingTsExtensions\": true }\n}\n"),
        ("src/main.ts", "const greet = (who: string): string => `Hello from ${who}!`;\nconsole.log(greet(\"{name}\"));\n"),
        (".gitignore", "node_modules/\n"),
    ], "src/main.ts"),
    ("ruby", "Ruby", "Scripting", "a script with a Gemfile", &[
        ("Gemfile", "source \"https://rubygems.org\"\n"),
        ("main.rb", "puts \"Hello from {name}!\"\n"),
    ], "main.rb"),
    ("lua", "Lua", "Scripting", "a script", &[("main.lua", "print(\"Hello from {name}!\")\n")], "main.lua"),
    ("bash", "Shell (Bash)", "Scripting", "a script", &[("main.sh", "#!/usr/bin/env bash\nset -euo pipefail\n\necho \"Hello from {name}!\"\n")], "main.sh"),
    ("php", "PHP", "Scripting", "a script with composer.json", &[
        ("composer.json", "{\n  \"name\": \"you/{ident}\",\n  \"require\": {}\n}\n"),
        ("index.php", "<?php\n\necho \"Hello from {name}!\\n\";\n"),
        (".gitignore", "/vendor\n"),
    ], "index.php"),
    ("java", "Java", "JVM and .NET", "a Main class (java runs it directly)", &[
        ("src/Main.java", "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello from {name}!\");\n    }\n}\n"),
        (".gitignore", "*.class\n/build\n"),
    ], "src/Main.java"),
    ("kotlin", "Kotlin", "JVM and .NET", "a script-free main file", &[
        ("src/main.kt", "fun main() {\n    println(\"Hello from {name}!\")\n}\n"),
        (".gitignore", "*.class\n/build\n*.jar\n"),
    ], "src/main.kt"),
    ("c-sharp", "C#", "JVM and .NET", "a .NET console project", &[
        ("{Class}.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net8.0</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n</Project>\n"),
        ("Program.cs", "Console.WriteLine(\"Hello from {name}!\");\n"),
        (".gitignore", "bin/\nobj/\n"),
    ], "Program.cs"),
    ("haskell", "Haskell", "Functional", "a Cabal executable", &[
        ("{ident}.cabal", "cabal-version: 3.0\nname: {ident}\nversion: 0.1.0\n\nexecutable {ident}\n  main-is: Main.hs\n  hs-source-dirs: app\n  build-depends: base\n  default-language: GHC2021\n"),
        ("app/Main.hs", "module Main where\n\nmain :: IO ()\nmain = putStrLn \"Hello from {name}!\"\n"),
        (".gitignore", "dist-newstyle/\n"),
    ], "app/Main.hs"),
    ("ocaml", "OCaml", "Functional", "a Dune project", &[
        ("dune-project", "(lang dune 3.0)\n"),
        ("bin/dune", "(executable (name main))\n"),
        ("bin/main.ml", "let () = print_endline \"Hello from {name}!\"\n"),
        (".gitignore", "_build/\n"),
    ], "bin/main.ml"),
    ("elixir", "Elixir", "Functional", "a script (mix new for a whole app)", &[("main.exs", "IO.puts(\"Hello from {name}!\")\n")], "main.exs"),
    ("clojure", "Clojure", "Functional", "a deps.edn project", &[
        ("deps.edn", "{:paths [\"src\"]}\n"),
        ("src/{ident}/core.clj", "(ns {ident}.core)\n\n(defn -main [& _args]\n  (println \"Hello from {name}!\"))\n"),
    ], "src/{ident}/core.clj"),
    ("freebasic", "FreeBASIC", "BASIC and DOS", "a QBasic-dialect program (fbc -lang qb)", &[
        ("main.bas", "' {name}\nCLS\nPRINT \"Hello from {name}!\"\nFOR i = 1 TO 3\n    PRINT i\nNEXT i\n"),
    ], "main.bas"),
    ("dos-djgpp", "DOS game: DJGPP (32-bit C)", "BASIC and DOS", "mode 13h graphics, built for DOS and run in DOSBox-X; F5 debugs", &[
        (".turbine/dos.json", "{ \"toolchain\": \"djgpp\" }\n"),
        ("game.c", "#include <dpmi.h>\n#include <go32.h>\n#include <sys/farptr.h>\n#include <conio.h>\n\nstatic void mode(int m) {\n    __dpmi_regs r = {0};\n    r.x.ax = m;\n    __dpmi_int(0x10, &r);\n}\n\nint main(void) {\n    mode(0x13); /* 320x200, 256 colours */\n    for (int y = 0; y < 200; y++)\n        for (int x = 0; x < 320; x++)\n            _farpokeb(_dos_ds, 0xA0000 + y * 320 + x, (unsigned char)(x ^ y));\n    getch();\n    mode(0x03);\n    return 0;\n}\n"),
        (".gitignore", GITIGNORE_NATIVE),
    ], "game.c"),
    ("dos-watcom", "DOS game: Open Watcom (32-bit C)", "BASIC and DOS", "DOS/4GW, mode 13h graphics, run in DOSBox-X", &[
        (".turbine/dos.json", "{ \"toolchain\": \"watcom\" }\n"),
        ("game.c", "#include <i86.h>\n#include <conio.h>\n\nstatic void mode(int m) {\n    union REGS r;\n    r.w.ax = m;\n    int386(0x10, &r, &r);\n}\n\nint main(void) {\n    unsigned char *vga = (unsigned char *)0xA0000;\n    mode(0x13);\n    for (int y = 0; y < 200; y++)\n        for (int x = 0; x < 320; x++)\n            vga[y * 320 + x] = (unsigned char)(x ^ y);\n    getch();\n    mode(0x03);\n    return 0;\n}\n"),
        (".gitignore", GITIGNORE_NATIVE),
    ], "game.c"),
    ("dos-turbo", "DOS game: Turbo C++ (16-bit)", "BASIC and DOS", "BGI graphics with your Turbo C++ (set its folder in .turbine/dos.json)", &[
        (".turbine/dos.json", "{ \"toolchain\": \"turbo\", \"turbo_dir\": \"/path/to/TC\" }\n"),
        ("GAME.C", "#include <graphics.h>\n#include <conio.h>\n\nint main(void) {\n    int gd = DETECT, gm, i;\n    initgraph(&gd, &gm, \"C:\\\\TC\\\\BGI\");\n    for (i = 0; i < 100; i++)\n        circle(getmaxx() / 2, getmaxy() / 2, i * 2);\n    getch();\n    closegraph();\n    return 0;\n}\n"),
        (".gitignore", GITIGNORE_NATIVE),
    ], "GAME.C"),
    ("web", "Web page (HTML, CSS, JS)", "Web", "a static site: index.html, style.css, script.js", &[
        ("index.html", "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  <title>{name}</title>\n  <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n  <h1>{name}</h1>\n  <script src=\"script.js\"></script>\n</body>\n</html>\n"),
        ("style.css", "body {\n  font-family: system-ui, sans-serif;\n  margin: 2rem;\n}\n"),
        ("script.js", "document.querySelector(\"h1\").textContent += \" works!\";\n"),
    ], "index.html"),
];

/// The project's name as an identifier (lower_snake) and as a type
/// (UpperCamel).
fn idents(name: &str) -> (String, String) {
    let words: Vec<String> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let mut snake = words.join("_");
    if snake.is_empty() || snake.starts_with(|c: char| c.is_ascii_digit()) {
        snake = format!("p_{snake}");
    }
    let camel: String = words.iter().map(|w| w[..1].to_uppercase() + &w[1..]).collect();
    let camel = if camel.is_empty() || camel.starts_with(|c: char| c.is_ascii_digit()) { format!("P{camel}") } else { camel };
    (snake, camel)
}

fn fill(t: &str, name: &str, ident: &str, class: &str) -> String {
    t.replace("{name}", name).replace("{ident}", ident).replace("{Class}", class)
}

/// Write a project's files (off the UI thread): the folder, the file to
/// open first, and what was done, or why not.
pub(super) fn create(keys: &[String], name: &str, parent: &Path, git: bool) -> Result<(PathBuf, PathBuf, String), String> {
    let (ident, class) = idents(name);
    let dir = parent.join(name);
    // (On the window's host.)
    if turbine_host::fs::exists(&dir) && !turbine_host::fs::read_dir(&dir).map_err(|e| e.to_string())?.is_empty() {
        return Err(format!("{} isn't empty", dir.display()));
    }
    let picked: Vec<&Template> = keys.iter().filter_map(|k| TEMPLATES.iter().find(|t| t.0 == k)).collect();
    if picked.is_empty() {
        return Err("Pick a language".into());
    }
    let several = picked.len() > 1;
    let mut first: Option<PathBuf> = None;
    let mut ignore = String::new();
    let mut made = Vec::new();
    for t in &picked {
        let base = if several { dir.join(t.0) } else { dir.clone() };
        for (path, text) in t.4 {
            let rel = fill(path, name, &ident, &class);
            let p = base.join(&rel);
            if rel == ".gitignore" && several {
                ignore.push_str(&fill(text, name, &ident, &class));
            }
            if let Some(d) = p.parent() {
                turbine_host::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            turbine_host::fs::write(&p, fill(text, name, &ident, &class)).map_err(|e| format!("{}: {e}", p.display()))?;
            if rel.ends_with(".sh") {
                let _ = turbine_host::command("chmod").arg("+x").arg(p.display().to_string()).output();
            }
        }
        if first.is_none() {
            first = Some(base.join(fill(t.5, name, &ident, &class)));
        }
        made.push(t.1);
    }
    let langs = made.join(", ");
    turbine_host::fs::write(dir.join("README.md"), format!("# {name}\n\nA {langs} project, started in Turbine.\n")).map_err(|e| e.to_string())?;
    if several && !ignore.is_empty() {
        let _ = turbine_host::fs::write(dir.join(".gitignore"), ignore);
    }
    let mut note = format!("Made {} ({langs})", dir.display());
    if git && turbine_services::build::on_path("git") {
        let ok = turbine_host::command("git").args(["init", "-q"]).current_dir(&dir).output().is_ok_and(|o| o.status.success());
        if ok {
            note.push_str(", a git repository");
        }
    }
    Ok((dir, first.unwrap_or_default(), note))
}

impl Workbench {
    /// The New Project page: every language, by kind, each a link.
    pub(super) fn new_project_page(&mut self) {
        let mut md = String::from("# New Project\n\nPick a language to start in; its name and place come next (you can add more languages there). Turbine writes the project itself — nothing to install first.\n");
        let mut kind = "";
        for t in TEMPLATES {
            if t.2 != kind {
                kind = t.2;
                md.push_str(&format!("\n## {kind}\n\n"));
            }
            md.push_str(&format!("- [{}](command:project.new:{}) — {}\n", t.1, t.0, t.3));
        }
        self.show_help("New Project", &md);
    }

    /// Name, place and languages (the chosen one ticked).
    pub(super) fn new_project_dialog(&mut self, key: &str) {
        // (Home's src, on the window's host; there not looked at first.)
        let h = turbine_host::current().home();
        let parent = if turbine_host::fs::local() && !h.join("src").is_dir() { h } else if turbine_host::fs::local() { h.join("src") } else { h };
        let label = TEMPLATES.iter().find(|t| t.0 == key).map_or(key, |t| t.1);
        // (Every language a tick, three columns: more than one for a project
        // of several, each in its own folder.)
        let checks: Vec<turbine_ui::dialog::Item> = TEMPLATES.iter().map(|t| ui::check(&format!("lang:{}", t.0), t.1, t.0 == key)).collect();
        let per = checks.len().div_ceil(3);
        let mut cols = Vec::new();
        let mut it = checks.into_iter();
        for _ in 0..3 {
            cols.push(ui::col(it.by_ref().take(per).collect()));
        }
        let d = Dialog::new("new_project", &format!("New Project: {label}"))
            .body(ui::col(vec![
                ui::input("name", "~N~ame:", "my-project"),
                ui::input("parent", "~L~ocation:", &parent.display().to_string()),
                ui::check("git", "Initialize a ~g~it repository", true),
                ui::label("Languages (more than one: a folder each):"),
                ui::row(cols),
            ]))
            .buttons(vec![ui::button("ok", "~C~reate", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// The dialog's answer: written off the UI thread, then opened.
    pub(super) fn new_project_done(&mut self, d: &Dialog) {
        let name = d.value("name").unwrap_or_default().trim().to_string();
        let parent = PathBuf::from(d.value("parent").unwrap_or_default().trim());
        let keys: Vec<String> = TEMPLATES.iter().filter(|t| d.checked(&format!("lang:{}", t.0))).map(|t| t.0.to_string()).collect();
        let git = d.checked("git");
        if name.is_empty() || name.contains('/') {
            self.say("Give the project a name (no slashes)");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(create(&keys, &name, &parent, git));
        });
        self.project_making = Some(rx);
    }

    /// Each tick: a project made — its folder opened, its first file shown.
    pub(super) fn new_project_tick(&mut self) {
        let Some(rx) = &self.project_making else { return };
        let Ok(r) = rx.try_recv() else { return };
        self.project_making = None;
        match r {
            Ok((dir, first, note)) => {
                self.open_folder(&dir);
                if first.is_file() {
                    self.open_path(&first);
                }
                self.say(note);
            }
            Err(e) => self.say(format!("New Project: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn projects_are_written_one_or_several_languages() {
        let base = std::env::temp_dir().join(format!("turbine-newproj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let (dir, first, _) = super::create(&["rust".into()], "My Game", &base, false).unwrap();
        assert!(std::fs::read_to_string(dir.join("Cargo.toml")).unwrap().contains("name = \"my_game\""));
        assert!(first.ends_with("src/main.rs") && first.is_file());
        assert!(super::create(&["rust".into()], "My Game", &base, false).is_err(), "not over a project");
        let (dir, _, _) = super::create(&["python".into(), "web".into()], "both", &base, false).unwrap();
        assert!(dir.join("python/src/both/main.py").is_file() && dir.join("web/index.html").is_file() && dir.join("README.md").is_file());
        for t in super::TEMPLATES {
            assert!(t.4.iter().any(|(p, _)| *p == t.5), "{}: its first file is one it makes", t.0);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
