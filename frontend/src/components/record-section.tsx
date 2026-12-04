import { cn } from "cn";
import type { ReactNode } from "react";

/**
 * One titled part of a record's page. Its actions sit right beside its title, small and quiet, so
 * they read as belonging to it and the page's one primary action stays the loudest thing on it.
 */
export function RecordSection({
  title,
  count,
  actions,
  children,
}: {
  title: string;
  count?: number;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className="space-y-2.5">
      <div className="flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1">
        <h2 className="font-heading text-base font-semibold">
          {title}
          {count != null && (
            <span className="ml-1.5 font-normal text-muted-foreground tabular-nums">{count}</span>
          )}
        </h2>
        {actions && <div className="flex items-center gap-1">{actions}</div>}
      </div>
      {children}
    </section>
  );
}

/**
 * The few facts someone opening the record looks for first, as a strip under its title: each a
 * small label over its value. Facts it doesn't have are left out.
 */
export function RecordSummary({ items }: { items: [label: string, value: ReactNode][] }) {
  const shown = items.filter(([, value]) => value != null && value !== "" && value !== false);
  if (shown.length === 0) return null;
  return (
    <dl className="-mt-2 flex flex-wrap gap-x-10 gap-y-3 border-y py-3">
      {shown.map(([label, value]) => (
        <div key={label} className="min-w-0 space-y-0.5">
          <dt className="text-muted-foreground text-xs">{label}</dt>
          <dd className="min-w-0 break-words font-medium text-sm">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * A record page's body: the work on it in the main column, on the page's own surface; what
 * supports it (comments, follow-ups) in a tinted side panel, so the two read as different in kind.
 * On a narrow screen the panel comes first: what is due shouldn't sit below the whole history.
 */
export function RecordLayout({ main, side }: { main: ReactNode; side: ReactNode }) {
  return (
    <div className="grid items-start gap-8 lg:grid-cols-[minmax(0,1fr)_22rem]">
      <div className="order-2 min-w-0 space-y-8 lg:order-1">{main}</div>
      <aside
        className={cn("order-1 min-w-0 space-y-6 rounded-xl bg-muted/60 p-4 md:p-5 lg:order-2")}
      >
        {side}
      </aside>
    </div>
  );
}

/**
 * What a section shows when it holds nothing: a dashed box where its list would be, so the
 * section keeps its shape and its title still has something to belong to.
 */
export function EmptySection({ children }: { children: ReactNode }) {
  return (
    <p className="rounded-lg border border-dashed px-3 py-4 text-muted-foreground text-sm">
      {children}
    </p>
  );
}
