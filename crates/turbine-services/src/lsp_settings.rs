//! Each language server's settings, so its features are on as VS Code's
//! extensions turn them on: inlay hints, linting, schemas, formatting.
//! (initializationOptions, settings): the settings go out in
//! `workspace/didChangeConfiguration` and answer `workspace/configuration`
//! by section ("gopls", "rust-analyzer", "yaml"...).

use serde_json::{Value, json};
use std::path::Path;

/// The server's program in a command line (`nix shell … -c gopls` → gopls).
pub fn program(argv: &[String]) -> String {
    let at = if argv.first().map(String::as_str) == Some("nix") { argv.iter().position(|a| a == "-c").map_or(0, |i| i + 1) } else { 0 };
    argv.get(at).map(|a| Path::new(a).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| a.clone())).unwrap_or_default()
}

/// Top-level directories to exclude from rust-analyzer's VFS/watcher (e.g. `.benix-test`,
/// `.direnv`, `node_modules`, plus any ignored directories in `root/.gitignore`).
fn rust_exclude_dirs(root: &Path) -> Vec<String> {
    let mut dirs: Vec<String> = [".git", ".direnv", ".benix-test", "node_modules", "result"]
        .into_iter()
        .map(String::from)
        .collect();
    if let Ok(gi) = std::fs::read_to_string(root.join(".gitignore")) {
        for raw in gi.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') || line.contains('*') {
                continue;
            }
            let rel = line.trim_start_matches('/').trim_end_matches('/');
            if !rel.is_empty() && root.join(rel).is_dir() && !dirs.iter().any(|d| d == rel) {
                dirs.push(rel.to_string());
            }
        }
    }
    dirs
}

