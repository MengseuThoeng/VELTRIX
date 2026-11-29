import { useCallback, useEffect, useState } from "react";
import { api, type Account, type AccountBalance, type GeneralLedgerRow } from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { Alert } from "@/components/ui/alert";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

interface GeneralLedgerViewProps {
  currency: string;
}

export function GeneralLedgerView({ currency }: GeneralLedgerViewProps) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [balances, setBalances] = useState<AccountBalance[]>([]);
  const [selectedAccountId, setSelectedAccountId] = useState<string>("");
  const [startDate, setStartDate] = useState<string>("");
  const [endDate, setEndDate] = useState<string>("");
  const [rows, setRows] = useState<GeneralLedgerRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadBase = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [accts, bals] = await Promise.all([
        api.listAccounts(),
        api.getAccountBalances(),
      ]);
      setAccounts(accts);
      setBalances(bals);
      if (accts.length > 0 && !selectedAccountId) {
        setSelectedAccountId(accts[0].id);
      }
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load ledger balances.");
    } finally {
      setLoading(false);
    }
  }, [selectedAccountId]);

  useEffect(() => {
    loadBase();
  }, [loadBase]);

  useEffect(() => {
    if (!selectedAccountId) return;
    let active = true;
    api
      .getGeneralLedger(selectedAccountId, startDate || undefined, endDate || undefined)
      .then((data) => {
        if (active) setRows(data);
      })
      .catch((err) => {
        if (active) setError(typeof err === "string" ? err : "Failed to query general ledger.");
      });
    return () => {
      active = false;
    };
  }, [selectedAccountId, startDate, endDate]);

  if (loading && accounts.length === 0) {
    return <LoadingSkeleton rows={5} />;
  }

  return (
    <div className="space-y-7">
      {error && (
        <Alert variant="destructive" title="Ledger Error">
          {error}
        </Alert>
      )}

      <div className="space-y-4">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
          <div className="sm:col-span-2">
            <FormField id="gl-account" label="Inspect Account Ledger">
              <Select
                id="gl-account"
                value={selectedAccountId}
                onChange={(e) => setSelectedAccountId(e.target.value)}
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </FormField>
          </div>

          <FormField id="gl-start" label="From Date">
            <Input
              id="gl-start"
              type="date"
              value={startDate}
              onChange={(e) => setStartDate(e.target.value)}
            />
          </FormField>

          <FormField id="gl-end" label="To Date">
            <Input
              id="gl-end"
              type="date"
              value={endDate}
              onChange={(e) => setEndDate(e.target.value)}
            />
          </FormField>
        </div>

        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Date</TableHead>
              <TableHead>Entry #</TableHead>
              <TableHead>Memo</TableHead>
              <TableHead numeric>Debit ({currency})</TableHead>
              <TableHead numeric>Credit ({currency})</TableHead>
              <TableHead numeric>Balance ({currency})</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.length === 0 ? (
              <TableRow>
                <TableCell colSpan={6} className="py-8 text-center text-muted-foreground">
                  No posted activity for this account in the selected date range.
                </TableCell>
              </TableRow>
            ) : (
              rows.map((r, idx) => (
                <TableRow key={`${r.entryId}-${idx}`}>
                  <TableCell className="font-mono text-xs">{r.entryDate}</TableCell>
                  <TableCell className="font-mono text-xs font-semibold">{r.entryNumber}</TableCell>
                  <TableCell>
                    <div>{r.memo}</div>
                    {r.lineDescription && (
                      <div className="text-xs text-muted-foreground">{r.lineDescription}</div>
                    )}
                  </TableCell>
                  <TableCell numeric>{r.debit}</TableCell>
                  <TableCell numeric>{r.credit}</TableCell>
                  <TableCell numeric className="font-semibold">
                    {r.runningBalance}
                  </TableCell>
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      </div>

      <div>
        <h3 className="mb-3 text-sm font-semibold text-foreground">
          Posted Account Balances ({currency})
        </h3>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Code</TableHead>
              <TableHead>Account</TableHead>
              <TableHead>Type</TableHead>
              <TableHead numeric>Debits</TableHead>
              <TableHead numeric>Credits</TableHead>
              <TableHead numeric>Net Balance</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {balances.map((b) => (
              <TableRow key={b.accountId}>
                <TableCell className="font-mono text-xs font-semibold">{b.code}</TableCell>
                <TableCell>{b.name}</TableCell>
                <TableCell className="capitalize text-muted-foreground">{b.accountType}</TableCell>
                <TableCell numeric>{b.debitTotal}</TableCell>
                <TableCell numeric>{b.creditTotal}</TableCell>
                <TableCell numeric className="font-semibold">
                  {b.netBalance}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </div>
  );
}
