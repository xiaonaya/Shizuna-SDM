import { AnimatePresence } from "framer-motion";
import type { TaskSnapshot } from "../types";
import { TaskCard } from "./TaskCard";
import { EmptyState } from "./EmptyState";

export function TaskList({
  tasks,
  categories,
  selectedId,
  onSelect,
  pushNote,
}: {
  tasks: TaskSnapshot[];
  categories?: Record<string, string>;
  selectedId: string | null;
  onSelect: (id: string) => void;
  pushNote: (level: string, message: string) => void;
}) {
  return (
    <div className="task-list">
      <AnimatePresence initial={false}>
        {tasks.map((task) => (
          <TaskCard
            key={task.id}
            task={task}
            category={categories?.[task.id]}
            selected={selectedId === task.id}
            onSelect={() => onSelect(task.id)}
            pushNote={pushNote}
          />
        ))}
      </AnimatePresence>
      {tasks.length === 0 && <EmptyState />}
    </div>
  );
}
