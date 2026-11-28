import { getClientsByIdOptions } from "@/api/@tanstack/react-query.gen";
import type { ClientResponse } from "@/api/types.gen";
import { RecordSummary } from "@/components/record-section";
import { Badge } from "@/components/ui/badge";
import { useQuery } from "@tanstack/react-query";
import { MailIcon, PhoneIcon } from "lucide-react";
import { statusLabels } from "./client-form";

const statusVariant = { prospect: "info", active: "success", dormant: "secondary" } as const;

export function useClient(id: string) {
  return useQuery(getClientsByIdOptions({ path: { id } }));
}

export function ClientHeadline({ client }: { client: ClientResponse }) {
  return (
    <span className="flex flex-wrap items-center gap-2">
      <Badge variant={statusVariant[client.status]}>{statusLabels[client.status]}</Badge>
      {client.contacts.length === 1 ? "1 contact" : `${client.contacts.length} contacts`}
    </span>
  );
}

/** What a recruiter checks first about a client, as the strip under its name. */
export function ClientSummary({ client }: { client: ClientResponse }) {
  return (
    <RecordSummary
      items={[
        ["Fee", `${client.feeBasisPoints / 100}% of first-year salary`],
        ["Industry", client.industry],
        [
          "Website",
          client.website && (
            <a href={client.website} target="_blank" rel="noreferrer" className="hover:underline">
              {client.website.replace(/^https?:\/\//, "")}
            </a>
          ),
        ],
        ["Owner", client.owner],
      ]}
    />
  );
}

export function ClientNotes({ client }: { client: ClientResponse }) {
  return client.notes ? (
    <p className="whitespace-pre-wrap text-sm">{client.notes}</p>
  ) : (
    <p className="text-muted-foreground text-sm">No notes yet: add them with Edit.</p>
  );
}

/** The people at the client, with a way to reach each. */
export function ClientContacts({ client }: { client: ClientResponse }) {
  if (client.contacts.length === 0)
    return <p className="text-muted-foreground text-sm">No contacts yet: add them with Edit.</p>;
  return (
    <ul className="divide-y rounded-lg border bg-card text-sm" aria-label="Contacts">
      {client.contacts.map((c) => (
        <li key={c.id} className="space-y-1 p-3">
          <div>
            <span className="font-medium">{c.name}</span>
            {c.title && <span className="text-muted-foreground"> · {c.title}</span>}
          </div>
          {(c.email || c.phone) && (
            <div className="flex flex-wrap gap-x-4 gap-y-1 text-muted-foreground">
              {c.email && (
                <a
                  href={`mailto:${c.email}`}
                  className="inline-flex items-center gap-1 hover:underline"
                >
                  <MailIcon className="size-3.5" aria-hidden /> {c.email}
                </a>
              )}
              {c.phone && (
                <a
                  href={`tel:${c.phone}`}
                  className="inline-flex items-center gap-1 hover:underline"
                >
                  <PhoneIcon className="size-3.5" aria-hidden /> {c.phone}
                </a>
              )}
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}
