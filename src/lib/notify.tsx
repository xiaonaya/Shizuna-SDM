import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { ipc } from "./ipc";
import { formatBytes } from "./format";
import type { SettingsView, TaskSnapshot } from "../types";

function truncate(value: string, max: number) {
  if (value.length <= max) return value;
  const head = value.slice(0, Math.floor(max / 2) - 1);
  const tail = value.slice(value.length - Math.floor(max / 2));
  return `${head}…${tail}`;
}

/**
 * Unified completion dispatcher:
 *  - always push an in-app「成就」弹窗（右上角，弹簧滑入 + 光扫，5.2s，悬停暂停）;
 *  - when the main window is not visible, try a Windows notification;
 *  - any native failure is silent and leaves the in-app card as the fallback.
 */
export async function notifyDownloadComplete(
  task: TaskSnapshot,
  settings: SettingsView | null,
) {
  // 屏幕右上角的独立小窗放「成就」式提示；即使主窗口收进托盘也能看见。
  void ipc
    .showAchievement({
      id: `complete-${task.id}`,
      overline: "下载完成",
      title: truncate(task.filename, 46),
      meta: formatBytes(task.totalBytes ?? task.receivedBytes),
      tone: "success",
      duration: 5200,
      fileId: task.id,
    })
    .catch((err) => console.warn("[sdm] achievement window unavailable", err));

  if (!settings?.notifyNative) return;
  try {
    const visible = await getCurrentWindow().isVisible();
    if (visible) return;

    let granted = await isPermissionGranted();
    if (!granted) {
      granted = (await requestPermission()) === "granted";
    }
    if (!granted) return;

    sendNotification({
      title: "下载完成",
      body: `${truncate(task.filename, 48)} · ${formatBytes(
        task.totalBytes ?? task.receivedBytes,
      )}`,
    });
  } catch (err) {
    // 降级：成就弹窗已经在层里了，恢复窗口即可看到；不向用户抛错。
    console.warn("[sdm] native notification unavailable", err);
  }
}

/** 失败提示：同一块成就板，图标换成逐个笔画出来的红叉。 */
export async function notifyDownloadFailed(
  task: TaskSnapshot,
  settings: SettingsView | null,
) {
  void ipc
    .showAchievement({
      id: `failed-${task.id}`,
      overline: "下载失败",
      title: truncate(task.filename, 46),
      meta: task.error?.trim() || "传输中断",
      tone: "error",
      duration: 6000,
      // 失败时没有可打开的文件，不给按钮
      fileId: null,
    })
    .catch((err) => console.warn("[sdm] achievement window unavailable", err));

  if (!settings?.notifyNative) return;
  try {
    const visible = await getCurrentWindow().isVisible();
    if (visible) return;

    let granted = await isPermissionGranted();
    if (!granted) {
      granted = (await requestPermission()) === "granted";
    }
    if (!granted) return;

    sendNotification({
      title: "下载失败",
      body: `${truncate(task.filename, 48)} · ${task.error?.trim() || "传输中断"}`,
    });
  } catch (err) {
    console.warn("[sdm] native notification unavailable", err);
  }
}
