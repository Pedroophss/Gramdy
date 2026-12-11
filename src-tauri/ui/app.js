"use strict";

/* ───────────────────────── backend bridge ─────────────────────────
   Inside Gramdy this is Tauri's invoke. Opened in a plain browser (design preview) a small
   in-memory mock is used instead, so the UI can be developed without the Rust app. */
const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : mockInvoke;

function mockInvoke(cmd, args = {}) {
  const wait = (ms, v) => new Promise((r) => setTimeout(() => r(v), ms));
  mockInvoke.settings = mockInvoke.settings || {
    hotkey: "ctrl+shift+g", language: "", engine: "local", model_id: "qwen2.5-1.5b", gpu: true, system_prompt: "", app_profiles: [], enable_gector: false, hotkey_gector: "ctrl+shift+h", gector_dir: "", spellcheck: true,
    spell_dict: "", base_url: "http://127.0.0.1:11434/v1", model: "qwen2.5:3b", api_key: "", timeout_secs: 60,
  };
  switch (cmd) {
    case "model_status": return wait(20, { gpu: "NVIDIA GeForce RTX 3050 Ti Laptop GPU", downloading: null, models: [
      { id: "qwen2.5-1.5b", name: "Qwen2.5 1.5B (fast)", description: "Small and quick, fine for everyday corrections.", size: 1117320736, license: "Apache-2.0", ready: !!mockInvoke.ready },
      { id: "qwen3-4b", name: "Qwen3 4B (better quality)", description: "Larger and more accurate, especially for other languages. Needs more memory.", size: 2497280256, license: "Apache-2.0", ready: false }] });
    case "download_model": case "cancel_download": case "delete_model": return wait(10);
    case "get_settings": return wait(30, { ...mockInvoke.settings });
    case "save_settings": mockInvoke.settings = { ...args.updated }; return wait(60);
    case "set_hotkeys_paused": return wait(10);
    case "test_connection": return wait(350, { models: ["llama3.2:3b", "qwen2.5:3b"], ms: 12 });
    case "get_autostart": return wait(10, false);
    case "set_autostart": return wait(10);
    case "app_info": return wait(10, { version: "0.1.0", config_dir: "C:\\Users\\you\\AppData\\Roaming\\dev.gramdy.app" });
    case "open_config_folder": return wait(10);
    case "default_prompt": return wait(10, "You are a proofreading engine. (default prompt)");
    case "detect_app": return wait(1500, "slack.exe");
    case "fix_text": {
      const text = args.text;
      const fixed = text
        .replace(/\bme and him goes\b/i, "He and I go").replace(/\bdont\b/gi, "don't").replace(/\btomorow\b/gi, "tomorrow")
        .replace(/\bTheir going\b/, "They're going").replace(/\bits ready\b/, "it's ready").replace(/\bthe the\b/gi, "the");
      return wait(420, { status: fixed === text ? "unchanged" : "fixed", text: fixed, reason: null, ms: 214, model: mockInvoke.settings.model });
    }
    default: return Promise.reject("unknown command " + cmd);
  }
}

/* ───────────────────────── helpers ───────────────────────── */
const $ = (id) => document.getElementById(id);
const MAX_CHARS = 4000;
const DEFAULT_HOTKEY = "ctrl+shift+g";
const DEFAULT_HOTKEY_GECTOR = "ctrl+shift+h";
const EXAMPLES = [
  "me and him goes to the park yesterday. Their going to submit the report tomorow, but I dont think its ready.",
  "Can you please send me the the invoice by friday? I would of called but my phone was dead.",
  "She dont like when people is late to meetings, and the datas shows that sales has increased.",
];

let settings = null;
let saveTimer = null;
let lastFixed = "";

function toast(message, bad = false) {
  const t = $("toast");
  t.textContent = message;
  t.classList.toggle("bad", bad);
  t.classList.add("show");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => t.classList.remove("show"), bad ? 4200 : 1600);
}

