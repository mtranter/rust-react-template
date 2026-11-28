import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";

/**
 * A form's field that the screen opening it has already decided (the candidate whose page it is),
 * shown read-only so the user sees what it applies to but can't point it elsewhere.
 */
export function FixedField({ id, label, value }: { id: string; label: string; value: string }) {
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        readOnly
        tabIndex={-1}
        value={value}
        className="border-transparent bg-muted/50 shadow-none focus-visible:ring-0"
      />
    </Field>
  );
}
