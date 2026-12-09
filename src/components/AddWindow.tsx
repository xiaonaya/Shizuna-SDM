import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  Clock3,
  Download,
  FileArchive,
  FileDown,
  FileText,
  Film,
  ExternalLink,
  FolderOpen,
  Link2,
  Loader2,
  Music,
  Package,
  Pause,
  Pencil,
  Play,
  Sliders,
  X,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { listen } from "@tauri-apps/api/event";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { ipc } from "../lib/ipc";
import { appWindow } from "../lib/window";
import { normalizeTheme } from "../lib/theme";
import { formatBytes, formatEta, formatSpeed, percent } from "../lib/format";
import type {
  CategoryRule,
  ProbeResult,
  SettingsView,
  TaskSnapshot,
} from "../types";

type ProbeState =
  | { phase: "idle" }
  | { phase: "loading" }
  | { phase: "ok"; result: ProbeResult }
  | { phase: "fail"; message: string };

const STATUS_TEXT: Record<string, string> = {
  queued: "排队中",
  probing: "探测中",
  downloading: "正在接收数据",
  paused: "已暂停",
  merging: "合并分片",
  verifying: "校验中",
  completed: "已完成",
  failed: "失败",
  cancelled: "已取消",
};

function filenameFromUrl(url: string): string {
  try {
    const path = new URL(url).pathname;
    const last = decodeURIComponent(path.split("/").filter(Boolean).pop() ?? "");
    return last || "";
  } catch {
    return "";
  }
}

function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

function FileGlyph({ name, size = 17 }: { name: string; size?: number }) {
  const ext = extensionOf(name);
  if (["zip", "rar", "7z", "tar", "gz", "xz"].includes(ext)) {
    return <FileArchive size={size} />;
  }
  if (["exe", "msi", "msix", "apk", "dmg", "iso"].includes(ext)) {
    return <Package size={size} />;
  }
  if (["mp4", "mkv", "avi", "mov", "webm"].includes(ext)) {
    return <Film size={size} />;
  }
  if (["mp3", "flac", "wav", "m4a", "ogg"].includes(ext)) {
    return <Music size={size} />;
  }
  if (["pdf", "doc", "docx", "txt", "md"].includes(ext)) {
    return <FileText size={size} />;
  }
  return <FileDown size={size} />;
}

