import type { ClientSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import { clientSortKeys } from "./clients-table";

export function validateClientsSearch(search: Record<string, unknown>): ListSearch<ClientSort> {
  return validateListSearch<ClientSort>(search, clientSortKeys);
}
