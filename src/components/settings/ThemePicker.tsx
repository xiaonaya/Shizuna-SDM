import { motion } from "framer-motion";
import { THEMES, type ThemeId } from "../../lib/theme";

export function ThemePicker({
  theme,
  onTheme,
}: {
  theme: ThemeId;
  onTheme: (theme: ThemeId) => void;
}) {
  return (
    <div className="theme-picker">
      {THEMES.map((option) => {
        const selected = option.id === theme;
        return (
          <button
            key={option.id}
            type="button"
            className={`theme-card ${selected ? "selected" : ""}`}
            onClick={() => onTheme(option.id)}
            aria-pressed={selected}
          >
            {selected && (
              <motion.span
                layoutId="theme-selected-ring"
                className="theme-ring"
                transition={{ type: "spring", stiffness: 460, damping: 32 }}
              />
            )}
            <span
              className="theme-preview"
              style={{ background: option.surface }}
            >
              <span
                className="tp-header"
                style={{ background: option.container }}
              />
              <span className="tp-card" style={{ background: option.container }}>
                <span className="tp-dot" style={{ background: option.accent }} />
                <span className="tp-lines">
                  <i style={{ background: option.accent, opacity: 0.8 }} />
                  <i style={{ background: option.accent, opacity: 0.35 }} />
                </span>
              </span>
              <span
                className="tp-progress"
                style={{
                  background: `linear-gradient(90deg, ${option.accent}, ${option.container})`,
                }}
              />
            </span>
            <span className="theme-name">{option.name}</span>
            <small>{option.tagline}</small>
          </button>
        );
      })}
    </div>
  );
}
