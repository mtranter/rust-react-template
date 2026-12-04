import type { SearchEntry } from "@/api/types.gen";
import { expect, test } from "vitest";
import { groupByConcept } from "./use-search-everything";

const entry = (id: string, concept: string): SearchEntry => ({
  id,
  concept,
  title: id,
  app: "notes",
  route: `/${id}`,
});

test("groups entries by concept, keeping the server's order of both", () => {
  const groups = groupByConcept([entry("a", "Note"), entry("b", "User"), entry("c", "Note")]);

  expect(groups.map((g) => [g.concept, g.entries.map((e) => e.id)])).toEqual([
    ["Note", ["a", "c"]],
    ["User", ["b"]],
  ]);
});
