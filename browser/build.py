from pathlib import Path
import tempfile, subprocess, shutil, os, re, sys

here = Path(__file__).resolve().parent
bridge = Path(os.getenv("BENUI_WEB", here.parent.parent / "home-services" / "benui"))
out = here / "dist"
out.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    shutil.copy(here / "shell.ben", tmp)
    subprocess.run(
        [
            shutil.which("ben") or Path.home() / ".local/bin/ben",
            "lang",
            "build",
            "shell.ben",
            "shell",
        ],
        cwd=tmp,
        check=True,
    )
    page = subprocess.check_output([Path(tmp) / "shell"], cwd=tmp, text=True)
    body = re.sub(' style="[^"]*"', "", page.split("<body>")[1].split("<script")[0])
    body = re.sub(
        '<input [^>]*id="input"[^>]*>',
        '<textarea id="input" aria-label="Turbine keyboard" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"></textarea>',
        body,
    )
    assert "<textarea" in body
    body = body.replace('id="status"', 'id="status" role="status"')
    subprocess.run(
        [
            sys.executable,
            bridge / "compile.py",
            out / "turbine.ben.wasm",
            here / "app.ben",
        ],
        check=True,
    )
    css = (here / "style.css").read_text()
    (out / "index.html").write_text(
        f"""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><title>Turbine</title><link rel="icon" href="/icon.svg"><style>{css}</style><body>{body}<script type="module" src="/benui.js" data-wasm="/turbine.ben.wasm"></script>"""
    )
