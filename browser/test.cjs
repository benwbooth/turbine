const { chromium } = require("playwright"),
  { spawn } = require("node:child_process"),
  fs = require("node:fs"),
  path = require("node:path"),
  net = require("node:net"),
  os = require("node:os"),
  assert = require("node:assert/strict"),
  { once } = require("node:events");
const live = process.argv.includes("--live");
async function test() {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "turbine-ui-"));
  const token = require("node:crypto").randomUUID();
  let server, browser;
  try {
    let origin = "https://turbine.benwbooth-nixos.duckdns.org";
    if (!live) {
      const sock = net.createServer().listen(0, "127.0.0.1");
      await once(sock, "listening");
      const address = "127.0.0.1:" + sock.address().port;
      sock.close();
      await once(sock, "close");
      origin = "http://" + address;
      server = spawn(
        process.env.TURBINE_TEST_BIN ||
          path.join(os.homedir(), ".local/bin/turbine"),
        ["serve", "--listen", address, "--no-automation"],
        {
          cwd: tmp,
          env: {
            ...process.env,
            HOME: tmp,
            XDG_CONFIG_HOME: tmp,
            XDG_STATE_HOME: tmp,
            XDG_DATA_HOME: tmp,
            TURBINE_WEB_TOKEN: token,
          },
          stdio: "ignore",
        },
      );
      await once(server, "spawn");
      for (let n = 0; n < 150; n++) {
        if (server.exitCode !== null) throw Error("Test server exited");
        if (
          await fetch(origin).then(
            (r) => r.status === 401,
            () => false,
          )
        )
          break;
        await new Promise((r) => setTimeout(r, 100));
      }
    }
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const p = await browser.newPage(),
      errors = [],
      sent = [],
      frames = [];
    p.setDefaultTimeout(10000);
    p.on("pageerror", (e) => {
      errors.push(e.message);
      console.error(e.message);
    });
    p.on("websocket", (ws) => {
      ws.on("framesent", (f) => sent.push(JSON.parse(f.payload)));
      ws.on("framereceived", (f) => frames.push(JSON.parse(f.payload).t));
    });
    assert.equal((await p.goto(origin)).status(), 401);
    await p.waitForSelector("input[type=password]");
    assert.equal(await p.locator("script").count(), 0);
    for (const name of ["benui.js", "turbine.ben.wasm"]) {
      const r = await p.request.get(origin + "/" + name);
      assert.equal(r.status(), 200);
      assert.ok(
        (await r.body()).equals(
          fs.readFileSync(path.join(__dirname, "dist", name)),
        ),
        name,
      );
    }
    if (live) {
      console.log("Public Turbine sign-in and assets passed");
      return;
    }
    await p.fill("input[type=password]", token);
    await p.click("button");
    await p.waitForSelector("#rows .row span");
    assert.ok(frames.includes("frame"));
    assert.ok((await p.locator("#rows").textContent()).trim().length);
    await p.keyboard.press("ArrowDown");
    await p.mouse.click(130, 110);
    await p.mouse.wheel(0, 70);
    await p.locator("#input").evaluate((node) => {
      const d = new DataTransfer();
      d.setData("text/plain", "sample");
      node.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: d,
          bubbles: true,
          cancelable: true,
        }),
      );
    });
    await p.setViewportSize({ width: 700, height: 500 });
    await p.waitForTimeout(400);
    assert.ok(sent.filter((m) => m.t === "size").length >= 2);
    assert.ok(sent.some((m) => m.t === "key" && m.k === "ArrowDown"));
    assert.ok(sent.some((m) => m.t === "mouse" && m.k === "down"));
    assert.ok(sent.some((m) => m.t === "mouse" && m.k === "wheel" && m.dy > 0));
    assert.ok(sent.some((m) => m.t === "paste" && m.s === "sample"));
    assert.deepEqual(errors, []);
    console.log(
      "Turbine token sign-in, editor frames, resize, keys, paste, clicks and wheel passed",
    );
  } finally {
    if (browser) await browser.close();
    if (server?.pid && server.exitCode === null && server.kill())
      await once(server, "exit");
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}
test().catch((e) => {
  console.error(e.message.split("Call log")[0]);
  process.exitCode = 1;
});
