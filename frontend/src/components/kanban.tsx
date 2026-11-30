import { cn } from "cn";
import { type ReactNode, useState } from "react";

export type KanbanColumn<C extends string> = { id: C; label: string };

/**
 * Items as columns of cards, dragged between columns with the browser's own drag and drop.
 * The board moves nothing itself: `onMove` decides (and may ask first). Drag is a shortcut,
 * so each card should also offer a keyboard way to move it.
 */
export function Kanban<T, C extends string>({
  columns,
  items,
  columnOf,
  itemKey,
  renderItem,
  canDrag = () => true,
  onMove,
}: {
  columns: readonly KanbanColumn<C>[];
  items: readonly T[];
  columnOf: (item: T) => C;
  itemKey: (item: T) => string;
  renderItem: (item: T) => ReactNode;
  canDrag?: (item: T) => boolean;
  onMove: (item: T, to: C) => void;
}) {
  const [dragging, setDragging] = useState<T>();
  const [over, setOver] = useState<C>();
  const end = () => {
    setDragging(undefined);
    setOver(undefined);
  };
  return (
    <div className="grid auto-cols-[minmax(10.5rem,1fr)] grid-flow-col gap-3 overflow-x-auto pb-2">
      {columns.map((column) => {
        const inColumn = items.filter((item) => columnOf(item) === column.id);
        const accepts = dragging !== undefined && columnOf(dragging) !== column.id;
        return (
          <section
            key={column.id}
            aria-label={column.label}
            className={cn(
              "space-y-2 rounded-lg bg-muted/50 p-2 transition-colors",
              accepts && "outline-2 outline-dashed outline-border",
              accepts && over === column.id && "bg-primary/10 outline-primary",
            )}
            onDragOver={(e) => {
              if (!accepts) return;
              e.preventDefault();
              e.dataTransfer.dropEffect = "move";
              setOver(column.id);
            }}
            onDragLeave={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(undefined);
            }}
            onDrop={(e) => {
              e.preventDefault();
              const item = dragging;
              end();
              if (item !== undefined && columnOf(item) !== column.id) onMove(item, column.id);
            }}
          >
            <h2 className="flex items-baseline justify-between px-1 text-sm font-medium">
              {column.label} <span className="text-muted-foreground">{inColumn.length}</span>
            </h2>
            {inColumn.map((item) => {
              const draggable = canDrag(item);
              return (
                <div
                  key={itemKey(item)}
                  draggable={draggable}
                  className={cn(
                    draggable && "cursor-grab active:cursor-grabbing",
                    dragging !== undefined && itemKey(dragging) === itemKey(item) && "opacity-50",
                  )}
                  onDragStart={(e) => {
                    // Firefox starts no drag without data.
                    e.dataTransfer.setData("text/plain", itemKey(item));
                    e.dataTransfer.effectAllowed = "move";
                    setDragging(item);
                  }}
                  onDragEnd={end}
                >
                  {renderItem(item)}
                </div>
              );
            })}
          </section>
        );
      })}
    </div>
  );
}
