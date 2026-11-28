import { listSearch } from "@/components/data-table";
import { Page } from "@/components/page";
import { ClientsTable, NewClientDialog } from "@/features/clients";
import { getRouteApi } from "@tanstack/react-router";

const route = getRouteApi("/app/recruitment/clients");

export function RecruitmentClientsPage() {
  const { page = 1, sort } = route.useSearch();
  const navigate = route.useNavigate();

  return (
    <Page
      title="Clients"
      description="The companies you recruit for, their contacts and fee terms."
      actions={<NewClientDialog />}
    >
      <ClientsTable
        page={page}
        sort={sort}
        onChange={(position) =>
          navigate({ search: (prev) => ({ ...prev, ...listSearch(position) }) })
        }
      />
    </Page>
  );
}
