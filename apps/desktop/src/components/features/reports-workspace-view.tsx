import { useCallback, useEffect, useState } from "react";
import { BarChart3, Download } from "lucide-react";
import {
  api,
  type BalanceSheetReport,
  type CustomerReceivableAging,
  type ProfitAndLossReport,
  type TrialBalanceReport,
  type VendorPayableAging,
} from "@/lib/api";
import { GeneralLedgerView } from "@/components/features/general-ledger-view";
import { EmptyState } from "@/components/patterns/empty-state";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

interface ReportsWorkspaceViewProps {
  hasCompany: boolean;
  currency: string;
}

type ReportTab = "trial_balance" | "pnl" | "balance_sheet" | "general_ledger" | "aging";

function yearStartIso(): string {
  return `${new Date().getFullYear()}-01-01`;
}

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

function downloadCsvFile(filename: string, content: string) {
  const blob = new Blob([content], { type: "text/csv;charset=utf-8;" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
}

export function ReportsWorkspaceView({ hasCompany, currency }: ReportsWorkspaceViewProps) {
  const [tab, setTab] = useState<ReportTab>("trial_balance");
  const [asOfDate, setAsOfDate] = useState(todayIso());
  const [startDate, setStartDate] = useState(yearStartIso());
  const [endDate, setEndDate] = useState(todayIso());

  const [trialBalance, setTrialBalance] = useState<TrialBalanceReport | null>(null);
  const [pnl, setPnl] = useState<ProfitAndLossReport | null>(null);
  const [balanceSheet, setBalanceSheet] = useState<BalanceSheetReport | null>(null);
  const [arAging, setArAging] = useState<CustomerReceivableAging[]>([]);
  const [apAging, setApAging] = useState<VendorPayableAging[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  const loadReports = useCallback(async () => {
    if (!hasCompany) return;
    setLoading(true);
    setError(null);
    try {
      if (tab === "trial_balance") {
        setTrialBalance(await api.getTrialBalance(asOfDate));
      } else if (tab === "pnl") {
        setPnl(await api.getProfitAndLoss(startDate, endDate));
      } else if (tab === "balance_sheet") {
        setBalanceSheet(await api.getBalanceSheet(asOfDate));
      } else if (tab === "aging") {
        const [ar, ap] = await Promise.all([
          api.getReceivablesAging(asOfDate),
          api.getPayablesAging(asOfDate),
        ]);
        setArAging(ar);
        setApAging(ap);
      }
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to generate financial report.");
    } finally {
      setLoading(false);
    }
  }, [hasCompany, tab, asOfDate, startDate, endDate]);

  useEffect(() => {
    loadReports();
  }, [loadReports]);

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Financial Reports"
          description="Trial balance, profit & loss, balance sheet, general ledger, and aging"
        />
        <EmptyState
          icon={BarChart3}
          title="Company workspace required"
          description="Initialize your company workspace in Overview first to generate financial statements."
        />
      </div>
    );
  }

  const handleExportCsv = async (reportType: "trial_balance" | "profit_and_loss" | "balance_sheet") => {
    setError(null);
    setExportNotice(null);
    try {
      const csv = await api.exportReportCsv(
        reportType,
        reportType === "profit_and_loss" ? startDate : undefined,
        reportType === "profit_and_loss" ? endDate : undefined,
        reportType !== "profit_and_loss" ? asOfDate : undefined,
      );
      const filename = `veltrix-${reportType}-${reportType === "profit_and_loss" ? `${startDate}-to-${endDate}` : asOfDate}.csv`;
      downloadCsvFile(filename, csv);
      setExportNotice(`Exported ${filename}`);
    } catch (err) {
      setError(typeof err === "string" ? err : "CSV export failed.");
    }
  };

  return (
    <div className="space-y-6">
      <PageHeader
        title="Financial Reports"
        description="Generated strictly from posted ledger entries with explicit reporting dates"
        actions={
          <div className="inline-flex flex-wrap rounded-md border border-border bg-card p-0.5">
            {(
              [
                { id: "trial_balance", label: "Trial Balance" },
                { id: "pnl", label: "Profit & Loss" },
                { id: "balance_sheet", label: "Balance Sheet" },
                { id: "general_ledger", label: "General Ledger" },
                { id: "aging", label: "AR & AP Aging" },
              ] as const
            ).map((item) => (
              <Button
                key={item.id}
                size="sm"
                variant={tab === item.id ? "default" : "ghost"}
                onClick={() => {
                  setExportNotice(null);
                  setTab(item.id);
                }}
              >
                {item.label}
              </Button>
            ))}
          </div>
        }
      />

      {error && <Alert variant="destructive">{error}</Alert>}
      {exportNotice && <Alert variant="success">{exportNotice}</Alert>}

      {tab !== "general_ledger" && (
        <div className="flex flex-wrap items-end justify-between gap-4">
          {tab === "pnl" ? (
            <div className="grid grid-cols-2 gap-4">
              <FormField id="rpt-start" label="From Date">
                <Input
                  id="rpt-start"
                  type="date"
                  value={startDate}
                  onChange={(e) => setStartDate(e.target.value)}
                />
              </FormField>
              <FormField id="rpt-end" label="To Date">
                <Input
                  id="rpt-end"
                  type="date"
                  value={endDate}
                  onChange={(e) => setEndDate(e.target.value)}
                />
              </FormField>
            </div>
          ) : (
            <div className="w-48">
              <FormField id="rpt-asof" label="As of Date">
                <Input
                  id="rpt-asof"
                  type="date"
                  value={asOfDate}
                  onChange={(e) => setAsOfDate(e.target.value)}
                />
              </FormField>
            </div>
          )}

          {(tab === "trial_balance" || tab === "pnl" || tab === "balance_sheet") && (
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                handleExportCsv(tab === "pnl" ? "profit_and_loss" : tab)
              }
            >
              <Download className="size-4" />
              <span>Export CSV</span>
            </Button>
          )}
        </div>
      )}

      {loading && tab !== "general_ledger" ? <LoadingSkeleton rows={5} /> : null}

      {tab === "trial_balance" && trialBalance && (
        <div className="space-y-4">
          <div className="flex items-center justify-between">
            <span className="text-xs text-muted-foreground">
              As of {trialBalance.asOfDate}
            </span>
            <Badge variant={trialBalance.isBalanced ? "success" : "destructive"}>
              {trialBalance.isBalanced ? "Debits = Credits (Balanced)" : "Out of Balance"}
            </Badge>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Account</TableHead>
                <TableHead>Type</TableHead>
                <TableHead numeric>Debit ({currency})</TableHead>
                <TableHead numeric>Credit ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {trialBalance.rows.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={5} className="py-8 text-center text-muted-foreground">
                    No posted activity as of {trialBalance.asOfDate}.
                  </TableCell>
                </TableRow>
              ) : (
                trialBalance.rows.map((r) => (
                  <TableRow key={r.accountId}>
                    <TableCell className="font-mono text-xs font-semibold">{r.code}</TableCell>
                    <TableCell>{r.name}</TableCell>
                    <TableCell className="capitalize text-muted-foreground">
                      {r.accountType}
                    </TableCell>
                    <TableCell numeric>{r.debitBalance}</TableCell>
                    <TableCell numeric>{r.creditBalance}</TableCell>
                  </TableRow>
                ))
              )}
              <TableRow className="bg-muted/40 font-semibold">
                <TableCell colSpan={3}>Total</TableCell>
                <TableCell numeric>{trialBalance.totalDebits}</TableCell>
                <TableCell numeric>{trialBalance.totalCredits}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>
      )}

      {tab === "pnl" && pnl && (
        <div className="space-y-4">
          <div className="text-xs text-muted-foreground">
            Statement Period: {pnl.startDate} to {pnl.endDate}
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Category / Account</TableHead>
                <TableHead numeric>Amount ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow className="bg-muted/30 font-semibold">
                <TableCell colSpan={3}>Revenue</TableCell>
              </TableRow>
              {pnl.revenueRows.map((r) => (
                <TableRow key={r.accountId}>
                  <TableCell className="font-mono text-xs">{r.code}</TableCell>
                  <TableCell>{r.name}</TableCell>
                  <TableCell numeric>{r.amount}</TableCell>
                </TableRow>
              ))}
              <TableRow className="font-semibold">
                <TableCell colSpan={2}>Total Revenue</TableCell>
                <TableCell numeric>{pnl.totalRevenue}</TableCell>
              </TableRow>

              <TableRow className="bg-muted/30 font-semibold">
                <TableCell colSpan={3}>Expenses</TableCell>
              </TableRow>
              {pnl.expenseRows.map((e) => (
                <TableRow key={e.accountId}>
                  <TableCell className="font-mono text-xs">{e.code}</TableCell>
                  <TableCell>{e.name}</TableCell>
                  <TableCell numeric>{e.amount}</TableCell>
                </TableRow>
              ))}
              <TableRow className="font-semibold">
                <TableCell colSpan={2}>Total Expenses</TableCell>
                <TableCell numeric>{pnl.totalExpenses}</TableCell>
              </TableRow>

              <TableRow className="bg-muted/50 text-sm font-bold">
                <TableCell colSpan={2}>Net Income</TableCell>
                <TableCell numeric>{pnl.netIncome}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>
      )}

      {tab === "balance_sheet" && balanceSheet && (
        <div className="space-y-4">
          <div className="flex items-center justify-between">
            <span className="text-xs text-muted-foreground">
              As of {balanceSheet.asOfDate}
            </span>
            <Badge variant={balanceSheet.isBalanced ? "success" : "destructive"}>
              {balanceSheet.isBalanced
                ? "Assets = Liabilities + Equity"
                : "Imbalance Detected"}
            </Badge>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Account</TableHead>
                <TableHead numeric>Balance ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow className="bg-muted/30 font-semibold">
                <TableCell colSpan={3}>Assets</TableCell>
              </TableRow>
              {balanceSheet.assetRows.map((a) => (
                <TableRow key={a.accountId}>
                  <TableCell className="font-mono text-xs">{a.code}</TableCell>
                  <TableCell>{a.name}</TableCell>
                  <TableCell numeric>{a.amount}</TableCell>
                </TableRow>
              ))}
              <TableRow className="bg-muted/50 font-bold">
                <TableCell colSpan={2}>Total Assets</TableCell>
                <TableCell numeric>{balanceSheet.totalAssets}</TableCell>
              </TableRow>

              <TableRow className="bg-muted/30 font-semibold">
                <TableCell colSpan={3}>Liabilities</TableCell>
              </TableRow>
              {balanceSheet.liabilityRows.map((l) => (
                <TableRow key={l.accountId}>
                  <TableCell className="font-mono text-xs">{l.code}</TableCell>
                  <TableCell>{l.name}</TableCell>
                  <TableCell numeric>{l.amount}</TableCell>
                </TableRow>
              ))}
              <TableRow className="font-semibold">
                <TableCell colSpan={2}>Total Liabilities</TableCell>
                <TableCell numeric>{balanceSheet.totalLiabilities}</TableCell>
              </TableRow>

              <TableRow className="bg-muted/30 font-semibold">
                <TableCell colSpan={3}>Equity</TableCell>
              </TableRow>
              {balanceSheet.equityRows.map((e) => (
                <TableRow key={e.accountId}>
                  <TableCell className="font-mono text-xs">{e.code}</TableCell>
                  <TableCell>{e.name}</TableCell>
                  <TableCell numeric>{e.amount}</TableCell>
                </TableRow>
              ))}
              <TableRow>
                <TableCell className="font-mono text-xs">—</TableCell>
                <TableCell>Current Period Earnings</TableCell>
                <TableCell numeric>{balanceSheet.currentEarnings}</TableCell>
              </TableRow>
              <TableRow className="font-semibold">
                <TableCell colSpan={2}>Total Equity</TableCell>
                <TableCell numeric>{balanceSheet.totalEquity}</TableCell>
              </TableRow>
              <TableRow className="bg-muted/50 font-bold">
                <TableCell colSpan={2}>Total Liabilities & Equity</TableCell>
                <TableCell numeric>{balanceSheet.totalLiabilitiesAndEquity}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>
      )}

      {tab === "general_ledger" && <GeneralLedgerView currency={currency} />}

      {tab === "aging" && (
        <div className="space-y-6">
          <div>
            <h3 className="mb-2 text-sm font-semibold">
              Accounts Receivable Aging (as of {asOfDate})
            </h3>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Customer</TableHead>
                  <TableHead numeric>Current</TableHead>
                  <TableHead numeric>1–30</TableHead>
                  <TableHead numeric>31–60</TableHead>
                  <TableHead numeric>61–90</TableHead>
                  <TableHead numeric>90+</TableHead>
                  <TableHead numeric>Total ({currency})</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {arAging.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={7} className="py-6 text-center text-muted-foreground">
                      No open receivables as of {asOfDate}.
                    </TableCell>
                  </TableRow>
                ) : (
                  arAging.map((r) => (
                    <TableRow key={r.customerId}>
                      <TableCell>{r.customerName}</TableCell>
                      <TableCell numeric>{r.current}</TableCell>
                      <TableCell numeric>{r.days1To30}</TableCell>
                      <TableCell numeric>{r.days31To60}</TableCell>
                      <TableCell numeric>{r.days61To90}</TableCell>
                      <TableCell numeric>{r.daysOver90}</TableCell>
                      <TableCell numeric className="font-semibold">
                        {r.totalOutstanding}
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>

          <div>
            <h3 className="mb-2 text-sm font-semibold">
              Accounts Payable Aging (as of {asOfDate})
            </h3>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Vendor</TableHead>
                  <TableHead numeric>Current</TableHead>
                  <TableHead numeric>1–30</TableHead>
                  <TableHead numeric>31–60</TableHead>
                  <TableHead numeric>61–90</TableHead>
                  <TableHead numeric>90+</TableHead>
                  <TableHead numeric>Total ({currency})</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {apAging.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={7} className="py-6 text-center text-muted-foreground">
                      No open payables as of {asOfDate}.
                    </TableCell>
                  </TableRow>
                ) : (
                  apAging.map((r) => (
                    <TableRow key={r.vendorId}>
                      <TableCell>{r.vendorName}</TableCell>
                      <TableCell numeric>{r.current}</TableCell>
                      <TableCell numeric>{r.days1To30}</TableCell>
                      <TableCell numeric>{r.days31To60}</TableCell>
                      <TableCell numeric>{r.days61To90}</TableCell>
                      <TableCell numeric>{r.daysOver90}</TableCell>
                      <TableCell numeric className="font-semibold">
                        {r.totalOutstanding}
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        </div>
      )}
    </div>
  );
}
