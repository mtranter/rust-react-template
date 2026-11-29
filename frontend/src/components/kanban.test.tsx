import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { Kanban } from "./kanban";

type Task = { id: string; name: string; status: "todo" | "done" };

function board(tasks: Task[], onMove = vi.fn()) {
  render(
    <Kanban
      columns={[
        { id: "todo", label: "To do" },
        { id: "done", label: "Done" },
      ]}
      items={tasks}
      columnOf={(t) => t.status}
      itemKey={(t) => t.id}
      canDrag={(t) => t.status !== "done"}
      renderItem={(t) => <p>{t.name}</p>}
      onMove={onMove}
    />,
  );
  return onMove;
}

const dataTransfer = { setData: () => {}, effectAllowed: "", dropEffect: "" };

test("each item sits in its column, counted", () => {
  board([
    { id: "1", name: "Write", status: "todo" },
    { id: "2", name: "Ship", status: "done" },
  ]);
  const todo = screen.getByRole("region", { name: "To do" });
  expect(within(todo).getByText("Write")).toBeInTheDocument();
  expect(within(todo).getByText("1")).toBeInTheDocument();
  expect(
    within(screen.getByRole("region", { name: "Done" })).getByText("Ship"),
  ).toBeInTheDocument();
});

test("dropping a card on another column asks to move it there", () => {
  const task: Task = { id: "1", name: "Write", status: "todo" };
  const onMove = board([task]);
  const done = screen.getByRole("region", { name: "Done" });
  fireEvent.dragStart(screen.getByText("Write"), { dataTransfer });
  fireEvent.dragOver(done, { dataTransfer });
  fireEvent.drop(done, { dataTransfer });
  expect(onMove).toHaveBeenCalledWith(task, "done");
});

test("dropping on its own column, or a card that can't be dragged, moves nothing", () => {
  const onMove = board([
    { id: "1", name: "Write", status: "todo" },
    { id: "2", name: "Ship", status: "done" },
  ]);
  const todo = screen.getByRole("region", { name: "To do" });
  fireEvent.dragStart(screen.getByText("Write"), { dataTransfer });
  fireEvent.drop(todo, { dataTransfer });
  expect(screen.getByText("Ship").closest("[draggable]")?.getAttribute("draggable")).toBe("false");
  expect(onMove).not.toHaveBeenCalled();
});
