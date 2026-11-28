import { getPlacementsRevenueOptions } from "@/api/@tanstack/react-query.gen";
import { isUnavailable } from "@/lib/api-errors";
import { useQuery } from "@tanstack/react-query";
import { amount, month } from "./labels";

/** Revenue from the placements not fallen through, placed in the period. */
export function RevenueSummary({ from, to }: { from?: string; to?: string }) {
  const revenue = useQuery(getPlacementsRevenueOptions({ query: { from, to } }));
  if (revenue.isError) {
    return (
      <p role="alert" className="text-destructive">
        {isUnavailable(revenue.error)
          ? "Revenue is still catching up with clients. Try again in a moment."
          : "Failed to load revenue."}
      </p>
    );
  }
  const report = revenue.data;
  const topClients = report?.byClient.slice(0, 5) ?? [];
  const months = report?.byMonth.slice(-6) ?? [];
  return (
    <section aria-label="Revenue" className="grid gap-3 sm:grid-cols-3">
      <div className="rounded-lg border p-4">
        <p className="text-muted-foreground text-sm">Revenue</p>
        <p className="font-semibold text-2xl">{report ? amount(report.revenue) : "…"}</p>
        <p className="text-muted-foreground text-sm">
          {report ? `${report.placements} placements, fallen through excluded` : ""}
        </p>
      </div>
      <div className="rounded-lg border p-4">
        <p className="mb-2 text-muted-foreground text-sm">By month</p>
        {months.length === 0 ? (
          <p className="text-muted-foreground text-sm">None yet</p>
        ) : (
          <ul className="space-y-1 text-sm">
            {months.map((m) => (
              <li key={m.month} className="flex justify-between gap-2">
                <span>{month(m.month)}</span>
                <span className="tabular-nums">{amount(m.revenue)}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="rounded-lg border p-4">
        <p className="mb-2 text-muted-foreground text-sm">Top clients</p>
        {topClients.length === 0 ? (
          <p className="text-muted-foreground text-sm">None yet</p>
        ) : (
          <ul className="space-y-1 text-sm">
            {topClients.map((c) => (
              <li key={c.clientId} className="flex justify-between gap-2">
                <span className="truncate">{c.clientName ?? "Unknown"}</span>
                <span className="tabular-nums">{amount(c.revenue)}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
