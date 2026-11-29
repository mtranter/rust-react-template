import { searchText } from "@/components/data-table";

export function validatePipelineSearch(search: Record<string, unknown>): { jobId?: string } {
  return { jobId: searchText(search.jobId) };
}
