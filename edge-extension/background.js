/**
 * Shizuna Bridge — MV3 service worker.
 *
 * A silent bridge: it never downloads, never rewrites requests, and never
 * shows UI. It cancels only the downloads it is about to hand off, then
 * restores them through the browser if the hand-off cannot complete.
 *
 * Protocol: POST http://127.0.0.1:<port>/v1/enqueue
 *           header X-SDM-Secret + body { url, filename, referer, cookie, secret }
 */

const DEFAULTS = {
  port: 7845,
  secret: "",
  enabled: true,
  captureCookies: false,
};

const BADGE_ON = "●";
const BADGE_ERR = "!";
const BADGE_COLOR = "#2e8f9b";
const BADGE_ERR_COLOR = "#b5893c";
const PING_TIMEOUT_MS = 450;
const POST_TIMEOUT_MS = 1500;
const MAX_RECENT = 200;

/** @type {{port:number, secret:string, enabled:boolean, captureCookies:boolean}} */
let cfg = { ...DEFAULTS };
const recent = new Map(); // download id -> timestamp

const cfgReady = loadConfig();

async function loadConfig() {
  try {
    const stored = await chrome.storage.local.get(DEFAULTS);
    cfg = { ...DEFAULTS, ...stored };
  } catch (err) {
    console.warn("[shizuna] settings unavailable", err);
  }
  await updateBadge();
  return cfg;
}

chrome.storage.onChanged.addListener((changes, area) => {
  if (area !== "local") return;
  let touched = false;
  for (const key of Object.keys(DEFAULTS)) {
    if (key in changes) {
      cfg[key] = changes[key].newValue;
      touched = true;
    }
  }
  if (touched) void updateBadge();
});

chrome.runtime.onInstalled.addListener(() => {
  void loadConfig();
});
chrome.runtime.onStartup.addListener(() => {
  void loadConfig();
});
chrome.action.onClicked.addListener(() => {
  void chrome.runtime.openOptionsPage();
});

chrome.downloads.onCreated.addListener((item) => {
  void handleCreated(item);
});

async function handleCreated(item) {
  let cancelled = false;
  try {
    if (!item || typeof item.id !== "number") return;
    if (!item.url || !/^https?:/i.test(item.url)) return;
    // Never re-capture a download we just restored via the browser.
    if (item.byExtensionId === chrome.runtime.id) return;
    if (recent.has(item.id)) return;

    await cfgReady;
    if (!cfg.enabled || !cfg.secret) return; // browser keeps its own download

    remember(item.id);

    // 1) stop the browser copy immediately
    cancelled = true;
    await cancelAndErase(item.id);

    // 2) can we reach the desktop app with the configured secret?
    const healthy = await ping(cfg.port, cfg.secret);
    if (!healthy) {
      await restore(item);
      return;
    }

    // 3) collect context, 4) hand off
    const payload = await buildPayload(item);
    const accepted = await enqueue(cfg.port, payload, cfg.secret);
    if (!accepted) {
      await restore(item);
    }
  } catch (err) {
    console.warn("[shizuna] hand-off failed", err);
    if (cancelled) {
      try {
        await restore(item);
      } catch {
        /* nothing else we can do; never interrupt with a dialog */
      }
    }
    void flashError();
  }
}

function remember(id) {
  if (recent.size >= MAX_RECENT) recent.clear();
  recent.set(id, Date.now());
}

async function cancelAndErase(id) {
  try {
    await chrome.downloads.cancel(id);
  } catch {
    /* already gone */
  }
  try {
    await chrome.downloads.erase({ id });
  } catch {
    /* history entry already gone */
  }
}

async function ping(port, secret) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), PING_TIMEOUT_MS);
  try {
    const res = await fetch(`http://127.0.0.1:${port}/v1/ping`, {
      method: "GET",
      headers: secret ? { "X-SDM-Secret": secret } : {},
      cache: "no-store",
      signal: controller.signal,
    });
    return res.ok;
  } catch {
    return false;
  } finally {
    clearTimeout(timer);
  }
}

async function buildPayload(item) {
  const filename = basename(item.filename || "");
  let cookie = "";
  if (cfg.captureCookies) {
    try {
      const list = await chrome.cookies.getAll({ url: item.url });
      cookie = list.map((c) => `${c.name}=${c.value}`).join("; ");
    } catch (err) {
      // No site permission: proceed without cookies, never interrupt.
      console.debug("[shizuna] cookie read skipped", err);
    }
  }
  return {
    url: item.url,
    filename,
    referer: item.referrer || "",
    cookie,
    userAgent: navigator.userAgent,
    totalBytes: item.totalBytes > 0 ? item.totalBytes : 0,
  };
}

async function enqueue(port, payload, secret) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), POST_TIMEOUT_MS);
  try {
    const res = await fetch(`http://127.0.0.1:${port}/v1/enqueue`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-SDM-Secret": secret,
      },
      body: JSON.stringify({ ...payload, secret }),
      signal: controller.signal,
    });
    if (res.status === 202) return true;
    console.warn("[shizuna] enqueue rejected", res.status);
    return false;
  } catch (err) {
    console.warn("[shizuna] enqueue failed", err);
    return false;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Restore the browser's own download. Chrome attaches cookies itself, so the
 * file is never lost even when SDM is closed, slow, or misconfigured.
 */
async function restore(item) {
  await flashError();
  if (!item || !item.url) return;
  const filename = basename(item.filename || "");
  try {
    const options = { url: item.url, conflictAction: "uniquify" };
    if (filename) options.filename = filename;
    await chrome.downloads.download(options);
  } catch (err) {
    console.warn("[shizuna] restore failed, retrying without filename", err);
    try {
      await chrome.downloads.download({
        url: item.url,
        conflictAction: "uniquify",
      });
    } catch (err2) {
      console.error("[shizuna] restore unavailable", err2);
    }
  }
}

function basename(path) {
  if (!path) return "";
  const normalized = path.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

async function updateBadge() {
  const on = cfg.enabled && !!cfg.secret;
  try {
    await chrome.action.setBadgeBackgroundColor({ color: BADGE_COLOR });
    await chrome.action.setBadgeText({ text: on ? BADGE_ON : "" });
  } catch {
    /* action not ready yet */
  }
}

async function flashError() {
  try {
    await chrome.action.setBadgeBackgroundColor({ color: BADGE_ERR_COLOR });
    await chrome.action.setBadgeText({ text: BADGE_ERR });
    setTimeout(() => {
      void updateBadge();
    }, 4000);
  } catch {
    /* ignore */
  }
}
