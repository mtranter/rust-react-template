import {
  getInterviewsQueryKey,
  putInterviewsByIdSlotMutation,
} from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse } from "@/api/types.gen";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { toast } from "@/components/ui/toast";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CalendarClockIcon } from "lucide-react";
import { useState } from "react";
import { InterviewForm, formFields, valuesOf } from "./interview-form";
import { useInterviewEdit, who } from "./use-interview-edit";

export function RescheduleInterviewDialog({ interview }: { interview: InterviewResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Reschedule the interview with ${who(interview)}`}
          />
        }
      >
        <CalendarClockIcon />
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Reschedule interview</DialogTitle>
        </DialogHeader>
        <Reschedule interview={interview} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function Reschedule({ interview, onSaved }: { interview: InterviewResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const move = useMutation({
    ...putInterviewsByIdSlotMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() }),
  });
  const { changedMeanwhile, run } = useInterviewEdit(interview);
  return (
    <InterviewForm
      initial={valuesOf(interview)}
      pickApplication={false}
      submitLabel="Save"
      changedMeanwhile={changedMeanwhile}
      save={async ({ applicationId: _, ...slot }) => {
        await run((headers) =>
          move.mutateAsync({ path: { id: interview.id }, headers, body: slot }),
        );
      }}
      onSaved={() => {
        toast.add({ type: "success", title: "Interview moved" });
        onSaved();
      }}
    />
  );
}