const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
const KEY_LABELS = { ctrl: "Ctrl", control: "Ctrl", shift: "Shift", alt: isMac ? "Option" : "Alt", super: isMac ? "Cmd" : "Win", meta: isMac ? "Cmd" : "Win", space: "Space", enter: "Enter", escape: "Esc", tab: "Tab", backspace: "Backspace", delete: "Delete" };
function prettyKey(k) {
  return KEY_LABELS[k] || (k.length === 1 ? k.toUpperCase() : k.charAt(0).toUpperCase() + k.slice(1));
}
function prettyHotkey(s) { return s.split("+").map(prettyKey).join(" + "); }

function renderHotkeyChips() {
  document.querySelectorAll("[data-hotkey]").forEach((el) => {
    el.replaceChildren(...settings.hotkey.split("+").map((k) => Object.assign(document.createElement("kbd"), { textContent: prettyKey(k) })));
  });
}

/* ───────────────────────── language ───────────────────────── */
function applyI18n() {
  document.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
  document.querySelectorAll("[data-i18n-ph]").forEach((el) => { el.placeholder = t(el.dataset.i18nPh); });
  document.querySelectorAll("[data-i18n-aria]").forEach((el) => { el.setAttribute("aria-label", t(el.dataset.i18nAria)); });
  document.querySelectorAll("[data-i18n-html]").forEach((el) => {
    el.innerHTML = t(el.dataset.i18nHtml).replace("{keys}", '<span class="keys" data-hotkey></span>');
  });
  document.title = "Gramdy";
  $("status-text").textContent = t(statusState.key, statusState.vars);
  document.querySelectorAll("#examples .chip").forEach((b, i) => { b.title = t("sample", { n: i + 1 }); });
  if (settings) { renderHotkeyChips(); renderProfiles(); renderConn(); fillEngines(); renderModels(); }
}

function fillEngines() {
  const keep = settings && settings.engine === "http" ? "http" : "local";
  $("engine").replaceChildren(new Option(t("eng_local"), "local"), new Option(t("eng_http"), "http"));
  $("engine").value = keep;
}

function fillLanguages() {
  $("language").replaceChildren(...LANGS.map(([code, name]) => Object.assign(new Option(name, code))));
  $("language").value = currentLang;
}
$("language").addEventListener("change", () => {
  settings.language = $("language").value;
  setLang(settings.language);
  applyI18n();
  save();
});

/* ───────────────────────── navigation ───────────────────────── */
function showPage(name) {
  document.querySelectorAll(".page").forEach((p) => p.classList.toggle("active", p.id === "page-" + name));
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.page === name));
}
document.querySelectorAll(".nav-item").forEach((b) => b.addEventListener("click", () => showPage(b.dataset.page)));

/* ───────────────────────── status / connection ───────────────────────── */
let statusState = { kind: "", key: "st_checking", vars: {} };
function setStatus(kind, key, vars = {}) {
  statusState = { kind, key, vars };
  $("status-dot").className = "dot " + kind;
  $("status-text").textContent = t(key, vars);
}

// Last connection result, kept so it can be re-rendered when the language changes.
let connState = null;
function renderConn() {
  const pill = $("conn-pill"), st = connState;
  if (!st) return;
  pill.classList.remove("hidden");
  if (st.kind === "checking") { pill.className = "pill muted"; pill.textContent = t("checking"); return; }
  if (st.kind === "ok") {
    pill.className = "pill"; pill.textContent = t("connected");
    $("conn-desc").textContent = t(st.n === 1 ? "conn_one" : "conn_many", { n: st.n, ms: st.ms });
    $("model-desc").textContent = t("model_desc");
  } else if (st.kind === "missing") {
    pill.className = "pill warn"; pill.textContent = t("model_missing");
    $("conn-desc").textContent = t("conn_missing", { model: st.model });
    $("model-desc").textContent = t("model_desc_missing", { model: st.model });
  } else {
    pill.className = "pill bad"; pill.textContent = t("not_reachable");
    $("conn-desc").textContent = t("conn_err", { err: st.err });
  }
}

