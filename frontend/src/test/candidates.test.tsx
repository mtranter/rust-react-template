import type { CandidateProfileRequest, CandidateResponse } from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

function candidate(n: number, changes: Partial<CandidateResponse> = {}): CandidateResponse {
  return {
    id: `candidate-${n}`,
    name: `Candidate ${n}`,
    email: `c${n}@example.com`,
    skills: ["Rust", "React"],
    seniority: "senior",
    location: "London",
    remotePreference: "remote",
    salaryExpectation: 90000,
    status: "active",
    notes: "",
    createdAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
    version: "1",
    ...changes,
  };
}

/** The candidates API over `items`, recording each list's query and each write's body and `If-Match`. */
function candidatesApi(items: CandidateResponse[]) {
  const queries: URLSearchParams[] = [];
  const sent: { body: CandidateProfileRequest; ifMatch: string | null }[] = [];
  server.use(
    http.get("*/api/candidates", ({ request }) => {
      const params = new URL(request.url).searchParams;
      queries.push(params);
      const status = params.get("status");
      const found = items.filter((c) => !status || c.status === status);
      return HttpResponse.json({ items: found, total: found.length, limit: 20, offset: 0 });
    }),
    http.get("*/api/candidates/:id", ({ params }) => {
      const found = items.find((c) => c.id === params.id);
      return HttpResponse.json(found, { headers: { ETag: `"${found?.version}"` } });
    }),
    http.post("*/api/candidates", async ({ request }) => {
      const body = (await request.json()) as CandidateProfileRequest;
      sent.push({ body, ifMatch: null });
      if ((body.salaryExpectation ?? 0) < 0) {
        return HttpResponse.json(
          refusal("validation_error", "salary must not be negative", "salaryExpectation"),
          { status: 422 },
        );
      }
      const created = candidate(items.length + 1, {
        ...body,
        skills: body.skills ?? [],
        location: body.location ?? "",
        notes: body.notes ?? "",
      });
      items.unshift(created);
      return HttpResponse.json(created, { headers: { ETag: '"1"' } });
    }),
    http.put("*/api/candidates/:id", async ({ params, request }) => {
      const index = items.findIndex((c) => c.id === params.id);
      const ifMatch = request.headers.get("If-Match");
      const body = (await request.json()) as CandidateProfileRequest;
      sent.push({ body, ifMatch });
      const current = items[index];
      if (ifMatch !== `"${current.version}"`) {
        return HttpResponse.json(refusal("precondition_failed", "changed"), { status: 412 });
      }
      const updated = {
        ...current,
        ...body,
        version: String(Number(current.version) + 1),
      } as CandidateResponse;
      items[index] = updated;
      return HttpResponse.json(updated, { headers: { ETag: `"${updated.version}"` } });
    }),
  );
  return { queries, sent };
}

test("the candidates page lists the talent pool with skills, seniority and status", async () => {
  candidatesApi([candidate(1), candidate(2, { status: "passive", skills: ["Go"] })]);
  renderAt("/recruitment/candidates");

  const table = await screen.findByRole("table");
  expect(await within(table).findByText("Candidate 1")).toBeInTheDocument();
  expect(within(table).getByText("Go")).toBeInTheDocument();
  expect(within(table).getAllByText("Senior")).toHaveLength(2);
  expect(within(table).getByText("Passive")).toBeInTheDocument();
});

test("a status filter is kept in the URL and sent to the server", async () => {
  const api = candidatesApi([candidate(1), candidate(2, { status: "placed" })]);
  renderAt("/recruitment/candidates?status=placed");

  expect(await screen.findByText("Candidate 2")).toBeInTheDocument();
  expect(screen.queryByText("Candidate 1")).not.toBeInTheDocument();
  expect(screen.getByLabelText("Status")).toHaveValue("placed");
  expect(api.queries.at(-1)?.get("status")).toBe("placed");
});

test("adds a candidate, sending skills as a list and showing the server's field errors", async () => {
  const api = candidatesApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/candidates");

  await user.click(await screen.findByRole("button", { name: "Add candidate" }));
  const dialog = await screen.findByRole("dialog", { name: "Add candidate" });
  await user.type(within(dialog).getByLabelText("Name"), "Ada Lovelace");
  await user.type(within(dialog).getByLabelText("Skills"), "Rust, Kafka ,");
  await user.selectOptions(within(dialog).getByLabelText("Seniority"), "lead");
  await user.type(within(dialog).getByLabelText("Salary expectation (yearly)"), "lots");
  await user.click(within(dialog).getByRole("button", { name: "Add candidate" }));

  expect(await within(dialog).findByText("salary must not be negative")).toBeInTheDocument();

  const salary = within(dialog).getByLabelText("Salary expectation (yearly)");
  await user.clear(salary);
  await user.type(salary, "95,000");
  await user.click(within(dialog).getByRole("button", { name: "Add candidate" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Add candidate" })).not.toBeInTheDocument(),
  );
  expect(await screen.findByText("Ada Lovelace")).toBeInTheDocument();
  expect(api.sent.at(-1)?.body).toMatchObject({
    name: "Ada Lovelace",
    skills: ["Rust", "Kafka"],
    seniority: "lead",
    salaryExpectation: 95000,
    status: "active",
  });
});

test("edits a candidate with the version it read, and reloads when someone changed it meanwhile", async () => {
  const items = [candidate(1, { version: "3" })];
  const api = candidatesApi(items);
  const user = userEvent.setup();
  renderAt("/recruitment/candidates");

  await user.click(await screen.findByRole("button", { name: "Edit Candidate 1" }));
  const dialog = await screen.findByRole("dialog", { name: "Edit candidate" });
  expect(within(dialog).getByLabelText("Skills")).toHaveValue("Rust, React");
  items[0] = { ...items[0], version: "4" };
  await user.selectOptions(within(dialog).getByLabelText("Status"), "placed");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  expect(
    await within(dialog).findByText(/Someone else changed this candidate/),
  ).toBeInTheDocument();
  expect(within(dialog).getByLabelText("Status")).toHaveValue("placed");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Edit candidate" })).not.toBeInTheDocument(),
  );
  expect(api.sent.map((s) => s.ifMatch)).toEqual(['"3"', '"4"']);
  expect(api.sent.at(-1)?.body.status).toBe("placed");
});
