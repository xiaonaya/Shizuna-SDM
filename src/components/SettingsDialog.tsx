import {
  Copy,
  FolderOpen,
  KeyRound,
  Moon,
  RefreshCw,
  Sun,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { disable, enable } from "@tauri-apps/plugin-autostart";
import type { AboutInfo, SettingsView } from "../types";
import { ipc } from "../lib/ipc";
import { dialogVariants, scrimVariants } from "../lib/motion";
import { IconButton } from "./IconButton";
import { useConfirm } from "./Confirm";
import { ThemePicker } from "./settings/ThemePicker";
import { CategoryRulesEditor } from "./settings/CategoryRulesEditor";
import { ScheduleEditor } from "./settings/ScheduleEditor";
import { SoundSettings } from "./settings/SoundSettings";
import { UpdateSettings } from "./settings/UpdateSettings";
import type { ThemeId } from "../lib/theme";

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

function Row({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div className="setting-row">
      <div className="setting-copy">
        <span>{title}</span>
        {hint && <small>{hint}</small>}
      </div>
      <div className="setting-control">{children}</div>
    </div>
  );
}

const LIMITS = [0, 5, 10, 20, 50];

export function SettingsDialog({
  open,
  settings,
  about,
  onClose,
  onPatch,
  onRefresh,
  pushNote,
  theme,
  onTheme,
  onProgressWindow,
}: {
  open: boolean;
  settings: SettingsView | null;
  about: AboutInfo | null;
  onClose: () => void;
  onPatch: (patch: Record<string, unknown>) => void;
  onRefresh: () => Promise<void>;
  pushNote: (level: string, message: string) => void;
  theme: ThemeId;
  onTheme: (theme: ThemeId) => void;
  onProgressWindow: (value: boolean) => void;
}) {
  const [secret, setSecret] = useState<string | null>(null);
  const confirm = useConfirm();

  useEffect(() => {
    if (!open) setSecret(null);
  }, [open]);

  if (!settings) {
    return (
      <AnimatePresence>
        {open && (
          <motion.div className="scrim" variants={scrimVariants} initial="initial" animate="animate" exit="exit">
            <div className="settings-dialog loading">设置加载中…</div>
          </motion.div>
        )}
      </AnimatePresence>
    );
  }

  const threadsPct = ((settings.defaultThreads - 1) / 31) * 100;

  async function pickDirectory() {
    try {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: settings?.defaultDir,
      });
      if (typeof selected === "string" && selected) {
        onPatch({ defaultDir: selected });
      }
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  async function toggleAutostart(value: boolean) {
    try {
      if (value) await enable();
      else await disable();
      onPatch({ autostart: value });
    } catch (err) {
      pushNote("error", `开机自启设置失败：${String(err)}`);
    }
  }

  async function revealSecret() {
    try {
      const value = await ipc.revealSecret();
      setSecret(value);
      return value;
    } catch (err) {
      pushNote("error", String(err));
      return null;
    }
  }

  async function copySecret() {
    const value = secret ?? (await revealSecret());
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      pushNote("info", "Secret 已复制");
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  async function regenerate() {
    const ok = await confirm({
      title: "重置桥接 Secret？",
      message: "重置后需要在 Edge 扩展里重新填写 Secret。",
      confirmLabel: "重置",
      danger: true,
      icon: "LockCurrent",
    });
    if (!ok) return;
    try {
      const value = await ipc.regenerateSecret();
      setSecret(value);
      await onRefresh();
      pushNote("warning", "Secret 已重置，请同步更新扩展");
    } catch (err) {
      pushNote("error", String(err));
    }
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
          onClick={onClose}
        >
          <motion.div
            className="settings-dialog"
            variants={dialogVariants}
            initial="initial"
            animate="animate"
            exit="exit"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="dialog-head">
              <div>
                <h2>设置</h2>
                <p>Shizuna · Material 3</p>
              </div>
              <IconButton label="关闭设置" onClick={onClose}>
                <X size={19} />
              </IconButton>
            </header>

            <div className="dialog-body">
              <section className="setting-section">
                <h4>下载</h4>
                <Row title="默认连接数" hint="每个任务的初始线程数，运行中也可调整">
                  <div className="inline-slider">
                    <input
                      className="m3-slider w-140"
                      type="range"
                      min={1}
                      max={32}
                      value={settings.defaultThreads}
                      style={{ "--pct": `${threadsPct}%` } as CSSProperties}
                      onChange={(event) =>
                        onPatch({ defaultThreads: Number(event.target.value) })
                      }
                    />
                    <b>{settings.defaultThreads}</b>
                  </div>
                </Row>
                {settings.defaultThreads > 16 && (
                  <p className="section-warn">超过 16 线程易触发服务器限流，仍允许调到 32。</p>
                )}

                <Row title="最大并发任务" hint="同时下载的任务数量">
                  <div className="stepper">
                    <button
                      type="button"
                      onClick={() =>
                        onPatch({
                          maxConcurrent: Math.max(1, settings.maxConcurrent - 1),
                        })
                      }
                    >
                      −
                    </button>
                    <b>{settings.maxConcurrent}</b>
                    <button
                      type="button"
                      onClick={() =>
                        onPatch({
                          maxConcurrent: Math.min(16, settings.maxConcurrent + 1),
                        })
                      }
                    >
                      +
                    </button>
                  </div>
                </Row>

                <Row title="全局限速" hint="所有任务共享的令牌桶">
                  <div className="limit-chips">
                    {LIMITS.map((mb) => {
                      const bps = mb * 1024 * 1024;
                      const selected = settings.globalLimitBps === bps;
                      return (
                        <button
                          key={mb}
                          type="button"
                          className={`limit-chip ${selected ? "selected" : ""}`}
                          onClick={() => onPatch({ globalLimitBps: bps })}
                        >
                          {mb === 0 ? "不限" : `${mb} MB/s`}
                        </button>
                      );
                    })}
                  </div>
                </Row>

                <Row title="默认目录" hint={settings.defaultDir}>
                  <button type="button" className="btn-outlined" onClick={pickDirectory}>
                    <FolderOpen size={15} /> 选择
                  </button>
                </Row>

                <Row title="完成后计算 SHA-256" hint="种子、安装包等大文件建议开启">
                  <Toggle
                    label="完成后计算 SHA-256"
                    checked={settings.hashAfterComplete}
                    onChange={(value) => onPatch({ hashAfterComplete: value })}
                  />
                </Row>

                <Row
                  title="镜像严格校验"
                  hint="开启时要求 ETag / Last-Modified 也一致；关闭后只比对大小，允许 CDN、反代重写响应头"
                >
                  <Toggle
                    label="镜像严格校验"
                    checked={settings.mirrorStrict}
                    onChange={(value) => onPatch({ mirrorStrict: value })}
                  />
                </Row>
              </section>

              <section className="setting-section">
                <h4>智能分类</h4>
                <CategoryRulesEditor
                  autoCategorize={settings.autoCategorize}
                  onToggle={(value) => onPatch({ autoCategorize: value })}
                  pushNote={pushNote}
                />
              </section>

              <section className="setting-section">
                <h4>计划限速</h4>
                <ScheduleEditor
                  schedule={settings.speedSchedule}
                  onChange={(next) => onPatch({ speedSchedule: next })}
                />
              </section>

              <section className="setting-section">
                <h4>系统与外观</h4>
                <Row title="开机自启">
                  <Toggle
                    label="开机自启"
                    checked={settings.autostart}
                    onChange={toggleAutostart}
                  />
                </Row>
                <Row title="关闭窗口时驻留托盘">
                  <Toggle
                    label="关闭窗口时驻留托盘"
                    checked={settings.closeToTray}
                    onChange={(value) => onPatch({ closeToTray: value })}
                  />
                </Row>
                <Row title="完成时发送系统通知">
                  <Toggle
                    label="完成时发送系统通知"
                    checked={settings.notifyNative}
                    onChange={(value) => onPatch({ notifyNative: value })}
                  />
                </Row>
                <Row
                  title="独立下载悬浮窗"
                  hint="像 IDM 一样，在桌面角落显示实时进度（默认关闭）"
                >
                  <Toggle
                    label="独立下载悬浮窗"
                    checked={settings.progressWindow}
                    onChange={onProgressWindow}
                  />
                </Row>
                <Row title="监听剪贴板" hint="检测到下载直链时在桌面右下角轻提示，不抢焦点">
                  <Toggle
                    label="监听剪贴板"
                    checked={settings.clipboardWatch}
                    onChange={(value) => onPatch({ clipboardWatch: value })}
                  />
                </Row>
                <Row title="仅识别常见文件后缀" hint="减少普通网页误报；关闭后更像宽松匹配">
                  <Toggle
                    label="仅识别常见文件后缀"
                    checked={settings.clipboardRequireExt}
                    onChange={(value) => onPatch({ clipboardRequireExt: value })}
                  />
                </Row>
                <Row title="氛围光" hint="背景柔和光晕，跟随主题换色；低配电脑自动降级">
                  <Toggle
                    label="氛围光"
                    checked={settings.ambientGlow}
                    onChange={(value) => onPatch({ ambientGlow: value })}
                  />
                </Row>
                <Row
                  title="独立窗口置顶"
                  hint="关闭后新增下载、悬浮窗不再盖在其他窗口上面"
                >
                  <Toggle
                    label="独立窗口置顶"
                    checked={settings.windowsOnTop}
                    onChange={(value) => onPatch({ windowsOnTop: value })}
                  />
                </Row>
                <Row
                  title="减弱圆角"
                  hint="关：Android 14–17 那种大圆角；开：更克制的直角感"
                >
                  <Toggle
                    label="减弱圆角"
                    checked={settings.radiusSoft}
                    onChange={(value) => onPatch({ radiusSoft: value })}
                  />
                </Row>
              </section>

              <section className="setting-section">
                <h4>主题</h4>
                <ThemePicker theme={theme} onTheme={onTheme} />
              </section>

              <section className="setting-section">
                <h4>声音提示</h4>
                <SoundSettings settings={settings} onPatch={onPatch} />
              </section>

              <section className="setting-section">
                <h4>Edge 桥接</h4>
                <div className="bridge-settings-line">
                  <span className={`live-dot ${settings.bridgeRunning ? "on" : "off"}`} />
                  <code>127.0.0.1:{settings.bridgePortActual || settings.bridgePort}</code>
                  <span className={settings.bridgeRunning ? "tone-ok" : "tone-warn"}>
                    {settings.bridgeRunning ? "运行中" : "未启动"}
                  </span>
                </div>
                <div className="secret-box">
                  <KeyRound size={15} />
                  <code>{secret ?? settings.bridgeSecretMasked}</code>
                  <button type="button" className="text-btn" onClick={revealSecret}>
                    {secret ? "已显示" : "显示"}
                  </button>
                  <button type="button" className="text-btn" onClick={copySecret}>
                    <Copy size={13} /> 复制
                  </button>
                  <button type="button" className="text-btn danger" onClick={regenerate}>
                    <RefreshCw size={13} /> 重置
                  </button>
                </div>
                <p className="section-hint">
                  Host 只接受回环地址，请求需携带 32 字节 Secret；Cookie 仅在扩展授权后随下载请求发送。
                </p>
              </section>

              <UpdateSettings
                settings={settings}
                onLocal={() => {
                  void onRefresh();
                }}
              />

              <section className="setting-section about-section">
                <h4>关于</h4>
                <div className="about-card">
                  <strong>Shizuna Download Manager v{about?.version ?? "0.1.0"}</strong>
                  <span>作者 {about?.author ?? "Shizuna"}</span>
                  <span>{about?.license ?? "PolyForm Noncommercial 1.0.0"}</span>
                  <span className="about-ai">
                    AI 参与：{about?.aiCredit ?? "DeepSeek v4.1 Flash 1017"}
                  </span>
                  <p>{about?.notice}</p>
                </div>
              </section>
            </div>

            <footer className="dialog-foot">
              <button type="button" className="btn-filled" onClick={onClose}>
                完成
              </button>
            </footer>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
