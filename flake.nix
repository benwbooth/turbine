{
  description = "Turbine: a retro DOS-style, AI-first code editor and IDE";

  # Pinned in flake.lock to the running system's nixpkgs revision; bump together.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # Qt for the desktop app (turbine-app, cxx-qt): one merged tree with qmake.
      qtFor = pkgs: with pkgs.qt6; [ qtbase qtdeclarative qtsvg qtwayland ];
      qtEnvFor = pkgs: pkgs.qt6.env "qt-turbine-${pkgs.qt6.qtbase.version}" ((builtins.tail (qtFor pkgs)) ++ [ pkgs.libGL ]);
    in
    {
      packages = forAll (pkgs:
        let
          # libghostty-vt-sys's build script declares rerun-if-changed on
          # crates/libghostty-vt-sys/build.rs (its path in the upstream workspace),
          # which doesn't exist in the published crate: cargo reran it, and
          # recompiled everything above it, on every build. The file it names, so
          # it's fresh. (Cargo checks only the files .cargo-checksum.json lists.)
          cargoDeps =
            let vendored = pkgs.rustPlatform.importCargoLock { lockFile = ./Cargo.lock; }; in
            pkgs.runCommand "cargo-vendor-dir" { } ''
              cp -a ${vendored} $out
              chmod u+w $out
              for c in $out/libghostty-vt-sys-*; do
                t=$(readlink -f "$c"); rm "$c"; cp -r "$t" "$c"; chmod -R u+w "$c"
                install -Dm644 "$c/build.rs" "$c/crates/libghostty-vt-sys/build.rs"
              done
            '';

          # Ghostty's terminal engine (libghostty-vt-sys builds it with Zig):
          # the commit its build.rs pins and the Zig packages it needs,
          # fetched ahead of time because builds are offline (as Tessera).
          ghosttySrc = pkgs.fetchFromGitHub {
            owner = "ghostty-org";
            repo = "ghostty";
            rev = "a887df42c56f6de86c0fe6da9c4eeca37931e083";
            hash = "sha256-1Zz65SCk3rkJ9+Q0MmyNOTNiDSLBRIHRd3IvFM4iNXw=";
          };
          zigDeps = pkgs.stdenvNoCC.mkDerivation {
            name = "ghostty-zig-deps";
            src = ghosttySrc;
            nativeBuildInputs = [ pkgs.zig_0_15 ];
            dontConfigure = true;
            dontFixup = true;
            buildPhase = ''
              export ZIG_GLOBAL_CACHE_DIR=$TMPDIR/zig
              zig build --fetch=all --global-cache-dir $TMPDIR/zig
            '';
            installPhase = "cp -r $TMPDIR/zig/p $out";
            outputHashMode = "recursive";
            outputHashAlgo = "sha256";
            outputHash = "sha256-PnM+hZIlLyQwK8vJgd/Bhjt1lNIz06T8FahwliRmMrY=";
          };

          # Build in a persistent target directory (/var/tmp/cargo-nix, exposed
          # to the sandbox by the system flake) so rebuilds only recompile what
          # changed. Falls back to a throwaway directory elsewhere.
          persistentCargo = name: cargoArgs: ''
            runHook preBuild
            workDir=$TMPDIR/cargo-nix
            if [ -w /var/tmp/cargo-nix ]; then
              workDir=/var/tmp/cargo-nix/${name}
            fi
            # A fixed path for the vendored crates (a symlink, set under the lock
            # below): cargo fingerprints each dependency by its path, so a new
            # vendor folder in the store (any Cargo.lock change) rebuilt them all.
            sed -i "s|^directory = .*|directory = \"$workDir/vendor\"|" "$NIX_BUILD_TOP/.cargo/config.toml"
            (
              umask 000
              mkdir -p "$workDir/src" "$workDir/target"
              touch "$workDir"
              # One build at a time in this directory: devloop's builds of the
              # working tree (home-services devloop/nix-dev-build) run these
              # same steps, and two syncs into src/ would mix their files.
              exec {lock}>>"$workDir/.lock"
              flock "$lock"
              ln -sfn ${cargoDeps} "$workDir/vendor.new" && mv -fT "$workDir/vendor.new" "$workDir/vendor"
              # Nix seeds GCC with the output's hash (-frandom-seed), which
              # differs per commit and in devloop's builds; bindgen reruns on
              # any change to its clang flags, and everything above it with
              # it. A fixed seed keeps builds deterministic and reusable.
              for v in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*-frandom-seed=.*/\1/p'); do
                case ''${!v} in *-frandom-seed=*)
                  export "$v=$(sed 's/-frandom-seed=[^ ]*/-frandom-seed=${name}/g' <<<"''${!v}")" ;;
                esac
              done
              # Zig writes into Ghostty's tree: a writable copy at a fixed path,
              # so cargo doesn't rebuild the engine every time.
              rsync -rc --no-times --no-perms --chmod=a+rwX ${ghosttySrc}/ "$workDir/ghostty/"
              export GHOSTTY_SOURCE_DIR="$workDir/ghostty"
              export GHOSTTY_ZIG_SYSTEM_DIR="${zigDeps}"
              export ZIG_GLOBAL_CACHE_DIR="$workDir/zig-cache"
              rsync -rc --no-times --no-perms --chmod=a+rwX --delete ./ "$workDir/src/"
              export NIX_ENFORCE_PURITY=0
              # mold links several times faster than the default linker.
              export RUSTFLAGS="''${RUSTFLAGS:-} -C link-arg=-fuse-ld=mold"
              cd "$workDir/src"
              # cxx-qt copies its QML exports with fs::copy, which also
              # chmods the destination: that fails on a file left by another
              # nixbld user. The exports are regenerated every build anyway.
              rm -rf "$workDir/target/cxxqt"
              # Build scripts that copy files out of the store (fs::copy keeps
              # the mode, and chmods): any build-script run whose out/ holds a
              # file this user can't write goes, fingerprint
              # included, so cargo reruns it.
              for d in "$workDir"/target/*/build/*; do
                [ -d "$d/out" ] || continue
                if [ -n "$(find "$d/out" -type f ! -writable -print -quit 2>/dev/null)" ]; then
                  # (Zig makes its cache folders 755: one left by another
                  # nixbld user, after a killed build, can't be emptied. Its
                  # parent is writable, so it can still be moved out of the way.)
                  rm -rf "$d" "$(dirname "$(dirname "$d")")/.fingerprint/$(basename "$d")" 2>/dev/null ||
                    mv -f "$d" "$(dirname "$d")/.stale.$(basename "$d").$$"
                fi
              done
              # fs::copy also sets the copy's permissions, which only its owner
              # may do: a build script copying over a file another nixbld user
              # left (tree-sitter's stdlib-symbols.txt) fails even though the
              # file is writable. Copy such files over themselves (mode and
              # times kept) so this user owns them; cheaper than rerunning
              # every build script.
              find "$workDir"/target -path '*/build/*/out/*' -type f ! -user "$(id -u)" -print0 2>/dev/null |
                while IFS= read -r -d "" f; do
                  cp -p "$f" "$f.own" 2>/dev/null && mv -f "$f.own" "$f" || rm -f "$f.own"
                done
              # A build script that copies a read-only file out of the store
              # (libsqlite3-sys's bindgen.rs) leaves a read-only copy, and its next
              # run can't copy over it: make such files writable first.
              find "$workDir"/target -path '*/build/*/out/*' -type f -user "$(id -u)" ! -perm -u+w \
                -exec chmod a+rwX {} + 2>/dev/null || true
              # The dev profile for incremental builds, but optimized as for
              # everyday use (it's the installed app): -O3, no debug info, no
              # debug assertions or overflow checks, whatever Cargo.toml's
              # dev profile says (it's for quick test builds).
              CARGO_PROFILE_DEV_OPT_LEVEL=3 CARGO_PROFILE_DEV_DEBUG=false \
              CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_PROFILE_DEV_OVERFLOW_CHECKS=false \
              CARGO_HOME="$NIX_BUILD_TOP/.cargo" CARGO_TARGET_DIR="$workDir/target" \
                cargo build ${cargoArgs} --offline --locked -j "$NIX_BUILD_CORES"
              find "$workDir/target" -mindepth 1 -user "$(id -u)" ! -perm -o+w -exec chmod a+rwX {} + 2>/dev/null || true
            )
            ln -sfn "$workDir/target" target
            runHook postBuild
          '';

          # The web front end's page (web/, its own Cargo workspace): Rust built
          # for WebAssembly, served by `turbine serve`. In a persistent build
          # folder too, so devloop's builds of the working tree and the
          # system's build of a commit share one compile.
          webDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./web/Cargo.lock; };
          # The fonts Turbine draws with, bundled so it looks the same on any
          # machine (the desktop app loads these; the page is served them):
          # the VGA ROM's 9- and 8-dot faces for the text, UbuntuMono Nerd
          # Font Mono for icons and Powerline's pieces, DejaVu Sans Mono for
          # the symbols the others haven't (▶). Each face: bold, italic too.
          turbineFonts = pkgs.runCommand "turbine-fonts" { } ''
            mkdir -p $out
            cp ${pkgs.ultimate-oldschool-pc-font-pack}/share/fonts/truetype/PxPlus_IBM_VGA_9x16.ttf \
               ${pkgs.ultimate-oldschool-pc-font-pack}/share/fonts/truetype/PxPlus_IBM_VGA_8x16.ttf \
               ${pkgs.nerd-fonts.ubuntu-mono}/share/fonts/truetype/NerdFonts/UbuntuMono/UbuntuMonoNerdFontMono-{Regular,Bold,Italic,BoldItalic}.ttf \
               ${pkgs.dejavu_fonts}/share/fonts/truetype/DejaVuSansMono{,-Bold,-Oblique,-BoldOblique}.ttf \
               $out/
          '';
          webCargo = ''
            runHook preBuild
            workDir=$TMPDIR/cargo-nix-web
            if [ -w /var/tmp/cargo-nix ]; then
              workDir=/var/tmp/cargo-nix/turbine-web
            fi
            sed -i "s|^directory = .*|directory = \"$workDir/vendor\"|" "$NIX_BUILD_TOP/.cargo/config.toml"
            (
              umask 000
              mkdir -p "$workDir/src" "$workDir/target"
              exec {lock}>>"$workDir/.lock"
              flock "$lock"
              ln -sfn ${webDeps} "$workDir/vendor.new" && mv -fT "$workDir/vendor.new" "$workDir/vendor"
              rsync -rc --no-times --no-perms --chmod=a+rwX --delete --exclude target --exclude dist ./ "$workDir/src/"
              export NIX_ENFORCE_PURITY=0
              cd "$workDir/src"
              CARGO_HOME="$NIX_BUILD_TOP/.cargo" CARGO_TARGET_DIR="$workDir/target" \
                cargo build --release --target wasm32-unknown-unknown --offline --locked -j "$NIX_BUILD_CORES"
              find "$workDir/target" -mindepth 1 -user "$(id -u)" ! -perm -o+w -exec chmod a+rwX {} + 2>/dev/null || true
            )
            ln -sfn "$workDir/target" target
            runHook postBuild
          '';
        in
        rec {
          # The page `turbine serve` serves: wasm-bindgen's module and its
          # WebAssembly (nixpkgs' wasm-bindgen-cli is the version web/Cargo.lock pins).
          web = pkgs.rustPlatform.buildRustPackage {
            pname = "turbine-web";
            version = "0.1.0";
            # (web/ alone: the page is built again only when it changes, not
            # with every commit to the rest of Turbine.)
            src = pkgs.lib.fileset.toSource {
              root = ./web;
              fileset = pkgs.lib.fileset.unions [ ./web/src ./web/Cargo.toml ./web/Cargo.lock ];
            };
            cargoDeps = webDeps;
            # wasm-bindgen-cli must match the lock's wasm-bindgen exactly (NixOS 26.11's default is newer).
            nativeBuildInputs = [ (let wb = (pkgs.lib.findFirst (p: p.name == "wasm-bindgen") null (builtins.fromTOML (builtins.readFile ./web/Cargo.lock)).package).version; in pkgs."wasm-bindgen-cli_${builtins.replaceStrings [ "." ] [ "_" ] wb}" or pkgs.wasm-bindgen-cli) pkgs.lld pkgs.rsync pkgs.flock ];
            buildPhase = webCargo;
            installPhase = ''
              runHook preInstall
              mkdir -p $out
              wasm-bindgen --target web --no-typescript --out-dir $out target/wasm32-unknown-unknown/release/turbine_web.wasm
              # The desktop app's fonts, so the page looks as it does.
              mkdir -p $out/fonts
              cp ${turbineFonts}/*.ttf $out/fonts/
              runHook postInstall
            '';
            doCheck = false;
          };

          # Both executables (turbine in the terminal, turbine-app the Qt
          # desktop app) in one cargo run and one build folder: the turbine
          # crate they share compiles once, and devloop's one dev build covers
          # both.
          turbine =
            let qtEnv = qtEnvFor pkgs; in
            pkgs.rustPlatform.buildRustPackage {
              pname = "turbine";
              version = "0.1.0";
              src = pkgs.lib.cleanSource ./.;
              inherit cargoDeps;
              nativeBuildInputs = [ pkgs.rsync pkgs.zig_0_15 pkgs.pkg-config pkgs.qt6.wrapQtAppsHook qtEnv pkgs.mold pkgs.flock ];
              buildInputs = (qtFor pkgs) ++ [ pkgs.libGL qtEnv ];
              # (Qt's setup hook sets QMAKE to qtbase's alone: the merged tree's.)
              preBuild = "export QMAKE=${qtEnv}/bin/qmake";
              buildPhase = persistentCargo "turbine" "--profile dev -p turbine -p turbine-app";
              # Only the desktop app gets Qt's wrapper.
              dontWrapQtApps = true;
              postFixup = "wrapQtApp $out/bin/turbine-app";
              installPhase = ''
                runHook preInstall
                install -Dm755 target/debug/turbine $out/bin/turbine
                install -Dm755 target/debug/turbine-app $out/bin/turbine-app
                # (`turbine serve` finds its page beside the program.)
                mkdir -p $out/share/turbine
                ln -s ${web} $out/share/turbine/web
                # (The fonts it draws with: the desktop app loads them from here.)
                ln -s ${turbineFonts} $out/share/turbine/fonts
                mkdir -p $out/share/applications
                cat > $out/share/applications/turbine.desktop <<DESKTOP
                [Desktop Entry]
                Type=Application
                Name=Turbine
                GenericName=Code Editor
                Comment=A retro DOS-style, AI-first code editor and IDE
                Exec=turbine-app %F
                Icon=accessories-text-editor
                Categories=Development;IDE;TextEditor;
                MimeType=text/plain;
                StartupWMClass=turbine
                DESKTOP
                runHook postInstall
              '';
              doCheck = false;
              meta = {
                description = "A retro DOS-style, AI-first code editor and IDE (terminal and desktop app)";
                license = pkgs.lib.licenses.mit;
                mainProgram = "turbine";
              };
            };
          # (The same package: both executables are in it.)
          turbine-app = turbine;
          default = turbine;
        });

      devShells = forAll (pkgs:
        let qtEnv = qtEnvFor pkgs; in
        {
          default = pkgs.mkShell {
            # Zig 0.15 and git: libghostty-vt-sys builds Ghostty's terminal engine.
            # Qt (qmake) for turbine-app.
            # lld: extensions link for wasm32-unknown-unknown (extensions/build.sh).
            # wasm-bindgen-cli: the web front end's page (web/build.sh).
            packages = with pkgs; [ cargo rustc rustfmt clippy rust-analyzer zig_0_15 git pkg-config qtEnv libGL lld wasm-bindgen-cli ];
            QMAKE = "${qtEnv}/bin/qmake";
            # Link with this shell's compiler: a system clang links against the
            # system glibc and the binary can't load this nixpkgs' Qt.
            "CARGO_TARGET_${pkgs.stdenv.hostPlatform.rust.cargoEnvVarTarget}_LINKER" = "cc";
            shellHook = ''
              export NIX_LDFLAGS="''${NIX_LDFLAGS//"-rpath $out/lib"/}"
            '';
          };
        });
    };
}
