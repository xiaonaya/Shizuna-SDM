/**
 * 打开软件时随机展示一句 slogan。
 *
 * 取值方式：模块加载时抽一次，整个会话内保持稳定（HMR 重渲染不会跳），
 * 重新打开 / 刷新才会换下一句。
 */
export const SLOGANS: readonly string[] = [
  "把链接变成文件，安静地做完",
  "分段、并发、校验，一步不少",
  "断了就从断点接着走",
  "慢的时候别催，它在算区间",
  "坏包不入库，校验不过就重来",
  "一个链接进去，一个完整的文件出来",
  "不用盯着进度条，它会自己走完",
  "多线程不是为了快，是为了不浪费带宽",
  "下完顺手把哈希对一遍，踏实",
  "该排队排队，该抢跑抢跑",
  "把琐碎交给它，把时间留给你",
  "稳定比飙速更值钱",
  "磁盘能装多少，它就敢拉多少",
  "复制粘贴，剩下的不用管",
  "开箱即用，关掉不留尾巴",
] as const;

const PICK_ID = "__sdm_slogan__";

/** 每个页面加载随机一句；同一会话内保持稳定 */
export function pickSlogan(): string {
  const globals = globalThis as unknown as Record<string, unknown>;
  const cached = globals[PICK_ID];
  if (typeof cached === "string") return cached;
  const next = SLOGANS[Math.floor(Math.random() * SLOGANS.length)];
  globals[PICK_ID] = next;
  return next;
}
