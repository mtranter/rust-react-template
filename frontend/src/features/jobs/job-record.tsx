import { getJobsByIdOptions, getJobsOptions } from "@/api/@tanstack/react-query.gen";
import type { JobResponse } from "@/api/types.gen";
import { Facts } from "@/components/record-section";
import { Badge } from "@/components/ui/badge";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { salaryBand, statusLabels, statusVariants, workplaceLabels } from "./labels";

export function useJob(id: string) {
  return useQuery(getJobsByIdOptions({ path: { id } }));
}

/** The job at a glance, under its title: for whom, its status and where. */
export function JobHeadline({ job }: { job: JobResponse }) {
  return (
    <span className="flex flex-wrap items-center gap-2">
      <Badge variant={statusVariants[job.status]}>{statusLabels[job.status]}</Badge>
      <Link
        to="/recruitment/clients/$client"
        params={{ client: job.clientId }}
        className="text-foreground hover:underline"
      >
        {job.clientName ?? "Unknown client"}
      </Link>
      {[job.location, workplaceLabels[job.workplace]].filter(Boolean).join(" · ")}
    </span>
  );
}

export function JobFacts({ job }: { job: JobResponse }) {
  return (
    <div className="space-y-4">
      <Facts
        items={[
          ["Salary", salaryBand(job.salaryMin, job.salaryMax)],
          [
            "Opened",
            new Date(job.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" }),
          ],
        ]}
      />
      {job.requiredSkills.length > 0 && (
        <div className="flex flex-wrap gap-1" aria-label="Required skills">
          {job.requiredSkills.map((skill) => (
            <Badge key={skill} variant="outline">
              {skill}
            </Badge>
          ))}
        </div>
      )}
      {job.description && <p className="whitespace-pre-wrap text-sm">{job.description}</p>}
    </div>
  );
}

/** A client's jobs, open ones first, each linking to its record. */
export function ClientJobs({ clientId }: { clientId: string }) {
  const jobs = useQuery(
    getJobsOptions({ query: { clientId, limit: 100, sort: ["status", "-createdAt"] } }),
  );
  if (jobs.isError)
    return (
      <p role="alert" className="text-destructive text-sm">
        Failed to load this client's jobs.
      </p>
    );
  if (jobs.isPending) return <p className="text-muted-foreground text-sm">Loading…</p>;
  if (jobs.data.items.length === 0)
    return <p className="text-muted-foreground text-sm">No jobs for this client yet.</p>;
  return (
    <ul className="divide-y rounded-lg border" aria-label="Jobs">
      {jobs.data.items.map((job) => (
        <li key={job.id} className="flex flex-wrap items-center gap-3 p-3">
          <div className="min-w-0 flex-1">
            <Link
              to="/recruitment/jobs/$job"
              params={{ job: job.id }}
              className="font-medium hover:underline"
            >
              {job.title}
            </Link>
            <p className="text-muted-foreground text-xs">
              {[
                salaryBand(job.salaryMin, job.salaryMax),
                job.location,
                workplaceLabels[job.workplace],
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
          </div>
          <Badge variant={statusVariants[job.status]}>{statusLabels[job.status]}</Badge>
        </li>
      ))}
    </ul>
  );
}
