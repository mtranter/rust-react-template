import { Page } from "@/components/page";
import { LeadBoard, NewLeadDialog } from "@/features/crm";

export function RecruitmentLeadsPage() {
  return (
    <Page
      title="Business development"
      description="Prospect companies from first contact to won, and into clients."
      actions={<NewLeadDialog />}
    >
      <LeadBoard />
    </Page>
  );
}
