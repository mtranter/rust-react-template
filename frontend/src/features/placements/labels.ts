import type { PlacementStatusDto } from "@/api/types.gen";

export const statusLabels: Record<PlacementStatusDto, string> = {
  placed: "Placed",
  started: "Started",
  fell_through: "Fell through",
};

export const statusVariants = {
  placed: "info",
  started: "success",
  fell_through: "destructive",
} as const satisfies Record<PlacementStatusDto, string>;

const money = new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 });

export function amount(value: number): string {
  return money.format(value);
}

export function percent(basisPoints: number): string {
  return `${(basisPoints / 100).toLocaleString(undefined, { maximumFractionDigits: 2 })}%`;
}

/** A `YYYY-MM-DD` date in the browser's locale, read as a calendar day (not UTC midnight). */
export function day(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString(undefined, { dateStyle: "medium" });
}

/** A `YYYY-MM` month in the browser's locale. */
export function month(iso: string): string {
  const [y, m] = iso.split("-").map(Number);
  return new Date(y, m - 1, 1).toLocaleDateString(undefined, { month: "short", year: "numeric" });
}
