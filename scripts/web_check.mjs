import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { browserHint, clean, installHint, lockedVersions, pinProblems, pinsSelfTest } from "./browser/pins.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const site = path.join(root, "site");
const pinDir = path.join(root, "scripts", "browser");
const toolDir = path.resolve(process.env.BROWSER_CHECK_DIR || pinDir);
let chromium;
let AxeBuilder;

function loadTools() {
  try {
    const problems = pinProblems(toolDir, lockedVersions(path.join(pinDir, "package-lock.json")));
    if (problems.length > 0) throw new Error(problems.join("\n"));
    const need = createRequire(path.join(toolDir, "package.json"));
    ({ chromium } = need("playwright"));
    ({ AxeBuilder } = need("@axe-core/playwright"));
  } catch (e) {
    console.log("Browser packages did not load:");
    console.log(e.message.split("\n").map(clean).join("\n"));
    console.log(installHint(toolDir, pinDir));
    process.exit(1);
  }
}

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const sizes = [
  { name: "desktop", width: 1366, height: 900 },
  { name: "phone", width: 390, height: 844 },
];
const longName = "a-very-long-file-name-".repeat(8) + ".gb";

export function foreignRequests(urls, origin) {
  return urls.filter((u) => !u.startsWith(origin + "/") && !u.startsWith("data:"));
}

function selfTest() {
  const origin = "http://127.0.0.1:1";
  const bad = foreignRequests([origin + "/a", "https://example.com/x", "http://127.0.0.1:2/a"], origin);
  if (bad.length !== 2) throw new Error("self test failed: foreign requests not found");
  if (foreignRequests([origin + "/a", origin + "/b.wasm"], origin).length !== 0) throw new Error("self test failed: same origin flagged");
}

function romWithHeader() {
  const rom = Buffer.alloc(0x8000);
  let sum = 0;
  for (let i = 0x134; i <= 0x14c; i++) sum = (sum - rom[i] - 1) & 0xff;
  rom[0x14d] = sum;
  return rom;
}

function serve() {
  const server = http.createServer((req, res) => {
    const name = req.url === "/" ? "index.html" : decodeURIComponent(req.url.split("?")[0]).replace(/^\/+/, "");
    const file = path.join(site, name);
    if (!file.startsWith(site + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404);
      res.end("not found");
      return;
    }
    res.writeHead(200, { "Content-Type": types[path.extname(file)] || "application/octet-stream" });
    res.end(fs.readFileSync(file));
  });
  return new Promise((resolve) => {
    server.listen(Number(process.env.WEB_CHECK_PORT || 0), "127.0.0.1", () => resolve(server));
  });
}

const expectedOrder = ["screen", "pause", "rewind", "fast", "demo", "rom", "Up", "Left", "Right", "Down", "B", "A", "Select", "Start"];
const bytes = (n) => Buffer.alloc(n);

function u32(n) {
  const out = [];
  do {
    let b = n & 0x7f;
    n >>>= 7;
    if (n) b |= 0x80;
    out.push(b);
  } while (n);
  return out;
}

function i32(n) {
  const out = [];
  for (;;) {
    const b = n & 0x7f;
    n >>= 7;
    if ((n === 0 && !(b & 0x40)) || (n === -1 && (b & 0x40))) {
      out.push(b);
      return out;
    }
    out.push(b | 0x80);
  }
}

function section(id, body) {
  return [id, ...u32(body.length), ...body];
}

function trapModule(trapIn) {
  const text = (t) => [...u32(t.length), ...Buffer.from(t)];
  const zero = [0x41, 0x00];
  const funcs = [
    ["pc_rom_cap", 0, [0x41, ...i32(8388608)]],
    ["pc_load_demo", 0, zero],
    ["pc_frames", 1, trapIn === "frames" ? [0x00] : zero],
    ["pc_rewind", 1, trapIn === "rewind" ? [0x00] : zero],
    ["pc_buttons", 2, []],
    ["pc_fb_ptr", 0, zero],
    ["pc_tiles_ptr", 0, zero],
    ["pc_regs_ptr", 0, zero],
    ["pc_rom_ptr", 0, zero],
    ["pc_load", 1, zero],
  ];
  const types = [[0x60, 0, 1, 0x7f], [0x60, 1, 0x7f, 1, 0x7f], [0x60, 1, 0x7f, 0]];
  const exports = funcs.map(([name], i) => [...text(name), 0x00, ...u32(i)]);
  exports.push([...text("memory"), 0x02, 0x00]);
  const code = funcs.map(([, , body]) => {
    const inner = [0x00, ...body, 0x0b];
    return [...u32(inner.length), ...inner];
  });
  const vec = (items) => [...u32(items.length), ...items.flat()];
  return Buffer.from([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    ...section(1, vec(types)),
    ...section(3, vec(funcs.map(([, t]) => [t]))),
    ...section(5, vec([[0x00, 0x02]])),
    ...section(7, vec(exports)),
    ...section(10, vec(code)),
  ]);
}

