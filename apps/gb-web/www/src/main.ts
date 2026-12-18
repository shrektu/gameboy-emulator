import "./style.css";

import { WebAudioOutput } from "./audio.ts";
import { InputController } from "./input.ts";
import init, { type Button, Emulator } from "./pkg/gb_web.js";
import { backupSave, loadSave, storeSave, whenWritesSettled } from "./storage.ts";

const SCREEN_WIDTH = 160;
const SCREEN_HEIGHT = 144;
const MS_PER_SEC = 1000;
const DEFAULT_SAMPLE_RATE = 48_000;
const HEX_RADIX = 16;
const HEX_PAD_LEN = 2;
const HIDDEN_SAVE_RETRY_DELAY_MS = 1000;
const HIDDEN_SAVE_RETRY_ATTEMPTS = 3;
const COLORIZE_STORAGE_KEY = "colorize-monochrome";
const COLORIZE_ENABLED = "1";

const canvas = document.getElementById("screen") as HTMLCanvasElement;
const ctx2d = canvas.getContext("2d")!;
const statusEl = document.getElementById("status") as HTMLParagraphElement;
const loadBtn = document.getElementById("load-btn") as HTMLButtonElement;
const romInput = document.getElementById("rom-input") as HTMLInputElement;
const pauseBtn = document.getElementById("pause-btn") as HTMLButtonElement;
const exportBtn = document.getElementById("export-btn") as HTMLButtonElement;
const importBtn = document.getElementById("import-btn") as HTMLButtonElement;
const saveInput = document.getElementById("save-input") as HTMLInputElement;
const colorizeInput = document.getElementById("colorize-input") as HTMLInputElement;

const audio = new WebAudioOutput();
const input = new InputController();
const imageData = ctx2d.createImageData(SCREEN_WIDTH, SCREEN_HEIGHT);

interface ImportTarget {
  emu: Emulator;
  rom: Uint8Array;
  hash: string;
  colorize: boolean;
}

interface LoadedGame {
  emu: Emulator;
  romHash: string;
  warning: string;
}

let emulator: Emulator | null = null;
let currentRom: Uint8Array | null = null;
let currentRomHash = "";
let currentColorize = false;
let pendingImportTarget: ImportTarget | null = null;
let userPaused = false;
let rafId: number | null = null;
let loadGeneration = 0;
let sessionBusy = false;
let saveFailureShown = false;
let sessionQueue: Promise<void> = Promise.resolve();
const pendingPersists = new Set<Promise<boolean>>();

loadBtn.disabled = true;

const wasmReady: Promise<boolean> = (async () => {
  if (!window.isSecureContext) {
    setStatus("This page needs HTTPS or localhost.");
    return false;
  }
  try {
    await init();
    loadBtn.disabled = false;
    return true;
  } catch (err) {
    setStatus(`Could not start the emulator: ${String(err)}`);
    return false;
  }
})();

colorizeInput.checked = readColorizePreference();
colorizeInput.addEventListener("change", () => {
  writeColorizePreference(colorizeInput.checked);
});
colorizeInput.addEventListener("click", (event) => {
  blurOnPointerClick(colorizeInput, event);
});

audio.setStateChangeHandler((running) => {
  emulator?.setAudioActive(running);
});

function readColorizePreference(): boolean {
  try {
    return localStorage.getItem(COLORIZE_STORAGE_KEY) === COLORIZE_ENABLED;
  } catch {
    return false;
  }
}

function writeColorizePreference(enabled: boolean): void {
  try {
    if (enabled) {
      localStorage.setItem(COLORIZE_STORAGE_KEY, COLORIZE_ENABLED);
    } else {
      localStorage.removeItem(COLORIZE_STORAGE_KEY);
    }
  } catch {
    return;
  }
}

function setStatus(text: string): void {
  statusEl.textContent = text;
}

function unixSecsNow(): number {
  return Date.now() / MS_PER_SEC;
}

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const copy = new Uint8Array(bytes);
  const digest = await crypto.subtle.digest("SHA-256", copy);
  const view = new Uint8Array(digest);
  return Array.from(view, (b) => b.toString(HEX_RADIX).padStart(HEX_PAD_LEN, "0")).join("");
}

