import { searchOneOf, searchPage } from "@/components/data-table";

export function validateActivitySearch(search: Record<string, unknown>): { page?: number } {
  return { page: searchPage(search.page) };
}

export const taskShows = ["today", "overdue", "upcoming", "allOpen", "allDone"] as const;

export function validateTasksSearch(search: Record<string, unknown>): {
  show?: (typeof taskShows)[number];
} {
  return { show: searchOneOf(search.show, taskShows) };
}
