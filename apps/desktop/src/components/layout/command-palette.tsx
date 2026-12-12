import * as React from "react";
import { Search } from "lucide-react";
import { api, type TransactionSearchHit } from "@/lib/api";
import { NAV_ITEMS, type NavSection } from "@/components/layout/navigation";
import { cn } from "@/lib/utils";

interface PaletteCommand {
  id: string;
  label: string;
  hint: string;
  run: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (section: NavSection) => void;
  onToggleTheme: () => void;
  hasWorkspace: boolean;
}

const HIT_SECTION: Record<string, NavSection> = {
  journal_entry: "accounting",
  sales_invoice: "sales",
  purchase_bill: "purchases",
};

export function CommandPalette({
  open,
  onClose,
  onNavigate,
  onToggleTheme,
  hasWorkspace,
}: CommandPaletteProps) {
  const [query, setQuery] = React.useState("");
  const [hits, setHits] = React.useState<TransactionSearchHit[]>([]);
  const [selected, setSelected] = React.useState(0);
  const inputRef = React.useRef<HTMLInputElement>(null);

  React.useEffect(() => {
    if (open) {
      setQuery("");
      setHits([]);
      setSelected(0);
      inputRef.current?.focus();
    }
  }, [open]);

  React.useEffect(() => {
    const q = query.trim();
    if (!open || !hasWorkspace || q.length < 2) {
      setHits([]);
      return;
    }
    let active = true;
    api
      .searchTransactions(q)
      .then((result) => {
        if (active) setHits((result ?? []).slice(0, 8));
      })
      .catch(() => {
        if (active) setHits([]);
      });
    return () => {
      active = false;
    };
  }, [query, open, hasWorkspace]);

  const commands = React.useMemo<PaletteCommand[]>(() => {
    const list: PaletteCommand[] = NAV_ITEMS.map((item) => ({
      id: `nav-${item.id}`,
      label: `Go to ${item.label}`,
      hint: "Navigate",
      run: () => onNavigate(item.id),
    }));
    list.push({
      id: "toggle-theme",
      label: "Toggle light / dark theme",
      hint: "Action",
      run: onToggleTheme,
    });
    const q = query.trim().toLowerCase();
    const matched = q ? list.filter((c) => c.label.toLowerCase().includes(q)) : list;
    const hitCommands: PaletteCommand[] = hits.map((hit) => ({
      id: `hit-${hit.kind}-${hit.id}`,
      label: `${hit.referenceNumber} — ${hit.summary}`,
      hint: hit.kind.replace("_", " "),
      run: () => onNavigate(HIT_SECTION[hit.kind] ?? "accounting"),
    }));
    return [...matched, ...hitCommands];
  }, [query, hits, onNavigate, onToggleTheme]);

  React.useEffect(() => {
    setSelected((prev) => Math.min(prev, Math.max(commands.length - 1, 0)));
  }, [commands.length]);

  if (!open) return null;

  const execute = (command: PaletteCommand | undefined) => {
    if (!command) return;
    onClose();
    command.run();
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setSelected((prev) => (commands.length ? (prev + 1) % commands.length : 0));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected((prev) => (commands.length ? (prev - 1 + commands.length) % commands.length : 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      execute(commands[selected]);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 p-4 pt-[15vh]"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        className="w-full max-w-xl overflow-hidden rounded-md border border-border bg-card text-card-foreground shadow-lg"
        onKeyDown={onKeyDown}
      >
        <div className="flex items-center gap-2.5 border-b border-border px-4">
          <Search className="size-4 text-muted-foreground" aria-hidden="true" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search commands and transactions"
            placeholder="Type a command or search transactions..."
            className="h-12 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          />
        </div>
        <ul role="listbox" className="max-h-80 overflow-y-auto py-1">
          {commands.length === 0 ? (
            <li className="px-4 py-3 text-sm text-muted-foreground">No matches.</li>
          ) : (
            commands.map((command, index) => (
              <li
                key={command.id}
                role="option"
                aria-selected={index === selected}
                onMouseEnter={() => setSelected(index)}
                onClick={() => execute(command)}
                className={cn(
                  "flex cursor-pointer items-center justify-between gap-3 px-4 py-2 text-[13px]",
                  index === selected && "bg-muted",
                )}
              >
                <span className="truncate">{command.label}</span>
                <span className="shrink-0 text-[11px] uppercase text-muted-foreground">
                  {command.hint}
                </span>
              </li>
            ))
          )}
        </ul>
      </div>
    </div>
  );
}
