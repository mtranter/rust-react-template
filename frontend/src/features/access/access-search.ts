import type { AuditSort, GrantSort } from "@/api/types.gen";
import {
  type ListSearch,
  searchDay,
  searchOneOf,
  searchText,
  validateListSearch,
} from "@/components/data-table";
import { type AuditFilter, auditChanges, auditSortKeys } from "./audit-log-table";
import { type GrantFilter, grantSortKeys } from "./grants-table";
import { invitationStatuses } from "./invitations-table";

export function validateSubjectsSearch(search: Record<string, unknown>): { search?: string } {
  return { search: searchText(search.search) };
}

export function validateInvitationsSearch(search: Record<string, unknown>): {
  status?: (typeof invitationStatuses)[number];
} {
  return { status: searchOneOf(search.status, invitationStatuses) };
}

export function validateGrantsSearch(
  search: Record<string, unknown>,
): GrantFilter & ListSearch<GrantSort> {
  return {
    role: searchText(search.role),
    resource: searchText(search.resource),
    action: searchText(search.action),
    ...validateListSearch<GrantSort>(search, grantSortKeys),
  };
}

export function validateAuditSearch(
  search: Record<string, unknown>,
): AuditFilter & ListSearch<AuditSort> {
  return {
    change: searchOneOf(search.change, auditChanges),
    role: searchText(search.role),
    actor: searchText(search.actor),
    subject: searchText(search.subject),
    since: searchDay(search.since),
    until: searchDay(search.until),
    ...validateListSearch<AuditSort>(search, auditSortKeys),
  };
}
