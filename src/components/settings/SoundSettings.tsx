import { Volume2 } from "lucide-react";
import type { CSSProperties } from "react";
import type { SettingsView } from "../../types";
import { playSound, unlockAudio } from "../../lib/sound";

function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`switch ${checked ? "on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="switch-thumb" />
    </button>
  );
}

export function SoundSettings({
  settings,
  onPatch,
}: {
  settings: SettingsView;
  onPatch: (patch: Record<string, unknown>) => void;
}) {
  function preview(kind: "complete" | "error") {
    unlockAudio();
    void playSound(kind, settings.soundVolume);
  }

  return (
    <div className="sound-settings">
      <div className="setting-row">
        <div className="setting-copy">
          <span>声音提示</span>
          <small>完成与中断的听觉反馈；音频文件随应用打包，不走网络</small>
        </div>
        <Toggle
          label="声音提示"
          checked={settings.soundEnabled}
          onChange={(value) => onPatch({ soundEnabled: value })}
        />
      </div>

      <div className={`sound-grid ${settings.soundEnabled ? "" : "disabled"}`}>
        <div className="sound-item">
          <span className="sound-swatch complete" />
          <div>
            <strong>完成音</strong>
            <small>清脆上扬</small>
          </div>
          <button
            type="button"
            className="text-btn"
            onClick={() => preview("complete")}
          >
            试听
          </button>
          <Toggle
            label="完成音"
            checked={settings.soundComplete}
            onChange={(value) => onPatch({ soundComplete: value })}
          />
        </div>
        <div className="sound-item">
          <span className="sound-swatch error" />
          <div>
            <strong>中断音</strong>
            <small>低沉短促</small>
          </div>
          <button type="button" className="text-btn" onClick={() => preview("error")}>
            试听
          </button>
          <Toggle
            label="中断音"
            checked={settings.soundError}
            onChange={(value) => onPatch({ soundError: value })}
          />
        </div>
        <div className="sound-volume">
          <Volume2 size={15} />
          <input
            className="m3-slider"
            type="range"
            min={0}
            max={100}
            value={settings.soundVolume}
            style={{ "--pct": `${settings.soundVolume}%` } as CSSProperties}
            onChange={(event) =>
              onPatch({ soundVolume: Number(event.target.value) })
            }
            aria-label="提示音音量"
          />
          <b>{settings.soundVolume}</b>
        </div>
      </div>
    </div>
  );
}
