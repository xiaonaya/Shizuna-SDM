/**
 * 更新检查（GitHub Releases）
 * 仓库还没建，先把 owner/repo 放在这里，建好后改两行就能用喵。
 */
export const UPDATE_REPO = {
  owner: "xiaonaya",
  repo: "Shizuna-SDM",
};

export interface GithubRelease {
  tag_name: string;
  name: string | null;
  body: string | null;
  html_url: string;
  prerelease: boolean;
  draft: boolean;
  published_at: string;
}

export interface VersionInfo {
  version: string;
  notes: string[];
}

/** 每个版本首次启动时弹的说明（本地内置，离线也能弹） */
export const CHANGELOG: Record<string, VersionInfo> = {
  "0.9.1": {
    version: "0.9.1",
    notes: [
      "修掉悬浮窗关闭后又被自动弹出来的问题喵",
      "关于页许可证改为 AGPL-3.0-only，不再显示 PolyForm Noncommercial 喵",
      "同一个下载链接只提示一次，不会每隔几秒重复弹喵",
      "新增下载窗口启动时预创建，首次打开更稳喵",
    ],
  },
  "0.9.0": {
    version: "0.9.0",
    notes: [
      "第一个预发布版本，多线程分段下载、断点续传、镜像回退已经能用了喵",
      "新增下载改成独立弹窗：确认页 → 进度页同一窗口渐变切换，文件名和图标会滑到新位置喵",
      "下载完成页支持打开文件 / 打开文件夹 / 复制链接 / 复制路径喵",
      "四套 M3 主题 + 氛围光，低配电脑自动降级喵",
      "Edge 扩展接管浏览器下载，扩展设置页跟随软件主题喵",
      "右下角进度悬浮窗、托盘、开机自启引导都齐了喵",
    ],
  },
};

/** 把 "v0.10.2" / "0.9.0-beta.1" 变成可比较的数字数组 */
export function parseVersion(raw: string): number[] {
  const cleaned = raw.replace(/^v/i, "").split("-")[0];
  return cleaned.split(".").map((part) => Number.parseInt(part, 10) || 0);
}

export function compareVersion(a: string, b: string): number {
  const left = parseVersion(a);
  const right = parseVersion(b);
  const len = Math.max(left.length, right.length);
  for (let i = 0; i < len; i += 1) {
    const l = left[i] ?? 0;
    const r = right[i] ?? 0;
    if (l !== r) return l > r ? 1 : -1;
  }
  return 0;
}

export async function fetchReleases(): Promise<GithubRelease[]> {
  const url = `https://api.github.com/repos/${UPDATE_REPO.owner}/${UPDATE_REPO.repo}/releases?per_page=20`;
  const response = await fetch(url, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!response.ok) {
    throw new Error(`GitHub 返回 ${response.status}`);
  }
  const list = (await response.json()) as GithubRelease[];
  return list
    .filter((item) => !item.draft)
    .sort((a, b) => compareVersion(b.tag_name, a.tag_name));
}

/** 按渠道挑出最新一条：稳定版只看正式版，预览版两条都看 */
export function pickLatest(
  releases: GithubRelease[],
  channel: "stable" | "preview",
): GithubRelease | null {
  const pool =
    channel === "preview" ? releases : releases.filter((item) => !item.prerelease);
  return pool[0] ?? null;
}
