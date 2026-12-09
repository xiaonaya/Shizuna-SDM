import {
  AlertTriangle,
  ChevronDown,
  ClipboardPaste,
  Download,
  Fingerprint,
  Link2,
  Network,
  Sparkles,
  Zap,
} from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useRef, useState, type CSSProperties, type FormEvent } from "react";
import type { ProbeResult } from "../types";
import { ipc } from "../lib/ipc";
import { formatBytes } from "../lib/format";
import { popVariants, springs } from "../lib/motion";

export function Composer({
  url,
  onUrl,
  threads,
  onThreads,
  onAdd,
  busy,
  pushNote,
}: {
  url: string;
  onUrl: (value: string) => void;
  threads: number;
  onThreads: (value: number) => void;
  onAdd: (url: string, threads: number, hash?: string, mirrors?: string[]) => void;
  busy: boolean;
  pushNote: (level: string, message: string) => void;
}) {
  const [probe, setProbe] = useState<ProbeResult | null>(null);
  const [probeError, setProbeError] = useState<string | null>(null);
  const [threadsOpen, setThreadsOpen] = useState(false);
  const [hashOpen, setHashOpen] = useState(false);
  const [hash, setHash] = useState("");
  const [hashInvalid, setHashInvalid] = useState(false);
  const [mirrorsOpen, setMirrorsOpen] = useState(false);
  const [mirrorsText, setMirrorsText] = useState("");
  const popRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!/^https?:\/\//i.test(url)) {
      setProbe(null);
      setProbeError(null);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(async () => {
      try {
        const result = await ipc.probe(url);
        if (alive) {
          setProbe(result);
          setProbeError(null);
        }
      } catch (err) {
        if (alive) {
          setProbe(null);
          setProbeError(String(err));
        }
      }
    }, 600);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [url]);

  useEffect(() => {
    if (!threadsOpen) return;
    const onDown = (event: PointerEvent) => {
      if (popRef.current && !popRef.current.contains(event.target as Node)) {
        setThreadsOpen(false);
      }
    };
    document.addEventListener("pointerdown", onDown);
    return () => document.removeEventListener("pointerdown", onDown);
  }, [threadsOpen]);

  async function paste() {
    try {
      const text = await ipc.clipboardUrl();
      if (text) {
        onUrl(text);
        setThreadsOpen(false);
      } else {
        pushNote("warning", "剪贴板里没有 http/https 链接");
      }
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    const value = url.trim();
    if (!value || busy) return;
    const expected = hash.trim();
    if (expected && !/^[0-9a-f]{64}$/i.test(expected)) {
      setHashInvalid(true);
      return;
    }
    setHashInvalid(false);
    const mirrors = mirrorsText
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => /^https?:\/\//i.test(line));
    onAdd(value, threads, expected || undefined, mirrors.length ? mirrors : undefined);
  }

  const pct = ((threads - 1) / 31) * 100;

  return (
    <div className="composer-wrap">
      <form className="composer" onSubmit={submit}>
        <Link2 size={19} className="composer-lead" />
        <input
          className="composer-input"
          value={url}
          onChange={(event) => onUrl(event.target.value)}
          placeholder="粘贴 http/https 链接，回车开始下载"
          spellCheck={false}
          autoFocus
        />
        <button
          type="button"
          className="icon-btn"
          onClick={paste}
          title="从剪贴板粘贴"
          aria-label="从剪贴板粘贴"
        >
          <ClipboardPaste size={18} />
        </button>

        <div className="thread-control" ref={popRef}>
          <button
            type="button"
            className={`thread-chip ${threadsOpen ? "open" : ""}`}
            onClick={() => setThreadsOpen((open) => !open)}
            title="调整单任务连接数（1–32）"
          >
            <Network size={15} />
            {threads} 线程
            <ChevronDown size={14} className="chevron" />
          </button>

          <AnimatePresence>
            {threadsOpen && (
              <motion.div
                className="popover thread-pop"
                variants={popVariants}
                initial="initial"
                animate="animate"
                exit="exit"
              >
                <div className="popover-head">
                  <span>单任务连接数</span>
                  <b>{threads}</b>
                </div>
                <input
                  className="m3-slider"
                  type="range"
                  min={1}
                  max={32}
                  value={threads}
                  style={{ "--pct": `${pct}%` } as CSSProperties}
                  onChange={(event) => onThreads(Number(event.target.value))}
                />
                <div className="popover-scale">
                  <span>单线 1</span>
                  <span>平衡 8</span>
                  <span>多线 16</span>
                  <span>激进 32</span>
                </div>
                {threads > 16 && (
                  <p className="popover-warn">
                    <Zap size={13} />
                    激进模式：易触发服务器限流，仍允许调到 32
                  </p>
                )}
                {probe?.supportsRange && (
                  <button
                    type="button"
                    className="suggest"
                    onClick={() => onThreads(probe.recommendedThreads)}
                  >
                    <Sparkles size={14} />
                    采用建议 · {probe.recommendedThreads} 线程
                  </button>
                )}
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        <motion.button
          type="submit"
          className="btn-filled composer-go"
          disabled={busy || !url.trim()}
          whileHover={{ scale: 1.02 }}
          whileTap={{ scale: 0.97 }}
          transition={springs.snappy}
        >
          <Download size={16} />
          {busy ? "投递中…" : "开始下载"}
        </motion.button>
      </form>

      <div className="mirror-line">
        <button
          type="button"
          className="text-btn"
          onClick={() => setMirrorsOpen((open) => !open)}
        >
          <Network size={13} />
          {mirrorsOpen ? "收起备用链接" : "添加备用链接"}
          {mirrorsText.trim() && <span className="mirror-count">已填</span>}
        </button>
        {mirrorsOpen && (
          <textarea
            className="mirror-input"
            value={mirrorsText}
            onChange={(event) => setMirrorsText(event.target.value)}
            placeholder="每行一个镜像 URL，例如 https://mirror.example.com/file.zip"
            rows={3}
            spellCheck={false}
          />
        )}
      </div>

      <div className="hash-line">
        <button
          type="button"
          className="text-btn"
          onClick={() => setHashOpen((open) => !open)}
        >
          <Fingerprint size={13} />
          {hashOpen ? "收起 Hash 校验" : "添加 SHA-256 校验"}
        </button>
        {hashOpen && (
          <input
            className={`hash-input ${hashInvalid ? "invalid" : ""}`}
            value={hash}
            onChange={(event) => {
              setHash(event.target.value);
              setHashInvalid(false);
            }}
            placeholder="64 位 SHA-256（可选）"
            spellCheck={false}
          />
        )}
        {hash && !hashOpen && (
          <span className="hash-chip">…{hash.slice(-8)}</span>
        )}
        {hashInvalid && (
          <span className="tone-error">SHA-256 应为 64 位十六进制</span>
        )}
      </div>

      <div className="probe-line">
        {probe ? (
          <>
            <span className="probe-name">{probe.filename}</span>
            <span>{formatBytes(probe.totalBytes)}</span>
            {probe.supportsRange ? (
              <span className="tone-ok">Range ✓</span>
            ) : (
              <span className="tone-warn">单线程</span>
            )}
            <span className="probe-dim">建议 {probe.recommendedThreads} 线程</span>
            {probe.supportsRange && (
              <button
                type="button"
                className="text-btn"
                onClick={() => onThreads(probe.recommendedThreads)}
              >
                采用建议
              </button>
            )}
            {probe.warning && (
              <span className="tone-warn">
                <AlertTriangle size={12} /> {probe.warning}
              </span>
            )}
          </>
        ) : probeError ? (
          <span className="tone-warn">探测失败：{probeError}</span>
        ) : (
          <span className="probe-dim">
            支持断点续传、Range 分段与全局限速；文件名会自动识别。
          </span>
        )}
      </div>
    </div>
  );
}
