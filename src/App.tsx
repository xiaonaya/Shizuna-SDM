import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { MotionConfig, motion } from "framer-motion";
import { Download, Pause, Play, Sparkles } from "lucide-react";
import { enable as enableAutostart } from "@tauri-apps/plugin-autostart";
import { ipc } from "./lib/ipc";
import { isActiveTask, useDownloads } from "./lib/useDownloads";
import { formatSpeed } from "./lib/format";
import { springs } from "./lib/motion";
import {
  applyTheme,
  nextTheme,
  normalizeTheme,
  readStoredTheme,
  themeById,
  type ThemeId,
} from "./lib/theme";
import { TitleBar } from "./components/TitleBar";
import { Rail, type Filter } from "./components/Rail";
import { Hero } from "./components/Hero";
import { Composer } from "./components/Composer";
import { TaskList } from "./components/TaskList";
import { TidePanel } from "./components/TidePanel";
import { BridgePanel } from "./components/BridgePanel";
import { QuotePanel } from "./components/QuotePanel";
import { SettingsDialog } from "./components/SettingsDialog";
import { ResizeHandles } from "./components/ResizeHandles";
import { ConfirmProvider } from "./components/Confirm";
import { AutostartPrompt } from "./components/AutostartPrompt";
import { UpdateNotice } from "./components/UpdateNotice";
import { compareVersion, CHANGELOG } from "./lib/updates";
import { getVersion } from "@tauri-apps/api/app";
import { ErrorCenter } from "./components/errors/ErrorCenter";
import { GooeyToaster } from "goey-toast";
import { notifyDownloadComplete, notifyDownloadFailed } from "./lib/notify";
import { preloadSounds, playSound, unlockAudio } from "./lib/sound";
import type { AboutInfo, RecoveryInfo, SettingsView, TaskSnapshot } from "./types";

const FILTER_TITLE: Record<Filter, string> = {
  all: "全部任务",
  downloading: "下载中",
  waiting: "等待与暂停",
  completed: "已完成",
  failed: "需要处理",
};

