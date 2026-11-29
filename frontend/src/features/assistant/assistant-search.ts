import { searchText } from "@/components/data-table";

export function validateAssistantSearch(search: Record<string, unknown>): {
  conversation?: string;
} {
  return { conversation: searchText(search.conversation) };
}
