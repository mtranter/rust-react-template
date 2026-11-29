import {
  getPipelineApplicationsQueryKey,
  putPipelineApplicationsByIdStageMutation,
} from "@/api/@tanstack/react-query.gen";
import type { ApplicationResponse, StageDto } from "@/api/types.gen";
import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { needsSalary } from "./labels";
import { SalaryDialog } from "./stage-control";

/**
 * Moving applications between stages, asking first for the salary an offer needs.
 * The board's drops and each card's select share it, so both ask and report alike.
 */
export function useStageMove() {
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState<{ application: ApplicationResponse; stage: StageDto }>();
  const mutation = useMutation({
    ...putPipelineApplicationsByIdStageMutation(),
    meta: { reports: ["precondition_failed", "validation_error"] },
    onSettled: () => queryClient.invalidateQueries({ queryKey: getPipelineApplicationsQueryKey() }),
    onError: (error) =>
      toast.add({
        type: "error",
        title: isPreconditionFailed(error)
          ? "The application changed meanwhile: reloaded, try again"
          : errorMessage(error),
      }),
  });
  const send = (application: ApplicationResponse, stage: StageDto, salary?: number) =>
    mutation.mutateAsync({
      path: { id: application.id },
      headers: ifMatch(application.version),
      body: { stage, salary },
    });
  const move = (application: ApplicationResponse, stage: StageDto) => {
    if (stage === application.stage || application.stage === "placed") return;
    if (stage === "offer" || (needsSalary(stage) && application.salary == null))
      setAsking({ application, stage });
    else void send(application, stage).catch(() => {});
  };
  const dialog = asking && (
    <SalaryDialog
      stage={asking.stage}
      candidate={asking.application.candidateName ?? "Unknown candidate"}
      initial={asking.application.salary}
      onClose={() => setAsking(undefined)}
      onSave={(salary) => send(asking.application, asking.stage, salary)}
    />
  );
  return { move, dialog, isPending: mutation.isPending };
}