function setEmulatorButton(button: Button, pressed: boolean): void {
  emulator?.setButton(button, pressed);
}

function updateControls(hasBattery: boolean): void {
  pauseBtn.disabled = false;
  exportBtn.disabled = !hasBattery;
  importBtn.disabled = !hasBattery;
  pauseBtn.textContent = userPaused ? "Resume" : "Pause";
}

function persistSaveAsync(emu: Emulator, romHash: string, bytes: Uint8Array): Promise<boolean> {
  const promise = storeSave(romHash, bytes)
    .then(() => {
      if (emulator === emu && saveFailureShown) {
        saveFailureShown = false;
        setStatus(emu.title() || "Loaded");
      }
      return true;
    })
    .catch((err: unknown) => {
      emu.saveFailed();
      if (emulator === emu) {
        saveFailureShown = true;
        setStatus(`Save failed: ${String(err)}`);
      }
      return false;
    });
  const tracked = promise.finally(() => {
    pendingPersists.delete(tracked);
  });
  pendingPersists.add(tracked);
  return tracked;
}

async function settlePendingPersists(): Promise<void> {
  while (pendingPersists.size > 0) {
    await Promise.all(pendingPersists);
  }
}

function sleepMs(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function flushHiddenWithRetries(): Promise<void> {
  const targetEmu = emulator;
  if (!targetEmu) {
    return;
  }
  for (let attempt = 0; attempt < HIDDEN_SAVE_RETRY_ATTEMPTS; attempt += 1) {
    await settlePendingPersists();
    if (!document.hidden || sessionBusy || emulator !== targetEmu) {
      return;
    }
    if (await flushCurrentSave()) {
      return;
    }
    if (attempt + 1 < HIDDEN_SAVE_RETRY_ATTEMPTS) {
      await sleepMs(HIDDEN_SAVE_RETRY_DELAY_MS);
    }
  }
}

function flushCurrentSave(): Promise<boolean> {
  if (!emulator || !currentRomHash) {
    return Promise.resolve(true);
  }
  const bytes = emulator.flushSave(performance.now(), unixSecsNow());
  if (bytes) {
    return persistSaveAsync(emulator, currentRomHash, bytes);
  }
  return Promise.resolve(true);
}

function frameLoop(): void {
  if (!emulator) {
    rafId = null;
    return;
  }
  if (!emulator.isPaused()) {
    input.poll(setEmulatorButton);
  }
  if (emulator.run(performance.now(), audio.queuedFrames())) {
    input.frameEmulated();
    imageData.data.set(emulator.frame());
    ctx2d.putImageData(imageData, 0, 0);
  }
  const samples = emulator.takeAudio();
  if (samples.length > 0 && audio.isRunning()) {
    audio.push(samples);
  }
  if (currentRomHash) {
    const bytes = emulator.pollSave(performance.now(), unixSecsNow());
    if (bytes) {
      persistSaveAsync(emulator, currentRomHash, bytes);
    }
  }
  rafId = requestAnimationFrame(frameLoop);
}

function stopLoop(): void {
  if (rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
}

function startLoop(): void {
  stopLoop();
  rafId = requestAnimationFrame(frameLoop);
}

function canRun(): boolean {
  return emulator !== null && !userPaused && !document.hidden && !sessionBusy;
}

function resumeAudioOnly(): void {
  if (!canRun() || !emulator) {
    return;
  }
  if (audio.isRunning()) {
    emulator.setAudioActive(true);
    return;
  }
  const current = emulator;
  void audio.resume().then((ok) => {
    if (emulator === current && canRun()) {
      current.setAudioActive(ok);
    }
  });
}

function resumeIfAllowed(): void {
  if (!canRun() || !emulator) {
    return;
  }
  if (emulator.isPaused()) {
    input.resync();
    emulator.setPaused(false, performance.now(), unixSecsNow());
  }
  resumeAudioOnly();
}

function runExclusive(op: () => Promise<void>): void {
  const next = sessionQueue.then(async () => {
    sessionBusy = true;
    const outgoing = emulator;
    stopLoop();
    if (outgoing) {
      outgoing.setPaused(true, performance.now(), unixSecsNow());
    }
    try {
      await op();
    } finally {
      sessionBusy = false;
      if (outgoing && emulator === outgoing && document.hidden) {
        void flushHiddenWithRetries();
      }
      resumeIfAllowed();
      if (emulator) {
        startLoop();
      }
    }
  });
  sessionQueue = next.catch(() => undefined);
}

function createEmulator(
  romBytes: Uint8Array,
  saveBytes: Uint8Array | undefined,
  sampleRate: number,
  colorize: boolean,
): Emulator {
  const nowMs = performance.now();
  const emu = new Emulator(romBytes, saveBytes, sampleRate, nowMs, unixSecsNow(), colorize);
  emu.setPaused(true, nowMs, unixSecsNow());
  return emu;
}

function installEmulator(nextEmu: Emulator, statusNote: string): void {
  emulator = nextEmu;
  saveFailureShown = false;
  audio.clear();
  input.resync();
  setStatus(`${nextEmu.title() || "Loaded"}${statusNote}`);
  releaseControlFocus();
}

function reportLoadFailure(myGen: number, text: string): void {
  if (myGen === loadGeneration) {
    setStatus(text);
  }
}

async function restoreBatteryGame(
  freshEmu: Emulator,
  romBytes: Uint8Array,
  sampleRate: number,
  myGen: number,
  colorize: boolean,
): Promise<LoadedGame | null> {
  let romHash: string;
  try {
    romHash = await sha256Hex(romBytes);
  } catch (err) {
    reportLoadFailure(myGen, `Failed to hash ROM: ${String(err)}`);
    return null;
  }
  if (myGen !== loadGeneration) {
    return null;
  }

  let existingSave: Uint8Array | undefined;
  try {
    existingSave = await loadSave(romHash);
  } catch (err) {
    reportLoadFailure(myGen, `Could not read the save: ${String(err)}`);
    return null;
  }
  if (myGen !== loadGeneration) {
    return null;
  }
  if (!existingSave) {
    return { emu: freshEmu, romHash, warning: "" };
  }

  try {
    const emu = createEmulator(romBytes, existingSave, sampleRate, colorize);
    return { emu, romHash, warning: "" };
  } catch (err) {
    try {
      await backupSave(romHash, existingSave);
    } catch (backupErr) {
      reportLoadFailure(myGen, `Could not back up the unreadable save: ${String(backupErr)}`);
      return null;
    }
    return { emu: freshEmu, romHash, warning: ` (${String(err)}; backed up old save)` };
  }
}

async function loadRomFile(file: File, myGen: number): Promise<void> {
  if (!(await wasmReady) || myGen !== loadGeneration) {
    return;
  }
  const flushPromise = flushCurrentSave();
  let romBytes: Uint8Array;
  try {
    romBytes = new Uint8Array(await file.arrayBuffer());
  } catch (err) {
    setStatus(`Failed to read the ROM file: ${String(err)}`);
    return;
  }
  if (myGen !== loadGeneration) {
    return;
  }

  await settlePendingPersists();
  if (myGen !== loadGeneration) {
    return;
  }
  await flushPromise;
  const retryFlushed = await flushCurrentSave();
  if (myGen !== loadGeneration) {
    return;
  }
  if (!retryFlushed) {
    setStatus("Could not save the current game: save write failed");
    return;
  }

  const sampleRate = await audio.init().catch(() => DEFAULT_SAMPLE_RATE);
  if (myGen !== loadGeneration) {
    return;
  }
  const colorize = colorizeInput.checked;
  let freshEmu: Emulator;
  try {
    freshEmu = createEmulator(romBytes, undefined, sampleRate, colorize);
  } catch (err) {
    setStatus(`Failed to load ROM: ${String(err)}`);
    return;
  }
  const game = freshEmu.hasBattery()
    ? await restoreBatteryGame(freshEmu, romBytes, sampleRate, myGen, colorize)
    : { emu: freshEmu, romHash: "", warning: "" };
  if (!game || myGen !== loadGeneration) {
    return;
  }

  currentRom = romBytes;
  currentRomHash = game.romHash;
  currentColorize = colorize;
  userPaused = false;
  game.emu.setAudioActive(false);
  updateControls(game.emu.hasBattery());
  installEmulator(game.emu, game.warning);
}

async function importSave(file: File, target: ImportTarget): Promise<void> {
  if (emulator !== target.emu) {
    setStatus("Import cancelled: another ROM was loaded");
    return;
  }
  try {
    const saveBytes = new Uint8Array(await file.arrayBuffer());
    await whenWritesSettled();
    const sampleRate = await audio.init().catch(() => DEFAULT_SAMPLE_RATE);
    const nextEmu = createEmulator(target.rom, saveBytes, sampleRate, target.colorize);
    await storeSave(target.hash, saveBytes);
    nextEmu.setAudioActive(audio.isRunning());
    installEmulator(nextEmu, " (imported save)");
  } catch (err) {
    setStatus(`Import failed: ${String(err)}`);
  }
}

function handleRomFile(file: File): void {
  const myGen = ++loadGeneration;
  runExclusive(() => loadRomFile(file, myGen));
}

function releaseControlFocus(): void {
  const active = document.activeElement;
  if (active instanceof HTMLButtonElement || active instanceof HTMLInputElement) {
    active.blur();
  }
}

function blurOnPointerClick(control: HTMLElement, event: MouseEvent): void {
  if (event.detail !== 0) {
    control.blur();
  }
}

loadBtn.addEventListener("click", (event) => {
  blurOnPointerClick(loadBtn, event);
  romInput.click();
});

importBtn.addEventListener("click", (event) => {
  blurOnPointerClick(importBtn, event);
  if (!emulator || !currentRom || !currentRomHash) {
    return;
  }
  pendingImportTarget = {
    emu: emulator,
    rom: currentRom,
    hash: currentRomHash,
    colorize: currentColorize,
  };
  saveInput.click();
});

romInput.addEventListener("change", () => {
  const file = romInput.files?.[0];
  romInput.value = "";
  if (file) {
    handleRomFile(file);
  }
});

window.addEventListener("dragover", (event) => {
  event.preventDefault();
});

window.addEventListener("drop", (event) => {
  event.preventDefault();
  const file = event.dataTransfer?.files[0];
  if (file) {
    handleRomFile(file);
  }
});

pauseBtn.addEventListener("click", (event) => {
  blurOnPointerClick(pauseBtn, event);
  if (!emulator) {
    return;
  }
  userPaused = !userPaused;
  const nowMs = performance.now();
  if (userPaused) {
    emulator.setPaused(true, nowMs, unixSecsNow());
    if (!sessionBusy) {
      void flushCurrentSave();
    }
    void audio.suspend();
    input.releaseAll(setEmulatorButton);
  } else {
    resumeIfAllowed();
  }
  updateControls(emulator.hasBattery());
});

exportBtn.addEventListener("click", (event) => {
  blurOnPointerClick(exportBtn, event);
  if (!emulator) {
    return;
  }
  const bytes = emulator.exportSave(unixSecsNow());
  if (!bytes) {
    return;
  }
  const blob = new Blob([new Uint8Array(bytes)], { type: "application/octet-stream" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  const rawTitle = emulator.title().replace(/[^A-Za-z0-9 _-]/g, "_");
  link.download = `${rawTitle || "game"}.sav`;
  link.click();
  URL.revokeObjectURL(url);
});

saveInput.addEventListener("change", () => {
  const file = saveInput.files?.[0];
  saveInput.value = "";
  const target = pendingImportTarget;
  pendingImportTarget = null;
  if (!file || !target) {
    return;
  }
  runExclusive(() => importSave(file, target));
});

window.addEventListener("pointerdown", resumeAudioOnly);
window.addEventListener("keydown", resumeAudioOnly);

document.addEventListener("visibilitychange", () => {
  if (sessionBusy || !emulator) {
    return;
  }
  const nowMs = performance.now();
  if (document.hidden) {
    emulator.setPaused(true, nowMs, unixSecsNow());
    void flushHiddenWithRetries();
    void audio.suspend();
    input.releaseAll(setEmulatorButton);
  } else {
    resumeIfAllowed();
  }
});

window.addEventListener("pagehide", () => {
  if (!sessionBusy) {
    void flushCurrentSave();
  }
});

await wasmReady;
