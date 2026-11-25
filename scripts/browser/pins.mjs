import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";

export function clean(text) {
  return String(text).replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, (c) => `\\u{${c.codePointAt(0).toString(16)}}`);
}

export function lockedVersions(lockFile) {
  const lock = JSON.parse(fs.readFileSync(lockFile, "utf8"));
  const out = new Map();
  for (const [key, entry] of Object.entries(lock.packages)) {
    if (key.startsWith("node_modules/")) out.set(key.slice("node_modules/".length), entry.version);
  }
  if (out.size === 0) throw new Error("the lockfile lists no packages");
  return out;
}

export function pinProblems(toolDir, locked) {
  const need = createRequire(path.join(toolDir, "package.json"));
  const problems = [];
  for (const [name, version] of locked) {
    const folder = path.join(toolDir, "node_modules", name);
    let found;
    try {
      found = JSON.parse(fs.readFileSync(path.join(folder, "package.json"), "utf8")).version;
    } catch {
      problems.push(`${name} is not installed in the tool folder`);
      continue;
    }
    if (found !== version) problems.push(`${name} is ${found}, the lockfile has ${version}`);
    for (const other of locked.keys()) {
      if (fs.existsSync(path.join(folder, "node_modules", other))) problems.push(`${name} holds its own copy of ${other}`);
    }
    try {
      if (!need.resolve(name).startsWith(fs.realpathSync(folder) + path.sep)) problems.push(`${name} loads from outside its folder`);
    } catch {
      problems.push(`${name} does not load`);
    }
  }
  return problems;
}

function quote(text) {
  return clean(`'${text.replaceAll("'", "'\\''")}'`);
}

function real(dir) {
  return fs.existsSync(dir) ? fs.realpathSync(dir) : dir;
}

export function browserHint(toolDir) {
  const cli = path.join(real(toolDir), "node_modules", "playwright", "cli.js");
  return `Run: node ${quote(cli)} install chromium`;
}

export function installHint(toolDir, pinDir) {
  const lines = [];
  if (real(toolDir) !== real(pinDir)) {
    const files = ["package.json", "package-lock.json"].map((f) => quote(path.join(pinDir, f))).join(" ");
    lines.push(`This replaces the two package files in that folder: cp ${files} ${quote(real(toolDir))}`);
  }
  lines.push(`Run: npm ci --prefix ${quote(real(toolDir))}`, browserHint(toolDir));
  return lines.join("\n");
}

function put(folder, name, version, extra = {}, index = true) {
  const dir = path.join(folder, "node_modules", name);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "package.json"), JSON.stringify({ name, version, ...extra }));
  if (index) fs.writeFileSync(path.join(dir, "index.js"), "");
}

function expect(actual, wanted) {
  if (JSON.stringify(actual) !== JSON.stringify(wanted)) {
    throw new Error(`self test failed: wanted ${JSON.stringify(wanted)}, got ${JSON.stringify(actual)}`);
  }
}

export function pinsSelfTest() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), "pins-"));
  try {
    const locked = new Map([["a", "1.0.0"], ["b", "2.0.0"]]);
    const folder = (name) => {
      const dir = path.join(base, name);
      put(dir, "b", "2.0.0");
      return dir;
    };
    const good = folder("good");
    put(good, "a", "1.0.0");
    expect(pinProblems(good, locked), []);
    expect(pinProblems(folder("good/child"), locked), ["a is not installed in the tool folder"]);
    const old = folder("old");
    put(old, "a", "0.9.0");
    expect(pinProblems(old, locked), ["a is 0.9.0, the lockfile has 1.0.0"]);
    const nested = folder("nested");
    put(nested, "a", "1.0.0");
    put(path.join(nested, "node_modules", "a"), "b", "2.0.0");
    expect(pinProblems(nested, locked), ["a holds its own copy of b"]);
    const hollow = folder("good/hollow");
    put(hollow, "a", "1.0.0", {}, false);
    expect(pinProblems(hollow, locked), ["a loads from outside its folder"]);
    const broken = folder("broken");
    put(broken, "a", "1.0.0", { exports: "./gone.js" }, false);
    expect(pinProblems(broken, locked), ["a does not load"]);
    const lockFile = path.join(base, "lock.json");
    const link = path.join(base, "link");
    fs.symlinkSync(good, link);
    const target = fs.realpathSync(good);
    expect(installHint(link, target).split("\n")[0], `Run: npm ci --prefix '${target}'`);
    fs.writeFileSync(lockFile, JSON.stringify({ packages: { "": {}, "node_modules/a": { version: "1.0.0" } } }));
    expect([...lockedVersions(lockFile)], [["a", "1.0.0"]]);
    fs.writeFileSync(lockFile, JSON.stringify({ packages: { "": {} } }));
    let message = "";
    try {
      lockedVersions(lockFile);
    } catch (e) {
      message = e.message;
    }
    expect(message, "the lockfile lists no packages");
  } finally {
    fs.rmSync(base, { recursive: true, force: true });
  }
  const run = "Run: npm ci --prefix '/t'\nRun: node '/t/node_modules/playwright/cli.js' install chromium";
  expect(installHint("/t", "/t"), run);
  expect(installHint("/t", "/p"), `This replaces the two package files in that folder: cp '/p/package.json' '/p/package-lock.json' '/t'\n${run}`);
  expect(browserHint("/a b'\n"), "Run: node '/a b'\\''\\u{a}/node_modules/playwright/cli.js' install chromium");
}
