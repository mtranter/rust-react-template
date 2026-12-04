import type { SearchEntry } from "@/api";
import { accessApi } from "@/test/access-fixtures";
import { renderAt } from "@/test/render-app";
import { searchApi } from "@/test/search-fixtures";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

// Over the platform's `access` screens and records, which every app keeps after `make init`.

const support: SearchEntry = {
  id: "support",
  concept: "Role",
  title: "support",
  subtitle: "Access",
  app: "access",
  route: "/access/roles/support",
};

test("⌘K finds a record by part of its name, and Enter opens it", async () => {
  server.use(...accessApi([]).handlers, ...searchApi([support]).handlers);
  const user = userEvent.setup();
  const { router } = renderAt("/access/subjects");
  await screen.findByRole("region", { name: "Users" });

  await user.keyboard("{Meta>}k{/Meta}");
  const dialog = await screen.findByRole("dialog");
  await user.type(within(dialog).getByRole("combobox"), "supp");
  const group = await within(dialog).findByRole("group", { name: "Role" });
  expect(within(group).getByRole("option", { name: /support/ })).toBeInTheDocument();
  await user.keyboard("{Enter}");

  await waitFor(() => expect(router.state.location.pathname).toBe("/access/roles/support"));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("typing asks once it pauses, not per keystroke, and not under two characters", async () => {
  const search = searchApi([]);
  server.use(...accessApi([]).handlers, ...search.handlers);
  const user = userEvent.setup();
  renderAt("/access/subjects");
  await screen.findByRole("region", { name: "Users" });

  await user.keyboard("{Control>}k{/Control}");
  const input = within(await screen.findByRole("dialog")).getByRole("combobox");
  await user.type(input, "s");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(search.requests).toEqual([]);
  await user.type(input, "upport");

  await waitFor(() => expect(search.requests).toEqual(["support"]));
});

test("an answer to an older query never replaces the newer one's", async () => {
  server.use(
    ...accessApi([]).handlers,
    http.get("*/api/search", async ({ request }) => {
      const q = new URL(request.url).searchParams.get("q");
      if (q === "su") await new Promise((resolve) => setTimeout(resolve, 600));
      const title = q === "su" ? "stale" : "fresh";
      return HttpResponse.json({ entries: [{ ...support, id: title, title }] });
    }),
  );
  const user = userEvent.setup();
  renderAt("/access/subjects");
  await screen.findByRole("region", { name: "Users" });

  await user.keyboard("{Control>}k{/Control}");
  const dialog = await screen.findByRole("dialog");
  const input = within(dialog).getByRole("combobox");
  await user.type(input, "su");
  await new Promise((resolve) => setTimeout(resolve, 250));
  await user.type(input, "pport");

  expect(await within(dialog).findByRole("option", { name: /fresh/ })).toBeInTheDocument();
  await new Promise((resolve) => setTimeout(resolve, 700));
  expect(within(dialog).queryByRole("option", { name: /stale/ })).not.toBeInTheDocument();
});

test("the shell's own actions are matched beside the records", async () => {
  server.use(
    ...accessApi([]).handlers,
    ...searchApi([{ ...support, title: "all apps support" }]).handlers,
  );
  const user = userEvent.setup();
  const { router } = renderAt("/access/subjects");
  await screen.findByRole("region", { name: "Users" });

  await user.keyboard("{Control>}k{/Control}");
  const dialog = await screen.findByRole("dialog");
  await user.type(within(dialog).getByRole("combobox"), "all apps");
  await within(dialog).findByRole("group", { name: "Role" });
  expect(within(dialog).queryByRole("option", { name: "Permissions" })).not.toBeInTheDocument();
  await user.click(within(dialog).getByRole("option", { name: "All apps" }));

  await waitFor(() => expect(router.state.location.pathname).toBe("/"));
});

test("a failed search says so and keeps the shell's actions", async () => {
  server.use(
    ...accessApi([]).handlers,
    http.get("*/api/search", () => HttpResponse.json({ code: "internal" }, { status: 500 })),
  );
  const user = userEvent.setup();
  renderAt("/access/subjects");
  await screen.findByRole("region", { name: "Users" });

  await user.keyboard("{Control>}k{/Control}");
  const dialog = await screen.findByRole("dialog");
  await user.type(within(dialog).getByRole("combobox"), "users");

  expect(await within(dialog).findByText("Records couldn't be searched.")).toBeInTheDocument();
  expect(within(dialog).getByRole("option", { name: "Users" })).toBeInTheDocument();
});
