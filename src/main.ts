import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

// ── DOM refs ──────────────────────────────────────────────────

const $ = (id: string) => document.getElementById(id)!;

const textInput = $("text-input") as HTMLTextAreaElement;
const btnStart = $("btn-start") as HTMLButtonElement;
const btnPause = $("btn-pause") as HTMLButtonElement;
const btnStop = $("btn-stop") as HTMLButtonElement;
const btnFormat = $("btn-format") as HTMLButtonElement;
const wpmMin = $("wpm-min") as HTMLInputElement;
const wpmMax = $("wpm-max") as HTMLInputElement;
const wpmLabel = $("wpm-label") as HTMLSpanElement;
const mistypeSlider = $("mistype") as HTMLInputElement;
const mistypeLabel = $("mistype-label") as HTMLSpanElement;
const statusEl = $("status") as HTMLSpanElement;
const progressPct = $("progress-pct") as HTMLSpanElement;
const progressBar = $("progress-bar") as HTMLDivElement;

const permissionBanner = $("permission-banner") as HTMLDivElement;
const btnOpenSettings = $("btn-open-settings") as HTMLButtonElement;
const btnRecheck = $("btn-recheck") as HTMLButtonElement;

let isPaused = false;
let isRunning = false;
let currentIndex = 0;

// ── Accessibility check ──────────────────────────────────────

const isMac = navigator.userAgent.includes("Mac");
const footerHint = $("footer-hint") as HTMLParagraphElement;

if (isMac) {
  footerHint.textContent =
    "macOS: System Settings > Privacy & Security > Accessibility";
} else {
  footerHint.textContent =
    "If the target app runs as Administrator, run this app as Administrator too";
  // Hide Open Settings button on non-macOS (not applicable)
  btnOpenSettings.style.display = "none";
}

async function checkPermission() {
  const trusted = await invoke<boolean>("check_accessibility");
  permissionBanner.style.display = trusted ? "none" : "flex";
}

btnOpenSettings.addEventListener("click", async () => {
  await invoke("open_accessibility_settings");
});

btnRecheck.addEventListener("click", () => {
  checkPermission();
});

// Check on launch
checkPermission();

// ── Caret helpers ─────────────────────────────────────────────

function parseCaretText(raw: string): { text: string; index: number } {
  const pos = raw.indexOf("^");
  if (pos === -1) return { text: raw, index: 0 };
  return { text: raw.slice(0, pos) + raw.slice(pos + 1), index: pos };
}

function insertCaret(text: string, index: number): string {
  const i = Math.min(Math.max(0, index), text.length);
  return text.slice(0, i) + "^" + text.slice(i);
}

// ── Sliders ───────────────────────────────────────────────────

function syncWpmLabel() {
  let min = +wpmMin.value;
  const max = +wpmMax.value;
  if (min > max) {
    wpmMin.value = String(max);
    min = max;
  }
  wpmLabel.textContent = `${min} \u2013 ${max} WPM`;
}

wpmMin.addEventListener("input", syncWpmLabel);
wpmMax.addEventListener("input", syncWpmLabel);

mistypeSlider.addEventListener("input", () => {
  mistypeLabel.textContent = `${mistypeSlider.value}%`;
});

// ── Speed presets ─────────────────────────────────────────────

document.querySelectorAll(".btn-preset").forEach((el) => {
  el.addEventListener("click", () => {
    const b = el as HTMLElement;
    wpmMin.value = b.dataset.min!;
    wpmMax.value = b.dataset.max!;
    syncWpmLabel();
  });
});

// ── Start ─────────────────────────────────────────────────────

btnStart.addEventListener("click", async () => {
  const raw = textInput.value;
  if (!raw.trim()) return;

  const { text, index } = parseCaretText(raw);
  currentIndex = index;
  setRunning(true);

  // Show caret in read-only textarea
  textInput.value = insertCaret(text, currentIndex);

  try {
    await invoke("start_typing", {
      config: {
        text,
        startIndex: index,
        minWpm: +wpmMin.value,
        maxWpm: +wpmMax.value,
        mistypeChance: +mistypeSlider.value / 100,
      },
    });
  } catch (e) {
    console.error("start_typing failed:", e);
    resetUI();
  }
});

