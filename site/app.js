"use strict";

const WASM_URL = "pocketcore.wasm";
const FETCH_TIMEOUT_MS = 10000;
const FRAME_MS = 1000 / 59.7;
const FAST_FRAMES = 4;
const TIME_SAMPLES = 60;
const WIDTH = 160;
const HEIGHT = 144;
const TILE_W = 128;
const TILE_H = 192;
const REG_COUNT = 14;
const MAX_CATCHUP = 4;

const MESSAGES = {
  1: "The file is too short to be a ROM.",
  2: "The header checksum does not match.",
  3: "The ROM size code in the header is not supported.",
  4: "The RAM size code in the header is not supported.",
  5: "The file length does not match the header.",
  6: "This cartridge type is not supported.",
  7: "The file is too large.",
  8: "Nothing is loaded yet.",
  9: "The rewind buffer is empty.",
  10: "The cartridge could not be read.",
  11: "The demo source is broken.",
  12: "A saved state was refused.",
};

const KEYS = {
  ArrowRight: 1, ArrowLeft: 2, ArrowUp: 4, ArrowDown: 8,
  z: 16, x: 32, c: 64, v: 128,
};

const REG_NAMES = ["A", "F", "B", "C", "D", "E", "H", "L", "SP", "PC", "IME", "HALT", "LOCK", "FRAMES"];

const screen = document.getElementById("screen");
const screenCtx = screen.getContext("2d");
const tilesCanvas = document.getElementById("tiles");
const tilesCtx = tilesCanvas.getContext("2d");
const statusBox = document.getElementById("status");
const frameTimeBox = document.getElementById("frame-time");
const regsBox = document.getElementById("regs");
const fileInput = document.getElementById("rom");
const pauseBtn = document.getElementById("pause");
const rewindBtn = document.getElementById("rewind");
const fastBtn = document.getElementById("fast");
const demoBtn = document.getElementById("demo");

let core = null;
let coreError = "";
let loaded = false;
let broken = false;
let loading = false;
let paused = false;
let rewinding = false;
let fast = false;
let keyMask = 0;
let pointerMask = 0;
let lastTime = 0;
let owed = 0;
let ticks = 0;
let times = [];
const regCells = [];

function setStatus(text) {
  statusBox.textContent = text;
}

function stop(e) {
  broken = true;
  loaded = false;
  setStatus("The core stopped: " + (e && e.message ? e.message : e) + ". Reload the page.");
}

function noCore() {
  setStatus(coreError || "The core is not loaded yet.");
}

function failText(code) {
  return MESSAGES[code] || "Unknown error " + code + ".";
}

function buildRegs() {
  for (const name of REG_NAMES) {
    const dt = document.createElement("dt");
    dt.textContent = name;
    const dd = document.createElement("dd");
    dd.textContent = "-";
    regsBox.append(dt, dd);
    regCells.push(dd);
  }
}

function hex(value, digits) {
  return value.toString(16).toUpperCase().padStart(digits, "0");
}

function drawRegs() {
  const regs = new Uint32Array(core.memory.buffer, core.pc_regs_ptr(), REG_COUNT);
  for (let i = 0; i < REG_COUNT; i++) {
    let text = String(regs[i]);
    if (i < 8) text = hex(regs[i], 2);
    if (i === 8 || i === 9) text = hex(regs[i], 4);
    regCells[i].textContent = text;
  }
}

function drawScreen() {
  const bytes = new Uint8ClampedArray(core.memory.buffer, core.pc_fb_ptr(), WIDTH * HEIGHT * 4);
  screenCtx.putImageData(new ImageData(bytes, WIDTH, HEIGHT), 0, 0);
}

function drawTiles() {
  const bytes = new Uint8ClampedArray(core.memory.buffer, core.pc_tiles_ptr(), TILE_W * TILE_H * 4);
  tilesCtx.putImageData(new ImageData(bytes, TILE_W, TILE_H), 0, 0);
}

function drawFrameTime() {
  if (times.length === 0) return;
  let sum = 0;
  for (const t of times) sum += t;
  const avg = sum / times.length;
  frameTimeBox.textContent = avg.toFixed(2) + " ms per frame, average of the last " + times.length + " runs in this browser.";
}

function sendButtons() {
  if (!core || broken) return;
  try {
    core.pc_buttons(keyMask | pointerMask);
  } catch (e) {
    stop(e);
  }
}

function setToggle(button, on) {
  button.setAttribute("aria-pressed", on ? "true" : "false");
}

function resetToggles() {
  paused = false;
  rewinding = false;
  fast = false;
  setToggle(pauseBtn, false);
  setToggle(rewindBtn, false);
  setToggle(fastBtn, false);
}

function advance() {
  if (rewinding) {
    const code = core.pc_rewind(1);
    if (code !== 0) {
      rewinding = false;
      setToggle(rewindBtn, false);
      setStatus(failText(code));
    }
    drawScreen();
    return;
  }
  if (paused) return;
  const count = fast ? FAST_FRAMES : 1;
  const start = performance.now();
  const code = core.pc_frames(count);
  const spent = performance.now() - start;
  if (code !== 0) {
    setStatus(failText(code));
    return;
  }
  times.push(spent / count);
  if (times.length > TIME_SAMPLES) times.shift();
  drawScreen();
}

