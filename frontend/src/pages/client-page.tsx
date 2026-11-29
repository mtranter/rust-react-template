import type { ClientResponse } from "@/api/types.gen";
import { Page } from "@/components/page";
import { RecordQuery } from "@/components/record-page";
import { RecordLayout, RecordSection } from "@/components/record-section";
import {
  ClientContacts,
  ClientHeadline,
  ClientNotes,
  ClientSummary,
  EditClientDialog,
  useClient,
} from "@/features/clients";
import { ActivityTimeline, LogActivityDialog, NewTaskDialog, TaskList } from "@/features/crm";
import { ClientJobs, NewJobDialog } from "@/features/jobs";
import { getRouteApi } from "@tanstack/react-router";
import { useState } from "react";

const clientRoute = getRouteApi("/app/recruitment/clients/$client");

/** One client: their jobs, the people there, and every conversation with them. */
export function ClientPage() {
  const { client: id } = clientRoute.useParams();
  return (
    <RecordQuery query={useClient(id)} what="client">
      {(c) => <ClientRecord c={c} />}
    </RecordQuery>
  );
}

function ClientRecord({ c }: { c: ClientResponse }) {
  const [page, setPage] = useState(1);
  const subject = { kind: "client" as const, id: c.id, label: c.name };
  return (
    <Page
      title={c.name}
      description={<ClientHeadline client={c} />}
      actions={
        <>
          <EditClientDialog client={c} labelled />
          <LogActivityDialog subject={subject} variant="outline" />
          <NewJobDialog clientId={c.id} clientName={c.name} />
        </>
      }
    >
      <ClientSummary client={c} />
      <RecordLayout
        main={
          <>
            <RecordSection title="Jobs">
              <ClientJobs clientId={c.id} />
            </RecordSection>
            <RecordSection title="History">
              <ActivityTimeline page={page} onPage={setPage} clientId={c.id} />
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
            <RecordSection title="Contacts" count={c.contacts.length}>
              <ClientContacts client={c} />
            </RecordSection>
            <RecordSection title="Notes">
              <ClientNotes client={c} />
            </RecordSection>
          </>
        }
      />
    </Page>
  );
}
