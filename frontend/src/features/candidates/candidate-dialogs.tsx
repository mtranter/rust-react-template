import {
  getCandidatesByIdOptions,
  getCandidatesQueryKey,
  postCandidatesMutation,
  putCandidatesByIdMutation,
} from "@/api/@tanstack/react-query.gen";
import type { CandidateResponse } from "@/api/types.gen";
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
import { CandidateForm, draftOf, emptyDraft, formFields } from "./candidate-form";

export function NewCandidateDialog() {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const register = useMutation({
    ...postCandidatesMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getCandidatesQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button />}>
        <PlusIcon /> Add candidate
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Add candidate</DialogTitle>
        </DialogHeader>
        <CandidateForm
          initial={emptyDraft}
          submitLabel="Add candidate"
          save={(body) => register.mutateAsync({ body })}
          onSaved={() => {
            toast.add({ type: "success", title: "Candidate added" });
            setOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

export function EditCandidateDialog({ candidate }: { candidate: CandidateResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={<Button variant="ghost" size="icon-sm" aria-label={`Edit ${candidate.name}`} />}
      >
        <PencilIcon />
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Edit candidate</DialogTitle>
        </DialogHeader>
        <EditCandidate candidate={candidate} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function EditCandidate({
  candidate,
  onSaved,
}: {
  candidate: CandidateResponse;
  onSaved: () => void;
}) {
  const queryClient = useQueryClient();
  const update = useMutation({
    ...putCandidatesByIdMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getCandidatesQueryKey() }),
  });
  const [version, setVersion] = useState(candidate.version);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);

  const reload = async () => {
    void queryClient.invalidateQueries({ queryKey: getCandidatesQueryKey() });
    try {
      const latest = await queryClient.fetchQuery(
        getCandidatesByIdOptions({ path: { id: candidate.id } }),
      );
      setVersion(latest.version);
      setChangedMeanwhile(true);
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };

  return (
    <CandidateForm
      initial={draftOf(candidate)}
      submitLabel="Save"
      changedMeanwhile={changedMeanwhile}
      save={async (body) => {
        setChangedMeanwhile(false);
        try {
          await update.mutateAsync({
            path: { id: candidate.id },
            headers: ifMatch(version),
            body,
          });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          throw error;
        }
      }}
      onSaved={() => {
        toast.add({ type: "success", title: "Candidate saved" });
        onSaved();
      }}
    />
  );
}
