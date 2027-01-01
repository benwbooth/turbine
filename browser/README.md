# Turbine Web

Run `python3 browser/build.py` with BenLang, Clang, wasm-ld, Node and
../home-services/benui (override BENUI_WEB). Rebuild the native turbine
executable to embed the files in browser/dist. TURBINE_WEB_DIR supplies
optional desktop fonts in its fonts subdirectory.

The controller renders the workbench protocol as styled DOM rows and sends
input over a same-origin WebSocket. Browser font fallback and line drawing
can differ from native VGA rendering.

With Playwright and CHROMIUM, run `node browser/test.cjs` to start a
disposable editor using TURBINE_TEST_BIN or ~/.local/bin/turbine. Use
--live to check only the sign-in page and public static assets.
