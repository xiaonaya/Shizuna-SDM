/**
 * Shizuna Bridge — options page.
 * Auto-saves to chrome.storage.local; the service worker reacts to changes.
 */

const DEFAULTS = {
  port: 7845,
  secret: "",
  enabled: true,
  captureCookies: false,
};

const SITE_ORIGINS = ["*://*/*"];
const SECRET_RE = /^[0-9a-f]{64}$/i;

/** 主题 id → 中文显示名，与桌面端 src/lib/theme.ts 保持一致 */
const THEME_NAMES = {
  "stillwater-dark": "子夜青",
  "stillwater-light": "清晨青",
  "midnight-ember": "极夜星火",
  "frosted-zenith": "长昼蓝",
};

const ui = {
  port: document.getElementById("port"),
  secret: document.getElementById("secret"),
  enabled: document.getElementById("enabled"),
  captureCookies: document.getElementById("captureCookies"),
  reveal: document.getElementById("reveal"),
  paste: document.getElementById("paste"),
  test: document.getElementById("test"),
  testResult: document.getElementById("testResult"),
  status: document.getElementById("status"),
  statusText: document.getElementById("statusText"),
  themeChip: document.getElementById("themeChip"),
  cookieHint: document.getElementById("cookieHint"),
  saveState: document.getElementById("saveState"),
};

const COOKIE_HINT =
  "开启后浏览器会请求“访问所有网站”的权限，仅用于读取当前下载地址的 Cookie。扩展不会上传任何数据，也不与外网通信。";

let saveTimer = null;
let savedTimer = null;

/** 首帧先用上次同步到的主题，避免白/黑闪一下 */
const cachedTheme = localStorage.getItem("sdm-theme");
if (cachedTheme && THEME_NAMES[cachedTheme]) {
  document.documentElement.dataset.theme = cachedTheme;
}

init().catch((err) => {
  console.error("[shizuna] options init failed", err);
});

async function init() {
  const stored = await chrome.storage.local.get(DEFAULTS);
  const cfg = { ...DEFAULTS, ...stored };
  ui.port.value = String(cfg.port);
  ui.secret.value = cfg.secret;
  ui.enabled.checked = !!cfg.enabled;
  ui.captureCookies.checked = !!cfg.captureCookies;

  bind();
  updateCookieHint();
  void silentProbe(cfg);
  void syncTheme(cfg.port);
  setInterval(() => {
    const port = Number(ui.port.value) || DEFAULTS.port;
    void syncTheme(port);
  }, 6000);
}

/** 从桌面端读取当前主题并套用，跟随软件换肤 */
async function syncTheme(port) {
  try {
    const res = await fetch(`http://127.0.0.1:${port}/v1/ping`, {
      method: "GET",
      cache: "no-store",
      signal: AbortSignal.timeout(2000),
    });
    if (!res.ok) return;
    const data = await res.json();
    const id = data && data.theme;
    if (!id || !THEME_NAMES[id]) return;
    if (document.documentElement.dataset.theme !== id) {
      document.documentElement.dataset.theme = id;
    }
    localStorage.setItem("sdm-theme", id);
    ui.themeChip.textContent = `跟随软件 · ${THEME_NAMES[id]}`;
    ui.themeChip.dataset.theme = id;
  } catch {
    /* 桌面端没开就保持当前外观 */
  }
}

function bind() {
  ui.port.addEventListener("input", scheduleSave);
  ui.secret.addEventListener("input", scheduleSave);
  ui.enabled.addEventListener("change", scheduleSave);
  ui.captureCookies.addEventListener("change", onCookieToggle);

  ui.reveal.addEventListener("click", () => {
    const showing = ui.secret.type === "text";
    ui.secret.type = showing ? "password" : "text";
    ui.reveal.textContent = showing ? "显示" : "隐藏";
  });

  ui.paste.addEventListener("click", async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text) {
        ui.secret.value = text.trim();
        scheduleSave();
      }
    } catch {
      ui.secret.focus();
      ui.secret.select();
    }
  });

  ui.test.addEventListener("click", () => {
    void testConnection();
  });
}