async function reg(page, index) {
  return (await page.locator("#regs dd").nth(index).textContent()).trim();
}

async function waitReg(page, index, text) {
  await page.waitForFunction(
    ([i, t]) => document.querySelectorAll("#regs dd")[i].textContent.trim() === t,
    [index, text],
    { timeout: 5000 }
  );
}

async function frames(page) {
  const text = await page.locator("#regs dd").last().textContent();
  return Number(text);
}

async function waitFrames(page, atLeast) {
  await page.waitForFunction(
    (n) => Number(document.querySelector("#regs dd:last-child").textContent) >= n,
    atLeast,
    { timeout: 15000 }
  );
}

async function checkSize(browser, size, origin, problems) {
  const context = await browser.newContext({ viewport: { width: size.width, height: size.height }, hasTouch: size.name === "phone" });
  const page = await context.newPage();
  const errors = [];
  const urls = [];
  const methods = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => {
    urls.push(r.url());
    methods.push(r.method());
  });
  const fail = (text) => {
    problems.push(`${size.name}: ${text}`);
    console.log(`  FAIL ${text}`);
  };
  console.log(`== ${size.name} ${size.width}x${size.height}`);

  await page.goto(origin + "/", { waitUntil: "networkidle" });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Demo program is running"), null, { timeout: 15000 });
  await waitFrames(page, 3);
  const overflow = async () => page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  if (await overflow()) fail("horizontal overflow after load");
  const axe = await new AxeBuilder({ page }).analyze();
  for (const v of axe.violations) fail(`axe ${v.impact} ${v.id} (${v.nodes.length})`);
  console.log(`  axe violations: ${axe.violations.length}`);

  const names = await page.locator("button, input, canvas[tabindex]").evaluateAll((els) =>
    els.map((e) => e.getAttribute("aria-label") || (e.labels && e.labels[0] && e.labels[0].textContent) || e.textContent.trim())
  );
  console.log(`  controls found: ${names.length}`);
  if (names.some((n) => !n)) fail("a control has no name");
  const small = await page.locator("button").evaluateAll((els) =>
    els.filter((e) => {
      const r = e.getBoundingClientRect();
      return r.width < 44 || r.height < 44;
    }).map((e) => e.textContent.trim())
  );
  if (small.length > 0) fail(`touch targets under 44 px: ${small.join(", ")}`);
  const frameText = (await page.textContent("#frame-time")).trim();
  if (!/^\d+\.\d+ ms per frame, average of the last \d+ runs in this browser\.$/.test(frameText)) fail(`frame time text: ${frameText}`);

  const seen = [];
  await page.locator("body").press("Tab");
  for (let i = 0; i < expectedOrder.length + 2; i++) {
    const id = await page.evaluate(() => {
      const e = document.activeElement;
      return e === document.body ? "" : e.id || e.textContent.trim() || e.tagName;
    });
    if (id === "" || seen.includes(id)) break;
    seen.push(id);
    await page.keyboard.press("Tab");
  }
  console.log(`  tab order: ${seen.join(" > ")}`);
  if (seen.join(",") !== expectedOrder.join(",")) fail(`Tab order is ${seen.join(",")}, expected ${expectedOrder.join(",")}`);

  const toggles = ["pause", "rewind", "fast"];
  for (const id of toggles) {
    await page.focus("#" + id);
    for (const key of ["Enter", "Space"]) {
      await page.keyboard.press(key);
      const on = await page.getAttribute("#" + id, "aria-pressed");
      if (on !== "true") fail(`${id} ${key} did not turn on`);
      await page.keyboard.press(key);
      const off = await page.getAttribute("#" + id, "aria-pressed");
      if (off !== "false") fail(`${id} ${key} did not turn off`);
    }
  }

  const pads = await page.locator("[data-bit]").count();
  for (let i = 0; i < pads; i++) {
    const button = page.locator("[data-bit]").nth(i);
    await button.focus();
    await page.keyboard.down("Space");
    if ((await button.getAttribute("data-down")) !== "1") fail(`pad button ${i} not held on Space down`);
    await page.keyboard.up("Space");
    if ((await button.getAttribute("data-down")) !== null) fail(`pad button ${i} not released on Space up`);
    await page.keyboard.down("Enter");
    if ((await button.getAttribute("data-down")) !== "1") fail(`pad button ${i} not held on Enter down`);
    await page.keyboard.up("Enter");
  }
  console.log(`  pad buttons: ${pads}`);

  await waitReg(page, 2, "EF");
  await page.focus("#screen");
  await page.keyboard.down("ArrowRight");
  await waitReg(page, 2, "EE").catch(() => fail("ArrowRight did not reach the machine"));
  await page.keyboard.press("Tab");
  await waitReg(page, 2, "EF").catch(() => fail("Tab did not release a held key"));
  await page.keyboard.up("ArrowRight");
  await page.focus("#pause");
  await page.keyboard.down("ArrowLeft");
  await page.waitForTimeout(300);
  if ((await reg(page, 2)) !== "EF") fail("a key reached the machine without focus on the screen");
  await page.keyboard.up("ArrowLeft");
  await page.focus("#screen");
  await page.keyboard.down("ArrowDown");
  await waitReg(page, 2, "E7").catch(() => fail("ArrowDown did not reach the machine"));
  await page.keyboard.up("ArrowDown");
  await waitReg(page, 2, "EF");
  const statusBefore = await page.textContent("#status");
  await page.keyboard.press("Escape");
  const afterEscape = await page.evaluate(() => ({
    id: document.activeElement.id,
    pressed: [...document.querySelectorAll("[aria-pressed]")].map((e) => e.getAttribute("aria-pressed")).join(","),
  }));
  if (afterEscape.id !== "screen") fail("Escape moved the focus");
  if (afterEscape.pressed !== "false,false,false") fail(`Escape changed a toggle: ${afterEscape.pressed}`);
  if ((await page.textContent("#status")) !== statusBefore) fail("Escape changed the status");
  await page.locator('[data-bit="4"]').hover();
  await page.mouse.down();
  await waitReg(page, 2, "EB").catch(() => fail("the on-screen Up button did not reach the machine"));
  await page.mouse.up();
  await waitReg(page, 2, "EF").catch(() => fail("the on-screen Up button stayed held"));

  await page.click("#pause");
  await page.waitForTimeout(300);
  const frozen = await frames(page);
  await page.waitForTimeout(400);
  if ((await frames(page)) !== frozen) fail("pause did not stop the frames");
  await page.click("#pause");
  await waitFrames(page, frozen + 3);

  await page.click("#demo");
  await page.click("#fast");
  const before = await frames(page);
  await page.waitForTimeout(500);
  if ((await frames(page)) < before + 8) fail("fast forward is not faster");
  await waitFrames(page, 400);
  await page.click("#fast");
  await page.click("#pause");
  await page.waitForTimeout(300);
  const full = await frames(page);
  const started = Date.now();
  await page.click("#rewind");
  await page.waitForFunction(() => document.getElementById("status").textContent === "The rewind buffer is empty.", null, { timeout: 10000 });
  const spent = Date.now() - started;
  await page.waitForTimeout(300);
  const back = await frames(page);
  console.log(`  rewind: ${full} to ${back} frames in ${spent} ms`);
  if (full - back < 300 || full - back > 360) fail(`rewind went back ${full - back} frames, expected 300 to 360`);
  if (spent < 400 || spent > 3000) fail(`rewind took ${spent} ms, expected 400 to 3000`);
  if ((await page.getAttribute("#rewind", "aria-pressed")) !== "false") fail("rewind stayed on after the buffer emptied");
  await page.click("#pause");
  await waitFrames(page, back + 3);

  await page.click("#demo");
  await page.waitForFunction(() => Number(document.querySelector("#regs dd:last-child").textContent) < 30);

  await page.setInputFiles("#rom", { name: longName, mimeType: "application/octet-stream", buffer: bytes(10) });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Could not load"));
  if ((await page.inputValue("#rom")) !== "") fail("the file input was not cleared after a load");
  if (await overflow()) fail("horizontal overflow with a long file name in an error");

  await page.focus("#demo");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.getElementById("status").textContent === "Demo program is running.");
  await page.setInputFiles("#rom", { name: "small.gb", mimeType: "application/octet-stream", buffer: bytes(10) });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Could not load"));
  await page.focus("#demo");
  await page.keyboard.press("Space");
  await page.waitForFunction(() => document.getElementById("status").textContent === "Demo program is running.");

  for (const key of ["Enter", "Space"]) {
    await page.focus("#rom");
    const [chooser] = await Promise.all([page.waitForEvent("filechooser", { timeout: 5000 }).catch(() => null), page.keyboard.press(key)]);
    if (!chooser) {
      fail(`${key} on the file input did not open the chooser`);
      continue;
    }
    await chooser.setFiles({ name: "small.gb", mimeType: "application/octet-stream", buffer: bytes(10) });
    await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Could not load"));
    await page.focus("#demo");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.getElementById("status").textContent === "Demo program is running.");
  }

  await page.setInputFiles("#rom", { name: "big.gb", mimeType: "application/octet-stream", buffer: bytes(8 * 1024 * 1024 + 1) });
  await page.waitForFunction(() => document.getElementById("status").textContent === "The file is larger than 8388608 bytes.");
  if ((await page.inputValue("#rom")) !== "") fail("the file input was not cleared after a large file");
  await page.evaluate(() => {
    const original = File.prototype.arrayBuffer;
    window.restoreRead = () => { File.prototype.arrayBuffer = original; };
    File.prototype.arrayBuffer = function () {
      return new Promise((resolve) => { window.releaseRead = () => resolve(original.call(this)); });
    };
  });
  await page.setInputFiles("#rom", { name: "one.gb", mimeType: "application/octet-stream", buffer: romWithHeader() });
  await page.setInputFiles("#rom", { name: "two.gb", mimeType: "application/octet-stream", buffer: romWithHeader() });
  await page.waitForFunction(() => document.getElementById("status").textContent === "Another file is still loading.", null, { timeout: 5000 })
    .catch(() => fail("a second file during a slow read was not refused"));
  await page.evaluate(() => { window.restoreRead(); window.releaseRead(); });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Loaded one.gb"), null, { timeout: 5000 })
    .catch(() => fail("the first file did not finish loading"));
  await page.setInputFiles("#rom", { name: longName, mimeType: "application/octet-stream", buffer: romWithHeader() });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Loaded"));
  await waitFrames(page, 3);
  if (await overflow()) fail("horizontal overflow with a long file name loaded");
  const axe2 = await new AxeBuilder({ page }).analyze();
  for (const v of axe2.violations) fail(`axe after load ${v.impact} ${v.id}`);

  const foreign = foreignRequests(urls, origin);
  console.log(`  requests: ${urls.length}, to other hosts: ${foreign.length}`);
  if (urls.length === 0) fail("no requests recorded");
  if (methods.some((m) => m !== "GET")) fail("a request is not a GET");
  const csp = await page.getAttribute('meta[http-equiv="Content-Security-Policy"]', "content");
  for (const part of ["default-src 'none'", "connect-src 'self'", "img-src 'self' data:"]) {
    if (!csp || !csp.includes(part)) fail(`CSP lacks ${part}`);
  }
  for (const u of foreign) fail(`request to ${u}`);
  console.log(`  console errors: ${errors.length}`);
  for (const e of errors) fail(`console error ${e}`);
  await context.close();
}

