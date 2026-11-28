import type { PlacementResponse, RevenueReportResponse, UpdatePlacementRequest } from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

function placement(n: number, changes: Partial<PlacementResponse> = {}): PlacementResponse {
  return {
    id: `placement-${n}`,
    applicationId: `app-${n}`,
    candidateId: `cand-${n}`,
    candidateName: "Ada Lovelace",
    jobId: "job-1",
    jobTitle: "Staff Engineer",
    clientId: "client-1",
    clientName: "Acme",
    salary: 100_000,
    feeBasisPoints: 2000,
    fee: 20_000,
    placedOn: "2026-11-02",
    guaranteeDays: 90,
    status: "placed",
    createdAt: "2026-11-02T09:00:00Z",
    version: "1",
    ...changes,
  };
}

const report: RevenueReportResponse = {
  placements: 1,
  revenue: 20_000,
  byMonth: [{ month: "2026-11", placements: 1, revenue: 20_000 }],
  byClient: [{ clientId: "client-1", clientName: "Acme", placements: 1, revenue: 20_000 }],
};

function placementsApi(items: PlacementResponse[]) {
  const updates: { body: UpdatePlacementRequest; ifMatch: string | null }[] = [];
  const queries: URLSearchParams[] = [];
  const revenueQueries: URLSearchParams[] = [];
  const answer = (p: PlacementResponse) =>
    HttpResponse.json(p, { headers: { ETag: `"${p.version}"` } });
  server.use(
    http.get("*/api/clients", () =>
      HttpResponse.json({
        items: [{ id: "client-1", name: "Acme" }],
        total: 1,
        limit: 100,
        offset: 0,
      }),
    ),
    http.get("*/api/placements/revenue", ({ request }) => {
      revenueQueries.push(new URL(request.url).searchParams);
      return HttpResponse.json(report);
    }),
    http.get("*/api/placements", ({ request }) => {
      const query = new URL(request.url).searchParams;
      queries.push(query);
      const status = query.get("status");
      const found = items.filter((p) => !status || p.status === status);
      return HttpResponse.json({ items: found, total: found.length, limit: 20, offset: 0 });
    }),
    http.get("*/api/placements/:id", ({ params }) =>
      answer(items.find((p) => p.id === params.id) as PlacementResponse),
    ),
    http.put("*/api/placements/:id", async ({ params, request }) => {
      const index = items.findIndex((p) => p.id === params.id);
      const ifMatch = request.headers.get("If-Match");
      const body = (await request.json()) as UpdatePlacementRequest;
      updates.push({ body, ifMatch });
      if (ifMatch !== `"${items[index].version}"`) {
        return HttpResponse.json(refusal("precondition_failed", "changed"), { status: 412 });
      }
      if (body.status === "started" && !body.startDate) {
        return HttpResponse.json(
          refusal("validation_error", "a started placement needs a start date", "startDate"),
          { status: 422 },
        );
      }
      items[index] = {
        ...items[index],
        ...body,
        version: String(Number(items[index].version) + 1),
      };
      return answer(items[index]);
    }),
  );
  return { updates, queries, revenueQueries };
}

test("the placements page lists each placement's names, fee and status, and the revenue", async () => {
  placementsApi([
    placement(1),
    placement(2, {
      candidateName: "Brian Kernighan",
      status: "fell_through",
      clientName: undefined,
    }),
  ]);

  renderAt("/recruitment/placements");

  const row = (await screen.findByText("Brian Kernighan")).closest("tr") as HTMLElement;
  expect(within(row).getByText("Fell through")).toBeInTheDocument();
  expect(within(row).getByText("Unknown")).toBeInTheDocument();
  const revenue = screen.getByRole("region", { name: "Revenue" });
  expect(within(revenue).getByText("1 placements, fallen through excluded")).toBeInTheDocument();
  expect(screen.getAllByRole("link", { name: "Placements" }).length).toBeGreaterThan(0);
});

test("filters go to the server, the period to the revenue too", async () => {
  const { queries, revenueQueries } = placementsApi([placement(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/placements");
  await screen.findAllByText("Ada Lovelace");

  await user.selectOptions(screen.getByLabelText("Status"), "started");
  await waitFor(() => expect(queries.at(-1)?.get("status")).toBe("started"));

  await user.type(screen.getByLabelText("Placed from"), "2026-11-01");
  await waitFor(() => expect(queries.at(-1)?.get("from")).toBe("2026-11-01"));
  await waitFor(() => expect(revenueQueries.at(-1)?.get("from")).toBe("2026-11-01"));
});

test("updating a placement sends the version read, and a server error lands on its field", async () => {
  const { updates } = placementsApi([placement(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/placements");

  await user.click(
    await screen.findByRole("button", { name: "Update the placement of Ada Lovelace" }),
  );
  const dialog = await screen.findByRole("dialog");
  await user.selectOptions(within(dialog).getByLabelText("Status"), "started");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(await within(dialog).findByText(/needs a start date/)).toBeInTheDocument();

  await user.type(within(dialog).getByLabelText("Start date"), "2026-12-01");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(updates.at(-1)).toEqual({
    body: { startDate: "2026-12-01", guaranteeDays: 90, status: "started" },
    ifMatch: '"1"',
  });
  const row = (await screen.findByText("Ada Lovelace")).closest("tr") as HTMLElement;
  expect(await within(row).findByText("Started")).toBeInTheDocument();
});

test("a placement changed meanwhile is reloaded, keeping what was typed", async () => {
  const items = [placement(1)];
  const { updates } = placementsApi(items);
  const user = userEvent.setup();
  renderAt("/recruitment/placements");

  await user.click(
    await screen.findByRole("button", { name: "Update the placement of Ada Lovelace" }),
  );
  const dialog = await screen.findByRole("dialog");
  items[0] = { ...items[0], version: "2" };
  const days = within(dialog).getByLabelText("Guarantee (days)");
  await user.clear(days);
  await user.type(days, "60");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  expect(await within(dialog).findByRole("alert")).toBeInTheDocument();
  expect(days).toHaveValue(60);
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(updates.map((u) => u.ifMatch)).toEqual(['"1"', '"2"']);
});
