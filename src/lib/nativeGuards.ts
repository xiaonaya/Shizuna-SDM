// WebView2 gives every window Edge's page context menu (返回 / 刷新 / 另存为 / 打印)
// and the browser reload shortcuts. In a desktop app both feel broken, so they are
// swallowed in release builds. Dev keeps them for debugging (right-click inspect, F12).
const BLOCKED_PLAIN_KEYS = new Set(["f5", "f7", "f12"]);
const BLOCKED_CTRL_KEYS = new Set(["r", "p", "s", "u", "o"]);

export function installNativeGuards() {
  if (!import.meta.env.PROD) return;

  document.addEventListener(
    "contextmenu",
    (event) => {
      event.preventDefault();
    },
    { capture: true },
  );

  document.addEventListener(
    "keydown",
    (event) => {
      const key = event.key.toLowerCase();
      const ctrl = event.ctrlKey || event.metaKey;

      if (BLOCKED_PLAIN_KEYS.has(key)) {
        event.preventDefault();
        return;
      }
      if (ctrl && BLOCKED_CTRL_KEYS.has(key)) {
        event.preventDefault();
        return;
      }
      if (ctrl && event.shiftKey && (key === "i" || key === "j" || key === "c")) {
        event.preventDefault();
      }
    },
    { capture: true },
  );
}
