import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { GooeyToaster, gooeyToast } from "goey-toast";
import "goey-toast/styles.css";
import "./styles/m3.css";
import "./styles/prompt.css";
import { ipc } from "./lib/ipc";
import { applyTheme, readStoredTheme, themeById } from "./lib/theme";
import { installNativeGuards } from "./lib/nativeGuards";
import type { ClipboardCandidate } from "./types";

installNativeGuards();

const storedTheme = readStoredTheme();
applyTheme(storedTheme);
document.documentElement.classList.add("prompt-html");
document.body.classList.add("prompt-body");

function hide() {
  getCurrentWindow().hide().catch(() => {});
}

function PromptIcon() {
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 3c3 4 5 6.6 5 9.2A5 5 0 0 1 12 17a5 5 0 0 1-5-4.8C7 9.6 9 7 12 3Z" />
      <path d="M12 19v3M9.5 20.5h5" opacity=".7" />
    </svg>
  );
}

function App() {
  const [theme, setTheme] = useState(storedTheme);
  useEffect(() => {
    const onStorage = () => {
      const next = readStoredTheme();
      applyTheme(next);
      setTheme(next);
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    listen<ClipboardCandidate>("sdm://clipboard-candidate", (event) => {
      if (disposed) return;
      const data = event.payload;
      const name = data.filename || data.url.split("/").pop() || "文件";
      gooeyToast("检测到下载链接", {
        id: "clipboard-candidate",
        description: `${name} · ${data.host}`,
        icon: <PromptIcon />,
        duration: 8000,
        preset: "bouncy",
        sound: false,
        showProgress: true,
        action: {
          label: "用 SDM 下载",
          onClick: () => {
            void ipc
              .enqueueClipboard(data.url)
              .then(() => hide())
              .catch((err) => console.warn("[sdm] clipboard enqueue failed", err));
          },
        },
        onAutoClose: hide,
        onDismiss: hide,
      });
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <GooeyToaster
      position="bottom-right"
      theme={themeById(theme).mode}
      duration={8000}
      visibleToasts={1}
      closeButton="top-right"
      offset={6}
      gap={6}
    />
  );
}

createRoot(document.getElementById("root")!).render(<App />);
