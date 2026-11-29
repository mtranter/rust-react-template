import { useEffect, useRef, useState } from "react";

/**
 * A text input's draft over a committed `value` (a URL's search, say): `onCommit` gets the draft
 * after `delay` ms without typing, so each keystroke isn't a request and a history entry. A new
 * `value` from outside (back, a link) replaces the draft.
 */
export function useDebouncedInput(
  value: string,
  onCommit: (value: string) => void,
  delay = 300,
): readonly [string, (draft: string) => void] {
  const [draft, setDraft] = useState(value);
  const commit = useRef(onCommit);
  commit.current = onCommit;
  useEffect(() => setDraft(value), [value]);
  useEffect(() => {
    if (draft === value) return;
    const timer = setTimeout(() => commit.current(draft), delay);
    return () => clearTimeout(timer);
  }, [draft, value, delay]);
  return [draft, setDraft] as const;
}

/** `value`, once it has stayed the same for `delay` ms. */
export function useDebouncedValue<T>(value: T, delay = 300): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), delay);
    return () => clearTimeout(timer);
  }, [value, delay]);
  return settled;
}
