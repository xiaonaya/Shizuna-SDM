import { Activity, ArrowDownWideNarrow, Gauge, Wifi } from "lucide-react";
import type { SettingsView, Tick } from "../types";
import { formatBytes, formatSpeed } from "../lib/format";

const LIMITS = [
  { label: "不限", bps: 0 },
  { label: "5 MB/s", bps: 5 },
  { label: "10 MB/s", bps: 10 },
  { label: "20 MB/s", bps: 20 },
];

export function TidePanel({
  tick,
  history,
  settings,
  onPatch,
}: {
  tick: Tick;
  history: number[];
  settings: SettingsView | null;
  onPatch: (patch: Record<string, unknown>) => void;
}) {
  const data = history.length > 1 ? history : [0, tick.aggregateSpeedBps];
  const max = Math.max(tick.peakSpeedBps, ...data, 1);
  const W = 276;
  const H = 70;
  const points = data.map((value, index) => {
    const x = (index / Math.max(1, data.length - 1)) * W;
    const y = H - 6 - (value / max) * (H - 14);
    return [x, y] as const;
  });
  const line = points
    .map(([x, y], index) => {
      if (index === 0) return `M${x.toFixed(1)},${y.toFixed(1)}`;
      const [px, py] = points[index - 1];
      const mx = (px + x) / 2;
      const my = (py + y) / 2;
      return `Q${px.toFixed(1)},${py.toFixed(1)} ${mx.toFixed(1)},${my.toFixed(1)}`;
    })
    .concat(
      points.length
        ? [
            `L${points[points.length - 1][0].toFixed(1)},${points[
              points.length - 1
            ][1].toFixed(1)}`,
          ]
        : [],
    )
    .join(" ");
  const area = `${line} L${W},${H} L0,${H} Z`;
  const end = points[points.length - 1] ?? [W, H];
  const active = tick.active > 0;
  const idle = !active && tick.receivedToday === 0 && tick.peakSpeedBps === 0;

  const currentLimit = settings?.globalLimitBps ?? 0;

  return (
    <section className="panel tide-panel">
      <header className="panel-head">
        <h3>
          <PulseIcon /> Pace
        </h3>
        <span className={`mini-badge ${active ? "on" : ""}`}>
          {active ? "传输中" : "空闲"}
        </span>
      </header>

      <div className="tide-speed">
        <strong>{formatSpeed(tick.aggregateSpeedBps)}</strong>
        <span>当前总速度</span>
      </div>

      {idle ? (
        <div className="tide-idle">
          <svg viewBox="0 0 276 34" preserveAspectRatio="none" aria-hidden>
            <path
              className="tide-idle-wave"
              d="M0 16 H276"
              fill="none"
              stroke="var(--primary)"
              strokeWidth="1.6"
              strokeDasharray="7 11"
              strokeLinecap="round"
            />
          </svg>
          <span>空闲 · 有链接就开跑</span>
        </div>
      ) : (
        <svg
          className="sparkline"
          viewBox={`0 0 ${W} ${H}`}
          preserveAspectRatio="none"
          aria-hidden
        >
          <defs>
            <linearGradient id="tide-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--primary)" stopOpacity="0.35" />
              <stop offset="100%" stopColor="var(--primary)" stopOpacity="0" />
            </linearGradient>
            <linearGradient id="tide-line" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="var(--tertiary)" />
              <stop offset="100%" stopColor="var(--primary)" />
            </linearGradient>
          </defs>
          <path d={area} fill="url(#tide-fill)" />
          <path
            d={line}
            fill="none"
            stroke="url(#tide-line)"
            strokeWidth="2"
            strokeLinejoin="round"
            strokeLinecap="round"
          />
          {active && <circle cx={end[0]} cy={end[1]} r="3.4" fill="var(--primary)" />}
        </svg>
      )}

      <div className="tide-stats">
        <span>
          <em>
            <Gauge size={12} /> 峰值
          </em>
          <b>{formatSpeed(tick.peakSpeedBps)}</b>
        </span>
        <span>
          <em>
            <Activity size={12} /> 平均
          </em>
          <b>{formatSpeed(tick.avgSpeedBps)}</b>
        </span>
        <span>
          <em>
            <Wifi size={12} /> 会话
          </em>
          <b>{formatBytes(tick.receivedToday)}</b>
        </span>
      </div>

      <div className="limit-row">
        <span className="limit-label">
          <ArrowDownWideNarrow size={13} /> 限速
        </span>
        <div className="limit-chips">
          {LIMITS.map((limit) => {
            const bps = limit.bps * 1024 * 1024;
            const selected = currentLimit === bps;
            return (
              <button
                key={limit.label}
                type="button"
                className={`limit-chip ${selected ? "selected" : ""}`}
                onClick={() => onPatch({ globalLimitBps: bps })}
              >
                {limit.label}
              </button>
            );
          })}
        </div>
      </div>
    </section>
  );
}

function PulseIcon() {
  return (
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d="M2 12h4l2.6-6.2 4 12.4L15.4 12H22" />
    </svg>
  );
}
