import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize } from "@tauri-apps/api/dpi";
import "./styles/m3.css";
import "./styles/achievement.css";
import { AchievementStack, type AchievementItem, type AchievementPayload } from "./lib/achievement";
import { applyTheme, readStoredTheme } from "./lib/theme";
import { installNativeGuards } from "./lib/nativeGuards";

/**
 * 成就提示小窗（`achievement`，透明 + 置顶 + 不带任务栏）。
 *
 * 贴在屏幕右上角，像 macOS 通知那样出现在应用窗口之外：
 * 主窗口发 `cmd_show_achievement` → Rust 摆好位置并 show → 这里收到
 * `sdm://achievement` 后播动画；全部卡片走完再把自己藏起来。
 *
 * 窗口尺寸跟着内容走（ResizeObserver），因为透明窗口的空白区域照样会吃掉
 * 桌面点击，留一大片空壳会挡住下面的东西。
 */

const WINDOW_WIDTH = 380;
const MAX_VISIBLE = 3;

applyTheme(readStoredTheme());
installNativeGuards();
document.documentElement.classList.add("ach-html");
document.body.classList.add("ach-body");

function hide() {
  void invoke("cmd_hide_achievement").catch(() => {});
}

function App() {
  const [items, setItems] = useState<AchievementItem[]>([]);
  const stackRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    listen<AchievementPayload>("sdm://achievement", (event) => {
      if (disposed) return;
      const data = event.payload;
      const item: AchievementItem = {
        id: data.id,
        overline: data.overline,
        title: data.title,
        meta: data.meta ?? undefined,
        tone: data.tone ?? "success",
        duration: data.duration ?? 5200,
        actions: data.fileId
          ? [
              {
                label: "打开文件",
                onClick: () => {
                  void invoke("cmd_open_file", { id: data.fileId }).catch(() => {});
                },
              },
              {
                label: "打开文件夹",
                onClick: () => {
                  void invoke("cmd_reveal_file", { id: data.fileId }).catch(() => {});
                },
              },
            ]
          : undefined,
      };
      setItems((prev) => [item, ...prev.filter((entry) => entry.id !== item.id)].slice(0, MAX_VISIBLE));
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

    const onStorage = () => applyTheme(readStoredTheme());
    window.addEventListener("storage", onStorage);

    return () => {
      disposed = true;
      unlisten?.();
      window.removeEventListener("storage", onStorage);
    };
  }, []);

  // 窗口高度贴合内容
  useEffect(() => {
    const el = stackRef.current;
    if (!el) return;
    const sync = () => {
      const height = Math.ceil(el.getBoundingClientRect().height) + 4;
      void getCurrentWindow()
        .setSize(new LogicalSize(WINDOW_WIDTH, Math.max(120, height)))
        .catch(() => {});
    };
    sync();
    const observer = new ResizeObserver(sync);
    observer.observe(el);
    return () => observer.disconnect();
  }, [items.length]);

  // 全部淡出后再收窗：等退场滑出动画走完（0.3s）再多留一点余量
  useEffect(() => {
    if (items.length > 0) return;
    const timer = window.setTimeout(hide, 470);
    return () => window.clearTimeout(timer);
  }, [items.length]);

  const dismiss = (id: string) => {
    setItems((prev) => prev.filter((entry) => entry.id !== id));
  };

  return (
    <div className="ach-stack" ref={stackRef}>
      <AchievementStack items={items} onDismiss={dismiss} />
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