async function checkConnection({ announce = false } = {}) {
  if (localOn()) { renderModels(); return; }
  const btn = $("test");
  btn.disabled = true;
  if (announce) { connState = { kind: "checking" }; renderConn(); }
  try {
    const candidate = { ...settings, ...readForm() };
    const info = await invoke("test_connection", { candidate });
    $("models").replaceChildren(...info.models.map((m) => Object.assign(document.createElement("option"), { value: m })));
    if (info.models.includes(candidate.model)) {
      setStatus("ok", "st_ready", { model: candidate.model });
      connState = { kind: "ok", n: info.models.length, ms: info.ms };
    } else {
      setStatus("warn", "st_missing");
      connState = { kind: "missing", model: candidate.model };
    }
  } catch (e) {
    setStatus("bad", "st_unreachable");
    connState = { kind: "bad", err: String(e).slice(0, 140) };
  } finally {
    renderConn();
    btn.disabled = false;
  }
}

/* ───────────────────────── built-in models ───────────────────────── */
let mstatus = null;          // result of model_status
const dl = {};               // model id -> last progress event

function fmtSize(b) { return b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : Math.round(b / 1e6) + " MB"; }
function fmtSpeed(b) { return b >= 1e6 ? (b / 1e6).toFixed(1) + " MB/s" : Math.round(b / 1e3) + " KB/s"; }
const localOn = () => !settings || settings.engine !== "http";
const currentModel = () => mstatus && (mstatus.models.find((m) => m.id === settings.model_id) || mstatus.models[0]);
const needsModel = () => localOn() && mstatus && !currentModel().ready;

async function refreshModels() {
  try { mstatus = await invoke("model_status"); } catch { return; }
  if (mstatus.downloading && !dl[mstatus.downloading]) dl[mstatus.downloading] = { state: "downloading", downloaded: 0, bytes_per_sec: 0 };
  renderModels();
}

function progressText(p, m) {
  if (p.state === "verifying") return t("verifying");
  const pct = Math.floor((p.downloaded / m.size) * 100);
  return `${pct}% · ${fmtSize(p.downloaded)} / ${fmtSize(m.size)}` + (p.bytes_per_sec ? " · " + fmtSpeed(p.bytes_per_sec) : "");
}
function setBar(bar, p, m) {
  bar.classList.remove("hidden");
  bar.classList.toggle("indet", p.state === "verifying");
  bar.firstElementChild.style.width = p.state === "verifying" ? "" : Math.min(100, (p.downloaded / m.size) * 100) + "%";
}

function renderModels() {
  if (!mstatus || !settings) return;
  $("local-box").classList.toggle("hidden", !localOn());
  $("http-box").classList.toggle("hidden", localOn());
  $("engine").value = localOn() ? "local" : "http";
  $("gpu").checked = settings.gpu;
  $("gpu-desc").textContent = mstatus.gpu ? t("gpu_found", { gpu: mstatus.gpu }) : t("gpu_none");

  const list = $("model-list");
  list.replaceChildren();
  for (const m of mstatus.models) {
    const p = dl[m.id] && ["downloading", "verifying"].includes(dl[m.id].state) ? dl[m.id] : null;
    const row = document.createElement("div");
    row.className = "row";
    const text = document.createElement("div");
    text.className = "row-text";
    text.innerHTML = `<div class="row-title"></div><div class="row-desc"></div>`;
    text.firstChild.textContent = m.name;
    text.lastChild.textContent = m.description + " " + t("model_size", { size: fmtSize(m.size), license: m.license });
    const ctl = document.createElement("div");
    ctl.className = "row-control";
    if (p) {
      const bar = Object.assign(document.createElement("div"), { className: "bar", innerHTML: "<i></i>" });
      setBar(bar, p, m);
      const sub = Object.assign(document.createElement("div"), { className: "row-desc", textContent: progressText(p, m) });
      text.append(bar, sub);
      if (p.state === "downloading") ctl.append(button(t("cancel"), "btn", () => invoke("cancel_download")));
    } else if (m.ready) {
      if (m.id === settings.model_id) ctl.append(Object.assign(document.createElement("span"), { className: "pill", textContent: t("in_use") }));
      else ctl.append(button(t("use_model"), "btn", () => { settings.model_id = m.id; renderModels(); save(); }));
      ctl.append(button(t("remove"), "link", async () => { await invoke("delete_model", { id: m.id }).catch((e) => toast(String(e), true)); refreshModels(); }));
    } else {
      ctl.append(button(t("download"), "btn", () => startDownload(m)));
    }
    row.append(text, ctl);
    list.append(row);
  }

  // first-run card on the Try page
  const cur = currentModel();
  const need = needsModel();
  $("setup").classList.toggle("hidden", !need);
  if (need) {
    const p = dl[cur.id] && ["downloading", "verifying"].includes(dl[cur.id].state) ? dl[cur.id] : null;
    $("setup-desc").textContent = p ? progressText(p, cur) : t("setup_desc", { size: fmtSize(cur.size) });
    if (p) setBar($("setup-bar"), p, cur); else $("setup-bar").classList.add("hidden");
    const btn = $("setup-btn");
    btn.dataset.i18n = p && p.state === "downloading" ? "cancel" : "download";
    btn.textContent = t(btn.dataset.i18n);
    btn.disabled = !!p && p.state === "verifying";
    btn.onclick = () => (p ? invoke("cancel_download") : startDownload(cur));
  }
  if (!need && localOn() && cur) setStatus("ok", "st_ready", { model: cur.name });
  else if (need) setStatus("warn", "st_missing");
}

