import { useCallback, useEffect, useState } from "react";
import { CheckCircle2, FileUp, Trash2 } from "lucide-react";
import {
  api,
  type Account,
  type CsvMatchResult,
  type Reconciliation,
  type ReconciliationWorkspace,
} from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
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

interface ReconciliationPanelProps {
  currencySymbol: string;
}

function todayIso(): string {
  const d = new Date();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${m}-${day}`;
}

function errText(err: unknown, fallback: string): string {
  return typeof err === "string" ? err : fallback;
}

export function ReconciliationPanel({ currencySymbol }: ReconciliationPanelProps) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [history, setHistory] = useState<Reconciliation[]>([]);
  const [workspace, setWorkspace] = useState<ReconciliationWorkspace | null>(null);
  const [importResult, setImportResult] = useState<CsvMatchResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [accountId, setAccountId] = useState("");
  const [statementDate, setStatementDate] = useState(todayIso());
  const [endingBalance, setEndingBalance] = useState("");

  const bankAccounts = accounts.filter((a) => a.isActive && a.accountType === "asset");
  const accountName = (id: string) => {
    const a = accounts.find((x) => x.id === id);
    return a ? `${a.code} — ${a.name}` : "Unknown account";
  };

  const load = useCallback(async () => {
    try {
      const [accsRaw, recsRaw] = await Promise.all([
        api.listAccounts(),
        api.listReconciliations(),
      ]);
      const accs = accsRaw ?? [];
      setAccounts(accs);
      setHistory(recsRaw ?? []);
      setAccountId((prev) => prev || accs.find((a) => a.isActive && a.accountType === "asset")?.id || "");
    } catch (err) {
      setError(errText(err, "Failed to load reconciliations."));
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const run = async (action: () => Promise<void>, fallback: string) => {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (err) {
      setError(errText(err, fallback));
    } finally {
      setBusy(false);
    }
  };

  const start = () =>
    run(async () => {
      const ws = await api.startReconciliation({ accountId, statementDate, endingBalance });
      setWorkspace(ws);
      setImportResult(null);
      await load();
    }, "Failed to start reconciliation.");

  const open = (id: string) =>
    run(async () => {
      setWorkspace(await api.getReconciliation(id));
      setImportResult(null);
    }, "Failed to open reconciliation.");

  const toggleLine = (lineId: string, cleared: boolean) => {
    if (!workspace) return;
    return run(async () => {
      setWorkspace(
        await api.setReconciliationLineCleared(workspace.reconciliation.id, lineId, cleared),
      );
    }, "Failed to update line.");
  };

  const importCsv = (file: File | undefined) => {
    if (!file || !workspace) return;
    return run(async () => {
      const text = await file.text();
      const result = await api.importReconciliationCsv(workspace.reconciliation.id, text);
      setImportResult(result);
      setWorkspace(result.workspace);
    }, "Failed to import bank CSV.");
  };

  const complete = () => {
    if (!workspace) return;
    return run(async () => {
      setWorkspace(await api.completeReconciliation(workspace.reconciliation.id));
      await load();
    }, "Failed to complete reconciliation.");
  };

  const discard = () => {
    if (!workspace) return;
    return run(async () => {
      await api.discardReconciliation(workspace.reconciliation.id);
      setWorkspace(null);
      setImportResult(null);
      await load();
    }, "Failed to discard reconciliation.");
  };

  const closeWorkspace = async () => {
    setWorkspace(null);
    setImportResult(null);
    await load();
  };

  const ws = workspace;
  const completed = ws?.reconciliation.status === "completed";
  const money = (v: string) => `${currencySymbol}${v}`;

  return (
    <section aria-labelledby="recon-title" className="space-y-4">
      <h2 id="recon-title" className="text-sm font-semibold">
        Bank Reconciliation
      </h2>
      {error && <Alert variant="destructive">{error}</Alert>}

      {!ws && (
        <>
          <Card>
            <CardHeader>
              <CardTitle className="text-sm">Start a reconciliation</CardTitle>
              <p className="text-xs text-muted-foreground">
                Enter the ending balance from your bank statement, then mark the ledger lines that
                appear on it. Reconciliation never changes your accounting entries.
              </p>
            </CardHeader>
            <CardContent>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-4">
                <FormField id="recon-account" label="Bank / cash account" required>
                  <Select
                    id="recon-account"
                    value={accountId}
                    onChange={(e) => setAccountId(e.target.value)}
                  >
                    {bankAccounts.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.code} — {a.name}
                      </option>
                    ))}
                  </Select>
                </FormField>
                <FormField id="recon-date" label="Statement date" required>
                  <Input
                    id="recon-date"
                    type="date"
                    value={statementDate}
                    onChange={(e) => setStatementDate(e.target.value)}
                  />
                </FormField>
                <FormField id="recon-balance" label="Statement ending balance" required>
                  <Input
                    id="recon-balance"
                    inputMode="decimal"
                    value={endingBalance}
                    onChange={(e) => setEndingBalance(e.target.value)}
                    placeholder="0.00"
                  />
                </FormField>
                <div className="flex items-end">
                  <Button size="sm" disabled={busy || !accountId || !endingBalance.trim()} onClick={start}>
                    Start Reconciliation
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle className="text-sm">History</CardTitle>
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Account</TableHead>
                    <TableHead>Statement date</TableHead>
                    <TableHead className="text-right">Ending balance</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead className="text-right">Action</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {history.length === 0 ? (
                    <TableRow>
                      <TableCell colSpan={5} className="py-6 text-center text-muted-foreground">
                        No reconciliations yet.
                      </TableCell>
                    </TableRow>
                  ) : (
                    history.map((r) => (
                      <TableRow key={r.id}>
                        <TableCell>{accountName(r.accountId)}</TableCell>
                        <TableCell className="font-mono text-xs">{r.statementDate}</TableCell>
                        <TableCell numeric>{money(r.endingBalance)}</TableCell>
                        <TableCell>
                          <Badge variant={r.status === "completed" ? "success" : "warning"}>
                            {r.status === "completed" ? "COMPLETED" : "IN PROGRESS"}
                          </Badge>
                        </TableCell>
                        <TableCell className="text-right">
                          <Button variant="outline" size="sm" onClick={() => open(r.id)}>
                            {r.status === "completed" ? "View" : "Resume"}
                          </Button>
                        </TableCell>
                      </TableRow>
                    ))
                  )}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        </>
      )}

      {ws && (
        <Card>
          <CardHeader className="flex flex-row items-start justify-between gap-4">
            <div>
              <CardTitle className="text-sm">
                {accountName(ws.reconciliation.accountId)} — statement {ws.reconciliation.statementDate}
              </CardTitle>
              <p className="mt-1 text-xs text-muted-foreground">
                Tick every line that appears on the bank statement. Complete when the difference is
                zero.
              </p>
            </div>
            <div className="flex shrink-0 gap-2">
              {!completed && (
                <>
                  <label
                    className={`inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border border-border bg-card px-3 text-xs font-medium hover:bg-muted ${busy ? "pointer-events-none opacity-50" : ""}`}
                  >
                    <FileUp className="size-3.5" />
                    <span>Import bank CSV</span>
                    <input
                      type="file"
                      accept=".csv,text/csv"
                      className="sr-only"
                      aria-label="Import bank CSV"
                      onChange={(e) => {
                        importCsv(e.target.files?.[0]);
                        e.target.value = "";
                      }}
                    />
                  </label>
                  <Button variant="ghost" size="sm" disabled={busy} onClick={discard}>
                    <Trash2 className="size-3.5 text-destructive" />
                    <span>Discard</span>
                  </Button>
                </>
              )}
              <Button variant="outline" size="sm" onClick={closeWorkspace}>
                {completed ? "Close" : "Save & Close"}
              </Button>
              {!completed && (
                <Button size="sm" disabled={busy || !ws.canComplete} onClick={complete}>
                  <CheckCircle2 className="size-3.5" />
                  <span>Complete</span>
                </Button>
              )}
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {[
                { label: "Statement ending balance", value: ws.reconciliation.endingBalance },
                { label: "Reconciled opening balance", value: ws.openingBalance },
                { label: "Cleared this statement", value: ws.clearedTotal },
                { label: "Difference", value: ws.difference },
              ].map((m) => (
                <div key={m.label} className="rounded-md border border-border p-3">
                  <div className="text-xs text-muted-foreground">{m.label}</div>
                  <div
                    className={`tabular-nums text-lg font-bold ${
                      m.label === "Difference" && !ws.canComplete && !completed
                        ? "text-destructive"
                        : ""
                    }`}
                  >
                    {money(m.value)}
                  </div>
                </div>
              ))}
            </div>

            {importResult && (
              <Alert variant={importResult.unmatched.length > 0 ? "warning" : "success"}>
                <div>
                  Matched {importResult.matched} bank row{importResult.matched === 1 ? "" : "s"}.
                  {importResult.unmatched.length > 0 &&
                    ` ${importResult.unmatched.length} bank row${importResult.unmatched.length === 1 ? "" : "s"} had no matching ledger line:`}
                  {importResult.unmatched.length > 0 && (
                    <ul className="mt-1 list-disc pl-5 text-xs">
                      {importResult.unmatched.map((u) => (
                        <li key={u.sourceLine}>
                          Line {u.sourceLine}: {u.date} {u.description} ({money(u.amount)})
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </Alert>
            )}

            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-10">Clear</TableHead>
                  <TableHead>Date</TableHead>
                  <TableHead>Entry</TableHead>
                  <TableHead>Description</TableHead>
                  <TableHead className="text-right">Amount</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {ws.lines.length === 0 ? (
                  <TableRow>
                    <TableCell colSpan={5} className="py-6 text-center text-muted-foreground">
                      No uncleared ledger lines up to this statement date.
                    </TableCell>
                  </TableRow>
                ) : (
                  ws.lines.map((l) => (
                    <TableRow key={l.journalLineId}>
                      <TableCell>
                        <input
                          type="checkbox"
                          aria-label={`Clear ${l.entryNumber} ${l.memo}`}
                          checked={l.cleared}
                          disabled={busy || completed}
                          onChange={(e) => toggleLine(l.journalLineId, e.target.checked)}
                        />
                      </TableCell>
                      <TableCell className="font-mono text-xs">{l.entryDate}</TableCell>
                      <TableCell className="font-mono text-xs">{l.entryNumber}</TableCell>
                      <TableCell>{l.memo}</TableCell>
                      <TableCell numeric>{money(l.amount)}</TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
    </section>
  );
}
