import { useCallback, useEffect, useState } from "react";
import { PlusCircle, RotateCcw, Send, Trash2, Pencil } from "lucide-react";
import { api, type Account, type JournalEntry, type JournalLineInput } from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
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

interface JournalEntriesViewProps {
  currency: string;
  searchQuery: string;
  onLedgerChanged: () => void;
}

function todayIsoDate(): string {
  return new Date().toISOString().slice(0, 10);
}

export function JournalEntriesView({
  currency,
  searchQuery,
  onLedgerChanged,
}: JournalEntriesViewProps) {
  const [entries, setEntries] = useState<JournalEntry[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Editor modal state
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | undefined>();
  const [entryDate, setEntryDate] = useState(todayIsoDate());
  const [memo, setMemo] = useState("");
  const [lines, setLines] = useState<JournalLineInput[]>([]);
  const [editorError, setEditorError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Reversal modal state
  const [reverseTarget, setReverseTarget] = useState<JournalEntry | null>(null);
  const [reversalDate, setReversalDate] = useState(todayIsoDate());
  const [reverseError, setReverseError] = useState<string | null>(null);
  const [reversing, setReversing] = useState(false);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [entryList, accountList] = await Promise.all([
        api.listJournalEntries(),
        api.listAccounts(),
      ]);
      setEntries(Array.isArray(entryList) ? entryList : []);
      setAccounts(Array.isArray(accountList) ? accountList : []);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load journal entries.");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadData();
  }, [loadData]);

  const activeAccounts = accounts.filter((a) => a.isActive);

  const openNewEditor = () => {
    const defaultAcct1 = activeAccounts[0]?.id ?? "";
    const defaultAcct2 = activeAccounts[1]?.id ?? defaultAcct1;
    setEditingId(undefined);
    setEntryDate(todayIsoDate());
    setMemo("");
    setLines([
      { accountId: defaultAcct1, debit: "", credit: "", description: "" },
      { accountId: defaultAcct2, debit: "", credit: "", description: "" },
    ]);
    setEditorError(null);
    setEditorOpen(true);
  };

  const openDraftEditor = (entry: JournalEntry) => {
    setEditingId(entry.id);
    setEntryDate(entry.entryDate);
    setMemo(entry.memo);
    setLines(
      entry.lines.map((l) => ({
        accountId: l.accountId,
        debit: Number(l.debit) > 0 ? l.debit : "",
        credit: Number(l.credit) > 0 ? l.credit : "",
        description: l.description ?? "",
      })),
    );
    setEditorError(null);
    setEditorOpen(true);
  };

  const updateLine = (idx: number, patch: Partial<JournalLineInput>) => {
    setLines((prev) => prev.map((line, i) => (i === idx ? { ...line, ...patch } : line)));
  };

  const addLine = () => {
    setLines((prev) => [
      ...prev,
      { accountId: activeAccounts[0]?.id ?? "", debit: "", credit: "", description: "" },
    ]);
  };

  const removeLine = (idx: number) => {
    if (lines.length <= 2) return;
    setLines((prev) => prev.filter((_, i) => i !== idx));
  };

  const submitEntry = async (postImmediately: boolean) => {
    if (!memo.trim()) {
      setEditorError("Memo / description is required.");
      return;
    }
    setSaving(true);
    setEditorError(null);
    try {
      await api.saveJournalEntry({
        entryId: editingId,
        entryDate,
        memo: memo.trim(),
        postImmediately,
        lines: lines.map((l) => ({
          accountId: l.accountId,
          debit: l.debit.trim() || "0",
          credit: l.credit.trim() || "0",
          description: l.description?.trim() || undefined,
        })),
      });
      setEditorOpen(false);
      await loadData();
      onLedgerChanged();
    } catch (err) {
      setEditorError(typeof err === "string" ? err : "Failed to save journal entry.");
    } finally {
      setSaving(false);
    }
  };

  const handlePostDraft = async (entryId: string) => {
    setError(null);
    try {
      await api.postJournalEntry(entryId);
      await loadData();
      onLedgerChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Could not post draft entry.");
    }
  };

  const handleDeleteDraft = async (entryId: string) => {
    setError(null);
    try {
      await api.deleteJournalDraft(entryId);
      await loadData();
      onLedgerChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Could not delete draft entry.");
    }
  };

  const handleConfirmReverse = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!reverseTarget) return;
    setReversing(true);
    setReverseError(null);
    try {
      await api.reverseJournalEntry(reverseTarget.id, reversalDate);
      setReverseTarget(null);
      await loadData();
      onLedgerChanged();
    } catch (err) {
      setReverseError(typeof err === "string" ? err : "Failed to reverse journal entry.");
    } finally {
      setReversing(false);
    }
  };

  const q = searchQuery.trim().toLowerCase();
  const visibleEntries = entries.filter((e) =>
    q
      ? e.entryNumber.toLowerCase().includes(q) ||
        e.memo.toLowerCase().includes(q) ||
        e.entryDate.includes(q)
      : true,
  );

  // Informational preview sum (authoritative arithmetic happens in Rust)
  const previewDebit = lines.reduce((acc, l) => acc + (parseFloat(l.debit) || 0), 0);
  const previewCredit = lines.reduce((acc, l) => acc + (parseFloat(l.credit) || 0), 0);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-[13px] text-muted-foreground">
          Posted entries are immutable. Use reversals to correct posted transactions.
        </p>
        <Button size="sm" onClick={openNewEditor} disabled={activeAccounts.length < 2}>
          <PlusCircle className="size-4" />
          <span>New Journal Entry</span>
        </Button>
      </div>

      {error && (
        <Alert variant="destructive" title="Error">
          {error}
        </Alert>
      )}

      {loading ? (
        <LoadingSkeleton rows={5} />
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Entry #</TableHead>
              <TableHead>Date</TableHead>
              <TableHead>Memo</TableHead>
              <TableHead>Status</TableHead>
              <TableHead numeric>Debit ({currency})</TableHead>
              <TableHead numeric>Credit ({currency})</TableHead>
              <TableHead className="text-right">Actions</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {visibleEntries.length === 0 ? (
              <TableRow>
                <TableCell colSpan={7} className="py-10 text-center text-muted-foreground">
                  No journal entries recorded yet. Click &ldquo;New Journal Entry&rdquo; to create one.
                </TableCell>
              </TableRow>
            ) : (
              visibleEntries.map((entry) => (
                <TableRow key={entry.id}>
                  <TableCell className="font-mono text-xs font-semibold">
                    {entry.entryNumber}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{entry.entryDate}</TableCell>
                  <TableCell>
                    <div className="font-medium">{entry.memo}</div>
                    {entry.reversalOfId && (
                      <div className="text-[11px] text-muted-foreground">Reversal entry</div>
                    )}
                  </TableCell>
                  <TableCell>
                    <Badge
                      variant={
                        entry.status === "posted"
                          ? "success"
                          : entry.status === "reversed"
                            ? "warning"
                            : "neutral"
                      }
                    >
                      {entry.status.toUpperCase()}
                    </Badge>
                  </TableCell>
                  <TableCell numeric>{entry.totalDebit}</TableCell>
                  <TableCell numeric>{entry.totalCredit}</TableCell>
                  <TableCell className="text-right">
                    <div className="inline-flex items-center gap-1">
                      {entry.status === "draft" && (
                        <>
                          <Button
                            variant="ghost"
                            size="sm"
                            aria-label={`Edit ${entry.entryNumber}`}
                            onClick={() => openDraftEditor(entry)}
                          >
                            <Pencil className="size-3.5" />
                          </Button>
                          <Button
                            variant="outline"
                            size="sm"
                            onClick={() => handlePostDraft(entry.id)}
                          >
                            <Send className="size-3.5" />
                            <span>Post</span>
                          </Button>
                          <Button
                            variant="ghost"
                            size="sm"
                            aria-label={`Delete ${entry.entryNumber}`}
                            onClick={() => handleDeleteDraft(entry.id)}
                          >
                            <Trash2 className="size-3.5 text-destructive" />
                          </Button>
                        </>
                      )}
                      {entry.status === "posted" && (
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => {
                            setReverseTarget(entry);
                            setReversalDate(todayIsoDate());
                            setReverseError(null);
                          }}
                        >
                          <RotateCcw className="size-3.5" />
                          <span>Reverse</span>
                        </Button>
                      )}
                      {entry.status === "reversed" && (
                        <span className="text-xs text-muted-foreground">Reversed</span>
                      )}
                    </div>
                  </TableCell>
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      )}

      {/* Journal Entry Editor Dialog */}
      <Dialog
        open={editorOpen}
        onClose={() => setEditorOpen(false)}
        title={editingId ? "Edit Draft Journal Entry" : "New Journal Entry"}
        description="Total debits must equal total credits before posting."
        className="max-w-3xl"
      >
        <div className="space-y-4">
          {editorError && <Alert variant="destructive">{editorError}</Alert>}

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <FormField id="je-date" label="Entry Date" required>
              <Input
                id="je-date"
                type="date"
                value={entryDate}
                onChange={(e) => setEntryDate(e.target.value)}
              />
            </FormField>
            <div className="sm:col-span-2">
              <FormField id="je-memo" label="Memo / Description" required>
                <Input
                  id="je-memo"
                  value={memo}
                  onChange={(e) => setMemo(e.target.value)}
                  placeholder="e.g. Owner capital contribution"
                />
              </FormField>
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-foreground">Journal Lines ({currency})</span>
              <Button type="button" variant="outline" size="sm" onClick={addLine}>
                Add Line
              </Button>
            </div>

            <div className="space-y-2 rounded-md border border-border p-3">
              {lines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-12 items-center gap-2">
                  <div className="col-span-5">
                    <Select
                      aria-label={`Line ${idx + 1} account`}
                      value={line.accountId}
                      onChange={(e) => updateLine(idx, { accountId: e.target.value })}
                    >
                      {activeAccounts.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="col-span-3">
                    <Input
                      aria-label={`Line ${idx + 1} debit`}
                      placeholder="Debit"
                      value={line.debit}
                      onChange={(e) =>
                        updateLine(idx, {
                          debit: e.target.value,
                          credit: e.target.value ? "" : line.credit,
                        })
                      }
                    />
                  </div>
                  <div className="col-span-3">
                    <Input
                      aria-label={`Line ${idx + 1} credit`}
                      placeholder="Credit"
                      value={line.credit}
                      onChange={(e) =>
                        updateLine(idx, {
                          credit: e.target.value,
                          debit: e.target.value ? "" : line.debit,
                        })
                      }
                    />
                  </div>
                  <div className="col-span-1 text-right">
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      disabled={lines.length <= 2}
                      aria-label={`Remove line ${idx + 1}`}
                      onClick={() => removeLine(idx)}
                    >
                      <Trash2 className="size-3.5 text-muted-foreground" />
                    </Button>
                  </div>
                </div>
              ))}

              <div className="flex justify-end gap-6 border-t border-border pt-2 font-mono text-xs tabular-nums">
                <span>Debits: {previewDebit.toFixed(2)}</span>
                <span>Credits: {previewCredit.toFixed(2)}</span>
                <span>Diff: {(previewDebit - previewCredit).toFixed(2)}</span>
              </div>
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setEditorOpen(false)}>
              Cancel
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={saving}
              onClick={() => submitEntry(false)}
            >
              Save Draft
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={saving}
              onClick={() => submitEntry(true)}
            >
              {saving ? "Posting..." : "Post Entry"}
            </Button>
          </div>
        </div>
      </Dialog>

      {/* Reversal Confirmation Dialog */}
      <Dialog
        open={Boolean(reverseTarget)}
        onClose={() => setReverseTarget(null)}
        title="Reverse Posted Journal Entry"
        description="Creates an immutable offsetting entry in an open accounting period."
      >
        {reverseTarget && (
          <form onSubmit={handleConfirmReverse} className="space-y-4">
            {reverseError && <Alert variant="destructive">{reverseError}</Alert>}
            <Alert variant="info">
              Reversing <strong>{reverseTarget.entryNumber}</strong> ({reverseTarget.memo}) will
              swap all debits and credits on the reversal date.
            </Alert>
            <FormField id="rev-date" label="Reversal Posting Date" required>
              <Input
                id="rev-date"
                type="date"
                value={reversalDate}
                onChange={(e) => setReversalDate(e.target.value)}
              />
            </FormField>
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setReverseTarget(null)}
              >
                Cancel
              </Button>
              <Button type="submit" variant="destructive" size="sm" disabled={reversing}>
                {reversing ? "Reversing..." : "Confirm Reversal"}
              </Button>
            </div>
          </form>
        )}
      </Dialog>
    </div>
  );
}
