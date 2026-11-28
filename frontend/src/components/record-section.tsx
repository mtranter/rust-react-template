import type { ReactNode } from "react";

/** One titled part of a record's page: what it holds, with the actions on it beside its title. */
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
    <section aria-label={title} className="space-y-3">
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-2">
        <h2 className="font-heading text-lg font-semibold">
          {title}
          {count != null && <span className="ml-2 text-muted-foreground text-sm">{count}</span>}
        </h2>
        {actions && <div className="flex items-center gap-2">{actions}</div>}
      </div>
      {children}
    </section>
  );
}

/** A record's facts as label and value, skipping any it doesn't have. */
export function Facts({ items }: { items: [label: string, value: ReactNode][] }) {
  const shown = items.filter(([, value]) => value != null && value !== "" && value !== false);
  return (
    <dl className="grid grid-cols-[minmax(7rem,auto)_1fr] gap-x-4 gap-y-2 text-sm">
      {shown.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="min-w-0 break-words">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A record page's body: the work about it on the left, its details on the right. */
export function RecordLayout({ main, side }: { main: ReactNode; side: ReactNode }) {
  return (
    <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_22rem]">
      <div className="min-w-0 space-y-8">{main}</div>
      <aside className="min-w-0 space-y-8">{side}</aside>
    </div>
  );
}
