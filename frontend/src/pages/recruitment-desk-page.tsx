import { Page } from "@/components/page";
import { RecordSection } from "@/components/record-section";
import { NewCandidateDialog } from "@/features/candidates";
import { LogActivityDialog, NewTaskDialog, TaskList } from "@/features/crm";
import { InterviewList } from "@/features/interviews";
import { ApplicationsAtStage } from "@/features/pipeline";

/** A recruiter's day: what's due, who's interviewing, what's waiting on them. */
export function RecruitmentDeskPage() {
  return (
    <Page
      title="Today"
      description="Your follow-ups, the interviews ahead, and what's waiting on you."
      actions={
        <>
          <LogActivityDialog variant="outline" />
          <NewCandidateDialog />
        </>
      }
    >
      <div className="grid gap-8 lg:grid-cols-2">
        <div className="space-y-8">
          <RecordSection title="Follow-ups due" actions={<NewTaskDialog variant="outline" />}>
            <TaskList view={{ mine: true, due: "todayOrOverdue" }} empty="Nothing due. Nice." />
          </RecordSection>
          <RecordSection title="Offers out">
            <ApplicationsAtStage stage="offer" empty="No offers waiting on an answer." />
          </RecordSection>
        </div>
        <div className="space-y-8">
          <RecordSection title="Coming up">
            <InterviewList upcoming limit={10} empty="No interviews scheduled." />
          </RecordSection>
          <RecordSection title="Waiting for feedback">
            <InterviewList
              awaitingOutcome
              limit={10}
              empty="Every past interview has its outcome."
            />
          </RecordSection>
        </div>
      </div>
    </Page>
  );
}