function button(label, cls, onClick) {
  return Object.assign(document.createElement("button"), { className: cls, textContent: label, onclick: onClick });
}

async function startDownload(m) {
  settings.model_id = m.id;
  dl[m.id] = { state: "downloading", downloaded: 0, bytes_per_sec: 0 };
  try { await invoke("download_model", { id: m.id }); save(); }
  catch (e) { delete dl[m.id]; toast(String(e), true); }
  renderModels();
}

if (tauri && tauri.event) {
  tauri.event.listen("model-progress", (e) => {
    const p = e.payload;
    dl[p.id] = p;
    if (p.state === "error") toast(t("dl_err", { err: p.message || "" }), true);
    else if (p.state === "cancelled") toast(t("dl_cancelled"));
    if (["done", "error", "cancelled"].includes(p.state)) refreshModels(); else renderModels();
  });
}

$("engine").addEventListener("change", () => { settings.engine = $("engine").value; renderModels(); save(); });
$("gpu").addEventListener("change", () => { settings.gpu = $("gpu").checked; save(); });

/* ───────────────────────── settings form ───────────────────────── */
const FIELDS = ["base_url", "model", "api_key", "timeout_secs"];
let DEFAULT_PROMPT = "";

function readForm() {
  return {
    base_url: $("base_url").value.trim(),
    model: $("model").value.trim(),
    api_key: $("api_key").value,
    timeout_secs: Math.min(300, Math.max(5, parseInt($("timeout_secs").value, 10) || 60)),
    enable_gector: $("enable_gector").checked,
    engine: $("engine").value,
    gpu: $("gpu").checked,
    // Stored empty while it equals the default, so future improvements to the default apply.
    system_prompt: $("system_prompt").value.trim() === DEFAULT_PROMPT.trim() ? "" : $("system_prompt").value,
  };
}

function fillForm() {
  FIELDS.forEach((f) => { $(f).value = settings[f]; });
  $("hotkey").textContent = prettyHotkey(settings.hotkey);
  $("hotkey_gector").textContent = prettyHotkey(settings.hotkey_gector);
  $("enable_gector").checked = settings.enable_gector;
  $("system_prompt").value = settings.system_prompt || DEFAULT_PROMPT;
  renderProfiles();
  $("gector-rows").classList.toggle("hidden", !settings.enable_gector);
  renderHotkeyChips();
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 500);
}

async function save() {
  const previous = settings;
  settings = { ...settings, ...readForm() };
  try {
    await invoke("save_settings", { updated: settings });
    toast(t("saved"));
    if (previous.enable_gector !== settings.enable_gector) toast(t("restart_note"));
    checkConnection();
  } catch (e) {
    settings = previous;
    fillForm();
    toast(String(e), true);
  }
}

FIELDS.forEach((f) => $(f).addEventListener("input", scheduleSave));
$("system_prompt").addEventListener("input", scheduleSave);
$("prompt-reset").addEventListener("click", () => { $("system_prompt").value = DEFAULT_PROMPT; scheduleSave(); });

/* ── app prompts ── */
function profileLabel(p) { return p.name.trim() || p.exe || t("new_app"); }

