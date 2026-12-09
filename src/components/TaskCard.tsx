import {
  AlertTriangle,
  ArrowDownToLine,
  Check,
  ChevronDown,
  Clock3,
  Combine,
  Disc3,
  ExternalLink,
  File,
  FileArchive,
  FileAudio,
  FileCode2,
  FileText,
  FileVideo,
  Fingerprint,
  FolderOpen,
  FolderTree,
  Image,
  Minus,
  Network,
  Package,
  Pause,
  Play,
  Plus,
  Radar,
  ShieldCheck,
  X,
  type LucideIcon,
} from "lucide-react";
import { motion } from "framer-motion";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import type { TaskSnapshot, TaskStatus } from "../types";
import { formatBytes, formatDuration, formatEta, formatMoment, formatSpeed, shortSha } from "../lib/format";
import { ipc } from "../lib/ipc";
import { cardVariants, springs } from "../lib/motion";
import { IconButton } from "./IconButton";
import { useConfirm } from "./Confirm";

const STATUS_META: Record<
  TaskStatus,
  { label: string; icon: LucideIcon; tone: string }
> = {
  queued: { label: "等待", icon: Clock3, tone: "neutral" },
  probing: { label: "探测中", icon: Radar, tone: "primary" },
  downloading: { label: "下载中", icon: ArrowDownToLine, tone: "primary" },
  paused: { label: "已暂停", icon: Pause, tone: "neutral" },
  merging: { label: "合并中", icon: Combine, tone: "primary" },
  verifying: { label: "校验中", icon: ShieldCheck, tone: "primary" },
  completed: { label: "已完成", icon: Check, tone: "success" },
  failed: { label: "失败", icon: AlertTriangle, tone: "error" },
  cancelled: { label: "已取消", icon: X, tone: "neutral" },
};

function fileIcon(name: string): LucideIcon {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (["zip", "rar", "7z", "tar", "gz", "bz2", "xz"].includes(ext)) return FileArchive;
  if (["mp3", "flac", "wav", "aac", "m4a", "ogg"].includes(ext)) return FileAudio;
  if (["mp4", "mkv", "mov", "avi", "webm", "ts"].includes(ext)) return FileVideo;
  if (["png", "jpg", "jpeg", "gif", "webp", "svg", "psd"].includes(ext)) return Image;
  if (["exe", "msi", "apk", "deb", "dmg"].includes(ext)) return Package;
  if (["iso", "img"].includes(ext)) return Disc3;
  if (["js", "ts", "tsx", "rs", "py", "json", "html", "css"].includes(ext)) return FileCode2;
  if (["pdf", "doc", "docx", "txt", "md", "epub"].includes(ext)) return FileText;
  return File;
}

function speedOrDash(value: number): string {
  return value > 0 ? formatSpeed(value) : "—";
}

