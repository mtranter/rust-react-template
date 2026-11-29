import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { type QueryKey, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

type Versioned = { version: string | number };

/**
 * An edit sent at the version last read (`If-Match`). On a `412` it refetches the resource with
 * `fetchLatest`, takes its version for the next try, sets `changedMeanwhile` and rethrows, so the
 * form keeps what the user typed. `onReloaded` sees the reloaded resource, for fields the form
 * sends back as read. The mutation names `"precondition_failed"` in `meta.reports` itself.
 */
export function useVersionedEdit<R extends Versioned>({
  initialVersion,
  fetchLatest,
  invalidate,
  onReloaded,
}: {
  initialVersion: R["version"];
  fetchLatest: () => Promise<R | null | undefined>;
  invalidate?: QueryKey;
  onReloaded?: (latest: R) => void;
}) {
  const queryClient = useQueryClient();
  const [version, setVersion] = useState(initialVersion);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);

  const reload = async () => {
    if (invalidate) void queryClient.invalidateQueries({ queryKey: invalidate });
    try {
      const latest = await fetchLatest();
      if (latest) {
        setVersion(latest.version);
        onReloaded?.(latest);
      }
      setChangedMeanwhile(true);
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };

  const run = async <T>(send: (headers: ReturnType<typeof ifMatch>) => Promise<T>): Promise<T> => {
    setChangedMeanwhile(false);
    try {
      return await send(ifMatch(String(version)));
    } catch (error) {
      if (isPreconditionFailed(error)) await reload();
      throw error;
    }
  };

  return { version, setVersion, changedMeanwhile, run };
}
