import { useCallback, useEffect, useState } from "react";
import { Landmark } from "lucide-react";
import { api, type CashBankActivityReport } from "@/lib/api";
import { ReconciliationPanel } from "@/components/features/reconciliation-panel";
import { EmptyState } from "@/components/patterns/empty-state";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

interface BankingViewProps {
  hasCompany: boolean;
  currency: string;
  currencySymbol: string;
}

function yearStartIso(): string {
  return `${new Date().getFullYear()}-01-01`;
}

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

export function BankingView({ hasCompany, currency, currencySymbol }: BankingViewProps) {
  const [startDate, setStartDate] = useState(yearStartIso());
  const [endDate, setEndDate] = useState(todayIso());
  const [report, setReport] = useState<CashBankActivityReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadBanking = useCallback(async () => {
    if (!hasCompany) return;
    setLoading(true);
    setError(null);
    try {
      const res = await api.getCashBankActivity(startDate, endDate);
      setReport(res);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load cash & banking activity.");
    } finally {
      setLoading(false);
    }
  }, [hasCompany, startDate, endDate]);

  useEffect(() => {
    loadBanking();
  }, [loadBanking]);

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Cash & Banking"
          description="Cash registers, bank accounts, and posted cash activity"
        />
        <EmptyState
          icon={Landmark}
          title="Company workspace required"
          description="Create your company workspace in Overview first to inspect Cash & Banking accounts."
        />
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Cash & Banking"
        description="Cash and bank balances reconciled strictly from posted ledger entries"
      />

      <div className="grid max-w-md grid-cols-2 gap-4">
        <FormField id="bank-start" label="From Date">
          <Input
            id="bank-start"
            type="date"
            value={startDate}
            onChange={(e) => setStartDate(e.target.value)}
          />
        </FormField>
        <FormField id="bank-end" label="To Date">
          <Input
            id="bank-end"
            type="date"
            value={endDate}
            onChange={(e) => setEndDate(e.target.value)}
          />
        </FormField>
      </div>

      {error && <Alert variant="destructive">{error}</Alert>}

      {loading && !report ? (
        <LoadingSkeleton rows={4} />
      ) : report ? (
        <>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <Card>
              <CardHeader className="pb-2">
                <CardTitle>Total Cash & Bank (as of {report.endDate})</CardTitle>
              </CardHeader>
              <CardContent>
                <div className="tabular-nums text-2xl font-bold">
                  {currencySymbol}
                  {report.totalCashClosing}
                </div>
              </CardContent>
            </Card>
            {report.accounts.map((a) => (
              <Card key={a.accountId}>
                <CardHeader className="pb-2">
                  <CardTitle>
                    {a.code} — {a.name}
                  </CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="tabular-nums text-2xl font-bold">
                    {currencySymbol}
                    {a.closingBalance}
                  </div>
                  <div className="mt-1 text-xs text-muted-foreground tabular-nums">
                    Inflows: {a.totalInflows} · Outflows: {a.totalOutflows}
                  </div>
                </CardContent>
              </Card>
            ))}
          </div>

          <div>
            <h2 className="mb-3 text-sm font-semibold">
              Cash & Bank Activity ({report.startDate} to {report.endDate})
            </h2>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Date</TableHead>
                  <TableHead>Entry #</TableHead>
                  <TableHead>Account</TableHead>
                  <TableHead>Memo</TableHead>
                  <TableHead numeric>Inflow ({currency})</TableHead>
                  <TableHead numeric>Outflow ({currency})</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {report.transactions.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={6} className="py-8 text-center text-muted-foreground">
                      No posted cash or bank movements in this date range.
                    </TableCell>
                  </TableRow>
                ) : (
                  report.transactions.map((t, idx) => (
                    <TableRow key={`${t.entryId}-${idx}`}>
                      <TableCell className="font-mono text-xs">{t.entryDate}</TableCell>
                      <TableCell className="font-mono text-xs font-semibold">
                        {t.entryNumber}
                      </TableCell>
                      <TableCell>
                        {t.accountCode} — {t.accountName}
                      </TableCell>
                      <TableCell>{t.memo}</TableCell>
                      <TableCell numeric>{t.inflow}</TableCell>
                      <TableCell numeric>{t.outflow}</TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        </>
      ) : null}

      <ReconciliationPanel currencySymbol={currencySymbol} />
    </div>
  );
}