export function TaskCard({
  task,
  category,
  selected,
  onSelect,
  pushNote,
}: {
  task: TaskSnapshot;
  /** 已归档到的分类名；来自 TaskStore，不在引擎快照里。 */
  category?: string;
  selected: boolean;
  onSelect: () => void;
  pushNote: (level: string, message: string) => void;
}) {
  const ref = useRef<HTMLElement | null>(null);
  const confirm = useConfirm();
  const meta = STATUS_META[task.status] ?? STATUS_META.queued;
  const StatusIcon = meta.icon;
  const FileIcon = fileIcon(task.filename);
  const ratio = task.totalBytes
    ? Math.min(1, task.receivedBytes / task.totalBytes)
    : 0;
  const glowT =
    task.status === "downloading"
      ? Math.min(1, task.speedBps / (10 * 1024 * 1024))
      : 0;
  const active = ["queued", "probing", "downloading", "merging", "verifying"].includes(
    task.status,
  );
  const lanes = [...task.segments].sort((a, b) => a.index - b.index);
  const settled =
    task.status === "completed" ||
    task.status === "failed" ||
    task.status === "cancelled";
  const [showDetail, setShowDetail] = useState(false);
  const hasDetail = task.sources.length > 1 || lanes.length > 0;

  useEffect(() => {
    if (selected) {
      ref.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }, [selected]);

  function fire(promise: Promise<unknown>) {
    promise.catch((err) => pushNote("error", String(err)));
  }

  function changeThreads(delta: number) {
    const next = Math.min(32, Math.max(1, task.threads + delta));
    if (next !== task.threads) fire(ipc.setThreads(task.id, next));
  }

  return (
    <motion.article
      ref={ref}
      layout
      variants={cardVariants}
      initial="initial"
      animate="animate"
      exit="exit"
      className={`task-card status-${task.status} ${selected ? "selected" : ""}`}
      onClick={onSelect}
    >
      <div className="task-avatar">
        <FileIcon size={22} />
      </div>

      <div className="task-body">
        <div className="task-title-row">
          <div className="task-title-wrap">
            <h3 className="task-title" title={task.filename}>
              {task.filename}
            </h3>
            <div className="task-meta">
              <span>{task.domain}</span>
              <span className="meta-dot" />
              <span>{formatBytes(task.totalBytes ?? task.receivedBytes)}</span>
              <span className="meta-dot" />
              <span>{task.threads} 线程</span>
              {task.supportsRange === false && (
                <span className="tone-warn">单线程</span>
              )}
              {task.sha256 && (
                <span className="fingerprint" title={task.sha256}>
                  <Fingerprint size={12} />
                  {shortSha(task.sha256)}
                </span>
              )}
              {category && (
                <span className="category-badge" title={`已归档到「${category}」`}>
                  <FolderTree size={12} />
                  {category}
                </span>
              )}
            </div>
          </div>
          <span className={`status-chip ${meta.tone}`}>
            <StatusIcon size={13} />
            {meta.label}
          </span>
        </div>

        <div className="task-progress">
          <div
            className="progress-glow"
            style={
              {
                "--glow-alpha": glowT,
                filter: `blur(${4 + 16 * glowT}px)`,
              } as CSSProperties
            }
          />
          <div className="progress-track">
            <motion.div
              className="progress-fill"
              initial={false}
              animate={{ scaleX: ratio }}
              transition={springs.progress}
            />
          </div>
        </div>

        <div className="task-stats">
          {settled ? (
            <>
              <span className="stat-main">
                <b>{formatBytes(task.totalBytes ?? task.receivedBytes)}</b>
                <em>体积</em>
              </span>
              {task.avgSpeedBps > 0 && (
                <span>
                  <b>{formatSpeed(task.avgSpeedBps)}</b>
                  <em>平均</em>
                </span>
              )}
              {task.completedAtMs ? (
                <>
                  <span>
                    <b>
                      {formatDuration(task.completedAtMs - task.createdAtMs)}
                    </b>
                    <em>用时</em>
                  </span>
                  <span>
                    <b>{formatMoment(task.completedAtMs)}</b>
                    <em>完成</em>
                  </span>
                </>
              ) : (
                <span>
                  <b>{formatBytes(task.receivedBytes)}</b>
                  <em>已下载</em>
                </span>
              )}
            </>
          ) : (
            <>
              <span className="stat-main">
                <b>{formatSpeed(task.speedBps)}</b>
                <em>当前</em>
              </span>
              <span>
                <b>{speedOrDash(task.peakSpeedBps)}</b>
                <em>峰值</em>
              </span>
              <span>
                <b>{speedOrDash(task.avgSpeedBps)}</b>
                <em>平均</em>
              </span>
              <span>
                <b>{formatEta(task.etaSecs)}</b>
                <em>剩余</em>
              </span>
              <span>
                <b>
                  {task.activeWorkers}/{task.threads}
                </b>
                <em>连接</em>
              </span>
            </>
          )}
          <span className="stat-percent">{(ratio * 100).toFixed(1)}%</span>
          {hasDetail && (
            <button
              type="button"
              className={`task-detail-toggle ${showDetail ? "open" : ""}`}
              onClick={(event) => {
                event.stopPropagation();
                setShowDetail((value) => !value);
              }}
            >
              线程明细
              <ChevronDown size={12} />
            </button>
          )}
        </div>

        {showDetail && task.sources.length > 1 && (
          <div className="source-strip">
            <span className="lanes-label">源</span>
            {task.sources.map((source) => (
              <span
                key={source.url}
                className={`source-chip ${source.primary ? "primary" : ""} ${source.healthy ? "" : "bad"}`}
                title={source.url}
              >
                <i />
                {source.primary ? "主" : "镜"} · {formatBytes(source.bytesFetched)}
              </span>
            ))}
          </div>
        )}

        {showDetail && lanes.length > 0 && (
          <div className="lanes-wrap">
            <span className="lanes-label">
              <Network size={12} /> 线程明细
            </span>
            <div className="lanes">
              {lanes.map((lane) => (
                <span
                  key={lane.index}
                  className={`lane ${lane.active ? "on" : ""}`}
                  title={
                    lane.active
                      ? `线程 #${lane.index + 1} 正在下载，当前区间 ${formatBytes(
                          lane.received,
                        )}`
                      : `线程 #${lane.index + 1} 已完成`
                  }
                >
                  <i />
                  <span>#{lane.index + 1}</span>
                  <b>{formatBytes(lane.totalReceived)}</b>
                </span>
              ))}
            </div>
          </div>
        )}

        {task.error && (
          <p className="task-error">
            <AlertTriangle size={13} /> {task.error}
          </p>
        )}
      </div>

      <div className="task-side" onClick={(event) => event.stopPropagation()}>
        {(active || task.status === "paused") && (
          <div className="thread-stepper" title="调整连接数（立即生效）">
            <button type="button" onClick={() => changeThreads(-1)} aria-label="减少线程">
              <Minus size={13} />
            </button>
            <span>{task.threads}</span>
            <button type="button" onClick={() => changeThreads(1)} aria-label="增加线程">
              <Plus size={13} />
            </button>
          </div>
        )}

        <div className="task-actions">
          {active && (
            <IconButton
              label="暂停"
              className="tonal"
              onClick={() => fire(ipc.pause(task.id))}
            >
              <Pause size={17} />
            </IconButton>
          )}
          {(task.status === "paused" || task.status === "failed") && (
            <IconButton
              label="继续"
              className="filled"
              onClick={() => fire(ipc.resume(task.id))}
            >
              <Play size={17} />
            </IconButton>
          )}
          {task.status === "completed" && (
            <IconButton
              label="打开文件"
              className="tonal"
              onClick={() => fire(ipc.openFile(task.id))}
            >
              <ExternalLink size={17} />
            </IconButton>
          )}
          {(task.status === "completed" || task.status === "failed") && (
            <IconButton
              label="打开所在文件夹"
              onClick={() => fire(ipc.revealFile(task.id))}
            >
              <FolderOpen size={17} />
            </IconButton>
          )}
          {task.status !== "completed" && task.status !== "cancelled" && (
            <IconButton
              label="取消并删除临时文件"
              className="danger"
              onClick={async () => {
                const ok = await confirm({
                  title: "取消并删除临时文件？",
                  message: task.filename,
                  confirmLabel: "取消任务",
                  cancelLabel: "保留",
                  danger: true,
                  icon: "DropletBroken",
                });
                if (ok) fire(ipc.cancel(task.id, true));
              }}
            >
              <X size={17} />
            </IconButton>
          )}
        </div>
      </div>
    </motion.article>
  );
}
