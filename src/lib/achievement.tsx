import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import { useEffect, useRef, useState, type ReactNode } from "react";

/**
 * 「成就」式完成提示的卡片本体。
 *
 * 造型借了 Minecraft 成就弹窗的味道：左侧图标牌、上面一行小字下面一行名字；
 * 动画是自研的 —— 弹簧落定、图标旋进来、一道斜光扫过、底部一条倒计时线。
 *
 * 它跑在一个独立的透明置顶小窗里（`achievement.html`），贴在**屏幕**右上角，
 * 所以入场是"从屏幕边缘滑进来"，而不是在应用窗口内部浮出来。
 *
 * 约束：
 *  - 只用 transform / opacity 动画（含 filter 光晕），不碰布局属性；
 *  - 主题色一律走 CSS 变量（见 `styles/achievement.css`）；
 *  - 尊重 `prefers-reduced-motion`：减少动效时只留淡入淡出。
 */

export type AchievementTone = "success" | "error" | "info";

export type AchievementAction = {
  label: string;
  onClick: () => void;
};

/** 卡片渲染所需数据。 */
export type AchievementItem = {
  id: string;
  /** 上方小字，如「下载完成」 */
  overline: string;
  /** 主标题，通常是文件名 */
  title: string;
  /** 副信息，如体积 */
  meta?: string;
  actions?: AchievementAction[];
  /** 停留时长（毫秒） */
  duration?: number;
  tone?: AchievementTone;
  icon?: ReactNode;
};

/** 主窗口 → 成就窗口 的事件负载（同时被 Rust 侧结构体镜像）。 */
export type AchievementPayload = {
  id: string;
  overline: string;
  title: string;
  meta?: string | null;
  tone?: AchievementTone | null;
  duration?: number | null;
  /** 关联任务 id，用于「打开文件 / 打开文件夹」 */
  fileId?: string | null;
};

/**
 * 状态图标：成功画绿勾、失败画红叉（描边逐段画出来），信息态画青蓝勾。
 * 动画只动 pathLength，等价于改 stroke-dashoffset，不触发布局。
 */
function StatusMark({ tone, reduced }: { tone: AchievementTone; reduced: boolean }) {
  const draw = {
    initial: reduced ? { pathLength: 1 } : { pathLength: 0 },
    animate: { pathLength: 1 },
    transition: reduced
      ? { duration: 0 }
      : { duration: 0.34, ease: "easeOut" as const, delay: 0.18 },
  };

  return (
    <svg className="ach-mark" viewBox="0 0 24 24" aria-hidden>
      {tone === "error" ? (
        <>
          <motion.path d="M7.2 7.2 16.8 16.8" {...draw} />
          <motion.path
            d="M16.8 7.2 7.2 16.8"
            {...draw}
            transition={{ ...draw.transition, delay: reduced ? 0 : 0.3 }}
          />
        </>
      ) : (
        <motion.path d="M5.4 12.6 10.2 17.4 18.8 6.6" {...draw} />
      )}
    </svg>
  );
}

