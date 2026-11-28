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
import { useNavigate } from "@tanstack/react-router";
import { PencilIcon, PlusIcon } from "lucide-react";
import { useRef, useState } from "react";
import { JobForm, formFields, valuesOf } from "./job-form";

/** Opens a job, for `clientId` if given; then goes to it. */
export function NewJobDialog({
  clientId,
  clientName,
  variant = "default",
  size = "default",
}: {
  clientId?: string;
  clientName?: string;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
} = {}) {
  const [open, setOpen] = useState(false);
  const created = useRef<string | undefined>(undefined);
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postJobsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getJobsQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> Open job
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Open job</DialogTitle>
        </DialogHeader>
        <JobForm
          initial={valuesOf(undefined, clientId)}
          fixedClient={clientId ? clientName : undefined}
          submitLabel="Open job"
          save={async (body) => {
            created.current = (await create.mutateAsync({ body })).id;
          }}
          onSaved={() => {
            toast.add({ type: "success", title: "Job opened" });
            setOpen(false);
            if (created.current)
              void navigate({ to: "/recruitment/jobs/$job", params: { job: created.current } });
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

/** `labelled` shows "Edit" beside the icon, as a record's page does. */
export function EditJobDialog({
  job,
  labelled,
}: {
  job: JobResponse;
  labelled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          labelled ? (
            <Button variant="outline" />
          ) : (
            <Button variant="ghost" size="icon-sm" aria-label={`Edit ${job.title}`} />
          )
        }
      >
        <PencilIcon />
        {labelled && "Edit"}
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
