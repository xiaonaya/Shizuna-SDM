import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  Download,
  Layers,
  Moon,
  Settings2,
  Sun,
  type LucideIcon,
} from "lucide-react";
import { motion } from "framer-motion";
import { layoutSpring } from "../lib/motion";
import { themeById, type ThemeId } from "../lib/theme";

export type Filter = "all" | "downloading" | "waiting" | "completed" | "failed";

const ITEMS: Array<{ id: Filter; label: string; icon: LucideIcon }> = [
  { id: "all", label: "全部", icon: Layers },
  { id: "downloading", label: "下载中", icon: Download },
  { id: "waiting", label: "等待", icon: Clock3 },
  { id: "completed", label: "已完成", icon: CheckCircle2 },
  { id: "failed", label: "失败", icon: AlertTriangle },
];

export function Rail({
  filter,
  counts,
  onFilter,
  onSettings,
  theme,
  onToggleTheme,
}: {
  filter: Filter;
  counts: Record<Filter, number>;
  onFilter: (filter: Filter) => void;
  onSettings: () => void;
  theme: ThemeId;
  onToggleTheme: () => void;
}) {
  return (
    <nav className="rail" aria-label="任务筛选">
      {ITEMS.map((item) => {
        const Icon = item.icon;
        const active = filter === item.id;
        return (
          <button
            key={item.id}
            type="button"
            className={`rail-item ${active ? "active" : ""}`}
            onClick={() => onFilter(item.id)}
            title={`${item.label}${counts[item.id] ? ` · ${counts[item.id]}` : ""}`}
          >
            <span className="rail-icon">
              {active && (
                <motion.span
                  layoutId="rail-pill"
                  className="rail-pill"
                  transition={layoutSpring}
                />
              )}
              <Icon size={19} strokeWidth={1.8} />
              {counts[item.id] > 0 && (
                <span className="rail-count">{counts[item.id]}</span>
              )}
            </span>
            <span className="rail-label">{item.label}</span>
          </button>
        );
      })}

      <span className="rail-spacer" />

      <button
        type="button"
        className="rail-item"
        onClick={onToggleTheme}
        title={`切换主题（当前：${themeById(theme).name}）`}
      >
        <span className="rail-icon">
          {themeById(theme).mode === "dark" ? <Sun size={19} /> : <Moon size={19} />}
        </span>
        <span className="rail-label">主题</span>
      </button>

      <button
        type="button"
        className="rail-item"
        onClick={onSettings}
        title="设置"
      >
        <span className="rail-icon">
          <Settings2 size={19} />
        </span>
        <span className="rail-label">设置</span>
      </button>
    </nav>
  );
}