/// Settings for a server, by its program, for the project at `root`.
pub fn for_server(program: &str, root: &Path) -> (Value, Value) {
    match program {
        "rust-analyzer" => {
            let exclude = rust_exclude_dirs(root);
            let ra = json!({
                // (Clippy's lints on save, as most Rust projects want.)
                "check": {"command": "clippy"},
                "cargo": {"buildScripts": {"enable": true}},
                "procMacro": {"enable": true},
                "files": {"excludeDirs": exclude},
                "inlayHints": {
                    "parameterHints": {"enable": true},
                    "typeHints": {"enable": true},
                    "chainingHints": {"enable": true},
                    "closingBraceHints": {"enable": true, "minLines": 25},
                    "lifetimeElisionHints": {"enable": "skip_trivial"},
                },
                "completion": {"callable": {"snippets": "none"}},
                // (Lenses as VS Code has them: Run, Debug, implementations.)
                "lens": {"enable": true},
            });
            (ra.clone(), json!({"rust-analyzer": ra}))
        }
        "gopls" => {
            let g = json!({
                "hints": {
                    "assignVariableTypes": true, "compositeLiteralFields": true, "compositeLiteralTypes": true,
                    "constantValues": true, "functionTypeParameters": true, "parameterNames": true, "rangeVariableTypes": true,
                },
                "staticcheck": true,
                "semanticTokens": true,
                "usePlaceholders": false,
                "analyses": {"unusedparams": true, "unusedvariable": true, "unusedwrite": true, "nilness": true, "shadow": false},
            });
            (g.clone(), json!({"gopls": g}))
        }
        "basedpyright-langserver" | "pyright-langserver" => {
            let analysis = json!({
                "typeCheckingMode": "standard",
                "autoSearchPaths": true,
                "useLibraryCodeForTypes": true,
                "autoImportCompletions": true,
                "diagnosticMode": "openFilesOnly",
                "inlayHints": {"variableTypes": true, "callArgumentNames": true, "functionReturnTypes": true, "genericTypes": false},
            });
            // (A project's own .venv, when it has one.)
            let mut python = json!({"analysis": analysis.clone()});
            if root.join(".venv").is_dir() {
                python["venvPath"] = json!(root);
                python["venv"] = json!(".venv");
            }
            (Value::Null, json!({"basedpyright": {"analysis": analysis}, "python": python}))
        }
        "pylsp" => (Value::Null, json!({"pylsp": {"plugins": {"ruff": {"enabled": true}, "pycodestyle": {"enabled": false}, "pyflakes": {"enabled": false}}}})),
        "typescript-language-server" => {
            let hints = json!({
                "includeInlayParameterNameHints": "all",
                "includeInlayParameterNameHintsWhenArgumentMatchesName": false,
                "includeInlayFunctionParameterTypeHints": true,
                "includeInlayVariableTypeHints": true,
                "includeInlayVariableTypeHintsWhenTypeMatchesName": false,
                "includeInlayPropertyDeclarationTypeHints": true,
                "includeInlayFunctionLikeReturnTypeHints": true,
                "includeInlayEnumMemberValueHints": true,
            });
            let mut prefs = hints.clone();
            prefs["importModuleSpecifierPreference"] = json!("shortest");
            prefs["quotePreference"] = json!("auto");
            (json!({"preferences": prefs, "hostInfo": "turbine"}), json!({"typescript": {"inlayHints": hints, "format": {"enable": true}}, "javascript": {"inlayHints": hints, "format": {"enable": true}}}))
        }
        "lua-language-server" => (
            Value::Null,
            json!({"Lua": {
                "hint": {"enable": true, "setType": true, "paramName": "All", "arrayIndex": "Disable"},
                "completion": {"callSnippet": "Disable"},
                "workspace": {"checkThirdParty": false},
                "telemetry": {"enable": false},
                "format": {"enable": true},
            }}),
        ),
        "yaml-language-server" => (
            Value::Null,
            // (Schemas for the files it knows — CI workflows, compose files,
            // k8s… — from schemastore.org, as VS Code's YAML extension does.)
            json!({
                "yaml": {
                    "schemaStore": {"enable": true, "url": "https://www.schemastore.org/api/json/catalog.json"},
                    "validate": true, "hover": true, "completion": true,
                    "format": {"enable": true},
                    "keyOrdering": false,
                },
                "redhat": {"telemetry": {"enabled": false}},
            }),
        ),
        "vscode-json-language-server" | "vscode-json-languageserver" => {
            let schemas = [
                (&["package.json"][..], "https://json.schemastore.org/package.json"),
                (&["tsconfig.json", "tsconfig.*.json", "jsconfig.json"][..], "https://json.schemastore.org/tsconfig.json"),
                (&[".eslintrc", ".eslintrc.json"][..], "https://json.schemastore.org/eslintrc.json"),
                (&[".prettierrc", ".prettierrc.json"][..], "https://json.schemastore.org/prettierrc.json"),
                (&[".babelrc", "babel.config.json"][..], "https://json.schemastore.org/babelrc.json"),
                (&["deno.json", "deno.jsonc"][..], "https://deno.land/x/deno/cli/schemas/config-file.v1.json"),
                (&["composer.json"][..], "https://getcomposer.org/schema.json"),
                (&["renovate.json", ".renovaterc.json"][..], "https://docs.renovatebot.com/renovate-schema.json"),
                (&[".vscode/launch.json", ".turbine/launch.json"][..], "https://raw.githubusercontent.com/microsoft/vscode-js-debug/main/src/build/schema.json"),
                (&["*.schema.json"][..], "https://json-schema.org/draft/2020-12/schema"),
            ];
            let list: Vec<Value> = schemas.iter().map(|(m, u)| json!({"fileMatch": m, "url": u})).collect();
            (
                json!({"provideFormatter": true, "handledSchemaProtocols": ["file", "http", "https"]}),
                json!({"json": {"validate": {"enable": true}, "format": {"enable": true}, "schemas": list}, "http": {"proxyStrictSSL": true}}),
            )
        }
        "vscode-html-language-server" => (
            json!({"provideFormatter": true, "embeddedLanguages": {"css": true, "javascript": true}}),
            json!({"html": {"format": {"enable": true}, "hover": {"documentation": true, "references": true}, "validate": {"scripts": true, "styles": true}}}),
        ),
        "vscode-css-language-server" => {
            let c = json!({"validate": true, "completion": {"completePropertyWithSemicolon": true}, "hover": {"documentation": true, "references": true}});
            (json!({"provideFormatter": true}), json!({"css": c, "scss": c, "less": c}))
        }
        "taplo" => (
            json!({"configurationSection": "evenBetterToml"}),
            json!({"evenBetterToml": {"schema": {"enabled": true, "catalogs": ["https://www.schemastore.org/api/json/catalog.json"]}, "formatter": {"alignEntries": false}}}),
        ),
        "nixd" => {
            // (This computer's NixOS options too, when it's built from a flake.)
            let mut options = json!({});
            if Path::new("/etc/nixos/flake.nix").exists() {
                let host = std::fs::read_to_string("/etc/hostname").map(|h| h.trim().to_string()).unwrap_or_default();
                if !host.is_empty() {
                    options["nixos"] = json!({"expr": format!("(builtins.getFlake \"/etc/nixos\").nixosConfigurations.\"{host}\".options")});
                }
            }
            let flake = root.join("flake.nix").exists();
            let nixpkgs = if flake { "import (builtins.getFlake \"nixpkgs\") { }" } else { "import <nixpkgs> { }" };
            (Value::Null, json!({"nixd": {"formatting": {"command": ["nixfmt"]}, "nixpkgs": {"expr": nixpkgs}, "options": options}}))
        }
        "nil" => (Value::Null, json!({"nil": {"formatting": {"command": ["nixfmt"]}, "nix": {"flake": {"autoArchive": false, "autoEvalInputs": false}}}})),
        "zls" => {
            let z = json!({"enable_inlay_hints": true, "inlay_hints_show_parameter_name": true, "inlay_hints_show_builtin": true, "warn_style": true, "enable_build_on_save": true, "enable_snippets": false});
            (z.clone(), json!({"zls": z}))
        }
        "haskell-language-server-wrapper" | "haskell-language-server" => (
            Value::Null,
            json!({"haskell": {"formattingProvider": "ormolu", "plugin": {"hlint": {"globalOn": true}, "stan": {"globalOn": false}}}}),
        ),
        "ocamllsp" => {
            let o = json!({"extendedHover": {"enable": true}, "inlayHints": {"hintPatternVariables": true, "hintLetBindings": true}, "codelens": {"enable": false}});
            (o.clone(), json!({"ocamllsp": o}))
        }
        "elixir-ls" => (Value::Null, json!({"elixirLS": {"dialyzerEnabled": true, "fetchDeps": false, "suggestSpecs": true, "signatureAfterComplete": true}})),
        "jdtls" => {
            let java = json!({
                "inlayHints": {"parameterNames": {"enabled": "all"}},
                "signatureHelp": {"enabled": true},
                "contentProvider": {"preferred": "fernflower"},
                "format": {"enabled": true},
                "references": {"includeDecompiledSources": true},
                "implementationsCodeLens": {"enabled": false},
                "referencesCodeLens": {"enabled": false},
            });
            (json!({"settings": {"java": java.clone()}}), json!({"java": java}))
        }
        "kotlin-language-server" => (Value::Null, json!({"kotlin": {"inlayHints": {"typeHints": true, "parameterHints": true, "chainedHints": true}, "linting": {"debounceTime": 250}}})),
        "dart" => (json!({"closingLabels": false, "outline": false, "flutterOutline": false}), json!({"dart": {"completeFunctionCalls": false, "showTodos": true, "enableSnippets": false}})),
        "tinymist" => {
            let t = json!({"exportPdf": "onSave", "formatterMode": "typstyle", "semanticTokens": "enable"});
            (t.clone(), json!({"tinymist": t}))
        }
        "texlab" => (Value::Null, json!({"texlab": {"build": {"onSave": false}, "chktex": {"onEdit": true, "onOpenAndSave": true}, "latexFormatter": "latexindent"}})),
        "fsautocomplete" => (
            json!({"AutomaticWorkspaceInit": true}),
            json!({"FSharp": {"inlayHints": {"enabled": true, "typeAnnotations": true, "parameterNames": true}, "linter": true, "unusedOpensAnalyzer": true, "unusedDeclarationsAnalyzer": true, "simplifyNameAnalyzer": true}}),
        ),
        "metals" => (
            json!({"isHttpEnabled": false, "statusBarProvider": "off", "inputBoxProvider": false, "quickPickProvider": false}),
            json!({"metals": {"inlayHints": {"inferredTypes": {"enable": true}, "implicitArguments": {"enable": true}, "implicitConversions": {"enable": true}, "typeParameters": {"enable": true}, "hintsInPatternMatch": {"enable": true}}}}),
        ),
        "solargraph" => (Value::Null, json!({"solargraph": {"diagnostics": true, "formatting": true, "completion": true, "hover": true}})),
        "ols" => (json!({"enable_inlay_hints": true, "enable_semantic_tokens": true, "enable_document_symbols": true, "enable_hover": true, "enable_snippets": false}), Value::Null),
        "intelephense" => (Value::Null, json!({"intelephense": {"files": {"maxSize": 5_000_000}, "format": {"enable": true}, "telemetry": {"enabled": false}}})),
        "phpactor" => (json!({"language_server_phpstan.enabled": false, "language_server_psalm.enabled": false}), Value::Null),
        "csharp-ls" => (Value::Null, json!({"csharp": {"solution": Value::Null}})),
        "lemminx" => (Value::Null, json!({"xml": {"format": {"enabled": true, "splitAttributes": false}, "validation": {"enabled": true, "schema": {"enabled": "always"}}, "completion": {"autoCloseTags": true}}})),
        "elp" => (Value::Null, json!({"elp": {"inlayHints": {"parameterHints": {"enable": true}}, "highlightDynamic": {"enable": true}}})),
        "clojure-lsp" => (json!({"semantic-tokens?": true}), Value::Null),
        "bash-language-server" => (Value::Null, json!({"bashIde": {"shellcheckPath": "shellcheck", "includeAllWorkspaceSymbols": true}})),
        "serve-d" => (Value::Null, json!({"d": {"enableFormatting": true, "enableLinting": true, "enableAutoComplete": true}})),
        "nimlangserver" => (Value::Null, json!({"nim": {"inlayHints": {"typeHints": {"enable": true}, "exceptionHints": {"enable": true}, "parameterHints": {"enable": true}}}})),
        "svelteserver" => (json!({"configuration": {"svelte": {"plugin": {"svelte": {"format": {"enable": true}}}}}}), Value::Null),
        "helm_ls" => (Value::Null, json!({"helm-ls": {"yamlls": {"enabled": true, "path": "yaml-language-server"}}})),
        _ => (Value::Null, Value::Null),
    }
}

