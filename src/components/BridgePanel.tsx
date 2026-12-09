import { Copy, KeyRound, Settings2, Unplug } from "lucide-react";
import { useState } from "react";
import type { SettingsView } from "../types";
import { ipc } from "../lib/ipc";

export function BridgePanel({
  settings,
  onSettings,
  pushNote,
}: {
  settings: SettingsView | null;
  onSettings: () => void;
  pushNote: (level: string, message: string) => void;
}) {
  const [secret, setSecret] = useState<string | null>(null);

  async function reveal() {
    try {
      setSecret(await ipc.revealSecret());
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  async function copy() {
    try {
      const value = secret ?? (await ipc.revealSecret());
      setSecret(value);
      await navigator.clipboard.writeText(value);
      pushNote("info", "Secret 已复制，粘贴到 Edge 扩展 Options");
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  const running = !!settings?.bridgeRunning;
  const port = settings?.bridgePortActual || settings?.bridgePort || 0;

  return (
    <section className="panel bridge-panel">
      <header className="panel-head">
        <h3>
          <span className={`live-dot ${running ? "on" : "off"}`} />
          Edge 桥接
        </h3>
        <button type="button" className="text-btn" onClick={onSettings}>
          <Settings2 size={13} /> 管理
        </button>
      </header>

      <div className="bridge-address">
        <Unplug size={15} />
        <code>127.0.0.1:{port || "—"}</code>
        <span className={running ? "tone-ok" : "tone-warn"}>
          {running ? "运行中" : "未启动"}
        </span>
      </div>

      <div className="bridge-secret">
        <KeyRound size={14} />
        <code>{secret ?? settings?.bridgeSecretMasked ?? ""}</code>
        <button type="button" className="text-btn" onClick={reveal}>
          {secret ? "已显示" : "显示"}
        </button>
        <button type="button" className="text-btn" onClick={copy}>
          <Copy size={13} /> 复制
        </button>
      </div>

      <p className="panel-hint">
        在扩展 Options 填入一次；改端口或 Secret 后需重新填写。
      </p>
    </section>
  );
}
