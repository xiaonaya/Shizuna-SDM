import { motion } from "framer-motion";
import { Sparkles, X } from "lucide-react";
import { CHANGELOG } from "../lib/updates";

/** 每个版本第一次启动时弹一次，看过的版本记进设置里，同版本不再打扰 */
export function UpdateNotice({
  version,
  onClose,
}: {
  version: string;
  onClose: () => void;
}) {
  const info = CHANGELOG[version];
  const notes = info?.notes ?? ["这个版本还没写说明，反正是更新了喵"];

  return (
    <div className="update-notice-scrim" role="dialog" aria-modal="true">
      <motion.div
        className="update-notice"
        initial={{ opacity: 0, y: 18, scale: 0.97 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ type: "spring", stiffness: 260, damping: 24 }}
      >
        <div className="update-notice-head">
          <span className="update-notice-mark">
            <Sparkles size={16} />
          </span>
          <div>
            <p>SHIZUNA · 更新说明</p>
            <h3>欢迎来到 v{version}</h3>
          </div>
          <button type="button" className="update-notice-x" onClick={onClose} aria-label="关闭">
            <X size={15} />
          </button>
        </div>

        <ul className="update-notice-list">
          {notes.map((note, index) => (
            <li key={index}>{note}</li>
          ))}
        </ul>

        <div className="update-notice-foot">
          <span>设置和历史下载都会原样保留喵</span>
          <button type="button" className="update-notice-ok" onClick={onClose}>
            知道啦
          </button>
        </div>
      </motion.div>
    </div>
  );
}
