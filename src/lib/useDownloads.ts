import { useCallback, useEffect, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ipc } from "./ipc";
import type { Notice, TaskSnapshot, Tick } from "../types";

export type Note = { id: number; level: string; message: string };

const EMPTY_TICK: Tick = {
  aggregateSpeedBps: 0,
  peakSpeedBps: 0,
  avgSpeedBps: 0,
  active: 0,
  queued: 0,
  receivedToday: 0,
};

export const ACTIVE_STATUSES = [
  "queued",
  "probing",
  "downloading",
  "merging",
  "verifying",
] as const;

export function isActiveTask(task: TaskSnapshot): boolean {
  return (ACTIVE_STATUSES as readonly string[]).includes(task.status);
}

export function useDownloads(options?: {
  onCompleted?: (task: TaskSnapshot) => void;
  onFailed?: (task: TaskSnapshot) => void;
}) {
  const handlers = useRef(options);
  handlers.current = options;
  const completedAnnounced = useRef<Set<string>>(new Set());
  const failedAnnounced = useRef<Set<string>>(new Set());
  const [byId, setById] = useState<Record<string, TaskSnapshot>>({});
  const [categories, setCategories] = useState<Record<string, string>>({});
  const [tick, setTick] = useState<Tick>(EMPTY_TICK);
  const [history, setHistory] = useState<number[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);

  const pushNote = useCallback((level: string, message: string) => {
    const id = Date.now() + Math.random();
    setNotes((prev) => [...prev, { id, level, message }]);
    window.setTimeout(() => {
      setNotes((prev) => prev.filter((note) => note.id !== id));
    }, 4800);
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];

    (async () => {
      try {
        const list = await ipc.listTasks();
        if (!disposed) {
          for (const task of list) {
            if (task.status === "completed") completedAnnounced.current.add(task.id);
            if (task.status === "failed") failedAnnounced.current.add(task.id);
          }
          setById(Object.fromEntries(list.map((task) => [task.id, task])));
        }
      } catch (err) {
        console.error(err);
        pushNote("error", `任务列表加载失败：${String(err)}`);
      }

      // 分类是 TaskStore 的字段，引擎快照里没有；单独补一次，否则重启后老任务的徽标会消失。
      try {
        const cats = await ipc.taskCategories();
        if (!disposed && Object.keys(cats).length > 0) setCategories(cats);
      } catch (err) {
        console.error(err);
      }

      const register = (fn: UnlistenFn) => {
        if (disposed) fn();
        else unlisteners.push(fn);
      };

      const listeners = await Promise.all([
        listen<TaskSnapshot>("sdm://task", (event) => {
          const task = event.payload;
          setById((prev) => ({ ...prev, [task.id]: task }));
          if (
            task.status === "completed" &&
            !completedAnnounced.current.has(task.id)
          ) {
            completedAnnounced.current.add(task.id);
            handlers.current?.onCompleted?.(task);
          }
          if (task.status === "failed" && !failedAnnounced.current.has(task.id)) {
            failedAnnounced.current.add(task.id);
            handlers.current?.onFailed?.(task);
          }
        }),
        listen<{ id: string }>("sdm://task-removed", (event) =>
          setById((prev) => {
            const next = { ...prev };
            delete next[event.payload.id];
            return next;
          }),
        ),
        listen<Tick>("sdm://tick", (event) => {
          setTick(event.payload);
          setHistory((prev) => [
            ...prev.slice(-119),
            event.payload.aggregateSpeedBps,
          ]);
        }),
        listen<Notice>("sdm://notice", (event) =>
          pushNote(event.payload.level, event.payload.message),
        ),
        listen<{ id: string; category: string; path: string }>(
          "sdm://categorized",
          (event) =>
            setCategories((prev) => ({
              ...prev,
              [event.payload.id]: event.payload.category,
            })),
        ),
      ]);
      listeners.forEach(register);
    })();

    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [pushNote]);

  const tasks = Object.values(byId).sort(
    (a, b) => b.createdAtMs - a.createdAtMs,
  );

  return { tasks, byId, categories, tick, history, notes, pushNote };
}
