import * as React from "react";
import { Command, Moon, Search, Sun } from "lucide-react";
import { Button } from "@/components/ui/button";

interface TopBarProps {
  searchQuery: string;
  onSearchChange: (value: string) => void;
  darkMode: boolean;
  onToggleTheme: () => void;
  primaryAction?: React.ReactNode;
  onOpenPalette?: () => void;
}

export function TopBar({
  searchQuery,
  onSearchChange,
  darkMode,
  onToggleTheme,
  primaryAction,
  onOpenPalette,
}: TopBarProps) {
  return (
    <header className="flex h-14 shrink-0 items-center justify-between border-b border-border bg-card px-6">
      <div className="flex w-80 items-center gap-2.5">
        <Search className="size-4 text-muted-foreground" aria-hidden="true" />
        <input
          type="search"
          aria-label="Global workspace search"
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder="Search invoices, accounts, vendors..."
          className="w-full bg-transparent text-[13px] text-foreground outline-none placeholder:text-muted-foreground"
        />
      </div>

      <div className="flex items-center gap-3">
        {onOpenPalette && (
          <Button type="button" variant="outline" size="sm" onClick={onOpenPalette}>
            <Command className="size-3.5" />
            <span>Ctrl+K</span>
          </Button>
        )}
        <Button
          type="button"
          variant="outline"
          size="icon"
          aria-label={darkMode ? "Switch to light theme" : "Switch to dark theme"}
          onClick={onToggleTheme}
        >
          {darkMode ? <Sun className="size-4" /> : <Moon className="size-4" />}
        </Button>
        {primaryAction}
      </div>
    </header>
  );
}