function readForm() {
  const port = Number(ui.port.value);
  const portOk = Number.isInteger(port) && port >= 1 && port <= 65535;
  const secret = ui.secret.value.trim();
  const secretOk = secret === "" || SECRET_RE.test(secret);
  return {
    port,
    portOk,
    secret,
    secretOk,
    enabled: ui.enabled.checked,
    captureCookies: ui.captureCookies.checked,
  };
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    void save();
  }, 240);
}

async function save() {
  const form = readForm();
  ui.port.classList.toggle("invalid", !form.portOk);
  ui.secret.classList.toggle("invalid", !form.secretOk);

  if (!form.portOk) {
    setSaveState("端口需在 1–65535 之间", "bad");
    return;
  }
  if (!form.secretOk) {
    setSaveState("Secret 应为 64 位十六进制", "bad");
    return;
  }

  await chrome.storage.local.set({
    port: form.port,
    secret: form.secret,
    enabled: form.enabled,
    captureCookies: form.captureCookies,
  });
  setSaveState("已保存", "saved");
}

function setSaveState(text, tone) {
  ui.saveState.textContent = text;
  ui.saveState.dataset.tone = tone || "";
  clearTimeout(savedTimer);
  if (tone === "saved") {
    savedTimer = setTimeout(() => {
      ui.saveState.textContent = "修改会自动保存";
      ui.saveState.dataset.tone = "";
    }, 1800);
  }
}

async function onCookieToggle() {
  if (!ui.captureCookies.checked) {
    updateCookieHint();
    scheduleSave();
    return;
  }
  try {
    const has = await chrome.permissions.contains({ origins: SITE_ORIGINS });
    if (has) {
      updateCookieHint();
      scheduleSave();
      return;
    }
    const granted = await chrome.permissions.request({ origins: SITE_ORIGINS });
    if (!granted) {
      ui.captureCookies.checked = false;
      setSaveState("未授权站点访问，无法携带 Cookie", "bad");
    }
  } catch (err) {
    ui.captureCookies.checked = false;
    console.warn("[shizuna] permission request failed", err);
    setSaveState("权限请求失败，已关闭 Cookie 捕获", "bad");
  }
  updateCookieHint();
  scheduleSave();
}

function updateCookieHint() {
  ui.cookieHint.textContent = ui.captureCookies.checked
    ? "已允许读取站点 Cookie，仅用于随下载请求发送到本机 SDM。可在浏览器扩展设置中随时撤销。"
    : COOKIE_HINT;
}

async function silentProbe(cfg) {
  if (!cfg.secret) {
    setStatus("idle", "待配置");
    return;
  }
  const result = await ping(cfg.port, cfg.secret);
  if (result === "ok") setStatus("ok", "已连接");
  else if (result === "auth") setStatus("bad", "密钥错误");
  else setStatus("bad", "未连接");
}

async function testConnection() {
  const form = readForm();
  if (!form.portOk) {
    setTest("端口无效", "bad");
    return;
  }
  ui.test.disabled = true;
  setTest("检测中…", "");
  try {
    const result = await ping(form.port, form.secret);
    if (result === "ok") {
      setTest("✓ 已连接 · 密钥有效", "ok");
      setStatus("ok", "已连接");
      void syncTheme(form.port);
    } else if (result === "auth") {
      setTest("✕ Secret 不正确", "bad");
      setStatus("bad", "密钥错误");
    } else {
      setTest("✕ 无法连接 · 请确认 SDM 正在运行且端口一致", "bad");
      setStatus("bad", "未连接");
    }
  } finally {
    ui.test.disabled = false;
  }
}

/** @returns {Promise<"ok"|"auth"|"down">} */
async function ping(port, secret) {
  try {
    const res = await fetch(`http://127.0.0.1:${port}/v1/ping`, {
      method: "GET",
      headers: secret ? { "X-SDM-Secret": secret } : {},
      cache: "no-store",
      signal: AbortSignal.timeout(2500),
    });
    if (res.ok) return "ok";
    if (res.status === 401) return "auth";
    return "down";
  } catch {
    return "down";
  }
}

function setTest(text, tone) {
  ui.testResult.textContent = text;
  ui.testResult.dataset.tone = tone || "";
}

function setStatus(state, text) {
  ui.status.dataset.state = state;
  ui.statusText.textContent = text;
}
