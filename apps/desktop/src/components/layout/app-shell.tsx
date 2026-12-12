import * as React from "react";
import { Sidebar } from "@/components/layout/sidebar";
import { TopBar } from "@/components/layout/top-bar";
import type { NavSection } from "@/components/layout/navigation";

interface AppShellProps {
  activeTab: NavSection;
  onSelectTab: (tab: NavSection) => void;
  companyName: string;
  workspaceStatus: string;
  updateVersion?: string | null;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  darkMode: boolean;
  onToggleTheme: () => void;
  primaryAction?: React.ReactNode;
  onOpenPalette?: () => void;
  children: React.ReactNode;
}

export function AppShell({
  activeTab,
  onSelectTab,
  companyName,
  workspaceStatus,
  updateVersion,
  searchQuery,
  onSearchChange,
  darkMode,
  onToggleTheme,
  primaryAction,
  onOpenPalette,
  children,
}: AppShellProps) {
  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={onSelectTab}
        companyName={companyName}
        workspaceStatus={workspaceStatus}
        updateVersion={updateVersion}
      />
      <div className="flex flex-1 flex-col overflow-hidden">
        <TopBar
          searchQuery={searchQuery}
          onSearchChange={onSearchChange}
          darkMode={darkMode}
          onToggleTheme={onToggleTheme}
          primaryAction={primaryAction}
          onOpenPalette={onOpenPalette}
        />
        <main className="flex-1 overflow-y-auto px-8 py-7">{children}</main>
      </div>
    </div>
  );
}
