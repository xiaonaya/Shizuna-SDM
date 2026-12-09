import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Rocket } from "lucide-react";
import { dialogVariants, scrimVariants, springs } from "../lib/motion";

interface Props {
  open: boolean;
  /** 现在就去开开机启动 */
  onAccept: (remember: boolean) => void;
  /** 以后再说 */
  onLater: (remember: boolean) => void;
}

/**
 * 第一次打开右下角悬浮窗时的提醒：悬浮窗要靠后台常驻才能出现，
 * 顺手建议把开机启动打开。
 */
export function AutostartPrompt({ open, onAccept, onLater }: Props) {
  const [remember, setRemember] = useState(false);

  function close(accept: boolean) {
    const flagged = remember;
    setRemember(false);
    if (accept) onAccept(flagged);
    else onLater(flagged);
  }

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="scrim"
          variants={scrimVariants}
          initial="initial"
          animate="animate"
          exit="exit"
          onClick={() => close(false)}
        >
          <motion.div
            className="confirm-card prompt-card"
            variants={dialogVariants}
            initial="initial"
            animate="animate"
            exit="exit"
            role="dialog"
            aria-modal="true"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="confirm-icon">
              <Rocket size={24} />
            </div>
            <div className="confirm-copy">
              <h3>顺手让它开机就在？</h3>
              <p>
                悬浮窗要桌面端在后台跑才会出现。打开开机启动，重启电脑后不用手动点，
                下载和悬浮窗都会自己就位。
              </p>
            </div>

            <label className="prompt-check">
              <input
                type="checkbox"
                checked={remember}
                onChange={(event) => setRemember(event.target.checked)}
              />
              <span>不再提示</span>
            </label>

            <div className="confirm-actions">
              <button type="button" className="btn-text" onClick={() => close(false)}>
                以后再说
              </button>
              <motion.button
                type="button"
                className="confirm-ok"
                onClick={() => close(true)}
                whileHover={{ scale: 1.02 }}
                whileTap={{ scale: 0.96 }}
                transition={springs.snappy}
              >
                好的喵
              </motion.button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