export default function App() {
  const settingsRef = useRef<SettingsView | null>(null);
  const lastErrorAt = useRef(0);
  const { tasks, categories, tick, history, notes, pushNote } = useDownloads({
    onCompleted: (task) => {
      const view = settingsRef.current;
      if (view?.soundEnabled && view.soundComplete) {
        void playSound("complete", view.soundVolume);
      }
      void notifyDownloadComplete(task, view);
    },
    onFailed: (task) => {
      const view = settingsRef.current;
      const now = Date.now();
      if (now - lastErrorAt.current >= 400) {
        lastErrorAt.current = now;
        void notifyDownloadFailed(task, view);
      }
      if (!view?.soundEnabled || !view.soundError) return;
      void playSound("error", view.soundVolume);
    },
  });
  const [filter, setFilter] = useState<Filter>("all");
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [about, setAbout] = useState<AboutInfo | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [recovery, setRecovery] = useState<RecoveryInfo>({ count: 0, ids: [] });
  const [url, setUrl] = useState("");
  const [threads, setThreads] = useState(8);
  const [busy, setBusy] = useState(false);
  const [theme, setTheme] = useState<ThemeId>(() => readStoredTheme());
  const [themeFlash, setThemeFlash] = useState<ThemeId | null>(null);
  const [autostartAsk, setAutostartAsk] = useState(false);
  const [noticeVersion, setNoticeVersion] = useState<string | null>(null);
  const [lowPerf] = useState(() => {
    const nav = navigator as Navigator & { deviceMemory?: number };
    const cores = nav.hardwareConcurrency ?? 8;
    const memory = nav.deviceMemory ?? 8;
    return cores <= 4 || memory <= 4;
  });
  const threadsTouched = useRef(false);
  const autoOpened = useRef(false);
  settingsRef.current = settings;

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  useEffect(() => {
    if (!settings) return;
    document.documentElement.dataset.radius = settings.radiusSoft
      ? "soft"
      : "round";
  }, [settings?.radiusSoft]);

  useEffect(() => {
    const unlock = () => unlockAudio();
    window.addEventListener("pointerdown", unlock, { once: true });
    void preloadSounds();
    return () => window.removeEventListener("pointerdown", unlock);
  }, []);

  async function resumeRecovered() {
    try {
      await ipc.resumeRecovered();
      setRecovery({ count: 0, ids: [] });
      pushNote("info", "已恢复未完成任务");
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  const refreshSettings = useCallback(async () => {
    try {
      setSettings(await ipc.getSettings());
    } catch (err) {
      pushNote("error", String(err));
    }
  }, [pushNote]);

  useEffect(() => {
    (async () => {
      try {
        const [view, info, recovered] = await Promise.all([
          ipc.getSettings(),
          ipc.about(),
          ipc.getRecovery(),
        ]);
        const launchUrl = await ipc.takeLaunchUrl();
        if (launchUrl) {
          setUrl(launchUrl);
          window.setTimeout(() => {
            document.querySelector<HTMLInputElement>(".composer-input")?.focus();
          }, 200);
        }
        setSettings(view);
        setAbout(info);
        setRecovery(recovered);
        // 每个版本第一次打开时弹一次更新说明，关掉后记进设置
        try {
          const current = await getVersion();
          const seen = view.lastSeenVersion;
          if (CHANGELOG[current] && (!seen || compareVersion(seen, current) < 0)) {
            setNoticeVersion(current);
          }
        } catch {
          /* 拿不到版本就安静跳过 */
        }
        const storedTheme = normalizeTheme(view.theme);
        setTheme((current) => (current === storedTheme ? current : storedTheme));
        if (!threadsTouched.current) {
          setThreads(view.defaultThreads);
        }
      } catch (err) {
        pushNote("error", `初始化失败：${String(err)}`);
      }
    })();
  }, [pushNote]);

  useEffect(() => {
    if (!settings || settings.bridgeRunning) return;
    const timer = window.setInterval(() => {
      ipc.getSettings().then(setSettings).catch(() => {});
    }, 1500);
    return () => window.clearInterval(timer);
  }, [settings?.bridgeRunning]);

  useEffect(() => {
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];
    const register = (fn: UnlistenFn) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    };
    (async () => {
      const listeners = await Promise.all([
        listen<{ id: string }>("sdm://select-task", (event) => {
          setFilter("all");
          setSelectedId(event.payload.id);
        }),
        listen("sdm://open-add", () => {
          document.querySelector<HTMLInputElement>(".composer-input")?.focus();
        }),
        listen<{ url: string }>("sdm://open-url", (event) => {
          setUrl(event.payload.url);
          document.querySelector<HTMLInputElement>(".composer-input")?.focus();
        }),
      ]);
      listeners.forEach(register);
    })();
    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  const activeCount = tasks.filter(isActiveTask).length;
  useEffect(() => {
    if (!settings?.progressWindow) return;
    if (activeCount > 0 && !autoOpened.current) {
      autoOpened.current = true;
      ipc.showProgressWindow().catch(() => {});
    }
    if (activeCount === 0) {
      autoOpened.current = false;
    }
  }, [activeCount, settings?.progressWindow]);

  const counts = useMemo<Record<Filter, number>>(
    () => ({
      all: tasks.length,
      downloading: tasks.filter((task) =>
        ["probing", "downloading", "merging", "verifying"].includes(task.status),
      ).length,
      waiting: tasks.filter((task) =>
        ["queued", "paused"].includes(task.status),
      ).length,
      completed: tasks.filter((task) => task.status === "completed").length,
      failed: tasks.filter((task) => task.status === "failed").length,
    }),
    [tasks],
  );

  const filtered = useMemo(() => {
    if (filter === "all") return tasks;
    if (filter === "downloading") {
      return tasks.filter((task) =>
        ["probing", "downloading", "merging", "verifying"].includes(task.status),
      );
    }
    if (filter === "waiting") {
      return tasks.filter((task) => ["queued", "paused"].includes(task.status));
    }
    return tasks.filter((task) => task.status === filter);
  }, [tasks, filter]);

  const patch = useCallback(
    async (next: Record<string, unknown>) => {
      try {
        setSettings(await ipc.updateSettings(next));
      } catch (err) {
        pushNote("error", String(err));
      }
    },
    [pushNote],
  );

  function changeTheme(next: ThemeId) {
    if (next === theme) return;
    setThemeFlash(next);
    setTheme(next);
    document.documentElement.classList.add("theme-transition");
    window.setTimeout(() => {
      document.documentElement.classList.remove("theme-transition");
    }, 460);
    void patch({ theme: next });
  }

  /** 主输入框的「开始下载」先拉起独立确认窗，参数在窗里再改 */
  function openAddDialog(value: string) {
    const trimmed = value.trim();
    if (!trimmed) return;
    ipc
      .openAddWindow(trimmed)
      .catch((err) => pushNote("error", String(err)));
  }

  async function addTask(
    value: string,
    count: number,
    hash?: string,
    mirrors?: string[],
  ) {
    if (busy) return;
    setBusy(true);
    try {
      await ipc.addTask({
        url: value,
        threads: count,
        expectedSha256: hash ?? null,
        mirrors: mirrors ?? null,
      });
      setUrl("");
      setSelectedId(null);
    } catch (err) {
      pushNote("error", String(err));
    } finally {
      setBusy(false);
    }
  }

  function toggleProgress() {
    ipc
      .toggleProgressWindow()
      .then((visible) => {
        if (visible) maybeAskAutostart();
      })
      .catch((err) => pushNote("error", String(err)));
  }

  /** 打开悬浮窗时，如果还没开机自启、也没勾过“不再提示”，就提醒一次 */
  function maybeAskAutostart() {
    const view = settingsRef.current;
    if (!view) return;
    if (view.autostart || view.autostartPromptDismissed) return;
    setAutostartAsk(true);
  }

  async function setProgressWindow(value: boolean) {
    await patch({ progressWindow: value });
    if (value) maybeAskAutostart();
  }

  async function acceptAutostart(remember: boolean) {
    setAutostartAsk(false);
    try {
      await enableAutostart();
    } catch (err) {
      pushNote("error", `开机启动注册失败：${String(err)}`);
    }
    await patch({
      autostart: true,
      ...(remember ? { autostartPromptDismissed: true } : {}),
    });
  }

  function deferAutostart(remember: boolean) {
    setAutostartAsk(false);
    if (remember) void patch({ autostartPromptDismissed: true });
  }

  function changeThreads(value: number) {
    threadsTouched.current = true;
    setThreads(value);
  }

  const canPause = counts.downloading + counts.waiting > 0;
  const canResume = tasks.some((task) =>
    ["paused", "failed", "queued"].includes(task.status),
  );

  return (
    <MotionConfig reducedMotion="user">
      <ConfirmProvider>
      <div
        className="app"
        data-ambient={settings?.ambientGlow ? "on" : "off"}
        data-perf={lowPerf ? "low" : "high"}
      >
        <div className="ambient-blob blob-a" aria-hidden />
        <div className="ambient-blob blob-b" aria-hidden />
        <div className="ambient-blob blob-c" aria-hidden />
        <div className="ambient-pulse" aria-hidden />

        <TitleBar
          onToggleProgress={toggleProgress}
          bridgeRunning={!!settings?.bridgeRunning}
          bridgePort={settings?.bridgePortActual || settings?.bridgePort || 0}
        />

        <div className="workspace">
          <Rail
            filter={filter}
            counts={counts}
            onFilter={setFilter}
            onSettings={() => setSettingsOpen(true)}
            theme={theme}
            onToggleTheme={() => changeTheme(nextTheme(theme))}
          />

          <main className="main">
            <Hero tick={tick} />

            <Composer
              url={url}
              onUrl={setUrl}
              threads={threads}
              onThreads={changeThreads}
              onAdd={openAddDialog}
              busy={busy}
              pushNote={pushNote}
            />

            {recovery.count > 0 && (
              <motion.div
                className="recovery-banner"
                initial={{ opacity: 0, y: -10 }}
                animate={{ opacity: 1, y: 0 }}
                transition={springs.gentle}
              >
                <span className="recovery-mark">↺</span>
                <div>
                  <strong>发现 {recovery.count} 个未完成任务</strong>
                  <small>分片已保留，恢复后将从断点继续。</small>
                </div>
                <button type="button" className="btn-tonal" onClick={resumeRecovered}>
                  恢复全部
                </button>
                <button
                  type="button"
                  className="text-btn"
                  onClick={() => setRecovery({ count: 0, ids: [] })}
                >
                  稍后
                </button>
              </motion.div>
            )}

            <section className="list-section">
              <div className="list-head">
                <div className="list-title">
                  <h2>{FILTER_TITLE[filter]}</h2>
                  <span>{filtered.length} 个任务</span>
                </div>
                <div className="list-actions">
                  <button
                    type="button"
                    className="btn-text"
                    disabled={!canPause}
                    onClick={() =>
                      ipc.pauseAll().catch((err) => pushNote("error", String(err)))
                    }
                  >
                    <Pause size={14} /> 全部暂停
                  </button>
                  <button
                    type="button"
                    className="btn-text"
                    disabled={!canResume}
                    onClick={() =>
                      ipc.resumeAll().catch((err) => pushNote("error", String(err)))
                    }
                  >
                    <Play size={14} /> 全部继续
                  </button>
                </div>
              </div>

              <div className="list-scroll">
                <TaskList
                  tasks={filtered}
                  categories={categories}
                  selectedId={selectedId}
                  onSelect={setSelectedId}
                  pushNote={pushNote}
                />
              </div>
            </section>
          </main>

          <aside className="aside">
            <TidePanel
              tick={tick}
              history={history}
              settings={settings}
              onPatch={patch}
            />
            <BridgePanel
              settings={settings}
              onSettings={() => setSettingsOpen(true)}
              pushNote={pushNote}
            />
            <QuotePanel />
          </aside>
        </div>

        <footer className="statusbar">
          <span className="status-brand">
            <Sparkles size={12} /> Shizuna {about?.version ?? "0.9.1"}
          </span>
          <span>
            <Download size={12} /> {tasks.length} 任务 ·{" "}
            {formatSpeed(tick.aggregateSpeedBps)} · 峰值{" "}
            {formatSpeed(tick.peakSpeedBps)}
          </span>
          <span>
            桥接 127.0.0.1:
            {settings?.bridgePortActual || settings?.bridgePort || "—"}
          </span>
        </footer>

        <ResizeHandles />

        <SettingsDialog
          open={settingsOpen}
          settings={settings}
          about={about}
          onClose={() => setSettingsOpen(false)}
          onPatch={patch}
          onRefresh={refreshSettings}
          pushNote={pushNote}
          onProgressWindow={(value) => void setProgressWindow(value)}
          theme={theme}
          onTheme={changeTheme}
        />

        <AutostartPrompt
          open={autostartAsk}
          onAccept={(remember) => void acceptAutostart(remember)}
          onLater={deferAutostart}
        />

        {noticeVersion && (
          <UpdateNotice
            version={noticeVersion}
            onClose={() => {
              const seen = noticeVersion;
              setNoticeVersion(null);
              void ipc.updateSettings({ lastSeenVersion: seen }).then(setSettings).catch(() => {});
            }}
          />
        )}

        {themeFlash && (
          <motion.div
            key={themeFlash}
            className="theme-wipe"
            style={{
              background: `radial-gradient(circle at 50% 45%, ${themeById(themeFlash).accent}, transparent 68%)`,
            }}
            initial={{ opacity: 0.8, scale: 0.25 }}
            animate={{ opacity: 0, scale: 2.8 }}
            transition={{ duration: 0.62, ease: [0.2, 0.7, 0.2, 1] }}
            onAnimationComplete={() => setThemeFlash(null)}
          />
        )}
        <ErrorCenter />
        <GooeyToaster
          position="bottom-right"
          theme={themeById(theme).mode}
          duration={5000}
          visibleToasts={3}
          closeButton="top-right"
          offset={232}
          gap={8}
        />
        <div className="toasts">
          {notes.map((note) => (
            <motion.div
              key={note.id}
              className={`toast ${note.level}`}
              initial={{ opacity: 0, y: 14, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, scale: 0.96 }}
              transition={springs.bouncy}
            >
              {note.message}
            </motion.div>
          ))}
        </div>
      </div>
      </ConfirmProvider>
    </MotionConfig>
  );
}
