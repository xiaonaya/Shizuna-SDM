import { Inbox } from "lucide-react";
import { motion } from "framer-motion";
import { springs } from "../lib/motion";

export function EmptyState() {
  function focusComposer() {
    document.querySelector<HTMLInputElement>(".composer-input")?.focus();
  }

  return (
    <motion.div
      className="empty-state"
      initial={{ opacity: 0, y: 14 }}
      animate={{ opacity: 1, y: 0 }}
      transition={springs.gentle}
    >
      <div className="ripple" aria-hidden>
        <svg viewBox="0 0 220 150" width="220" height="150">
          <defs>
            <linearGradient id="ripple-stroke" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="var(--primary)" stopOpacity="0.85" />
              <stop offset="100%" stopColor="var(--tertiary)" stopOpacity="0.25" />
            </linearGradient>
            <linearGradient id="drop-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--primary)" />
              <stop offset="100%" stopColor="var(--tertiary)" />
            </linearGradient>
          </defs>
          <ellipse cx="110" cy="96" rx="86" ry="18" fill="var(--primary)" opacity="0.06" />
          <ellipse cx="110" cy="98" rx="64" ry="12" fill="none" stroke="url(#ripple-stroke)" strokeOpacity="0.5" />
          <ellipse cx="110" cy="100" rx="44" ry="8" fill="none" stroke="url(#ripple-stroke)" strokeOpacity="0.35" />
          <path
            d="M110 26c12 16 21 27 21 38a21 21 0 0 1-42 0c0-11 9-22 21-38Z"
            fill="url(#drop-fill)"
            opacity="0.85"
          />
          <circle cx="103" cy="58" r="4" fill="white" opacity="0.5" />
        </svg>
      </div>
      <h2>还没有任务</h2>
      <p>粘贴一个链接，或从 Edge 扩展投递下载。大文件会自动切段、多线并行拉取。</p>
      <div className="empty-actions">
        <button type="button" className="btn-tonal" onClick={focusComposer}>
          <Inbox size={16} />
          聚焦输入框
        </button>
      </div>
    </motion.div>
  );
}
