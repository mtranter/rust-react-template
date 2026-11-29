import { getInterviewsByIdOptions, getInterviewsQueryKey } from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse } from "@/api/types.gen";
import { useVersionedEdit } from "@/lib/use-versioned-edit";
import { useQueryClient } from "@tanstack/react-query";

export function who(interview: InterviewResponse) {
  return interview.candidateName ?? "this candidate";
}

export function useInterviewEdit(interview: InterviewResponse) {
  const queryClient = useQueryClient();
  return useVersionedEdit({
    initialVersion: interview.version,
    fetchLatest: () =>
      queryClient.fetchQuery(getInterviewsByIdOptions({ path: { id: interview.id } })),
    invalidate: getInterviewsQueryKey(),
  });
}
