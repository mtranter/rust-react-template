import { Page } from "@/components/page";
import { isNotFound } from "@/lib/api-errors";
import type { ReactNode } from "react";

type RecordQueryResult<T> =
  | { isError: true; error: unknown; isPending: false; data: undefined }
  | { isError: false; isPending: true; error: unknown; data: undefined }
  | { isError: false; isPending: false; error: unknown; data: T };

/**
 * A record page's states: a page saying the record is missing (or couldn't load), one loading,
 * then `children` with the record. `what` names it in the missing page's title.
 */
export function RecordQuery<T>({
  query,
  what,
  children,
}: {
  query: { isError: boolean; isPending: boolean; error: unknown; data: T | undefined };
  what: string;
  children: (record: T) => ReactNode;
}) {
  const q = query as RecordQueryResult<T>;
  if (q.isError) return <RecordMissing what={what} error={q.error} />;
  if (q.isPending) return <RecordLoading />;
  return children(q.data);
}

export function RecordMissing({ what, error }: { what: string; error: unknown }) {
  return (
    <Page title={isNotFound(error) ? `No such ${what}` : `Couldn't load this ${what}`}>
      <p className="text-muted-foreground">
        {isNotFound(error)
          ? "It may have been removed, or the link is wrong."
          : "Try again in a moment."}
      </p>
    </Page>
  );
}

export function RecordLoading() {
  return (
    <Page title="Loading…">
      <span />
    </Page>
  );
}
