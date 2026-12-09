import { getCurrentWindow } from "@tauri-apps/api/window";

export type ResizeDirection =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

export const appWindow = getCurrentWindow();

export function minimizeWindow() {
  appWindow.minimize().catch(() => {});
}

export function toggleMaximizeWindow() {
  appWindow.toggleMaximize().catch(() => {});
}

export function closeWindow() {
  appWindow.close().catch(() => {});
}

export function startResize(direction: ResizeDirection) {
  appWindow.startResizeDragging(direction).catch(() => {});
}

export function hideCurrentWindow() {
  appWindow.hide().catch(() => {});
}
