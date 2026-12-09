import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimatePresence, motion } from "framer-motion";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { ErrorIcon } from "./ErrorIcons";
import { ipc } from "../../lib/ipc";
import type { ErrorInfo } from "../../types";
import { dialogVariants, scrimVariants, springs } from "../../lib/motion";

const WARNING_CODES = new Set([
  "CATEGORY_MOVE_FAILED",
  "FILE_LOCKED",
  "HASH_FAILED",
  "PARTS_MISSING",
  "HTTP_416",
  "RANGE_UNSUPPORTED",
  "MIRROR_MISMATCH",
]);

const ACTION_LABEL: Record<string, string> = {
  retry: "重试",
  changePath: "更换保存路径",
  openFolder: "打开文件夹",
  retryArchive: "重试归档",
  details: "详情",
  close: "关闭",
};

export function ErrorCenter() {
  const [queue, setQueue] = useState<ErrorInfo[]>([]);
  const [showDetail, setShowDetail] = useState(false);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<ErrorInfo>("sdm://error", (event) => {
      if (disposed) return;
      const info = event.payload;
      setQueue((prev) => {
        if (
          prev.some(
            (item) =>
              item.taskId === info.taskId &&
              item.code === info.code &&
              item.message === info.message,
          )
        ) {
          return prev;
        }
        return [...prev, info];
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

  const current = queue[0];
  const banner = current && WARNING_CODES.has(current.code);
  const actions = useMemo(
    () =>
      (current?.actions ?? []).filter((action) =>
        action === "details" || action === "close" || !!current?.taskId,
      ),
    [current],
  );

  useEffect(() => {
    setShowDetail(false);
  }, [current?.taskId, current?.code]);

  useEffect(() => {
    if (!banner) return;
    const timer = window.setTimeout(() => dismiss(), 6500);
    return () => window.clearTimeout(timer);
  }, [banner, current]);

  function dismiss() {
    setQueue((prev) => prev.slice(1));
  }

  async function runAction(action: string) {
    if (!current) return;
    if (action === "details") {
      setShowDetail((value) => !value);
      return;
    }
    if (action === "close") {
      dismiss();
      return;
    }
    if (!current.taskId) {
      dismiss();
      return;
    }
    try {
      if (action === "retry") {
        await ipc.resume(current.taskId);
      } else if (action === "openFolder") {
        await ipc.revealFile(current.taskId);
      } else if (action === "changePath") {
        const dir = await openDialog({
          directory: true,
          multiple: false,
          title: "为任务选择新的保存目录",
        });
        if (typeof dir === "string" && dir) {
          await ipc.changeTaskDir(current.taskId, dir);
        }
      } else if (action === "retryArchive") {
        await ipc.retryArchive(current.taskId);
      }
    } catch (err) {
      console.warn("[sdm] error action failed", err);
    }
    dismiss();
  }

  return (
    <>
      <AnimatePresence>
        {banner && current && (
          <motion.div
            key={`${current.code}-${current.taskId}`}
            className="error-banner"
            initial={{ opacity: 0, y: -18, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -10, scale: 0.98 }}
            transition={springs.bouncy}
          >
            <span className="error-banner-icon">
              <ErrorIcon name={current.icon} size={20} />
            </span>
            <div>
              <strong>{current.message}</strong>
              {current.detail && <small>{current.detail}</small>}
            </div>
            {current.actions.includes("retry") ? (
              <button type="button" className="text-btn" onClick={() => runAction("retry")}>
                重试
              </button>
            ) : current.actions.includes("retryArchive") ? (
              <button
                type="button"
                className="text-btn"
                onClick={() => runAction("retryArchive")}
              >
                重试归档
              </button>
            ) : null}
            <button type="button" className="text-btn" onClick={dismiss}>
              关闭
            </button>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence>
        {!banner && current && (
          <motion.div
            className="scrim error-scrim"
            variants={scrimVariants}
            initial="initial"
            animate="animate"
            exit="exit"
            onClick={dismiss}
          >
            <motion.div
              className="error-card"
              variants={dialogVariants}
              initial="initial"
              animate="animate"
              exit="exit"
              onClick={(event) => event.stopPropagation()}
              role="alertdialog"
              aria-modal="true"
            >
              <div className="error-icon">
                <ErrorIcon name={current.icon} size={38} />
              </div>
              <div className="error-copy">
                <span className="error-code">{current.code}</span>
                <h3>{current.message}</h3>
                {current.detail && (
                  <p className={showDetail ? "expanded" : ""}>{current.detail}</p>
                )}
                {queue.length > 1 && (
                  <small className="error-queue">还有 {queue.length - 1} 条提示</small>
                )}
              </div>
              <div className="error-actions">
                {actions.map((action) => (
                  <motion.button
                    key={action}
                    type="button"
                    className={`error-action ${action}`}
                    whileHover={{ scale: 1.02 }}
                    whileTap={{ scale: 0.96 }}
                    transition={springs.snappy}
                    onClick={() => runAction(action)}
                  >
                    {ACTION_LABEL[action] ?? action}
                  </motion.button>
                ))}
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}
