import { getCrmSubjectsOptions } from "@/api/@tanstack/react-query.gen";
import type { CrmSubjectDto, CrmSubjectMatchResponse } from "@/api/types.gen";
import { FixedField } from "@/components/fixed-field";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { useDebouncedValue } from "@/hooks/use-debounced-input";
import { useQuery } from "@tanstack/react-query";
import { XIcon } from "lucide-react";
import { useState } from "react";
import { subjectKindLabels } from "./labels";

export type PickedSubject = CrmSubjectDto & { label: string };

export function pickedOf(m: CrmSubjectMatchResponse): PickedSubject {
  return {
    kind: m.kind,
    id: m.id,
    clientId: m.clientId,
    label: m.clientName ? `${m.name} (${m.clientName})` : m.name,
  };
}

/** Finds a candidate, client or contact by the start of their name. */
export function SubjectPicker({
  id,
  label,
  value,
  onChange,
  fixed,
}: {
  id: string;
  label: string;
  /** Set by the screen opening the form (a record's page): shown, not changeable. */
  fixed?: boolean;
  value: PickedSubject | undefined;
  onChange: (subject: PickedSubject | undefined) => void;
}) {
  const [text, setText] = useState("");
  const settled = useDebouncedValue(text.trim(), 250);
  // Cleared at once, so a picked or erased name doesn't search again while it settles.
  const name = text.trim() ? settled : "";
  const found = useQuery({
    ...getCrmSubjectsOptions({ query: { name, limit: 8 } }),
    enabled: name.length > 0 && !value,
  });

  if (value && fixed)
    return (
      <FixedField
        id={id}
        label={label}
        value={`${value.label} · ${subjectKindLabels[value.kind]}`}
      />
    );

  if (value) {
    return (
      <Field>
        <FieldLabel htmlFor={id}>{label}</FieldLabel>
        <div className="flex items-center gap-2">
          <Input id={id} readOnly value={`${value.label} · ${subjectKindLabels[value.kind]}`} />
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={`Clear ${label.toLowerCase()}`}
            onClick={() => onChange(undefined)}
          >
            <XIcon />
          </Button>
        </div>
      </Field>
    );
  }

  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        autoComplete="off"
        placeholder="Start typing a name"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      {name && (
        <ul className="rounded-md border text-sm" aria-label={`${label} matches`}>
          {found.isError && <li className="p-2 text-muted-foreground">Search isn't ready yet.</li>}
          {found.data?.items.length === 0 && (
            <li className="p-2 text-muted-foreground">No one matches.</li>
          )}
          {found.data?.items.map((m) => (
            <li key={`${m.kind}-${m.id}`}>
              <button
                type="button"
                className="flex w-full justify-between p-2 text-left hover:bg-accent"
                onClick={() => {
                  onChange(pickedOf(m));
                  setText("");
                }}
              >
                <span>{m.clientName ? `${m.name} (${m.clientName})` : m.name}</span>
                <span className="text-muted-foreground">{subjectKindLabels[m.kind]}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Field>
  );
}
