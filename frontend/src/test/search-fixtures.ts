import type { SearchEntry } from "@/api/types.gen";
import { http, HttpResponse, delay } from "msw";

/**
 * `search_everything` over `entries`, matching `q` case-insensitively in a title or subtitle, as
 * the server does at its simplest. `requests` records each `q` asked and `aborted` each one whose
 * request was cancelled before it was answered; `latency` holds every answer back that long.
 */
export function searchApi(entries: SearchEntry[], latency = 0) {
  const requests: string[] = [];
  const aborted: string[] = [];
  const handlers = [
    http.get("*/api/search", async ({ request }) => {
      const q = new URL(request.url).searchParams.get("q") ?? "";
      requests.push(q);
      request.signal.addEventListener("abort", () => aborted.push(q));
      if (latency) await delay(latency);
      const needle = q.toLowerCase();
      return HttpResponse.json({
        entries: entries.filter((entry) =>
          `${entry.title} ${entry.subtitle ?? ""}`.toLowerCase().includes(needle),
        ),
      });
    }),
  ];
  return { handlers, requests, aborted };
}

export const searchEntries: SearchEntry[] = [
  {
    id: "n1",
    concept: "Note",
    title: "Standup minutes",
    subtitle: "Alice",
    app: "crm",
    route: "/crm/contacts/n1",
  },
  {
    id: "n2",
    concept: "Note",
    title: "Stand-in rota",
    subtitle: "Bob",
    app: "crm",
    route: "/crm/contacts/n2",
  },
  {
    id: "u1",
    concept: "User",
    title: "Stanley Admin",
    subtitle: "stan@example.com",
    app: "access",
    route: "/access/subjects?search=stan",
  },
];
