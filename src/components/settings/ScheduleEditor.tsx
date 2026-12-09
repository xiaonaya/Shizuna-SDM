import { useEffect, useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import type { SpeedSchedule, SpeedWindow } from "../../types";

const DAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];

function minutes(value: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
}

function segmentStyle(window: SpeedWindow, part: "day" | "night") {
  const start = minutes(window.start) ?? 0;
  const end = minutes(window.end) ?? 0;
  if (start < end) {
    return {
      left: `${(start / 1440) * 100}%`,
      width: `${((end - start) / 1440) * 100}%`,
    };
  }
  if (part === "day") {
    return { left: `${(start / 1440) * 100}%`, width: `${((1440 - start) / 1440) * 100}%` };
  }
  return { left: "0%", width: `${(end / 1440) * 100}%` };
}

export function ScheduleEditor({
  schedule,
  onChange,
}: {
  schedule: SpeedSchedule;
  onChange: (next: SpeedSchedule) => void;
}) {
  const [draft, setDraft] = useState(schedule);

  useEffect(() => {
    setDraft(schedule);
  }, [schedule]);

  function commit(next: SpeedSchedule) {
    setDraft(next);
    onChange(next);
  }

  function update(index: number, patch: Partial<SpeedWindow>) {
    commit({
      ...draft,
      windows: draft.windows.map((window, i) =>
        i === index ? { ...window, ...patch } : window,
      ),
    });
  }

  function add() {
    const id = `window-${Date.now()}`;
    commit({
      ...draft,
      windows: [
        ...draft.windows,
        {
          id,
          days: [1, 2, 3, 4, 5, 6, 7],
          start: "02:00",
          end: "08:00",
          limitBps: 0,
        },
      ],
    });
  }

  return (
    <div className="schedule-editor">
      <div className="category-head">
        <div className="setting-copy">
          <span>按时间段切换限速</span>
          <small>例如 02:00–08:00 不限速，其余时间使用回退限速</small>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={draft.enabled}
          className={`switch ${draft.enabled ? "on" : ""}`}
          onClick={() => commit({ ...draft, enabled: !draft.enabled })}
        >
          <span className="switch-thumb" />
        </button>
      </div>

      <div className="schedule-timeline" aria-hidden>
        <div className="schedule-track">
          {draft.windows.flatMap((window) => {
            const start = minutes(window.start) ?? 0;
            const end = minutes(window.end) ?? 0;
            const parts = start < end ? (["day"] as const) : (["day", "night"] as const);
            return parts.map((part) => (
              <span
                key={`${window.id}-${part}`}
                className={`schedule-segment ${window.limitBps === 0 ? "free" : ""}`}
                style={segmentStyle(window, part)}
              />
            ));
          })}
        </div>
        <div className="schedule-ticks">
          <span>00</span>
          <span>06</span>
          <span>12</span>
          <span>18</span>
          <span>24</span>
        </div>
      </div>

      <div className="schedule-fallback">
        <span>回退限速</span>
        <input
          type="number"
          min={0}
          step={0.5}
          value={draft.fallbackLimitBps / (1024 * 1024)}
          onChange={(event) =>
            commit({
              ...draft,
              fallbackLimitBps: Math.max(
                0,
                Math.round(Number(event.target.value || 0) * 1024 * 1024),
              ),
            })
          }
        />
        <small>MB/s，0 表示不限</small>
      </div>

      <div className="schedule-windows">
        {draft.windows.map((window, index) => (
          <div className="schedule-window" key={window.id}>
            <div className="day-pills">
              {DAY_LABELS.map((label, dayIndex) => {
                const day = dayIndex + 1;
                const active = window.days.includes(day);
                return (
                  <button
                    key={day}
                    type="button"
                    className={`day-pill ${active ? "on" : ""}`}
                    onClick={() =>
                      update(index, {
                        days: active
                          ? window.days.filter((item) => item !== day)
                          : [...window.days, day].sort(),
                      })
                    }
                  >
                    {label}
                  </button>
                );
              })}
            </div>
            <div className="time-range">
              <input
                value={window.start}
                className={minutes(window.start) == null ? "invalid" : ""}
                onChange={(event) => update(index, { start: event.target.value })}
                aria-label="开始时间"
              />
              <span>→</span>
              <input
                value={window.end}
                className={minutes(window.end) == null ? "invalid" : ""}
                onChange={(event) => update(index, { end: event.target.value })}
                aria-label="结束时间"
              />
            </div>
            <div className="speed-range">
              <input
                type="number"
                min={0}
                step={0.5}
                value={window.limitBps / (1024 * 1024)}
                onChange={(event) =>
                  update(index, {
                    limitBps: Math.max(
                      0,
                      Math.round(Number(event.target.value || 0) * 1024 * 1024),
                    ),
                  })
                }
                aria-label="该时段限速"
              />
              <span>MB/s</span>
            </div>
            <button
              type="button"
              className="icon-btn danger mini"
              aria-label="删除时间段"
              onClick={() =>
                commit({
                  ...draft,
                  windows: draft.windows.filter((_, i) => i !== index),
                })
              }
            >
              <Trash2 size={14} />
            </button>
          </div>
        ))}
      </div>

      <div className="category-actions">
        <button type="button" className="btn-outlined" onClick={add}>
          <Plus size={14} /> 添加时间段
        </button>
        <span className="section-hint">
          跨午夜时间段会自动拆分显示；匹配规则为“最后一条命中优先”。
        </span>
      </div>
    </div>
  );
}