function renderProfiles() {
  const box = $("profiles");
  box.replaceChildren();
  settings.app_profiles.forEach((p, i) => {
    const card = document.createElement("div");
    card.className = "profile";
    card.innerHTML = `
      <div class="row stack">
        <div class="p-head">
          <input class="text" data-k="name" placeholder="${t("ph_name")}" spellcheck="false" aria-label="${t("ph_name")}">
          <label class="switch" title="Enabled"><input type="checkbox" data-k="enabled"><span></span></label>
          <button class="link" data-del>${t("delete")}</button>
        </div>
        <div class="p-exe">
          <span class="p-label">${t("program")}</span>
          <input class="text" data-k="exe" placeholder="slack.exe" spellcheck="false" aria-label="${t("program")}">
          <button class="btn" data-detect>${t("detect")}</button>
        </div>
        <textarea class="area" data-k="prompt" rows="3" placeholder="${t("ph_instr")}" spellcheck="false" aria-label="${t("prompt_title")}"></textarea>
        <div class="p-free">
          <label class="switch"><input type="checkbox" data-k="rewrite"><span></span></label>
          <div><div class="p-label strong">${t("free_mode")}</div><div class="row-desc">${t("free_desc")}</div></div>
        </div>
      </div>`;
    card.querySelectorAll("[data-k]").forEach((el) => {
      const k = el.dataset.k;
      if (el.type === "checkbox") el.checked = p[k]; else el.value = p[k];
      el.addEventListener("input", () => { p[k] = el.type === "checkbox" ? el.checked : el.value; fillTryProfiles(); scheduleSave(); });
    });
    card.querySelector("[data-del]").addEventListener("click", () => {
      settings.app_profiles.splice(i, 1); renderProfiles(); scheduleSave();
    });
    const detect = card.querySelector("[data-detect]");
    detect.addEventListener("click", async () => {
      detect.disabled = true;
      for (let s = 3; s > 0; s--) { detect.textContent = t("detect_wait", { n: s }); await new Promise((r) => setTimeout(r, 1000)); }
      detect.textContent = t("detecting");
      try {
        const exe = await invoke("detect_app", { seconds: 0 });
        p.exe = exe;
        if (!p.name.trim()) p.name = exe.replace(/\.exe$/i, "").replace(/^./, (c) => c.toUpperCase());
        renderProfiles(); scheduleSave();
      } catch (e) { toast(String(e), true); detect.disabled = false; detect.textContent = t("detect"); }
    });
    box.append(card);
  });
  fillTryProfiles();
}
$("profile-add").addEventListener("click", () => {
  settings.app_profiles.push({ name: "", exe: "", prompt: "", enabled: true, rewrite: false });
  renderProfiles();
  $("profiles").lastElementChild.querySelector('[data-k="name"]').focus();
});

function fillTryProfiles() {
  const sel = $("try-profile"), keep = sel.value;
  sel.replaceChildren(new Option(t("default"), ""), ...settings.app_profiles.map((p, i) => new Option(profileLabel(p), String(i))));
  sel.value = [...sel.options].some((o) => o.value === keep) ? keep : "";
  $("try-profile-wrap").classList.toggle("hidden", settings.app_profiles.length === 0);
}
$("enable_gector").addEventListener("change", () => {
  $("gector-rows").classList.toggle("hidden", !$("enable_gector").checked);
  scheduleSave();
});
$("test").addEventListener("click", () => checkConnection({ announce: true }));

$("autostart").addEventListener("change", async (e) => {
  try { await invoke("set_autostart", { enabled: e.target.checked }); toast(t(e.target.checked ? "login_on" : "login_off")); }
  catch (err) { e.target.checked = !e.target.checked; toast(String(err), true); }
});

/* ── shortcut recorder ── */
const CODE_KEYS = { Space: "space", Enter: "enter", Tab: "tab", Backspace: "backspace", Delete: "delete", Insert: "insert", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown", ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
function keyFromEvent(e) {
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3).toLowerCase();
  if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) return e.code.toLowerCase();
  if (CODE_KEYS[e.code]) return CODE_KEYS[e.code];
  // No usable `code` (some input methods): fall back to the produced character.
  if (!e.code || e.code === "Unidentified") {
    if (/^[a-z0-9]$/i.test(e.key)) return e.key.toLowerCase();
    if (/^F([1-9]|1[0-9]|2[0-4])$/i.test(e.key)) return e.key.toLowerCase();
  }
  return null;
}