function step() {
  advance();
  ticks++;
  if (ticks % 6 === 0) {
    drawRegs();
    drawTiles();
    drawFrameTime();
  }
}

function tick(now) {
  if (broken) return;
  requestAnimationFrame(tick);
  const gap = now - lastTime;
  lastTime = now;
  if (!loaded) return;
  owed += Math.min(gap, 250);
  try {
    for (let n = 0; n < MAX_CATCHUP && owed >= FRAME_MS; n++) {
      owed -= FRAME_MS;
      step();
    }
  } catch (e) {
    stop(e);
    return;
  }
  if (owed >= FRAME_MS) owed = 0;
}

function started(text) {
  loaded = true;
  resetToggles();
  times = [];
  owed = 0;
  sendButtons();
  drawScreen();
  drawRegs();
  drawTiles();
  setStatus(text);
}

function loadDemo() {
  if (!core) {
    noCore();
    return;
  }
  if (broken || loading) return;
  try {
    const code = core.pc_load_demo();
    if (code !== 0) {
      setStatus(failText(code));
      return;
    }
    started("Demo program is running.");
  } catch (e) {
    stop(e);
  }
}

async function loadFile(file) {
  if (!core) {
    noCore();
    fileInput.value = "";
    return;
  }
  if (broken) return;
  if (loading) {
    setStatus("Another file is still loading.");
    return;
  }
  loading = true;
  try {
    await readFile(file);
  } catch (e) {
    stop(e);
  } finally {
    loading = false;
    fileInput.value = "";
  }
}

async function readFile(file) {
  if (file.size > core.pc_rom_cap()) {
    setStatus("The file is larger than " + core.pc_rom_cap() + " bytes.");
    return;
  }
  let buffer;
  try {
    buffer = await file.arrayBuffer();
  } catch (e) {
    setStatus("The file could not be read.");
    return;
  }
  const target = new Uint8Array(core.memory.buffer, core.pc_rom_ptr(), core.pc_rom_cap());
  target.set(new Uint8Array(buffer));
  const code = core.pc_load(buffer.byteLength);
  if (code !== 0) {
    setStatus("Could not load " + file.name + ": " + failText(code));
    return;
  }
  started("Loaded " + file.name + " (" + buffer.byteLength + " bytes).");
}

function pressOn(button, bit) {
  pointerMask |= bit;
  button.dataset.down = "1";
  sendButtons();
}

function pressOff(button, bit) {
  pointerMask &= ~bit;
  delete button.dataset.down;
  sendButtons();
}

function wirePad() {
  for (const button of document.querySelectorAll("[data-bit]")) {
    const bit = Number(button.dataset.bit);
    button.addEventListener("pointerdown", (e) => {
      button.setPointerCapture(e.pointerId);
      pressOn(button, bit);
    });
    for (const name of ["pointerup", "pointercancel", "lostpointercapture"]) {
      button.addEventListener(name, () => pressOff(button, bit));
    }
    button.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      pressOn(button, bit);
    });
    button.addEventListener("keyup", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      pressOff(button, bit);
    });
    button.addEventListener("blur", () => pressOff(button, bit));
    button.addEventListener("contextmenu", (e) => e.preventDefault());
  }
}

function keyBit(e) {
  if (e.ctrlKey || e.metaKey || e.altKey) return 0;
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  return KEYS[key] || 0;
}

function wireKeys() {
  screen.addEventListener("keydown", (e) => {
    const bit = keyBit(e);
    if (!bit) return;
    e.preventDefault();
    keyMask |= bit;
    sendButtons();
  });
  screen.addEventListener("keyup", (e) => {
    const bit = keyBit(e);
    if (!bit) return;
    keyMask &= ~bit;
    sendButtons();
  });
  screen.addEventListener("blur", () => {
    keyMask = 0;
    sendButtons();
  });
}

function wireToggle(button, get, set) {
  button.addEventListener("click", () => {
    set(!get());
    setToggle(button, get());
  });
}

function wireControls() {
  wireToggle(pauseBtn, () => paused, (v) => { paused = v; });
  wireToggle(rewindBtn, () => rewinding, (v) => { rewinding = v; });
  wireToggle(fastBtn, () => fast, (v) => { fast = v; });
  demoBtn.addEventListener("click", loadDemo);
  fileInput.addEventListener("change", () => {
    const file = fileInput.files[0];
    if (file) loadFile(file);
  });
}

async function loadCore() {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), FETCH_TIMEOUT_MS);
  try {
    const response = await fetch(WASM_URL, { signal: controller.signal });
    if (!response.ok) throw new Error("HTTP " + response.status);
    const bytes = await response.arrayBuffer();
    const result = await WebAssembly.instantiate(bytes, {});
    core = result.instance.exports;
    loadDemo();
  } catch (e) {
    const why = e.name === "AbortError" ? "it took longer than " + FETCH_TIMEOUT_MS / 1000 + " seconds" : e.message;
    coreError = "The core could not be loaded: " + why + ".";
    setStatus(coreError);
  } finally {
    clearTimeout(timer);
  }
}

setStatus("Loading the core.");
buildRegs();
wirePad();
wireKeys();
wireControls();
requestAnimationFrame((now) => {
  lastTime = now;
  requestAnimationFrame(tick);
});
loadCore();