export function AchievementCard({
  item,
  onDone,
}: {
  item: AchievementItem;
  onDone: () => void;
}) {
  const reduced = useReducedMotion() ?? false;
  const tone = item.tone ?? "success";
  const duration = item.duration ?? 5200;

  const [paused, setPaused] = useState(false);
  const timer = useRef<number | null>(null);
  const doneRef = useRef(onDone);
  doneRef.current = onDone;

  useEffect(() => {
    timer.current = window.setTimeout(() => doneRef.current(), duration);
    return () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    };
  }, [duration]);

  return (
    <motion.div
      className={`ach ach-${tone}${paused ? " is-paused" : ""}`}
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      style={{ "--ach-duration": `${duration}ms` } as React.CSSProperties}
      initial={reduced ? { opacity: 0 } : { x: 380, scale: 0.965 }}
      animate={reduced ? { opacity: 1 } : { x: 0, scale: 1 }}
      exit={
        reduced
          ? { opacity: 0, transition: { duration: 0.18 } }
          : {
              x: 400,
              transition: { duration: 0.32, ease: [0.5, 0, 0.9, 0.4] },
            }
      }
      transition={
        reduced
          ? { duration: 0.24 }
          : {
              // 位移慢一点、不过冲：小窗只有卡片那么宽，冲过头会被裁边
              x: { type: "spring", stiffness: 120, damping: 21, mass: 1.05 },
              // 回弹交给缩放，落定时轻轻弹一下才有「成就」那味儿
              scale: {
                type: "spring",
                stiffness: 230,
                damping: 11,
                mass: 0.85,
                delay: 0.12,
              },
            }
      }
      role="status"
      aria-live="polite"
    >
      <span className="ach-plate">
        <motion.span
          className="ach-icon"
          initial={reduced ? { opacity: 0 } : { scale: 0.3, rotate: -32, opacity: 0 }}
          animate={reduced ? { opacity: 1 } : { scale: 1, rotate: 0, opacity: 1 }}
          transition={
            reduced
              ? { duration: 0.2 }
              : { type: "spring", stiffness: 460, damping: 15, delay: 0.06 }
          }
        >
          {!reduced && <span className="ach-halo" aria-hidden />}
          <span className="ach-glyph">
            {item.icon ?? <StatusMark tone={tone} reduced={reduced} />}
          </span>
          {!reduced && <span className="ach-ring" aria-hidden />}
        </motion.span>

        <span className="ach-body">
          <motion.span
            className="ach-head"
            initial={reduced ? { opacity: 0 } : { opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ delay: reduced ? 0 : 0.1, duration: 0.24 }}
          >
            <span className="ach-overline">
              <span className="ach-dot" aria-hidden />
              {item.overline}
            </span>
            {item.meta && (
              <motion.span
                className="ach-chip"
                initial={reduced ? { opacity: 0 } : { opacity: 0, scale: 0.86 }}
                animate={{ opacity: 1, scale: 1 }}
                transition={
                  reduced
                    ? { duration: 0.18 }
                    : { type: "spring", stiffness: 420, damping: 18, delay: 0.24 }
                }
              >
                {item.meta}
              </motion.span>
            )}
          </motion.span>

          <motion.span
            className="ach-title"
            title={item.title}
            initial={reduced ? { opacity: 0 } : { opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ delay: reduced ? 0 : 0.15, duration: 0.26 }}
          >
            {item.title}
          </motion.span>

          {item.actions && item.actions.length > 0 && (
            <motion.span
              className="ach-actions"
              initial={reduced ? { opacity: 0 } : { opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: reduced ? 0 : 0.26, duration: 0.22 }}
            >
              {item.actions.map((action) => (
                <button
                  key={action.label}
                  type="button"
                  onClick={(event) => {
                    event.stopPropagation();
                    action.onClick();
                  }}
                >
                  {action.label}
                </button>
              ))}
            </motion.span>
          )}
        </span>
      </span>

      {!reduced && <span className="ach-sheen" aria-hidden />}
      {!reduced && (
        <>
          <span className="ach-spark a" aria-hidden />
          <span className="ach-spark b" aria-hidden />
          <span className="ach-spark c" aria-hidden />
        </>
      )}
      <span className="ach-timer" aria-hidden />
    </motion.div>
  );
}

/** 供 `achievement.tsx` 复用的堆叠容器，负责进出场编排。 */
export function AchievementStack({
  items,
  onDismiss,
}: {
  items: AchievementItem[];
  onDismiss: (id: string) => void;
}) {
  return (
    <AnimatePresence>
      {items.map((item) => (
        <AchievementCard key={item.id} item={item} onDone={() => onDismiss(item.id)} />
      ))}
    </AnimatePresence>
  );
}