function recordShortcut(button, field, fallback) {
  button.addEventListener("click", async () => {
    if (button.classList.contains("recording")) return;
    const before = settings[field];
    button.classList.add("recording");
    button.textContent = t("press_new");

    const finish = async (value) => {
      window.removeEventListener("keydown", onKey, true);
      button.removeEventListener("blur", onBlur);
      button.classList.remove("recording");
      if (value && value !== before) {
        settings[field] = value;
        button.textContent = prettyHotkey(value);
        await save();
      } else {
        button.textContent = prettyHotkey(before);
        await invoke("set_hotkeys_paused", { paused: false }).catch(() => {});
      }
      fillForm();
    };
    const onBlur = () => finish(null);
    const onKey = (e) => {
      e.preventDefault(); e.stopPropagation();
      if (e.key === "Escape") return finish(null);
      const key = keyFromEvent(e);
      if (!key) return; // only a modifier so far
      if (!(e.ctrlKey || e.altKey || e.metaKey)) { toast(t("need_mod"), true); return; }
      const mods = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "super"].filter(Boolean);
      finish([...mods, key].join("+"));
    };
    // Listen first, then pause the global shortcuts (so the current combination can be re-recorded).
    window.addEventListener("keydown", onKey, true);
    button.addEventListener("blur", onBlur);
    await invoke("set_hotkeys_paused", { paused: true }).catch(() => {});
  });
}
recordShortcut($("hotkey"), "hotkey");
recordShortcut($("hotkey_gector"), "hotkey_gector");
$("hotkey-reset").addEventListener("click", async () => {
  if (settings.hotkey === DEFAULT_HOTKEY) return;
  settings.hotkey = DEFAULT_HOTKEY;
  await save();
  fillForm();
});

/* ───────────────────────── try it ───────────────────────── */
const input = $("input");

function updateCount() {
  const n = input.value.length;
  $("count").textContent = `${n} / ${MAX_CHARS}`;
  $("count").style.color = n > MAX_CHARS ? "var(--bad)" : "";
}
input.addEventListener("input", updateCount);

const chips = $("examples");
EXAMPLES.forEach((text, i) => {
  const b = Object.assign(document.createElement("button"), { className: "chip", textContent: String(i + 1), type: "button", title: t("sample", { n: i + 1 }) });
  b.addEventListener("click", () => { input.value = text; updateCount(); input.focus(); });
  chips.append(b);
});

$("clear").addEventListener("click", () => { input.value = ""; updateCount(); $("result").classList.add("hidden"); input.focus(); });

/* word-level diff (LCS) → [{op: "eq"|"del"|"ins", text}] */
function diffWords(a, b) {
  const A = a.split(/(\s+)/).filter(Boolean), B = b.split(/(\s+)/).filter(Boolean);
  const n = A.length, m = B.length;
  const lcs = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--)
    lcs[i][j] = A[i] === B[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  const out = [];
  const push = (op, text) => { const last = out[out.length - 1]; if (last && last.op === op) last.text += text; else out.push({ op, text }); };
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (A[i] === B[j]) { push("eq", A[i]); i++; j++; }
    else if (lcs[i + 1][j] >= lcs[i][j + 1]) { push("del", A[i]); i++; }
    else { push("ins", B[j]); j++; }
  }
  while (i < n) push("del", A[i++]);
  while (j < m) push("ins", B[j++]);
  return out;
}

function renderDiff(original, fixed) {
  const body = $("result-body");
  body.replaceChildren(...diffWords(original, fixed).map(({ op, text }) => {
    if (op === "eq") return document.createTextNode(text);
    // whitespace-only edits would render as empty marks; show them plainly
    if (!text.trim()) return document.createTextNode(op === "ins" ? text : "");
    return Object.assign(document.createElement("span"), { className: op, textContent: text });
  }));
}

