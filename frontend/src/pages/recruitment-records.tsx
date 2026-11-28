import { Page } from "@/components/page";
import { RecordLayout, RecordSection } from "@/components/record-section";
import {
  CandidateFacts,
  CandidateHeadline,
  EditCandidateDialog,
  useCandidate,
} from "@/features/candidates";
import {
  ClientContacts,
  ClientFacts,
  ClientHeadline,
  EditClientDialog,
  useClient,
} from "@/features/clients";
import { ActivityTimeline, LogActivityDialog, NewTaskDialog, TaskList } from "@/features/crm";
import { InterviewList, ScheduleInterviewDialog } from "@/features/interviews";
import {
  ClientJobs,
  EditJobDialog,
  JobFacts,
  JobHeadline,
  NewJobDialog,
  useJob,
} from "@/features/jobs";
import { CandidateApplications, NewApplicationDialog, PipelineBoard } from "@/features/pipeline";
import { isNotFound } from "@/lib/api-errors";
import { getRouteApi } from "@tanstack/react-router";
import { useState } from "react";

const candidateRoute = getRouteApi("/app/recruitment/candidates/$candidate");
const jobRoute = getRouteApi("/app/recruitment/jobs/$job");
const clientRoute = getRouteApi("/app/recruitment/clients/$client");

function Missing({ what, error }: { what: string; error: unknown }) {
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

function Loading() {
  return (
    <Page title="Loading…">
      <span />
    </Page>
  );
}

/** Everything about one candidate: where they're up for, interviews, follow-ups and history. */
export function CandidatePage() {
  const { candidate: id } = candidateRoute.useParams();
  const candidate = useCandidate(id);
  const [page, setPage] = useState(1);
  if (candidate.isError) return <Missing what="candidate" error={candidate.error} />;
  if (candidate.isPending) return <Loading />;
  const c = candidate.data;
  const subject = { kind: "candidate" as const, id: c.id, label: c.name };
  return (
    <Page
      title={c.name}
      description={<CandidateHeadline candidate={c} />}
      actions={
        <>
          <LogActivityDialog subject={subject} variant="outline" />
          <EditCandidateDialog candidate={c} labelled />
        </>
      }
    >
      <RecordLayout
        main={
          <>
            <RecordSection
              title="Applications"
              actions={
                <NewApplicationDialog
                  candidateId={c.id}
                  fixedName={c.name}
                  label="Put forward"
                  variant="outline"
                />
              }
            >
              <CandidateApplications candidateId={c.id} />
            </RecordSection>
            <RecordSection
              title="Interviews"
              actions={
                <ScheduleInterviewDialog
                  scope={{ candidateId: c.id, name: c.name }}
                  variant="outline"
                />
              }
            >
              <InterviewList candidateId={c.id} empty="No interviews yet." />
            </RecordSection>
            <RecordSection title="History">
              <ActivityTimeline page={page} onPage={setPage} subject={subject} />
            </RecordSection>
          </>
        }
        side={
          <>
            <RecordSection title="Profile">
              <CandidateFacts candidate={c} />
            </RecordSection>
            <RecordSection
              title="Follow-ups"
              actions={<NewTaskDialog subject={subject} variant="outline" />}
            >
              <TaskList
                view={{ mine: false, done: false }}
                subject={subject}
                empty="Nothing to follow up."
              />
            </RecordSection>
          </>
        }
      />
    </Page>
  );
}

/** One job: its pipeline as a board, its interviews and the brief. */
export function JobPage() {
  const { job: id } = jobRoute.useParams();
  const job = useJob(id);
  if (job.isError) return <Missing what="job" error={job.error} />;
  if (job.isPending) return <Loading />;
  const j = job.data;
  return (
    <Page
      title={j.title}
      description={<JobHeadline job={j} />}
      actions={
        <>
          <EditJobDialog job={j} labelled />
          <NewApplicationDialog jobId={j.id} fixedName={j.title} />
        </>
      }
    >
      <RecordSection title="Pipeline">
        <PipelineBoard jobId={j.id} />
      </RecordSection>
      <RecordLayout
        main={
          <RecordSection
            title="Interviews"
            actions={
              <ScheduleInterviewDialog scope={{ jobId: j.id, name: j.title }} variant="outline" />
            }
          >
            <InterviewList jobId={j.id} empty="No interviews for this job yet." />
          </RecordSection>
        }
        side={
          <RecordSection title="Brief">
            <JobFacts job={j} />
          </RecordSection>
        }
      />
    </Page>
  );
}

/** One client: their jobs, the people there, and every conversation with them. */
export function ClientPage() {
  const { client: id } = clientRoute.useParams();
  const client = useClient(id);
  const [page, setPage] = useState(1);
  if (client.isError) return <Missing what="client" error={client.error} />;
  if (client.isPending) return <Loading />;
  const c = client.data;
  const subject = { kind: "client" as const, id: c.id, label: c.name };
  return (
    <Page
      title={c.name}
      description={<ClientHeadline client={c} />}
      actions={
        <>
          <LogActivityDialog subject={subject} variant="outline" />
          <EditClientDialog client={c} labelled />
        </>
      }
    >
      <RecordLayout
        main={
          <>
            <RecordSection
              title="Jobs"
              actions={<NewJobDialog clientId={c.id} clientName={c.name} variant="outline" />}
            >
              <ClientJobs clientId={c.id} />
            </RecordSection>
            <RecordSection title="History">
              <ActivityTimeline page={page} onPage={setPage} clientId={c.id} />
            </RecordSection>
          </>
        }
        side={
          <>
            <RecordSection title="Details">
              <ClientFacts client={c} />
            </RecordSection>
            <RecordSection title="Contacts" count={c.contacts.length}>
              <ClientContacts client={c} />
            </RecordSection>
            <RecordSection
              title="Follow-ups"
              actions={<NewTaskDialog subject={subject} variant="outline" />}
            >
              <TaskList
                view={{ mine: false, done: false }}
                subject={subject}
                empty="Nothing to follow up."
              />
            </RecordSection>
          </>
        }
      />
    </Page>
  );
}
