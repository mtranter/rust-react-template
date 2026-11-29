import type { CandidateResponse } from "@/api/types.gen";
import { Page } from "@/components/page";
import { RecordQuery } from "@/components/record-page";
import { RecordLayout, RecordSection } from "@/components/record-section";
import {
  CandidateHeadline,
  CandidateNotes,
  CandidateSummary,
  EditCandidateDialog,
  useCandidate,
} from "@/features/candidates";
import { ActivityTimeline, LogActivityDialog, NewTaskDialog, TaskList } from "@/features/crm";
import { InterviewList, ScheduleInterviewDialog } from "@/features/interviews";
import { CandidateApplications, NewApplicationDialog } from "@/features/pipeline";
import { getRouteApi } from "@tanstack/react-router";
import { useState } from "react";

const candidateRoute = getRouteApi("/app/recruitment/candidates/$candidate");

/**
 * Everything about one candidate. The summary strip answers "who is this"; the main column is
 * where the work on them happens; the side panel holds what supports it.
 */
export function CandidatePage() {
  const { candidate: id } = candidateRoute.useParams();
  return (
    <RecordQuery query={useCandidate(id)} what="candidate">
      {(c) => <CandidateRecord c={c} />}
    </RecordQuery>
  );
}

function CandidateRecord({ c }: { c: CandidateResponse }) {
  const [page, setPage] = useState(1);
  const subject = { kind: "candidate" as const, id: c.id, label: c.name };
  return (
    <Page
      title={c.name}
      description={<CandidateHeadline candidate={c} />}
      actions={
        <>
          <EditCandidateDialog candidate={c} labelled />
          <LogActivityDialog subject={subject} variant="outline" />
          <NewApplicationDialog candidateId={c.id} fixedName={c.name} label="Put forward" />
        </>
      }
    >
      <CandidateSummary candidate={c} />
      <RecordLayout
        main={
          <>
            <RecordSection title="Applications">
              <CandidateApplications candidateId={c.id} />
            </RecordSection>
            <RecordSection
              title="Interviews"
              actions={
                <ScheduleInterviewDialog
                  scope={{ candidateId: c.id, name: c.name }}
                  variant="ghost"
                  size="sm"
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
            <RecordSection
              title="Follow-ups"
              actions={<NewTaskDialog subject={subject} variant="ghost" size="sm" />}
            >
              <TaskList
                view={{ mine: false, done: false }}
                subject={subject}
                empty="Nothing to follow up."
              />
            </RecordSection>
            <RecordSection title="Notes">
              <CandidateNotes candidate={c} />
            </RecordSection>
          </>
        }
      />
    </Page>
  );
}
