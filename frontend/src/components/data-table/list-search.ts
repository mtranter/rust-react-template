import type { SortKey } from "./use-data-table";

/** A list's place in its route's search; the defaults (page 1, no sort) are left out. */
export type ListSearch<TSort extends string> = { page?: number; sort?: TSort };

/** Which rows a server-paged list shows: `page` is 1-based, `sort` as the API takes it. */
export type ListPosition<TSort extends string> = { page: number; sort?: TSort };

/**
 * What of a route's search is a valid `ListSearch`, so a stale or malformed link falls back to
 * the defaults. An invalid value comes back as `undefined` because the router lays this over
 * the raw search: a key left out would keep the bad value.
 */
export function validateListSearch<TSort extends string>(
  { page, sort }: Record<string, unknown>,
  sortable: readonly SortKey<TSort>[],
): ListSearch<TSort> {
  const isSort =
    typeof sort === "string" && (sortable as readonly string[]).includes(sort.replace(/^-/, ""));
  return {
    page: searchPage(page),
    sort: isSort ? (sort as TSort) : undefined,
  };
}

/**
 * A new position as search params. `page` is present, as `undefined`, even on page 1, so that
 * spread over the previous search it clears the old page.
 */
export function listSearch<TSort extends string>({
  page,
  sort,
}: ListPosition<TSort>): ListSearch<TSort> {
  return { page: page > 1 ? page : undefined, sort };
}

/** A search value that is a non-blank string, else `undefined`. */
export function searchText(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value : undefined;
}

/** A search value that is one of `options` (an array, or a record's keys), else `undefined`. */
export function searchOneOf<T extends string>(
  value: unknown,
  options: readonly T[] | Record<T, unknown>,
): T | undefined {
  if (typeof value !== "string") return undefined;
  const known = Array.isArray(options) ? options.includes(value) : Object.hasOwn(options, value);
  return known ? (value as T) : undefined;
}

/** A search value that is a page past the first, else `undefined` (page 1 is left out). */
export function searchPage(value: unknown): number | undefined {
  return Number.isSafeInteger(value) && (value as number) > 1 ? (value as number) : undefined;
}

/** A search value that is a `YYYY-MM-DD` day, else `undefined`. */
export function searchDay(value: unknown): string | undefined {
  return typeof value === "string" && /^\d{4}-\d{2}-\d{2}$/.test(value) ? value : undefined;
}
