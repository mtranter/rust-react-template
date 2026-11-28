import type { AuditSort, ClientSort, GrantSort, NoteSort, NoteSummarySort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import {
  type AuditFilter,
  type GrantFilter,
  auditChanges,
  auditSortKeys,
  grantSortKeys,
  invitationStatuses,
} from "@/features/access";
import { validateCandidatesSearch } from "@/features/candidates";
import { clientSortKeys } from "@/features/clients";
import { validateInterviewsSearch } from "@/features/interviews";
import { validateJobsSearch } from "@/features/jobs";
import { noteSummarySortKeys } from "@/features/note-search";
import { noteSortKeys } from "@/features/notes";
import { validatePlacementsSearch } from "@/features/placements";
import { ThemeLoader } from "@/lib/theming";
import {
  AccessAuditPage,
  AccessInvitationsPage,
  AccessPermissionsPage,
  AccessRolesPage,
  AccessUsersPage,
} from "@/pages/access-page";
import { AssistantPage } from "@/pages/assistant-page";
import { HomePage } from "@/pages/home-page";
import { IntegrationPage, IntegrationsPage } from "@/pages/integrations-page";
import { NotesPage } from "@/pages/notes-page";
import { RecruitmentActivityPage } from "@/pages/recruitment-activity-page";
import { RecruitmentCandidatesPage } from "@/pages/recruitment-candidates-page";
import { RecruitmentClientsPage } from "@/pages/recruitment-clients-page";
import { RecruitmentDeskPage } from "@/pages/recruitment-desk-page";
import { RecruitmentInterviewsPage } from "@/pages/recruitment-interviews-page";
import { RecruitmentJobsPage } from "@/pages/recruitment-jobs-page";
import { RecruitmentLeadsPage } from "@/pages/recruitment-leads-page";
import { RecruitmentPipelinePage } from "@/pages/recruitment-pipeline-page";
import { RecruitmentPlacementsPage } from "@/pages/recruitment-placements-page";
import { CandidatePage, ClientPage, JobPage } from "@/pages/recruitment-records";
import { RecruitmentTasksPage } from "@/pages/recruitment-tasks-page";
import { RolePage } from "@/pages/role-page";
import { RootLayout } from "@/pages/root-layout";
import { SearchPage } from "@/pages/search-page";
import { SignInCallbackPage } from "@/pages/sign-in-callback-page";
import { SignedOutPage } from "@/pages/signed-out-page";
import { AppVisibilityPage, ThemingPage } from "@/pages/ui-settings-page";
import {
  Outlet,
  type RouterHistory,
  createRootRoute,
  createRoute,
  createRouter,
  redirect,
} from "@tanstack/react-router";

// The org's theme applies on every route, the signed-out and callback pages too.
const rootRoute = createRootRoute({
  component: () => (
    <>
      <ThemeLoader />
      <Outlet />
    </>
  ),
});

// Pathless: every screen but signing in and out, which a visitor reaches before they are signed in.
const appRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "app",
  component: RootLayout,
});

const callbackRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/auth/callback",
  component: SignInCallbackPage,
});
const signedOutRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/auth/signed-out",
  component: SignedOutPage,
});

const indexRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/",
  component: HomePage,
});

const notesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/notes",
});
const notesIndexRoute = createRoute({
  getParentRoute: () => notesRoute,
  path: "/",
  validateSearch: (search: Record<string, unknown>): ListSearch<NoteSort> =>
    validateListSearch<NoteSort>(search, noteSortKeys),
  component: NotesPage,
});
const notesSearchRoute = createRoute({
  getParentRoute: () => notesRoute,
  path: "/search",
  validateSearch: (
    search: Record<string, unknown>,
  ): { q?: string } & ListSearch<NoteSummarySort> => ({
    q: typeof search.q === "string" && search.q ? search.q : undefined,
    ...validateListSearch<NoteSummarySort>(search, noteSummarySortKeys),
  }),
  component: SearchPage,
});
// Where the notes list and its search were before the suite had apps.
const homeRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/home",
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/notes", search });
  },
});
const searchRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/search",
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/notes/search", search });
  },
});

// `?tab=` is where the access screen's areas were when they were tabs of one page.
const accessRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access",
  beforeLoad: ({ search }) => {
    const { tab, ...rest } = search as Record<string, unknown>;
    throw redirect({
      to:
        tab === "roles"
          ? "/access/roles"
          : tab === "grants"
            ? "/access/permissions"
            : tab === "invitations"
              ? "/access/invitations"
              : "/access/subjects",
      search: rest,
    });
  },
});
const accessUsersRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/subjects",
  validateSearch: (search: Record<string, unknown>): { search?: string } => ({
    search: typeof search.search === "string" && search.search ? search.search : undefined,
  }),
  component: AccessUsersPage,
});
const accessRolesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/roles",
  component: AccessRolesPage,
});
const accessInvitationsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/invitations",
  validateSearch: (
    search: Record<string, unknown>,
  ): { status?: (typeof invitationStatuses)[number] } => ({
    status: invitationStatuses.find((s) => s === search.status),
  }),
  component: AccessInvitationsPage,
});
const accessPermissionsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/permissions",
  validateSearch: (search: Record<string, unknown>): GrantFilter & ListSearch<GrantSort> => ({
    ...grantFilter(search),
    ...validateListSearch<GrantSort>(search, grantSortKeys),
  }),
  component: AccessPermissionsPage,
});
const accessAuditRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/audit",
  validateSearch: (search: Record<string, unknown>): AuditFilter & ListSearch<AuditSort> => ({
    ...auditFilter(search),
    ...validateListSearch<AuditSort>(search, auditSortKeys),
  }),
  component: AccessAuditPage,
});

const roleRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/access/roles/$role",
  component: RolePage,
});

const integrationsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/integrations",
  component: IntegrationsPage,
});
const integrationRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/integrations/$key",
  component: IntegrationPage,
});

const themingRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/ui-settings/theming",
  component: ThemingPage,
});
const uiSettingsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/ui-settings",
  beforeLoad: () => {
    throw redirect({ to: "/ui-settings/theming" });
  },
});
// Where the theme editor was before UI settings had more than it.
const appearanceRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/appearance",
  beforeLoad: () => {
    throw redirect({ to: "/ui-settings/theming" });
  },
});
const appVisibilityRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/ui-settings/app-visibility",
  component: AppVisibilityPage,
});

const assistantRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/assistant",
  validateSearch: (search: Record<string, unknown>): { conversation?: string } => ({
    conversation:
      typeof search.conversation === "string" && search.conversation
        ? search.conversation
        : undefined,
  }),
  component: AssistantPage,
});

const recruitmentDeskRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment",
  component: RecruitmentDeskPage,
});
const recruitmentCandidateRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/candidates/$candidate",
  component: CandidatePage,
});
const recruitmentJobRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/jobs/$job",
  component: JobPage,
});
const recruitmentClientRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/clients/$client",
  component: ClientPage,
});

const recruitmentCandidatesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/candidates",
  validateSearch: validateCandidatesSearch,
  component: RecruitmentCandidatesPage,
});
const recruitmentClientsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/clients",
  validateSearch: (search: Record<string, unknown>): ListSearch<ClientSort> =>
    validateListSearch<ClientSort>(search, clientSortKeys),
  component: RecruitmentClientsPage,
});
const recruitmentJobsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/jobs",
  validateSearch: validateJobsSearch,
  component: RecruitmentJobsPage,
});

const recruitmentActivityRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/activity",
  validateSearch: (search: Record<string, unknown>): { page?: number } => ({
    page:
      Number.isSafeInteger(search.page) && (search.page as number) > 1
        ? (search.page as number)
        : undefined,
  }),
  component: RecruitmentActivityPage,
});
const taskShows = ["today", "overdue", "upcoming", "allOpen", "allDone"] as const;
const recruitmentTasksRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/tasks",
  validateSearch: (search: Record<string, unknown>): { show?: (typeof taskShows)[number] } => ({
    show: (taskShows as readonly unknown[]).includes(search.show)
      ? (search.show as (typeof taskShows)[number])
      : undefined,
  }),
  component: RecruitmentTasksPage,
});
const recruitmentLeadsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/leads",
  component: RecruitmentLeadsPage,
});

const recruitmentPipelineRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/pipeline",
  validateSearch: (search: Record<string, unknown>): { jobId?: string } => ({
    jobId: typeof search.jobId === "string" && search.jobId ? search.jobId : undefined,
  }),
  component: RecruitmentPipelinePage,
});

const recruitmentInterviewsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/interviews",
  validateSearch: validateInterviewsSearch,
  component: RecruitmentInterviewsPage,
});

const recruitmentPlacementsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/recruitment/placements",
  validateSearch: validatePlacementsSearch,
  component: RecruitmentPlacementsPage,
});

const routeTree = rootRoute.addChildren([
  appRoute.addChildren([
    indexRoute,
    recruitmentDeskRoute,
    recruitmentCandidatesRoute,
    recruitmentCandidateRoute,
    recruitmentClientsRoute,
    recruitmentClientRoute,
    recruitmentJobRoute,
    recruitmentJobsRoute,
    recruitmentPipelineRoute,
    recruitmentInterviewsRoute,
    recruitmentPlacementsRoute,
    recruitmentActivityRoute,
    recruitmentTasksRoute,
    recruitmentLeadsRoute,
    notesRoute.addChildren([notesIndexRoute, notesSearchRoute]),
    homeRoute,
    searchRoute,
    accessRoute,
    accessUsersRoute,
    accessRolesRoute,
    accessInvitationsRoute,
    accessPermissionsRoute,
    accessAuditRoute,
    roleRoute,
    integrationsRoute,
    integrationRoute,
    uiSettingsRoute,
    appearanceRoute,
    themingRoute,
    appVisibilityRoute,
    assistantRoute,
  ]),
  callbackRoute,
  signedOutRoute,
]);

function grantFilter(search: Record<string, unknown>): GrantFilter {
  const text = (value: unknown) => (typeof value === "string" && value ? value : undefined);
  return { role: text(search.role), resource: text(search.resource), action: text(search.action) };
}

function auditFilter(search: Record<string, unknown>): AuditFilter {
  const text = (value: unknown) => (typeof value === "string" && value ? value : undefined);
  const day = (value: unknown) =>
    typeof value === "string" && /^\d{4}-\d{2}-\d{2}$/.test(value) ? value : undefined;
  return {
    change: auditChanges.find((c) => c === search.change),
    role: text(search.role),
    actor: text(search.actor),
    subject: text(search.subject),
    since: day(search.since),
    until: day(search.until),
  };
}

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, history });
}

export type AppRouter = ReturnType<typeof createAppRouter>;

declare module "@tanstack/react-router" {
  interface Register {
    router: AppRouter;
  }
}
