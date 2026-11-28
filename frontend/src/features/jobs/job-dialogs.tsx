import {
  getJobsByIdOptions,
  getJobsQueryKey,
  postJobsMutation,
  putJobsByIdMutation,
} from "@/api/@tanstack/react-query.gen";
import type { JobResponse } from "@/api/types.gen";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { PencilIcon, PlusIcon } from "lucide-react";
import { useState } from "react";
import { JobForm, formFields, valuesOf } from "./job-form";

export function NewJobDialog() {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postJobsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getJobsQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button />}>
        <PlusIcon /> Open job
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Open job</DialogTitle>
        </DialogHeader>
        <JobForm
          initial={valuesOf()}
          submitLabel="Open job"
          save={(body) => create.mutateAsync({ body })}
          onSaved={() => {
            toast.add({ type: "success", title: "Job opened" });
            setOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

export function EditJobDialog({ job }: { job: JobResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={<Button variant="ghost" size="icon-sm" aria-label={`Edit ${job.title}`} />}
      >
        <PencilIcon />
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Edit job</DialogTitle>
        </DialogHeader>
        <EditJob job={job} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function EditJob({ job, onSaved }: { job: JobResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const update = useMutation({
    ...putJobsByIdMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getJobsQueryKey() }),
  });
  const [version, setVersion] = useState(job.version);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);

  const reload = async () => {
    void queryClient.invalidateQueries({ queryKey: getJobsQueryKey() });
    try {
      const latest = await queryClient.fetchQuery(getJobsByIdOptions({ path: { id: job.id } }));
      setVersion(latest.version);
      setChangedMeanwhile(true);
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };

  return (
    <JobForm
      initial={valuesOf(job)}
      submitLabel="Save"
      changedMeanwhile={changedMeanwhile}
      save={async (body) => {
        setChangedMeanwhile(false);
        try {
          await update.mutateAsync({ path: { id: job.id }, headers: ifMatch(version), body });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          throw error;
        }
      }}
      onSaved={() => {
        toast.add({ type: "success", title: "Job saved" });
        onSaved();
      }}
    />
  );
}
