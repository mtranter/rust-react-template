import { Link } from "@tanstack/react-router";

/**
 * A candidate, job or client named in a list, linking to its record; plain "Unknown" while the
 * listing module's copy lacks it.
 */
export function RecordLink({
  kind,
  id,
  name,
}: {
  kind: "candidate" | "job" | "client";
  id?: string;
  name?: string;
}) {
  if (!id || name == null)
    return <span className="text-muted-foreground">{name ?? "Unknown"}</span>;
  const className = "hover:underline";
  if (kind === "candidate")
    return (
      <Link
        to="/recruitment/candidates/$candidate"
        params={{ candidate: id }}
        className={className}
      >
        {name}
      </Link>
    );
  if (kind === "job")
    return (
      <Link to="/recruitment/jobs/$job" params={{ job: id }} className={className}>
        {name}
      </Link>
    );
  return (
    <Link to="/recruitment/clients/$client" params={{ client: id }} className={className}>
      {name}
    </Link>
  );
}