// ── Pause / Resume ────────────────────────────────────────────

btnPause.addEventListener("click", async () => {
  if (!isPaused) {
    // Pause: show caret at current position, make textarea editable
    await invoke("pause_typing");
    isPaused = true;
    btnPause.textContent = "Resume";
    textInput.readOnly = false;

    // Strip any old caret and insert at current position
    const clean = textInput.value.replace(/\^/g, "");
    textInput.value = insertCaret(clean, currentIndex);
  } else {
    // Resume: read caret position from textarea, send updated text + position
    const raw = textInput.value;
    const { text, index } = parseCaretText(raw);
    currentIndex = index;

    textInput.value = insertCaret(text, currentIndex);
    textInput.readOnly = true;

    btnPause.disabled = true;
    btnStop.disabled = true;
    for (let i = 3; i >= 1; i--) {
      statusEl.textContent = `Resuming in ${i}...`;
      await sleep(1000);
    }
    await invoke("resume_typing", { text, startIndex: index });
    isPaused = false;
    btnPause.textContent = "Pause";
    btnPause.disabled = false;
    btnStop.disabled = false;
  }
});

// ── Stop ──────────────────────────────────────────────────────

btnStop.addEventListener("click", async () => {
  await invoke("stop_typing");

  // Strip caret and show clean text
  textInput.value = textInput.value.replace(/\^/g, "");
  resetUI();
});

// ── Remove markdown formatting ────────────────────────────────

btnFormat.addEventListener("click", () => {
  let t = textInput.value;
  t = t.replace(/(\*\*|__)(.*?)\1/g, "$2"); // bold
  t = t.replace(/`{1,3}[^`]*`{1,3}/g, ""); // code
  t = t.replace(/^#+\s*/gm, ""); // headings
  t = t.replace(/\[.*?\]\(.*?\)/g, ""); // links
  textInput.value = t;
});

// ── Backend events ────────────────────────────────────────────

listen<string>("typer-status", (e) => {
  statusEl.textContent = e.payload;
});

listen<number[]>("typer-progress", (e) => {
  if (!isRunning) return;
  const [current, total] = e.payload;
  currentIndex = current;
  const pct = Math.round((current / total) * 100);
  progressPct.textContent = `${pct}%`;
  progressBar.style.width = `${pct}%`;

  // Update caret position in textarea while typing
  if (!isPaused) {
    const clean = textInput.value.replace(/\^/g, "");
    textInput.value = insertCaret(clean, currentIndex);
  }
});

listen("typer-finished", () => {
  // Strip caret on finish
  textInput.value = textInput.value.replace(/\^/g, "");
  resetUI();
});

// ── Auto-pause when user clicks back to this window ───────────

getCurrentWindow().onFocusChanged(({ payload: focused }) => {
  if (focused && isRunning && !isPaused) {
    invoke("pause_typing");
    isPaused = true;
    btnPause.textContent = "Resume";
    textInput.readOnly = false;

    const clean = textInput.value.replace(/\^/g, "");
    textInput.value = insertCaret(clean, currentIndex);
  }
});

// ── Helpers ───────────────────────────────────────────────────

function setRunning(v: boolean) {
  isRunning = v;
  btnStart.disabled = v;
  btnPause.disabled = !v;
  btnStop.disabled = !v;
  textInput.readOnly = v;
  btnFormat.disabled = v;
  progressBar.style.width = "0%";
  progressPct.textContent = "";
}

function resetUI() {
  isRunning = false;
  isPaused = false;
  btnStart.disabled = false;
  btnPause.disabled = true;
  btnPause.textContent = "Pause";
  btnStop.disabled = true;
  textInput.readOnly = false;
  btnFormat.disabled = false;
}

function sleep(ms: number): Promise<void> {
  return new Promise((r) => setTimeout(r, ms));
}