function setView(view) {
  document.querySelectorAll("#view-seg button").forEach((b) => b.classList.toggle("active", b.dataset.view === view));
  $("result-body").classList.toggle("clean", view === "clean");
}
document.querySelectorAll("#view-seg button").forEach((b) => b.addEventListener("click", () => setView(b.dataset.view)));

const REASONS = {
  "model added commentary": "why_commentary",
  "rewrote too much": "why_rewrote",
  "length changed too much": "why_length",
  "line breaks changed": "why_breaks",
};

async function fixIt() {
  const text = input.value;
  if (!text.trim()) { toast(t("t_type_first"), true); input.focus(); return; }
  if (needsModel()) { toast(t("setup_desc", { size: fmtSize(currentModel().size) }), true); return; }
  const btn = $("fix"), label = btn.querySelector("[data-i18n]");
  btn.disabled = true;
  label.textContent = t("fixing_btn");
  try {
    const profile = $("try-profile").value === "" ? null : Number($("try-profile").value);
    const r = await invoke("fix_text", { text, profile });
    const pill = $("result-pill");
    $("result").classList.remove("hidden");
    lastFixed = r.text;
    renderDiff(text, r.text);
    setView("changes");
    $("result-meta").textContent = `${r.ms} ms · ${r.model}`;
    $("copy").classList.toggle("hidden", r.status !== "fixed");
    $("use").classList.toggle("hidden", r.status !== "fixed");
    $("view-seg").classList.toggle("hidden", r.status !== "fixed");
    if (r.status === "fixed") { pill.className = "pill"; pill.textContent = t("r_fixed"); }
    else if (r.status === "unchanged") { pill.className = "pill muted"; pill.textContent = t("r_unchanged"); }
    else { pill.className = "pill warn"; pill.textContent = t("r_kept"); $("result-meta").textContent += ` · ${REASONS[r.reason] ? t(REASONS[r.reason]) : r.reason}`; }
  } catch (e) {
    toast(String(e), true);
  } finally {
    btn.disabled = false;
    label.textContent = t("fix");
  }
}
$("fix").addEventListener("click", fixIt);
input.addEventListener("keydown", (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); fixIt(); } });

$("copy").addEventListener("click", async () => {
  try { await navigator.clipboard.writeText(lastFixed); toast(t("t_copied")); } catch { toast(t("t_copy_fail"), true); }
});
$("use").addEventListener("click", () => { input.value = lastFixed; updateCount(); $("result").classList.add("hidden"); input.focus(); });

/* ───────────────────────── about ───────────────────────── */
$("open-config").addEventListener("click", () => invoke("open_config_folder"));
document.querySelectorAll("[data-url]").forEach((b) => b.addEventListener("click", () => {
  const url = b.dataset.url;
  if (tauri && tauri.opener) tauri.opener.openUrl(url); else window.open(url, "_blank");
}));

/* ───────────────────────── window buttons ───────────────────────── */
if (tauri) {
  const win = tauri.window.getCurrentWindow();
  $("win-min").addEventListener("click", () => win.minimize());
  $("win-max").addEventListener("click", () => win.toggleMaximize());
  $("win-close").addEventListener("click", () => win.close());
  $("page-try").closest(".app").previousElementSibling.addEventListener("dblclick", (e) => { if (!e.target.closest("button")) win.toggleMaximize(); });
} else {
  document.querySelector(".titlebar").classList.add("hidden");
}

/* ───────────────────────── boot ───────────────────────── */
(async function boot() {
  settings = await invoke("get_settings");
  DEFAULT_PROMPT = await invoke("default_prompt");
  // First run: use the system language (stored, so the tray and the overlay follow it too).
  const firstRun = !settings.language;
  setLang(settings.language || navigator.language);
  fillLanguages();
  fillForm();
  applyI18n();
  await refreshModels();
  if (firstRun) { settings.language = currentLang; invoke("save_settings", { updated: settings }).catch(() => {}); }
  updateCount();
  invoke("get_autostart").then((v) => { $("autostart").checked = v; }).catch(() => {});
  invoke("app_info").then((i) => { $("version").textContent = "v" + i.version; $("config-dir").textContent = i.config_dir; }).catch(() => {});
  checkConnection();
  input.focus();
})();
