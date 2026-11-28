import {
  getClientsByIdOptions,
  getClientsQueryKey,
  postClientsMutation,
  putClientsByIdMutation,
} from "@/api/@tanstack/react-query.gen";
import type { ClientResponse } from "@/api/types.gen";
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
import { ClientForm, formFields, valuesOf } from "./client-form";

/** Then goes to the new record. */
export function NewClientDialog() {
  const [open, setOpen] = useState(false);
  const created = useRef<string | undefined>(undefined);
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postClientsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getClientsQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button />}>
        <PlusIcon /> New client
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>New client</DialogTitle>
        </DialogHeader>
        <ClientForm
          initial={valuesOf()}
          submitLabel="Create client"
          save={async (body) => {
            created.current = (await create.mutateAsync({ body })).id;
          }}
          onSaved={() => {
            toast.add({ type: "success", title: "Client created" });
            setOpen(false);
            if (created.current)
              void navigate({
                to: "/recruitment/clients/$client",
                params: { client: created.current },
              });
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

/** `labelled` shows "Edit" beside the icon, as a record's page does. */
export function EditClientDialog({
  client,
  labelled,
}: {
  client: ClientResponse;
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
            <Button variant="ghost" size="icon-sm" aria-label={`Edit ${client.name}`} />
          )
        }
      >
        <PencilIcon />
        {labelled && "Edit"}
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Edit client</DialogTitle>
        </DialogHeader>
        <EditClient client={client} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function EditClient({ client, onSaved }: { client: ClientResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const update = useMutation({
    ...putClientsByIdMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getClientsQueryKey() }),
  });
  const [version, setVersion] = useState(client.version);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);

  const reload = async () => {
    void queryClient.invalidateQueries({ queryKey: getClientsQueryKey() });
    try {
      const latest = await queryClient.fetchQuery(
        getClientsByIdOptions({ path: { id: client.id } }),
      );
      setVersion(latest.version);
      setChangedMeanwhile(true);
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };

  return (
    <ClientForm
      initial={valuesOf(client)}
      submitLabel="Save"
      changedMeanwhile={changedMeanwhile}
      save={async (body) => {
        setChangedMeanwhile(false);
        try {
          await update.mutateAsync({ path: { id: client.id }, headers: ifMatch(version), body });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          throw error;
        }
      }}
      onSaved={() => {
        toast.add({ type: "success", title: "Client saved" });
        onSaved();
      }}
    />
  );
}