export function AddWindow() {
  const [stage, setStage] = useState<"form" | "progress">("form");
  const [url, setUrl] = useState("");
  const [filename, setFilename] = useState("");
  const [filenameTouched, setFilenameTouched] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [saveDir, setSaveDir] = useState("");
  const [threads, setThreads] = useState(8);
  const [sha, setSha] = useState("");
  const [mirrors, setMirrors] = useState("");
  const [advanced, setAdvanced] = useState(false);
  const [detail, setDetail] = useState(false);
  const [categoryId, setCategoryId] = useState("");
  const [useCategoryPath, setUseCategoryPath] = useState(false);
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [rules, setRules] = useState<CategoryRule[]>([]);
  const [probe, setProbe] = useState<ProbeState>({ phase: "idle" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [task, setTask] = useState<TaskSnapshot | null>(null);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [lowPerf] = useState(() => {
    const nav = navigator as Navigator & { deviceMemory?: number };
    const cores = nav.hardwareConcurrency ?? 8;
    const memory = nav.deviceMemory ?? 8;
    return cores <= 4 || memory <= 4;
  });
  const urlRef = useRef<HTMLInputElement | null>(null);

  const selectedRule = useMemo(
    () => rules.find((rule) => rule.id === categoryId) ?? null,
    [rules, categoryId],
  );

  const load = useCallback(async () => {
    const [prefill, view, store] = await Promise.all([
      ipc.takeAddUrl().catch(() => null),
      ipc.getSettings().catch(() => null),
      ipc.getCategories().catch(() => null),
    ]);
    if (view) {
      setSettings(view);
      setSaveDir(view.defaultDir);
      setThreads(view.defaultThreads);
      document.documentElement.dataset.theme = normalizeTheme(view.theme);
      document.documentElement.dataset.radius = view.radiusSoft ? "soft" : "round";
    }
    if (store) setRules(store.rules.filter((rule) => rule.enabled));
    if (prefill) {
      setUrl(prefill);
      setFilename((current) => current || filenameFromUrl(prefill));
    }
    window.setTimeout(() => urlRef.current?.focus(), 140);
  }, []);

  useEffect(() => {
    void load();
    const off = listen("sdm://add-open", () => {
      setError(null);
      setProbe({ phase: "idle" });
      setStage("form");
      setTask(null);
      setTaskId(null);
      setDetail(false);
      setRenaming(false);
      void load();
    });
    return () => {
      void off.then((fn) => fn());
    };
  }, [load]);

  useProbeEffect(url, filenameTouched, setProbe, setFilename, setThreads);

  const close = useCallback(() => {
    ipc.closeAddWindow().catch(() => appWindow.hide());
  }, []);

  /** 复制链接 / 路径，按钮短暂显示“已复制” */
  async function copyText(text: string, key: string) {
    try {
      await writeText(text);
      setCopied(key);
      window.setTimeout(() => setCopied(null), 1500);
    } catch {
      /* 剪贴板被占用就算了 */
    }
  }

  async function pickFolder() {    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: saveDir || undefined,
    });
    if (typeof selected === "string" && selected) setSaveDir(selected);
  }

  function pickCategory(value: string) {
    setCategoryId(value);
    const rule = rules.find((item) => item.id === value);
    if (rule?.target) {
      setSaveDir(rule.target);
      setUseCategoryPath(true);
    } else {
      setUseCategoryPath(false);
    }
  }

  async function submit(later: boolean) {
    if (busy) return;
    if (!/^https?:\/\//i.test(url.trim())) {
      setError("链接要以 http:// 或 https:// 开头");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const id = await ipc.addTask({
        url: url.trim(),
        filename: filename.trim() || null,
        saveDir: saveDir || null,
        threads,
        expectedSha256: sha.trim() || null,
        mirrors: mirrors
          .split(/[\s,]+/)
          .map((item) => item.trim())
          .filter(Boolean),
      });
      if (later) await ipc.pause(id).catch(() => {});
      if (useCategoryPath && selectedRule && saveDir) {
        await ipc
          .updateCategories({
            schemaVersion: 1,
            rules: rules.map((rule) =>
              rule.id === selectedRule.id ? { ...rule, target: saveDir } : rule,
            ),
          })
          .catch(() => {});
      }
      setTaskId(id);
      setStage("progress");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  const resizeToken = useRef(0);

  /** 两个阶段内容高度差不少，窗口跟着慢慢收放 */
  async function animateHeight(target: number) {
    const token = ++resizeToken.current;
    try {
      const [scale, size] = await Promise.all([
        appWindow.scaleFactor(),
        appWindow.innerSize(),
      ]);
      const from = size.height / (scale || 1);
      const steps = 8;
      for (let i = 1; i <= steps; i++) {
        if (token !== resizeToken.current) return;
        const height = from + ((target - from) * i) / steps;
        await appWindow.setSize(new LogicalSize(528, Math.round(height)));
        await new Promise((resolve) => window.setTimeout(resolve, 14));
      }
    } catch {
      /* 窗口已关就当没事 */
    }
  }

  useEffect(() => {
    const done = task?.status === "completed";
    if (stage === "form") {
      void animateHeight(advanced ? 700 : 548);
    } else if (done) {
      void animateHeight(detail ? 620 : 492);
    } else {
      void animateHeight(detail ? 560 : 446);
    }
  }, [stage, advanced, detail, task?.status]);

  /** 进度阶段：直接轮询任务快照，少依赖事件通道 */
  useEffect(() => {
    if (stage !== "progress" || !taskId) return;    let alive = true;
    const pull = () => {
      ipc
        .listTasks()
        .then((list) => {
          if (!alive) return;
          const found = list.find((item) => item.id === taskId) ?? null;
          if (found) setTask(found);
        })
        .catch(() => {});
    };
    pull();
    const timer = window.setInterval(pull, 450);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [stage, taskId]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      }
      if (
        event.key === "Enter" &&
        stage === "form" &&
        !renaming &&
        !(event.target instanceof HTMLTextAreaElement)
      ) {
        event.preventDefault();
        void submit(false);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const ambient = settings?.ambientGlow ?? true;
  const probeInfo = probe.phase === "ok" ? probe.result : null;
  const displayName = filename || filenameFromUrl(url) || "未命名文件";
  const sizeText = probeInfo ? formatBytes(probeInfo.totalBytes ?? 0) : "";
  const pct = task ? percent(task.receivedBytes, task.totalBytes) : 0;
  const statusText = task ? (STATUS_TEXT[task.status] ?? task.status) : "准备中";

  /** 整个窗口表面都能拖着走，只有真正的控件除外 */
  function shellDrag(event: React.MouseEvent) {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (
      target.closest(
        "button, a, input, select, textarea, label, [data-no-drag], .add-seg, .add-advanced",
      )
    ) {
      return;
    }
    if (window.getSelection()?.toString()) return;
    void getCurrentWindow().startDragging().catch(() => {});
  }

  return (
    <div
      className="add-root"
      data-ambient={ambient ? "on" : "off"}
      data-perf={lowPerf ? "low" : "high"}
      data-stage={stage}
      onMouseDown={shellDrag}
    >
      <motion.div
        className="add-card"
        initial={{ opacity: 0, scale: 0.94, y: 16 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={{ type: "spring", stiffness: 260, damping: 26, mass: 0.9 }}
      >
        <div className="add-ambient" aria-hidden>
          <span className="add-blob add-blob-a" />
          <span className="add-blob add-blob-b" />
          <span className="add-pulse" />
        </div>

        <header className="add-head">
          <span className="add-mark">
            {stage === "form" ? (
              <Download size={16} />
            ) : task?.status === "completed" ? (
              <Check size={16} />
            ) : (
              <Play size={16} />
            )}
          </span>
          <div className="add-title">
            <p>SHIZUNA</p>
            <h1>
              {stage === "form"
                ? "新增下载"
                : task?.status === "completed"
                  ? "下载完成"
                  : task?.status === "paused"
                    ? "已暂停"
                    : task?.status === "failed"
                      ? "下载出错"
                      : "正在下载"}
            </h1>
          </div>
          <span className="add-state" data-tone={stage === "progress" ? "ok" : probe.phase}>
            {stage === "progress" ? statusText : stateLabel(probe.phase, probeInfo)}
          </span>
          <button type="button" className="add-x" onClick={close} aria-label="关闭">
            <X size={15} />
          </button>
        </header>

        <div className="add-body">
          <AnimatePresence initial={false} mode="popLayout">
            {stage === "form" ? (
              <motion.div
                key="form"
                layout
                className="add-stage"
                exit={{ opacity: 0, y: -8, transition: { duration: 0.18 } }}
              >
                <label className="add-field">
                  <span className="add-label">
                    <Link2 size={13} /> 链接
                  </span>
                  <div className="add-input-wrap">
                    <input
                      ref={urlRef}
                      className="add-input add-input-url"
                      value={url}
                      spellCheck={false}
                      placeholder="https://example.com/file.zip"
                      onChange={(event) => setUrl(event.target.value)}
                    />
                    {probe.phase === "loading" && (
                      <Loader2 size={14} className="add-spin" />
                    )}
                    {probeInfo && <Check size={14} className="add-ok" />}
                  </div>
                </label>

                <div className="add-probe">
                  {probeInfo ? (
                    <>
                      <span className="add-chip">{sizeText || "大小未知"}</span>
                      <span className="add-chip">
                        {probeInfo.supportsRange ? "可多线程" : "不支持分段"}
                      </span>
                      {probeInfo.warning && (
                        <span className="add-chip warn">
                          <AlertTriangle size={11} /> {probeInfo.warning}
                        </span>
                      )}
                    </>
                  ) : probe.phase === "fail" ? (
                    <span className="add-chip warn">
                      <AlertTriangle size={11} /> 探测失败，仍可直接开始
                    </span>
                  ) : (
                    <span className="add-chip dim">
                      粘上链接会自动识别文件名和大小
                    </span>
                  )}
                </div>

                <div className="add-file">
                  <motion.span
                    layoutId="file-icon"
                    className="add-file-icon"
                    transition={{ type: "spring", stiffness: 300, damping: 30 }}
                  >
                    <FileGlyph name={displayName} />
                  </motion.span>
                  <div className="add-file-main">
                    {renaming ? (
                      <input
                        className="add-input add-rename-input"
                        autoFocus
                        defaultValue={displayName}
                        onBlur={(event) => {
                          setFilename(event.target.value.trim());
                          setFilenameTouched(true);
                          setRenaming(false);
                        }}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") {
                            event.currentTarget.blur();
                          }
                        }}
                      />
                    ) : (
                      <motion.span
                        layoutId="file-name"
                        className="add-file-name"
                        transition={{ type: "spring", stiffness: 300, damping: 30 }}
                      >
                        {displayName}
                      </motion.span>
                    )}
                    <span className="add-file-sub">
                      {sizeText || "等待探测"} · {hostOf(url) || "未知来源"}
                    </span>
                  </div>
                  {!renaming && (
                    <button
                      type="button"
                      className="add-rename"
                      onClick={() => setRenaming(true)}
                      title="重命名"
                    >
                      <Pencil size={13} />
                    </button>
                  )}
                </div>

                <div className="add-grid">
                  <label className="add-field">
                    <span className="add-label">分类</span>
                    <div className="add-select-wrap">
                      <select
                        className="add-input add-select"
                        value={categoryId}
                        onChange={(event) => pickCategory(event.target.value)}
                      >
                        <option value="">不指定</option>
                        {rules.map((rule) => (
                          <option key={rule.id} value={rule.id}>
                            {rule.name}
                          </option>
                        ))}
                      </select>
                      <ChevronDown size={13} className="add-select-arrow" />
                    </div>
                  </label>

                  <div className="add-field">
                    <span className="add-label">线程</span>
                    <div className="add-stepper">
                      {[4, 8, 16].map((value) => (
                        <button
                          key={value}
                          type="button"
                          className={threads === value ? "on" : ""}
                          onClick={() => setThreads(value)}
                        >
                          {value}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="add-field add-field-wide">
                    <span className="add-label">另存为</span>
                    <div className="add-path">
                      <input
                        className="add-input add-input-path"
                        value={saveDir}
                        spellCheck={false}
                        placeholder="选择保存目录"
                        onChange={(event) => setSaveDir(event.target.value)}
                      />
                      <button type="button" className="add-pick" onClick={pickFolder}>
                        <FolderOpen size={14} /> 选择
                      </button>
                    </div>
                  </div>
                </div>

                {selectedRule && (
                  <label className="add-check">
                    <input
                      type="checkbox"
                      checked={useCategoryPath}
                      onChange={(event) => setUseCategoryPath(event.target.checked)}
                    />
                    <span>让「{selectedRule.name}」以后都保存到这个目录</span>
                  </label>
                )}

                <div className="add-row">
                  <button
                    type="button"
                    className={`add-advanced ${advanced ? "open" : ""}`}
                    onClick={() => setAdvanced((value) => !value)}
                  >
                    <Sliders size={13} /> 校验与镜像
                    <ChevronDown size={13} className="add-advanced-arrow" />
                  </button>
                </div>

                <AnimatePresence initial={false}>
                  {advanced && (
                    <motion.div
                      className="add-more"
                      initial={{ opacity: 0, height: 0 }}
                      animate={{ opacity: 1, height: "auto" }}
                      exit={{ opacity: 0, height: 0 }}
                      transition={{ duration: 0.24, ease: [0.2, 0.8, 0.2, 1] }}
                    >
                      <label className="add-field">
                        <span className="add-label">SHA-256（可选）</span>
                        <input
                          className="add-input add-mono"
                          value={sha}
                          spellCheck={false}
                          placeholder="下载完成后比对，不匹配会标红"
                          onChange={(event) => setSha(event.target.value)}
                        />
                      </label>
                      <label className="add-field">
                        <span className="add-label">备用镜像（空格或逗号分隔）</span>
                        <textarea
                          className="add-input add-mono add-textarea"
                          value={mirrors}
                          spellCheck={false}
                          rows={2}
                          placeholder="https://mirror-a.com/file.zip https://mirror-b.com/file.zip"
                          onChange={(event) => setMirrors(event.target.value)}
                        />
                      </label>
                    </motion.div>
                  )}
                </AnimatePresence>

                {error && (
                  <div className="add-error">
                    <AlertTriangle size={13} /> {error}
                  </div>
                )}
              </motion.div>
            ) : (
              <motion.div
                key="progress"
                layout
                className="add-stage add-stage-progress"
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.26, delay: 0.06 }}
              >
                <div className="add-file">
                  <motion.span
                    layoutId="file-icon"
                    className="add-file-icon"
                    transition={{ type: "spring", stiffness: 300, damping: 30 }}
                  >
                    <FileGlyph name={displayName} />
                  </motion.span>
                  <div className="add-file-main">
                    <motion.span
                      layoutId="file-name"
                      className="add-file-name"
                      transition={{ type: "spring", stiffness: 300, damping: 30 }}
                    >
                      {task?.filename || displayName}
                    </motion.span>
                    <span className="add-file-sub">
                      {task?.savePath || `${saveDir}\\${displayName}`}
                    </span>
                  </div>
                  <span className="add-pct">{pct.toFixed(0)}%</span>
                </div>

                <div className="add-bar">
                  <motion.div
                    className={`add-bar-fill ${task?.status === "completed" ? "done" : ""}`}
                    initial={{ scaleX: 0 }}
                    animate={{ scaleX: Math.max(0.004, pct / 100) }}
                    transition={{ type: "spring", stiffness: 140, damping: 26 }}
                  />
                </div>

                {task?.status === "completed" ? (
                  <motion.div
                    className="add-done"
                    initial={{ opacity: 0, y: 8 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ duration: 0.26 }}
                  >
                    <div className="add-done-head">
                      <span className="add-done-mark">
                        <Check size={15} />
                      </span>
                      <div>
                        <strong>下载完成</strong>
                        <span>
                          已下载 {formatBytes(task.totalBytes ?? task.receivedBytes)}
                          {task.totalBytes ? `（${task.totalBytes} 字节）` : ""}
                        </span>
                      </div>
                    </div>

                    <div className="add-copy-row">
                      <span className="add-copy-key">地址</span>
                      <code className="add-copy-val" title={task.url}>
                        {task.url}
                      </code>
                      <button
                        type="button"
                        className="add-copy-btn"
                        onClick={() => void copyText(task.url, "url")}
                      >
                        {copied === "url" ? "已复制" : "复制"}
                      </button>
                    </div>

                    <div className="add-copy-row">
                      <span className="add-copy-key">另存为</span>
                      <code className="add-copy-val" title={task.savePath}>
                        {task.savePath}
                      </code>
                      <button
                        type="button"
                        className="add-copy-btn"
                        onClick={() => void copyText(task.savePath, "path")}
                      >
                        {copied === "path" ? "已复制" : "复制"}
                      </button>
                    </div>
                  </motion.div>
                ) : (
                  <div className="add-stats">
                  <div>
                    <span>文件大小</span>
                    <strong>{task?.totalBytes ? formatBytes(task.totalBytes) : "未知"}</strong>
                  </div>
                  <div>
                    <span>已下载</span>
                    <strong>{formatBytes(task?.receivedBytes ?? 0)}</strong>
                  </div>
                  <div>
                    <span>传输速度</span>
                    <strong className="add-live">{formatSpeed(task?.speedBps ?? 0)}</strong>
                  </div>
                  <div>
                    <span>剩余时间</span>
                    <strong>{formatEta(task?.etaSecs ?? null)}</strong>
                  </div>
                  </div>
                )}

                {task?.status !== "completed" && (
                  <div className="add-progress-row">
                    <span className="add-chip">
                      {task?.activeWorkers ?? 0}/{task?.threads ?? threads} 连接
                    </span>
                  <span className="add-chip">{task?.parts ?? 0} 分片</span>
                  {task?.supportsRange === false && (
                    <span className="add-chip warn">单连接</span>
                  )}
                  {task?.error && (
                    <span className="add-chip warn">
                      <AlertTriangle size={11} /> {task.error}
                    </span>
                  )}
                  <button
                    type="button"
                    className={`add-advanced ${detail ? "open" : ""}`}
                    onClick={() => setDetail((value) => !value)}
                  >
                    {detail ? "收起细节" : "线程细节"}
                    <ChevronDown size={13} className="add-advanced-arrow" />
                  </button>
                  </div>
                )}

                <AnimatePresence initial={false}>
                  {detail && (
                    <motion.div
                      className="add-segments"
                      initial={{ opacity: 0, height: 0 }}
                      animate={{ opacity: 1, height: "auto" }}
                      exit={{ opacity: 0, height: 0 }}
                      transition={{ duration: 0.22, ease: [0.2, 0.8, 0.2, 1] }}
                    >
                      {(task?.segments ?? []).slice(0, 8).map((segment) => {
                        const span = Math.max(1, segment.end - segment.start);
                        const ratio = Math.min(1, segment.received / span);
                        return (
                          <div className="add-seg" key={segment.index}>
                            <span className="add-seg-idx">{segment.index + 1}</span>
                            <span className="add-seg-bar">
                              <i style={{ width: `${ratio * 100}%` }} />
                            </span>
                            <span className="add-seg-num">
                              {formatBytes(segment.received)}
                            </span>
                            <span
                              className={`add-seg-dot ${segment.active ? "on" : ""}`}
                            />
                          </div>
                        );
                      })}
                      {!task?.segments?.length && (
                        <span className="add-chip dim">还没有分段信息</span>
                      )}
                    </motion.div>
                  )}
                </AnimatePresence>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        <footer className="add-foot">
          {stage === "form" ? (
            <>
              <span className="add-hint">回车开始 · Esc 关闭</span>
              <div className="add-actions">
                <button type="button" className="add-btn ghost" onClick={close}>
                  取消
                </button>
                <button
                  type="button"
                  className="add-btn tonal"
                  disabled={busy}
                  onClick={() => void submit(true)}
                >
                  <Clock3 size={14} /> 稍后下载
                </button>
                <motion.button
                  type="button"
                  className="add-btn primary"
                  disabled={busy}
                  onClick={() => void submit(false)}
                  whileHover={{ scale: 1.02 }}
                  whileTap={{ scale: 0.975 }}
                >
                  {busy ? (
                    <Loader2 size={14} className="add-spin" />
                  ) : (
                    <Download size={14} />
                  )}
                  开始下载
                </motion.button>
              </div>
            </>
          ) : (
            <>
              <span className="add-hint">
                {task?.status === "completed"
                  ? "下载完成，文件已经就位"
                  : "关掉这个窗口后，下载会在主窗口继续"}
              </span>
              <div className="add-actions">
                {task?.status === "completed" ? (
                  <>
                    <button
                      type="button"
                      className="add-btn ghost"
                      onClick={() =>
                        taskId && ipc.revealFile(taskId).catch(() => {})
                      }
                    >
                      <FolderOpen size={14} /> 打开文件夹
                    </button>
                    <button
                      type="button"
                      className="add-btn ghost"
                      onClick={close}
                    >
                      关闭
                    </button>
                    <button
                      type="button"
                      className="add-btn primary"
                      onClick={() =>
                        taskId && ipc.openFile(taskId).catch(() => {})
                      }
                    >
                      <ExternalLink size={14} /> 打开文件
                    </button>
                  </>
                ) : (
                  <>
                    <button
                      type="button"
                      className="add-btn ghost"
                      onClick={() => taskId && ipc.cancel(taskId).catch(() => {})}
                    >
                      取消任务
                    </button>
                    <button
                      type="button"
                      className="add-btn tonal"
                      onClick={() => {
                        if (!taskId) return;
                        const call =
                          task?.status === "paused" ? ipc.resume : ipc.pause;
                        call(taskId).catch(() => {});
                      }}
                    >
                      {task?.status === "paused" ? (
                        <>
                          <Play size={14} /> 继续
                        </>
                      ) : (
                        <>
                          <Pause size={14} /> 暂停
                        </>
                      )}
                    </button>
                    <button type="button" className="add-btn primary" onClick={close}>
                      后台运行
                    </button>
                  </>
                )}
              </div>
            </>
          )}
        </footer>
      </motion.div>
    </div>
  );
}

function stateLabel(phase: ProbeState["phase"], info: ProbeResult | null): string {
  if (phase === "loading") return "探测中";
  if (phase === "ok") return info?.supportsRange ? "支持分段" : "单连接";
  if (phase === "fail") return "无法探测";
  return "待填写";
}

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return "";
  }
}

/** 链接变化时轻探一次，拿文件名 / 大小 / 建议线程 */
function useProbeEffect(
  url: string,
  filenameTouched: boolean,
  setProbe: (state: ProbeState) => void,
  setFilename: (updater: (current: string) => string) => void,
  setThreads: (updater: (current: number) => number) => void,
) {
  useEffect(() => {
    if (!/^https?:\/\//i.test(url)) {
      setProbe({ phase: "idle" });
      return;
    }
    let alive = true;
    setProbe({ phase: "loading" });
    const timer = window.setTimeout(() => {
      ipc
        .probe(url)
        .then((result) => {
          if (!alive) return;
          setProbe({ phase: "ok", result });
          if (!filenameTouched) {
            setFilename(() => result.filename || filenameFromUrl(url));
          }
          if (result.supportsRange && result.recommendedThreads > 0) {
            setThreads((current) =>
              current === 8 ? result.recommendedThreads : current,
            );
          }
        })
        .catch((err) => {
          if (alive) setProbe({ phase: "fail", message: String(err) });
        });
    }, 420);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [url, filenameTouched, setProbe, setFilename, setThreads]);
}
