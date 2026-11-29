import { useState } from "react";
import { BookOpen } from "lucide-react";
import { AuditHistoryView } from "@/components/features/audit-history-view";
import { ChartOfAccountsView } from "@/components/features/chart-of-accounts-view";
import { GeneralLedgerView } from "@/components/features/general-ledger-view";
import { JournalEntriesView } from "@/components/features/journal-entries-view";
import { EmptyState } from "@/components/patterns/empty-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Button } from "@/components/ui/button";

interface AccountingWorkspaceViewProps {
  hasCompany: boolean;
  currency: string;
  searchQuery: string;
  onDataChanged: () => void;
}

type AccountingSubTab = "journal" | "ledger" | "accounts" | "audit";

export function AccountingWorkspaceView({
  hasCompany,
  currency,
  searchQuery,
  onDataChanged,
}: AccountingWorkspaceViewProps) {
  const [subTab, setSubTab] = useState<AccountingSubTab>("journal");

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Accounting & Ledger"
          description="Journal entries, general ledger, and chart of accounts"
        />
        <EmptyState
          icon={BookOpen}
          title="Company workspace required"
          description="Create your company workspace in Overview first to unlock the Chart of Accounts and double-entry ledger."
        />
      </div>
    );
  }

  return (
    <div>
      <PageHeader
        title="Accounting & Double-Entry Ledger"
        description="Manage journal entries, inspect general ledger running balances, and view audit history"
        actions={
          <div className="inline-flex flex-wrap rounded-md border border-border bg-card p-0.5">
            {(
              [
                { id: "journal", label: "Journal Entries" },
                { id: "ledger", label: "General Ledger" },
                { id: "accounts", label: "Chart of Accounts" },
                { id: "audit", label: "Audit History" },
              ] as const
            ).map((tab) => (
              <Button
                key={tab.id}
                size="sm"
                variant={subTab === tab.id ? "default" : "ghost"}
                onClick={() => setSubTab(tab.id)}
              >
                {tab.label}
              </Button>
            ))}
          </div>
        }
      />

      {subTab === "journal" && (
        <JournalEntriesView
          currency={currency}
          searchQuery={searchQuery}
          onLedgerChanged={onDataChanged}
        />
      )}
      {subTab === "ledger" && <GeneralLedgerView currency={currency} />}
      {subTab === "accounts" && (
        <ChartOfAccountsView
          hasCompany={hasCompany}
          searchQuery={searchQuery}
          onAccountsChanged={onDataChanged}
          embedded
        />
      )}
      {subTab === "audit" && <AuditHistoryView />}
    </div>
  );
}
