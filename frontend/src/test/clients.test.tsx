import type { ClientRequest, ClientResponse } from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

function client(n: number, changes: Partial<ClientResponse> = {}): ClientResponse {
  return {
    id: `client-${n}`,
    name: `Client ${n}`,
    feeBasisPoints: 2000,
    status: "active",
    notes: "",
    contacts: [{ id: `contact-${n}`, name: `Contact ${n}`, title: "Head of Talent" }],
    createdAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
    version: "1",
    ...changes,
  };
}

function clientsApi(items: ClientResponse[]) {
  const sent: { body: ClientRequest; ifMatch: string | null }[] = [];
  server.use(
    http.get("*/api/clients", () =>
      HttpResponse.json({ items, total: items.length, limit: 20, offset: 0 }),
    ),
    http.get("*/api/clients/:id", ({ params }) => {
      const found = items.find((c) => c.id === params.id);
      return HttpResponse.json(found, { headers: { ETag: `"${found?.version}"` } });
    }),
    http.post("*/api/clients", async ({ request }) => {
      const body = (await request.json()) as ClientRequest;
      sent.push({ body, ifMatch: null });
      if (body.feeBasisPoints > 10000) {
        return HttpResponse.json(
          refusal("validation_error", "fee must be between 0 and 10000", "feeBasisPoints"),
          { status: 422 },
        );
      }
      const created = client(items.length + 1, {
        ...body,
        status: body.status ?? "prospect",
        notes: body.notes ?? "",
        contacts: (body.contacts ?? []).map((c, i) => ({ ...c, id: `new-${i}` })),
      });
      items.push(created);
      return HttpResponse.json(created, { headers: { ETag: '"1"' } });
    }),
    http.put("*/api/clients/:id", async ({ params, request }) => {
      const index = items.findIndex((c) => c.id === params.id);
      const ifMatch = request.headers.get("If-Match");
      const body = (await request.json()) as ClientRequest;
      sent.push({ body, ifMatch });
      const current = items[index];
      if (ifMatch !== `"${current.version}"`) {
        return HttpResponse.json(refusal("precondition_failed", "changed"), { status: 412 });
      }
      const updated = {
        ...current,
        ...body,
        contacts: (body.contacts ?? []).map((c, i) => ({ ...c, id: c.id ?? `new-${i}` })),
        version: String(Number(current.version) + 1),
      } as ClientResponse;
      items[index] = updated;
      return HttpResponse.json(updated, { headers: { ETag: `"${updated.version}"` } });
    }),
  );
  return sent;
}

test("the clients page lists each client's status, fee and contacts", async () => {
  clientsApi([client(1), client(2, { status: "prospect", feeBasisPoints: 1750 })]);

  renderAt("/recruitment/clients");

  const row = (await screen.findByText("Client 2")).closest("tr") as HTMLElement;
  expect(within(row).getByText("Prospect")).toBeInTheDocument();
  expect(within(row).getByText("17.5%")).toBeInTheDocument();
  expect(within(row).getByText("Contact 2 (Head of Talent)")).toBeInTheDocument();
});

test("a new client is sent with its fee in basis points and a contact", async () => {
  const sent = clientsApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/clients");
  await screen.findByText("No clients yet.");

  await user.click(screen.getByRole("button", { name: "New client" }));
  await user.type(screen.getByLabelText("Company name"), "Acme");
  const fee = screen.getByLabelText("Fee (% of first-year salary)");
  await user.clear(fee);
  await user.type(fee, "22.5");
  await user.click(screen.getByRole("button", { name: "Add contact" }));
  await user.type(screen.getByLabelText("Name"), "Ann");
  await user.type(screen.getByLabelText("Role"), "CTO");
  await user.click(screen.getByRole("button", { name: "Create client" }));

  expect(await screen.findByText("Acme")).toBeInTheDocument();
  expect(sent[0].body).toMatchObject({
    name: "Acme",
    feeBasisPoints: 2250,
    status: "prospect",
    contacts: [{ name: "Ann", title: "CTO" }],
  });
});

test("the server's refusal of the fee shows on the fee input", async () => {
  clientsApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/clients");
  await screen.findByText("No clients yet.");

  await user.click(screen.getByRole("button", { name: "New client" }));
  await user.type(screen.getByLabelText("Company name"), "Acme");
  const fee = screen.getByLabelText("Fee (% of first-year salary)");
  await user.clear(fee);
  await user.type(fee, "150");
  await user.click(screen.getByRole("button", { name: "Create client" }));

  expect(await screen.findByText("fee must be between 0 and 10000")).toBeInTheDocument();
});

test("an edit sends If-Match and keeps the contact's id", async () => {
  const sent = clientsApi([client(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/clients");

  await user.click(await screen.findByRole("button", { name: "Edit Client 1" }));
  await user.selectOptions(screen.getByLabelText("Status"), "dormant");
  await user.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(() => expect(screen.getByText("Dormant")).toBeInTheDocument());
  expect(sent[0].ifMatch).toBe('"1"');
  expect(sent[0].body.contacts?.[0].id).toBe("contact-1");
});
