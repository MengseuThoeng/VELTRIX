import { NAV_ITEMS, type NavSection } from "@/components/layout/navigation";

interface SidebarProps {
  activeTab: NavSection;
  onSelectTab: (tab: NavSection) => void;
  companyName: string;
  workspaceStatus: string;
  updateVersion?: string | null;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  companyName,
  workspaceStatus,
  updateVersion,
}: SidebarProps) {
  return (
    <aside
      aria-label="Primary navigation"
      className="flex w-60 shrink-0 flex-col bg-sidebar text-sidebar-foreground"
    >
      <div className="flex h-14 items-center gap-2.5 border-b border-white/10 px-5">
        <img
          src="/veltrix-icon.png"
          alt="VELTRIX"
          className="size-7 rounded-md object-contain"
        />
        <span className="text-base font-bold tracking-wide text-white">VELTRIX</span>
        <span className="ml-auto rounded bg-primary/20 px-1.5 py-0.5 text-[11px] font-semibold text-blue-400">
          LOCAL
        </span>
      </div>

      <nav className="flex flex-1 flex-col gap-0.5 px-2 py-3">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={isActive ? "page" : undefined}
              onClick={() => onSelectTab(item.id)}
              className={`flex w-full cursor-pointer items-center gap-3 rounded-md px-3 py-2 text-left text-[13.5px] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${
                isActive
                  ? "bg-sidebar-active font-semibold text-sidebar-active-foreground"
                  : "font-medium text-sidebar-foreground hover:bg-white/5 hover:text-white"
              }`}
            >
              <Icon className="size-[18px]" aria-hidden="true" />
              <span>{item.label}</span>
              {item.id === "settings" && updateVersion && (
                <span
                  title={`Update v${updateVersion} available`}
                  className="ml-auto rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-400"
                >
                  UPDATE
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="border-t border-white/10 px-5 py-4 text-xs">
        <div className="font-semibold text-white">{companyName}</div>
        <div className="mt-0.5 text-[11px] text-muted-foreground">{workspaceStatus}</div>
      </div>
    </aside>
  );
}
