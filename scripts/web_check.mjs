import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const site = path.join(root, "site");
const toolDir = process.env.BROWSER_CHECK_DIR;
if (!toolDir) {
  console.log("Set BROWSER_CHECK_DIR to the folder with playwright and @axe-core/playwright.");
  process.exit(1);
}
const need = createRequire(path.join(toolDir, "package.json"));
const { chromium } = need("playwright");
const { AxeBuilder } = need("@axe-core/playwright");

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
  if (names.length < 14) fail(`only ${names.length} controls found`);
  if (names.some((n) => !n)) fail("a control has no name");

  const seen = [];
  await page.locator("body").press("Tab");
  for (let i = 0; i < names.length + 2; i++) {
    const id = await page.evaluate(() => {
      const e = document.activeElement;
      return e === document.body ? "" : e.id || e.textContent.trim() || e.tagName;
    });
    if (id === "" || seen.includes(id)) break;
    seen.push(id);
    await page.keyboard.press("Tab");
  }
  console.log(`  tab order visited: ${seen.length}`);
  if (seen.length !== names.length) fail(`Tab reached ${seen.length} of ${names.length} controls`);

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

  await page.focus("#screen");
  for (const key of ["ArrowRight", "z", "x", "c", "v"]) {
    await page.keyboard.down(key);
    await page.keyboard.up(key);
  }

  await page.click("#pause");
  await page.waitForTimeout(300);
  const frozen = await frames(page);
  await page.waitForTimeout(400);
  if ((await frames(page)) !== frozen) fail("pause did not stop the frames");
  await page.click("#pause");
  await waitFrames(page, frozen + 3);

  await page.click("#rewind");
  await page.waitForTimeout(400);
  await page.click("#rewind");
  await page.click("#fast");
  const before = await frames(page);
  await page.waitForTimeout(500);
  if ((await frames(page)) < before + 8) fail("fast forward is not faster");
  await page.click("#fast");

  await page.click("#demo");
  await page.waitForFunction(() => Number(document.querySelector("#regs dd:last-child").textContent) < 30);

  await page.setInputFiles("#rom", { name: longName, mimeType: "application/octet-stream", buffer: Buffer.alloc(10) });
  await page.waitForFunction(() => document.getElementById("status").textContent.startsWith("Could not load"));
  if (await overflow()) fail("horizontal overflow with a long file name in an error");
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
  for (const part of ["default-src 'none'", "connect-src 'self'"]) {
    if (!csp || !csp.includes(part)) fail(`CSP lacks ${part}`);
  }
  for (const u of foreign) fail(`request to ${u}`);
  console.log(`  console errors: ${errors.length}`);
  for (const e of errors) fail(`console error ${e}`);
  await context.close();
}

selfTest();
if (!fs.existsSync(path.join(site, "pocketcore.wasm"))) {
  execFileSync("bash", [path.join(root, "scripts", "build_web.sh")], { stdio: "inherit" });
}
const server = await serve();
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
const problems = [];
try {
  for (const size of sizes) await checkSize(browser, size, origin, problems);
} catch (e) {
  problems.push(`crash: ${e.message}`);
  console.log(e.stack);
}
await browser.close();
server.close();
console.log(problems.length === 0 ? "RESULT: PASS" : `RESULT: ${problems.length} problems`);
process.exit(problems.length === 0 ? 0 : 1);
