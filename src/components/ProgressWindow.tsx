import { useEffect } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
import { currentMonitor } from "@tauri-apps/api/window";
import { ArrowUpRight, GripVertical, Inbox, Maximize2, X } from "lucide-react";
import { Logo } from "./Logo";
import { IconButton } from "./IconButton";
import { appWindow } from "../lib/window";
import { ipc } from "../lib/ipc";
import { isActiveTask, useDownloads } from "../lib/useDownloads";
import { formatBytes, formatEta, formatSpeed, percent } from "../lib/format";
import { cardVariants } from "../lib/motion";

export function ProgressWindow() {
  const { tasks, tick, pushNote } = useDownloads();
  const active = tasks.filter(isActiveTask);
  const rows = active.slice(0, 5);
  const completed = tasks.filter((task) => task.status === "completed").length;

  useEffect(() => {
    const height = rows.length
      ? Math.min(384, 112 + rows.length * 56)
      : 188;
    void (async () => {
      try {
        await appWindow.setSize(new LogicalSize(410, height));
        const [monitor, size] = await Promise.all([
          currentMonitor(),
          appWindow.outerSize(),
        ]);
        if (!monitor) return;
        const margin = Math.round(12 * monitor.scaleFactor);
        await appWindow.setPosition(
          new PhysicalPosition(
            monitor.position.x + monitor.size.width - size.width - margin,
            monitor.position.y + monitor.size.height - size.height - margin,
          ),
        );
      } catch (err) {
        console.warn("[sdm] progress window sizing failed", err);
      }
    })();
  }, [rows.length]);

  function focusTask(id: string) {
    ipc.focusTask(id).catch((err) => pushNote("error", String(err)));
  }

  return (
    <div className="pw-shell">
      <div className="pw-card">
        <header className="pw-head" data-tauri-drag-region>
          <Logo size={20} />
          <span className="pw-name" data-tauri-drag-region>
            Shizuna
          </span>
          <span className={`pw-badge ${active.length ? "on" : ""}`}>
            {active.length ? "传输中" : "空闲"}
          </span>
          <span className="pw-grip" data-tauri-drag-region>
            <GripVertical size={13} />
          </span>
          <IconButton
            label="打开主窗口"
            onClick={() => ipc.showMainWindow().catch(() => {})}
          >
            <Maximize2 size={15} />
          </IconButton>
          <IconButton
            label="关闭悬浮窗"
            onClick={() => void ipc.hideProgressWindow().catch(() => {})}
          >
            <X size={15} />
          </IconButton>
        </header>

        {rows.length === 0 ? (
          <div className="pw-idle">
            <div className="pw-idle-mark">
              <Inbox size={26} />
            </div>
            <strong>都做完了</strong>
            <span>
              {completed > 0
                ? `本次已完成 ${completed} 个任务`
                : "等待新的任务"}
            </span>
            <button
              type="button"
              className="pw-open"
              onClick={() => ipc.showMainWindow().catch(() => {})}
            >
              打开主窗口 <ArrowUpRight size={13} />
            </button>
          </div>
        ) : (
          <div className="pw-rows">
            <AnimatePresence initial={false}>
              {rows.map((task) => {
                const ratio = percent(task.receivedBytes, task.totalBytes) / 100;
                return (
                  <motion.button
                    type="button"
                    key={task.id}
                    className="pw-row"
                    onClick={() => focusTask(task.id)}
                    variants={cardVariants}
                    initial="initial"
                    animate="animate"
                    exit="exit"
                    layout
                  >
                    <div className="pw-row-top">
                      <span className="pw-file" title={task.filename}>
                        {task.filename}
                      </span>
                      <span className="pw-speed">{formatSpeed(task.speedBps)}</span>
                    </div>
                    <div className="pw-bar">
                      <motion.div
                        className="pw-fill"
                        initial={false}
                        animate={{ scaleX: Math.max(0.015, ratio) }}
                        transition={{ type: "spring", stiffness: 160, damping: 28 }}
                      />
                    </div>
                    <div className="pw-row-meta">
                      <span>{task.activeWorkers} 连接</span>
                      <span>{formatBytes(task.receivedBytes)}</span>
                      <span>剩余 {formatEta(task.etaSecs)}</span>
                      <span className="pw-pct">{(ratio * 100).toFixed(0)}%</span>
                    </div>
                  </motion.button>
                );
              })}
            </AnimatePresence>
          </div>
        )}

        <footer className="pw-foot">
          <span>{formatSpeed(tick.aggregateSpeedBps)}</span>
          <span>
            {active.length > 0
              ? `${active.length} 个任务 · 峰值 ${formatSpeed(tick.peakSpeedBps)}`
              : "无活动下载"}
          </span>
        </footer>
      </div>
    </div>
  );
}
