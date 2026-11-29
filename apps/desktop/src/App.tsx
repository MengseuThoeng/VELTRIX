import { useCallback, useEffect, useState } from "react";
import { Activity } from "lucide-react";
import {
  api,
  type DashboardSummary,
  type SystemStatus,
  type TransactionSearchHit,
  type WorkspaceOverview,
} from "@/lib/api";
import { AccountingWorkspaceView } from "@/components/features/accounting-workspace-view";
import { BankingView } from "@/components/features/banking-view";
import { CompanySetup } from "@/components/features/company-setup";
import { PurchasesWorkspaceView } from "@/components/features/purchases-workspace-view";
import { ReportsWorkspaceView } from "@/components/features/reports-workspace-view";
import { SalesWorkspaceView } from "@/components/features/sales-workspace-view";
import { SettingsPeriodsView } from "@/components/features/settings-periods-view";
import { AppShell } from "@/components/layout/app-shell";
import type { NavSection } from "@/components/layout/navigation";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

type ThemeMode = "light" | "dark";

export default function App() {
  const [activeTab, setActiveTab] = useState<NavSection>("overview");
  const [theme, setTheme] = useState<ThemeMode>(() => {
    if (typeof window !== "undefined" && window.localStorage) {
      const saved = window.localStorage.getItem("veltrix-theme");
      if (saved === "dark" || saved === "light") return saved;
    }
    return "light";
  });
  const [searchQuery, setSearchQuery] = useState("");
  const [loadingWorkspace, setLoadingWorkspace] = useState(true);
  const [systemStatus, setSystemStatus] = useState<SystemStatus | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceOverview | null>(null);
  const [dashboard, setDashboard] = useState<DashboardSummary | null>(null);
  const [searchResults, setSearchResults] = useState<TransactionSearchHit[]>([]);
  const [ipcError, setIpcError] = useState<string | null>(null);

  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [greetingName, setGreetingName] = useState("");
  const [greetingError, setGreetingError] = useState<string | undefined>();
  const [greetingResult, setGreetingResult] = useState<string | null>(null);

  const darkMode = theme === "dark";

  useEffect(() => {
    document.documentElement.classList.toggle("dark", darkMode);
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.setItem("veltrix-theme", theme);
    }
  }, [darkMode, theme]);

  const loadWorkspaceAndEngine = useCallback(async () => {
    setLoadingWorkspace(true);
    setIpcError(null);
    try {
      const [status, overview] = await Promise.all([
        api.getSystemStatus(),
        api.getWorkspaceOverview(),
      ]);
      setSystemStatus(status);
      setWorkspace(overview);
      if (overview) {
        const dash = await api.getDashboardSummary().catch(() => null);
        setDashboard(dash);
      } else {
        setDashboard(null);
      }
    } catch {
      setSystemStatus(null);
      setIpcError(
        "Native Tauri IPC is unavailable in standalone browser mode. Launch via `pnpm tauri dev` to connect to the local SQLite database.",
      );
    } finally {
      setLoadingWorkspace(false);
    }
  }, []);

  useEffect(() => {
    loadWorkspaceAndEngine();
  }, [loadWorkspaceAndEngine]);

  useEffect(() => {
    const q = searchQuery.trim();
    if (!workspace || q.length < 2) {
      setSearchResults([]);
      return;
    }
    let active = true;
    api
      .searchTransactions(q)
      .then((hits) => {
        if (active) setSearchResults(hits ?? []);
      })
      .catch(() => {
        if (active) setSearchResults([]);
      });
    return () => {
      active = false;
    };
  }, [searchQuery, workspace]);

  const handleToggleTheme = () => {
    setTheme((prev) => (prev === "dark" ? "light" : "dark"));
  };

  const handleTestGreeting = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = greetingName.trim();
    if (!trimmed) {
      setGreetingError("Enter a name to test the Rust IPC command.");
      setGreetingResult(null);
      return;
    }
    setGreetingError(undefined);
    try {
      const response = await api.greet(trimmed);
      setGreetingResult(response);
    } catch {
      setGreetingError("Tauri IPC is unavailable outside the desktop window.");
    }
  };

  const companyName = workspace ? workspace.company.name : "No workspace selected";
  const workspaceStatus = workspace
    ? `${workspace.company.baseCurrency} • ${workspace.openPeriodsCount} Open Periods`
    : "Setup Required";

  return (
    <AppShell
      activeTab={activeTab}
      onSelectTab={setActiveTab}
      companyName={companyName}
      workspaceStatus={workspaceStatus}
      searchQuery={searchQuery}
      onSearchChange={setSearchQuery}
      darkMode={darkMode}
      onToggleTheme={handleToggleTheme}
      primaryAction={
        <Button size="sm" variant="outline" onClick={() => setDiagnosticsOpen(true)}>
          <Activity className="size-4" />
          <span>System Status</span>
        </Button>
      }
    >
      {workspace && workspace.company.name.includes("[Demo Data]") && (
        <Alert variant="info" title="Sample Demo Workspace Active" className="mb-4">
          You are viewing clearly identified fictional <strong>Demo Data</strong> backed by real
          double-entry SQLite records. Create a clean workspace anytime by restoring a clean
          database or resetting local app data.
        </Alert>
      )}

      {workspace && searchQuery.trim().length >= 2 && searchResults.length > 0 && (
        <div className="mb-6 rounded-md border border-border bg-card p-4">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              Transaction Search Matches ({searchResults.length})
            </h2>
            <Button size="sm" variant="ghost" onClick={() => setSearchQuery("")}>
              Clear Search
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Ref #</TableHead>
                <TableHead>Type</TableHead>
                <TableHead>Date</TableHead>
                <TableHead>Status</TableHead>
                <TableHead>Summary</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {searchResults.map((hit) => (
                <TableRow key={`${hit.kind}-${hit.id}`}>
                  <TableCell className="font-mono text-xs font-semibold">
                    {hit.referenceNumber}
                  </TableCell>
                  <TableCell className="capitalize text-muted-foreground">
                    {hit.kind.replace("_", " ")}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{hit.date}</TableCell>
                  <TableCell>
                    <Badge variant="neutral">{hit.status.toUpperCase()}</Badge>
                  </TableCell>
                  <TableCell>{hit.summary}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}

      {activeTab === "overview" && (
        <div>
          <PageHeader
            title="Financial Overview"
            description={
              workspace
                ? `${workspace.company.name} • Base Currency: ${workspace.company.baseCurrency} • Accrual Basis${
                    dashboard ? ` • As of ${dashboard.asOfDate}` : ""
                  }`
                : "Initialize your company workspace to create your Chart of Accounts and fiscal periods"
            }
          />

          <div className="mb-6">
            {loadingWorkspace ? (
              <LoadingSkeleton rows={3} />
            ) : ipcError ? (
              <Alert variant="warning" title="Browser Preview Mode">
                {ipcError}
              </Alert>
            ) : !workspace ? (
              <CompanySetup
                onComplete={(overview) => {
                  setWorkspace(overview);
                  loadWorkspaceAndEngine();
                }}
              />
            ) : (
              <div className="space-y-6">
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  <Card>
                    <CardHeader className="pb-2">
                      <CardTitle>Cash & Bank Balances</CardTitle>
                    </CardHeader>
                    <CardContent>
                      <div className="tabular-nums text-2xl font-bold">
                        {workspace.company.currencySymbol}
                        {workspace.cashAndBankBalance}
                      </div>
                      <div className="mt-1.5 text-xs text-muted-foreground">
                        {dashboard ? `As of ${dashboard.asOfDate}` : "Cash & Operating Bank"}
                      </div>
                    </CardContent>
                  </Card>

                  <Card>
                    <CardHeader className="pb-2">
                      <CardTitle>Accounts Receivable</CardTitle>
                    </CardHeader>
                    <CardContent>
                      <div className="tabular-nums text-2xl font-bold">
                        {workspace.company.currencySymbol}
                        {workspace.accountsReceivableTotal}
                      </div>
                      <div className="mt-1.5 text-xs text-muted-foreground">
                        {workspace.unpaidInvoicesCount} unpaid posted invoices
                      </div>
                    </CardContent>
                  </Card>

                  <Card>
                    <CardHeader className="pb-2">
                      <CardTitle>Accounts Payable</CardTitle>
                    </CardHeader>
                    <CardContent>
                      <div className="tabular-nums text-2xl font-bold">
                        {workspace.company.currencySymbol}
                        {workspace.accountsPayableTotal}
                      </div>
                      <div className="mt-1.5 text-xs text-muted-foreground">
                        {workspace.unpaidBillsCount} unpaid posted bills
                      </div>
                    </CardContent>
                  </Card>

                  <Card>
                    <CardHeader className="pb-2">
                      <CardTitle>Net Income (YTD)</CardTitle>
                    </CardHeader>
                    <CardContent>
                      <div className="tabular-nums text-2xl font-bold">
                        {workspace.company.currencySymbol}
                        {dashboard ? dashboard.periodNetIncome : "0.00"}
                      </div>
                      <div className="mt-1.5 text-xs text-muted-foreground">
                        {dashboard
                          ? `${dashboard.periodStart} to ${dashboard.periodEnd}`
                          : `${workspace.postedEntriesCount} posted entries`}
                      </div>
                    </CardContent>
                  </Card>
                </div>

                {dashboard && (
                  <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                    <div>
                      <h2 className="mb-2.5 text-sm font-semibold">Recent Posted Transactions</h2>
                      <Table>
                        <TableHeader>
                          <TableRow>
                            <TableHead>Entry #</TableHead>
                            <TableHead>Date</TableHead>
                            <TableHead>Memo</TableHead>
                            <TableHead numeric>Amount ({workspace.company.baseCurrency})</TableHead>
                          </TableRow>
                        </TableHeader>
                        <TableBody>
                          {dashboard.recentTransactions.length === 0 ? (
                            <TableRow>
                              <TableCell colSpan={4} className="py-6 text-center text-muted-foreground">
                                No posted transactions yet.
                              </TableCell>
                            </TableRow>
                          ) : (
                            dashboard.recentTransactions.map((tx) => (
                              <TableRow key={tx.id}>
                                <TableCell className="font-mono text-xs font-semibold">
                                  {tx.entryNumber}
                                </TableCell>
                                <TableCell className="font-mono text-xs">{tx.entryDate}</TableCell>
                                <TableCell>{tx.memo}</TableCell>
                                <TableCell numeric>{tx.totalDebit}</TableCell>
                              </TableRow>
                            ))
                          )}
                        </TableBody>
                      </Table>
                    </div>

                    <div>
                      <h2 className="mb-2.5 text-sm font-semibold">Outstanding Invoices</h2>
                      <Table>
                        <TableHeader>
                          <TableRow>
                            <TableHead>Invoice #</TableHead>
                            <TableHead>Customer</TableHead>
                            <TableHead>Due Date</TableHead>
                            <TableHead numeric>Balance ({workspace.company.baseCurrency})</TableHead>
                          </TableRow>
                        </TableHeader>
                        <TableBody>
                          {dashboard.outstandingInvoices.length === 0 ? (
                            <TableRow>
                              <TableCell colSpan={4} className="py-6 text-center text-muted-foreground">
                                No unpaid posted invoices.
                              </TableCell>
                            </TableRow>
                          ) : (
                            dashboard.outstandingInvoices.map((item) => (
                              <TableRow key={item.invoice.id}>
                                <TableCell className="font-mono text-xs font-semibold">
                                  {item.invoice.invoiceNumber}
                                </TableCell>
                                <TableCell>{item.customerName}</TableCell>
                                <TableCell className="font-mono text-xs">
                                  {item.invoice.dueDate}
                                </TableCell>
                                <TableCell numeric className="font-semibold">
                                  {item.invoice.outstanding}
                                </TableCell>
                              </TableRow>
                            ))
                          )}
                        </TableBody>
                      </Table>
                    </div>
                  </div>
                )}

                {systemStatus && (
                  <Alert variant="success" title="SQLite Database & Domain Engine Active">
                    <div className="flex flex-wrap items-center gap-3">
                      <span>
                        {systemStatus.appName} v{systemStatus.version}
                      </span>
                      <Badge variant="success">SQLite Connected</Badge>
                      <Badge variant="default">Foreign Keys Enforced</Badge>
                      <Badge variant="default">Double-Entry Enforced</Badge>
                    </div>
                  </Alert>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {activeTab === "sales" && (
        <SalesWorkspaceView
          hasCompany={Boolean(workspace)}
          currency={workspace?.company.baseCurrency ?? "USD"}
          searchQuery={searchQuery}
          onDataChanged={loadWorkspaceAndEngine}
        />
      )}

      {activeTab === "purchases" && (
        <PurchasesWorkspaceView
          hasCompany={Boolean(workspace)}
          currency={workspace?.company.baseCurrency ?? "USD"}
          searchQuery={searchQuery}
          onDataChanged={loadWorkspaceAndEngine}
        />
      )}

      {activeTab === "banking" && (
        <BankingView
          hasCompany={Boolean(workspace)}
          currency={workspace?.company.baseCurrency ?? "USD"}
          currencySymbol={workspace?.company.currencySymbol ?? "$"}
        />
      )}

      {activeTab === "accounting" && (
        <AccountingWorkspaceView
          hasCompany={Boolean(workspace)}
          currency={workspace?.company.baseCurrency ?? "USD"}
          searchQuery={searchQuery}
          onDataChanged={loadWorkspaceAndEngine}
        />
      )}

      {activeTab === "reports" && (
        <ReportsWorkspaceView
          hasCompany={Boolean(workspace)}
          currency={workspace?.company.baseCurrency ?? "USD"}
        />
      )}

      {activeTab === "settings" && (
        <SettingsPeriodsView
          theme={theme}
          onChangeTheme={setTheme}
          company={workspace?.company ?? null}
          onRefreshEngine={loadWorkspaceAndEngine}
          onPeriodsChanged={loadWorkspaceAndEngine}
        />
      )}

      <Dialog
        open={diagnosticsOpen}
        onClose={() => setDiagnosticsOpen(false)}
        title="System & IPC Diagnostics"
        description="Verify live communication between React, Rust domain engine, and SQLite."
      >
        <div className="space-y-4">
          {systemStatus ? (
            <div className="rounded-md border border-border bg-muted/40 p-3 font-mono text-xs">
              <div>App: {systemStatus.appName}</div>
              <div>Version: {systemStatus.version}</div>
              <div>Domain Engine: {systemStatus.domainEngineReady ? "READY" : "OFFLINE"}</div>
              <div>SQLite Layer: {systemStatus.databaseReady ? "READY" : "OFFLINE"}</div>
              <div>
                Double-Entry Rule: {systemStatus.doubleEntryEnforced ? "ENFORCED" : "DISABLED"}
              </div>
            </div>
          ) : (
            <Alert variant="warning">
              {ipcError ?? "Running outside Tauri desktop runtime."}
            </Alert>
          )}

          <form onSubmit={handleTestGreeting} className="space-y-3 border-t border-border pt-4">
            <FormField
              id="ipc-test-name"
              label="Test Rust Command (`greet`)"
              required
              error={greetingError}
            >
              <Input
                id="ipc-test-name"
                value={greetingName}
                hasError={Boolean(greetingError)}
                onChange={(e) => {
                  setGreetingName(e.target.value);
                  if (greetingError) setGreetingError(undefined);
                }}
                placeholder="Enter your name..."
              />
            </FormField>

            {greetingResult && <Alert variant="success">{greetingResult}</Alert>}

            <div className="flex justify-end gap-2 pt-1">
              <Button type="button" variant="outline" size="sm" onClick={() => setDiagnosticsOpen(false)}>
                Close
              </Button>
              <Button type="submit" size="sm">
                Send to Rust
              </Button>
            </div>
          </form>
        </div>
      </Dialog>
    </AppShell>
  );
}
