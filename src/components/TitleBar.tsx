import { Minus, PictureInPicture2, Square, X } from "lucide-react";
import { motion } from "framer-motion";
import { Logo } from "./Logo";
import { IconButton } from "./IconButton";
import { closeWindow, minimizeWindow, toggleMaximizeWindow } from "../lib/window";
import { springs } from "../lib/motion";

export function TitleBar({
  onToggleProgress,
  bridgeRunning,
  bridgePort,
}: {
  onToggleProgress: () => void;
  bridgeRunning: boolean;
  bridgePort: number;
}) {
  return (
    <header className="titlebar">
      <div
        className="tb-brand"
        data-tauri-drag-region
        onDoubleClick={toggleMaximizeWindow}
      >
        <Logo size={22} />
        <span className="tb-name">Shizuna</span>
        <span className="tb-tag">ENGINE</span>
      </div>

      <div className="tb-drag" data-tauri-drag-region onDoubleClick={toggleMaximizeWindow} />

      <div className={`tb-bridge ${bridgeRunning ? "on" : "off"}`}>
        <i />
        {bridgeRunning ? `桥接 127.0.0.1:${bridgePort}` : "桥接未启动"}
      </div>

      <div className="tb-actions">
        <IconButton label="下载悬浮窗" onClick={onToggleProgress}>
          <PictureInPicture2 size={18} />
        </IconButton>
        <span className="tb-sep" />
        <motion.button
          type="button"
          className="win-btn"
          aria-label="最小化"
          title="最小化"
          onClick={minimizeWindow}
          whileTap={{ scale: 0.9 }}
          transition={springs.snappy}
        >
          <Minus size={16} />
        </motion.button>
        <motion.button
          type="button"
          className="win-btn"
          aria-label="最大化"
          title="最大化 / 还原"
          onClick={toggleMaximizeWindow}
          whileTap={{ scale: 0.9 }}
          transition={springs.snappy}
        >
          <Square size={13} />
        </motion.button>
        <motion.button
          type="button"
          className="win-btn close"
          aria-label="关闭"
          title="关闭"
          onClick={closeWindow}
          whileTap={{ scale: 0.9 }}
          transition={springs.snappy}
        >
          <X size={16} />
        </motion.button>
      </div>
    </header>
  );
}
