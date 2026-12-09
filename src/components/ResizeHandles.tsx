import { startResize } from "../lib/window";

const EDGES: Array<{ cls: string; dir: Parameters<typeof startResize>[0] }> = [
  { cls: "rz-n", dir: "North" },
  { cls: "rz-s", dir: "South" },
  { cls: "rz-e", dir: "East" },
  { cls: "rz-w", dir: "West" },
  { cls: "rz-ne", dir: "NorthEast" },
  { cls: "rz-nw", dir: "NorthWest" },
  { cls: "rz-se", dir: "SouthEast" },
  { cls: "rz-sw", dir: "SouthWest" },
];

/** Invisible hit areas so a decorations:false window still resizes. */
export function ResizeHandles() {
  return (
    <>
      {EDGES.map((edge) => (
        <div
          key={edge.cls}
          className={`resize-handle ${edge.cls}`}
          onPointerDown={(event) => {
            event.preventDefault();
            startResize(edge.dir);
          }}
        />
      ))}
    </>
  );
}
