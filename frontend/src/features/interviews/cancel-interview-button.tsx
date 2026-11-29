import {
  getInterviewsQueryKey,
  postInterviewsByIdCancelMutation,
} from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse } from "@/api/types.gen";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { toast } from "@/components/ui/toast";
import { ifMatch } from "@/lib/if-match";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { XIcon } from "lucide-react";
import { who } from "./use-interview-edit";

export function CancelInterviewButton({ interview }: { interview: InterviewResponse }) {
  const queryClient = useQueryClient();
  const cancel = useMutation({
    ...postInterviewsByIdCancelMutation(),
    onSuccess: () => {
      toast.add({ type: "success", title: "Interview cancelled" });
      return queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() });
    },
  });
  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Cancel the interview with ${who(interview)}`}
          />
        }
      >
        <XIcon />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Cancel this interview?</AlertDialogTitle>
          <AlertDialogDescription>
            The interview with {who(interview)} is cancelled and can't be moved again. Schedule a
            new one if it should still happen.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep it</AlertDialogCancel>
          <AlertDialogAction
            onClick={() =>
              cancel.mutate({ path: { id: interview.id }, headers: ifMatch(interview.version) })
            }
          >
            Cancel interview
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
