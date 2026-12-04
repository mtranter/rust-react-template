import { Button } from "@/components/ui/button";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Kbd } from "@/components/ui/kbd";
import { useAssistantOn } from "@/features/assistant";
import { minQueryLength, useSearchEverything } from "@/features/search";
import { signedOutPath, useSession } from "@/lib/sign-in";
import { useNavigate } from "@tanstack/react-router";
import { FileTextIcon, LayoutGridIcon, LogOutIcon, SearchIcon, SparklesIcon } from "lucide-react";
import { type ComponentType, useEffect, useState } from "react";
import { useCapabilities } from "./capabilities";

const onMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.userAgent);

type Action = {
  key: string;
  label: string;
  /** What the typed words are matched against, beside the label. */
  keywords: string;
  icon: ComponentType;
  run: () => void;
};

type ActionGroup = { heading: string; actions: Action[] };

/**
 * The action bar: a button in the header, or ⌘K / Ctrl+K anywhere. Typing finds the records the
 * caller may see (`search_everything`), grouped by concept, beside every area of every app and the
 * shell's own actions, which are matched here rather than by the server.
 */
export function GoTo() {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const navigate = useNavigate();
  const { apps, platform } = useCapabilities();
  const assistantOn = useAssistantOn();
  const session = useSession();
  const { groups, searching, failed } = useSearchEverything(open ? query : "");

  useEffect(() => {
    const toggle = (event: KeyboardEvent) => {
      if (event.key === "k" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        setOpen((was) => !was);
      }
    };
    window.addEventListener("keydown", toggle);
    return () => window.removeEventListener("keydown", toggle);
  }, []);

  const openChange = (next: boolean) => {
    setOpen(next);
    if (!next) setQuery("");
  };
  const go = (href: string) => {
    openChange(false);
    void navigate({ href });
  };

  const staticGroups: ActionGroup[] = [
    ...[...apps, ...platform].map((app) => ({
      heading: app.label,
      actions: app.areas.map((area) => ({
        key: area.to,
        label: area.label,
        keywords: app.label,
        icon: area.icon,
        run: () => go(area.to),
      })),
    })),
    {
      heading: "Everywhere",
      actions: [
        ...(assistantOn
          ? [
              {
                key: "assistant",
                label: "Assistant",
                keywords: "",
                icon: SparklesIcon,
                run: () => go("/assistant"),
              },
            ]
          : []),
        {
          key: "apps",
          label: "All apps",
          keywords: "launcher home",
          icon: LayoutGridIcon,
          run: () => go("/"),
        },
        ...(session?.user
          ? [
              {
                key: "sign-out",
                label: "Sign out",
                keywords: "log out",
                icon: LogOutIcon,
                run: () => {
                  openChange(false);
                  void session.signOut().then((left) => {
                    if (!left) void navigate({ to: signedOutPath });
                  });
                },
              },
            ]
          : []),
      ],
    },
  ];
  const shown = staticGroups
    .map((group) => ({ ...group, actions: group.actions.filter((a) => matches(a, query)) }))
    .filter((group) => group.actions.length > 0);
  const tooShort = query.trim().length < minQueryLength;

  return (
    <>
      <Button
        variant="outline"
        size="sm"
        aria-label="Go to"
        className="text-muted-foreground md:w-56 md:justify-start"
        onClick={() => setOpen(true)}
      >
        <SearchIcon />
        <span className="hidden md:inline">Go to…</span>
        <Kbd className="ml-auto hidden md:inline-flex">{onMac ? "⌘K" : "Ctrl K"}</Kbd>
      </Button>
      <CommandDialog
        open={open}
        onOpenChange={openChange}
        title="Go to"
        description="Find any record, or jump to any app or area."
      >
        <Command shouldFilter={false}>
          <CommandInput placeholder="Search or go to…" value={query} onValueChange={setQuery} />
          <CommandList>
            {!searching && <CommandEmpty>Nothing matches.</CommandEmpty>}
            {!tooShort &&
              groups.map((group) => (
                <CommandGroup key={group.concept} heading={group.concept}>
                  {group.entries.map((entry) => (
                    <CommandItem
                      key={`${entry.concept}:${entry.id}`}
                      value={`record:${entry.concept}:${entry.id}`}
                      onSelect={() => go(entry.route)}
                    >
                      <FileTextIcon />
                      <span className="truncate">{entry.title}</span>
                      {entry.subtitle && (
                        <span className="text-muted-foreground ml-auto truncate text-xs">
                          {entry.subtitle}
                        </span>
                      )}
                    </CommandItem>
                  ))}
                </CommandGroup>
              ))}
            {shown.map((group) => (
              <CommandGroup key={group.heading} heading={group.heading}>
                {group.actions.map((action) => (
                  <CommandItem
                    key={action.key}
                    value={`action:${action.key}`}
                    onSelect={action.run}
                  >
                    <action.icon />
                    {action.label}
                  </CommandItem>
                ))}
              </CommandGroup>
            ))}
            {!tooShort && failed && (
              <output className="block px-3 py-2 text-muted-foreground text-xs">
                Records couldn't be searched.
              </output>
            )}
          </CommandList>
        </Command>
      </CommandDialog>
    </>
  );
}

function matches(action: Action, query: string) {
  const haystack = `${action.label} ${action.keywords}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.includes(word));
}
