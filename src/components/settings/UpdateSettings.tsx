import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { CheckCircle2, Loader2, RefreshCw, TriangleAlert } from "lucide-react";
import { motion } from "framer-motion";
import type { SettingsView } from "../../types";
import { ipc } from "../../lib/ipc";
import { compareVersion, fetchReleases, pickLatest, type GithubRelease } from "../../lib/updates";

type CheckState =
  | { phase: "idle" }
  | { phase: "loading" }
  | { phase: "latest" }
  | { phase: "found"; release: GithubRelease }
  | { phase: "error"; message: string };

export function UpdateSettings({
  settings,
  onLocal,
}: {
  settings: SettingsView;
  onLocal: (view: SettingsView) => void;
}) {
  const [version, setVersion] = useState("");
  const [check, setCheck] = useState<CheckState>({ phase: "idle" });
  const [askPreview, setAskPreview] = useState(false);

  useEffect(() => {
    void getVersion().then(setVersion).catch(() => setVersion(""));
  }, []);

  async function runCheck(channel: "stable" | "preview" = settings.updateChannel) {
    setCheck({ phase: "loading" });
    try {
      const latest = pickLatest(await fetchReleases(), channel);
      if (!latest) {
        setCheck({ phase: "latest" });
        return;
      }
      if (version && compareVersion(latest.tag_name, version) <= 0) {
        setCheck({ phase: "latest" });
        return;
      }
      setCheck({ phase: "found", release: latest });
    } catch (err) {
      setCheck({ phase: "error", message: String(err) });
    }
  }

  async function chooseChannel(next: "stable" | "preview") {
    const view = await ipc.updateSettings({ updateChannel: next });
    onLocal(view);
    if (next === "preview") {
      setAskPreview(true);
    } else {
      void runCheck("stable");
    }
  }

  async function acceptPreview() {
    setAskPreview(false);
    void runCheck("preview");
  }

  return (
    <section className="setting-section update-section">
      <h4>更新</h4>

      <div className="setting-row">
        <div className="setting-copy">
          <span>更新渠道</span>
          <p>
            稳定版只收正式 Release，预览版会连 Preview 一起扫；预览版可能不稳定喵
          </p>
        </div>
        <div className="update-select-wrap">
          <select
            className="update-select"
            value={settings.updateChannel}
            onChange={(event) => void chooseChannel(event.target.value as "stable" | "preview")}
          >
            <option value="stable">稳定版 · Release</option>
            <option value="preview">预览版 · Preview</option>
          </select>
        </div>
      </div>

      <div className="setting-row">
        <div className="setting-copy">
          <span>检查更新</span>
          <p>当前版本 v{version || "0.9.0"}，从 GitHub Releases 拉取最新版本与说明</p>
        </div>
        <button
          type="button"
          className="update-btn"
          disabled={check.phase === "loading"}
          onClick={() => void runCheck()}
        >
          {check.phase === "loading" ? (
            <Loader2 size={14} className="add-spin" />
          ) : (
            <RefreshCw size={14} />
          )}
          检查更新
        </button>
      </div>

      {check.phase === "latest" && (
        <div className="update-result ok">
          <CheckCircle2 size={14} /> 已经是最新版本了喵
        </div>
      )}

      {check.phase === "error" && (
        <div className="update-result warn">
          <TriangleAlert size={14} /> 检查失败：{check.message}
        </div>
      )}

      {check.phase === "found" && (
        <motion.div
          className="update-card"
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
        >
          <div className="update-card-head">
            <div>
              <strong>
                {check.release.name || check.release.tag_name}
                <span className="update-tag">{check.release.tag_name}</span>
              </strong>
              <p>发布于 {new Date(check.release.published_at).toLocaleDateString()}</p>
            </div>
            <button
              type="button"
              className="update-btn primary"
              onClick={() => void openUrl(check.release.html_url)}
            >
              打开下载页
            </button>
          </div>
          <pre className="update-notes">{check.release.body?.trim() || "这个版本没写说明喵"}</pre>
        </motion.div>
      )}

      {askPreview && (
        <div className="update-ask">
          <div className="update-ask-card">
            <h5>要切到预览版吗喵？</h5>
            <p>
              预览版是还没充分测试的构建，可能崩、可能丢任务、接口也可能改；尝鲜可以，主力机建议留在稳定版喵。
            </p>
            <div className="update-ask-actions">
              <button
                type="button"
                className="update-btn ghost"
                onClick={() => setAskPreview(false)}
              >
                还是算了
              </button>
              <button type="button" className="update-btn primary" onClick={() => void acceptPreview()}>
                我知道，继续
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
