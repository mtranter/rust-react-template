import { getInterviewsQueryKey, postInterviewsMutation } from "@/api/@tanstack/react-query.gen";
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
import { PlusIcon } from "lucide-react";
import { useState } from "react";
import { InterviewForm, type InterviewScope, formFields, valuesOf } from "./interview-form";

/** `scope` fixes the candidate or job when scheduled from its page: only its applications are offered. */
export function ScheduleInterviewDialog({
  applicationId,
  scope,
  variant = "default",
  size = "default",
}: {
  applicationId?: string;
  scope?: InterviewScope;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
}) {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postInterviewsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> Schedule interview
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Schedule interview</DialogTitle>
        </DialogHeader>
        <InterviewForm
          initial={valuesOf(undefined, applicationId)}
          pickApplication
          scope={scope}
          submitLabel="Schedule"
          save={(body) => create.mutateAsync({ body })}
          onSaved={() => {
            toast.add({ type: "success", title: "Interview scheduled" });
            setOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