/// The settings `workspace/configuration` asks for: a section ("gopls",
/// "yaml.format"…) of them, or all of them.
pub fn section(settings: &Value, section: Option<&str>) -> Value {
    let Some(s) = section.filter(|s| !s.is_empty()) else { return settings.clone() };
    let mut v = settings;
    for part in s.split('.') {
        match v.get(part) {
            Some(x) => v = x,
            None => return Value::Null,
        }
    }
    v.clone()
}

/// `{data}` in a server's command: a folder of its own for this project
/// (jdtls's workspace), in Turbine's cache.
pub fn fill_data(argv: &[String], root: &Path) -> Vec<String> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    fill_data_in(argv, root, &base)
}

fn fill_data_in(argv: &[String], root: &Path, base: &Path) -> Vec<String> {
    if !argv.iter().any(|a| a.contains("{data}")) {
        return argv.to_vec();
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = base.join("turbine").join(program(argv)).join(format!("{name}-{:016x}", h.finish()));
    let _ = std::fs::create_dir_all(&dir);
    argv.iter().map(|a| a.replace("{data}", &dir.display().to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_sections_and_data() {
        let argv: Vec<String> = ["nix", "shell", "nixpkgs#gopls", "-c", "gopls"].iter().map(|s| s.to_string()).collect();
        assert_eq!(program(&argv), "gopls");
        assert_eq!(program(&["/usr/bin/rust-analyzer".to_string()]), "rust-analyzer");
        let (_, s) = for_server("gopls", Path::new("/tmp"));
        assert_eq!(section(&s, Some("gopls.hints.parameterNames")), json!(true));
        assert_eq!(section(&s, Some("nope")), Value::Null);
        assert_eq!(section(&s, None), s);
        let dir = std::env::temp_dir().join(format!("turbine-lspset-{}", std::process::id()));
        let filled = fill_data_in(&["jdtls".to_string(), "-data".into(), "{data}".into()], Path::new("/home/x/proj"), &dir);
        assert!(filled[2].starts_with(&dir.join("turbine/jdtls/proj-").display().to_string()), "{filled:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
