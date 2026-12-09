import { useEffect, useId } from "react";
import { motion, useSpring, useTransform } from "framer-motion";
import { formatSpeed } from "../lib/format";
import { springs } from "../lib/motion";

const R = 64;
const CIRC = 2 * Math.PI * R;

export function SpeedGauge({
  speed,
  active,
}: {
  speed: number;
  active: boolean;
}) {
  const gradientId = `gauge-${useId().replace(/:/g, "")}`;
  const safeSpeed = Number.isFinite(speed) && speed > 0 ? speed : 0;
  const animated = useSpring(safeSpeed, springs.gentle);
  useEffect(() => {
    animated.set(safeSpeed);
  }, [animated, safeSpeed]);

  const value = useTransform(animated, (v) => formatSpeed(v).split(" ")[0]);
  const unit = useTransform(animated, (v) => formatSpeed(v).split(" ").slice(1).join(" "));
  const dash = useTransform(animated, (v) => {
    const ratio = Math.min(1, Math.sqrt(Math.max(0, v) / (25 * 1024 * 1024)));
    return CIRC * (1 - ratio);
  });

  // 数字太长（930.5 / 1023 / 12345.6）时逐级缩字号，保证不溢出圆环
  const digits = formatSpeed(safeSpeed).split(" ")[0];
  const compact = digits.length >= 5 && digits.length < 7;
  const tiny = digits.length >= 7;
  const sizeClass = tiny ? "is-tiny" : compact ? "is-compact" : "";

  return (
    <div className={`gauge ${active ? "active" : ""}`}>
      <div className="gauge-glow" aria-hidden />
      <svg viewBox="0 0 160 160" className="gauge-svg" aria-hidden>
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="var(--primary)" />
            <stop offset="55%" stopColor="var(--tertiary)" />
            <stop offset="100%" stopColor="var(--primary)" />
          </linearGradient>
        </defs>
        <circle
          cx="80"
          cy="80"
          r={R}
          fill="none"
          stroke="var(--outline-variant)"
          strokeWidth="9"
          opacity="0.55"
        />
        <motion.circle
          cx="80"
          cy="80"
          r={R}
          fill="none"
          stroke={`url(#${gradientId})`}
          strokeWidth="9"
          strokeLinecap="round"
          strokeDasharray={CIRC}
          style={{ strokeDashoffset: dash }}
          transform="rotate(-90 80 80)"
        />
      </svg>
      <div className="gauge-center">
        <div className={`gauge-value ${sizeClass}`}>
          <motion.span>{value}</motion.span>
          <motion.em>{unit}</motion.em>
        </div>
        <span className="gauge-label">总速度</span>
      </div>
      {active && <span className="gauge-beat" aria-hidden />}
    </div>
  );
}