async function failureCase(browser, size, origin, problems, name, setup, expect) {
  const context = await browser.newContext({ viewport: { width: size.width, height: size.height } });
  const page = await context.newPage();
  const fail = (text) => {
    problems.push(`${size.name}: ${name}: ${text}`);
    console.log(`  FAIL ${name}: ${text}`);
  };
  const status = () => page.textContent("#status");
  try {
    await setup(page);
    await page.waitForFunction((t) => document.getElementById("status").textContent.startsWith(t), expect, { timeout: 15000 });
    if (name !== "trap in frames" && name !== "trap in rewind") {
      await page.click("#demo");
      if (!(await status()).startsWith(expect)) fail(`Load demo hid the message: ${await status()}`);
      await page.setInputFiles("#rom", { name: "a.gb", mimeType: "application/octet-stream", buffer: bytes(10) });
      if (!(await status()).startsWith(expect)) fail(`the file picker hid the message: ${await status()}`);
      if ((await page.inputValue("#rom")) !== "") fail("the file input was not cleared");
    }
  } catch (e) {
    fail(e.message.split("\n")[0]);
  }
  await context.close();
  console.log(`  case ${name}: done`);
}

async function slowLoad(browser, size, origin, problems) {
  const context = await browser.newContext({ viewport: { width: size.width, height: size.height } });
  const page = await context.newPage();
  await page.route("**/pocketcore.wasm", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 2000));
    await route.continue();
  });
  await page.goto(origin + "/");
  await page.waitForFunction(() => document.getElementById("status").textContent === "Demo program is running.", null, { timeout: 15000 });
  await page.waitForTimeout(100);
  const count = await frames(page);
  console.log(`  slow load: ${count} frames 100 ms after start`);
  if (count > 12) {
    problems.push(`${size.name}: slow load: ${count} frames in the first 100 ms, expected at most 12`);
    console.log("  FAIL slow load burst");
  }
  await context.close();
}

