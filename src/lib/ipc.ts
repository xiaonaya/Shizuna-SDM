import { invoke } from "@tauri-apps/api/core";
import type {
  AboutInfo,
  CategoryPreview,
  CategoryStore,
  RecoveryInfo,
  ProbeResult,
  SettingsView,
  TaskSnapshot,
} from "../types";

export const ipc = {
  listTasks: () => invoke<TaskSnapshot[]>("cmd_list_tasks"),
  /** id → 分类名，用于启动时补齐任务卡徽标（引擎快照不含分类）。 */
  taskCategories: () =>
    invoke<Record<string, string>>("cmd_task_categories"),

  addTask: (req: {
    url: string;
    saveDir?: string | null;
    threads?: number | null;
    filename?: string | null;
    expectedSha256?: string | null;
    mirrors?: string[] | null;
  }) => invoke<string>("cmd_add_task", { req }),

  probe: (url: string) => invoke<ProbeResult>("cmd_probe_url", { url }),

  pause: (id: string) => invoke<void>("cmd_pause_task", { id }),
  resume: (id: string) => invoke<void>("cmd_resume_task", { id }),
  cancel: (id: string, deleteParts = true) =>
    invoke<void>("cmd_cancel_task", { req: { id, deleteParts } }),
  setThreads: (id: string, threads: number) =>
    invoke<void>("cmd_set_task_threads", { req: { id, threads } }),
  pauseAll: () => invoke<void>("cmd_pause_all"),
  resumeAll: () => invoke<void>("cmd_resume_all"),

  openFile: (id: string) => invoke<void>("cmd_open_file", { id }),
  revealFile: (id: string) => invoke<void>("cmd_reveal_file", { id }),

  getSettings: () => invoke<SettingsView>("cmd_get_settings"),
  updateSettings: (patch: Record<string, unknown>) =>
    invoke<SettingsView>("cmd_update_settings", { patch }),
  revealSecret: () => invoke<string>("cmd_reveal_secret"),
  regenerateSecret: () => invoke<string>("cmd_regenerate_secret"),
  clipboardUrl: () => invoke<string | null>("cmd_clipboard_url"),

  showProgressWindow: () => invoke<void>("cmd_show_progress_window"),
  toggleProgressWindow: () => invoke<boolean>("cmd_toggle_progress_window"),
  hideProgressWindow: () => invoke<void>("cmd_hide_progress_window"),

  /** 「新增下载」独立弹窗 */
  openAddWindow: (url: string) => invoke<void>("cmd_open_add_window", { url }),
  closeAddWindow: () => invoke<void>("cmd_close_add_window"),
  takeAddUrl: () => invoke<string | null>("cmd_take_add_url"),

  /** 弹出屏幕右上角的成就式完成提示（独立置顶小窗）。 */
  showAchievement: (payload: {
    id: string;
    overline: string;
    title: string;
    meta?: string | null;
    tone?: string | null;
    duration?: number | null;
    fileId?: string | null;
  }) => invoke<void>("cmd_show_achievement", { payload }),
  hideAchievement: () => invoke<void>("cmd_hide_achievement"),

  showMainWindow: () => invoke<void>("cmd_show_main_window"),
  focusTask: (id: string) => invoke<void>("cmd_focus_task", { id }),
  hidePromptWindow: () => invoke<void>("cmd_hide_prompt_window"),
  enqueueClipboard: (url: string) => invoke<string>("cmd_enqueue_clipboard", { url }),
  getRecovery: () => invoke<RecoveryInfo>("cmd_get_recovery"),
  resumeRecovered: () => invoke<number>("cmd_resume_recovered"),
  getCategories: () => invoke<CategoryStore>("cmd_get_categories"),
  updateCategories: (store: CategoryStore) =>
    invoke<CategoryStore>("cmd_update_categories", { store }),
  testCategory: (filename: string) =>
    invoke<CategoryPreview | null>("cmd_test_category", { filename }),
  changeTaskDir: (id: string, dir: string) =>
    invoke<string>("cmd_change_task_dir", { req: { id, dir } }),
  retryArchive: (id: string) => invoke<void>("cmd_retry_archive", { id }),
  takeLaunchUrl: () => invoke<string | null>("cmd_take_launch_url"),

  about: () => invoke<AboutInfo>("cmd_get_about"),
};