async function failureCases(browser, size, origin, problems) {
  console.log(`== ${size.name} failure cases`);
  const wasmUrl = "**/pocketcore.wasm";
  await failureCase(browser, size, origin, problems, "wasm 404", async (page) => {
    await page.route(wasmUrl, (route) => route.fulfill({ status: 404, body: "no" }));
    await page.goto(origin + "/");
  }, "The core could not be loaded: HTTP 404");
  await failureCase(browser, size, origin, problems, "wasm not a module", async (page) => {
    await page.route(wasmUrl, (route) => route.fulfill({ status: 200, contentType: "application/wasm", body: "nope" }));
    await page.goto(origin + "/");
  }, "The core could not be loaded");
  await failureCase(browser, size, origin, problems, "wasm timeout", async (page) => {
    await page.clock.install();
    await page.route(wasmUrl, () => {});
    await page.goto(origin + "/", { waitUntil: "domcontentloaded" });
    await page.clock.fastForward(11000);
  }, "The core could not be loaded: it took longer than 10 seconds");
  await slowLoad(browser, size, origin, problems);
  for (const where of ["frames", "rewind"]) {
    await failureCase(browser, size, origin, problems, `trap in ${where}`, async (page) => {
      await page.route(wasmUrl, (route) => route.fulfill({ status: 200, contentType: "application/wasm", body: trapModule(where) }));
      await page.goto(origin + "/");
      await page.waitForFunction(() => document.getElementById("status").textContent === "Demo program is running.");
      if (where === "rewind") await page.click("#rewind");
    }, "The core stopped: ");
  }
}

selfTest();
pinsSelfTest();
loadTools();
if (!fs.existsSync(path.join(site, "pocketcore.wasm"))) {
  execFileSync("bash", [path.join(root, "scripts", "build_web.sh")], { stdio: "inherit" });
}
const server = await serve();
const origin = `http://127.0.0.1:${server.address().port}`;
let browser;
try {
  browser = await chromium.launch();
} catch (e) {
  console.log(`Browser did not start: ${clean(e.message.split("\n")[0])}`);
  console.log(browserHint(toolDir));
  process.exit(1);
}
const problems = [];
try {
  for (const size of sizes) {
    await checkSize(browser, size, origin, problems);
    await failureCases(browser, size, origin, problems);
  }
} catch (e) {
  problems.push(`crash: ${e.message}`);
  console.log(e.stack);
}
await browser.close();
server.close();
console.log(problems.length === 0 ? "RESULT: PASS" : `RESULT: ${problems.length} problems`);
process.exit(problems.length === 0 ? 0 : 1);
