import { useCallback, useEffect, useState } from "react";
import { PlayCircle, PlusCircle, Trash2, Pause, Play } from "lucide-react";
import {
  api,
  type Account,
  type RecurringFrequency,
  type RecurringTemplate,
} from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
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

interface Party {
  id: string;
  name: string;
}

interface RecurringTemplatesViewProps {
  kind: "invoice" | "bill";
  parties: Party[];
  accounts: Account[];
  onGenerated: () => void;
}

interface LineDraft {
  description: string;
  accountId: string;
  quantity: string;
  unitPrice: string;
  taxRatePercent: string;
}

const FREQUENCY_LABEL: Record<RecurringFrequency, string> = {
  weekly: "Weekly",
  monthly: "Monthly",
  quarterly: "Quarterly",
  yearly: "Yearly",
};

/** Local calendar date as YYYY-MM-DD (not UTC, so "today" matches the user's day). */
function localToday(): string {
  const d = new Date();
  const month = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${month}-${day}`;
}

export function RecurringTemplatesView({
  kind,
  parties,
  accounts,
  onGenerated,
}: RecurringTemplatesViewProps) {
  const noun = kind === "invoice" ? "invoice" : "bill";
  const partyLabel = kind === "invoice" ? "Customer" : "Vendor";
  const [templates, setTemplates] = useState<RecurringTemplate[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [generating, setGenerating] = useState(false);

  const [open, setOpen] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [name, setName] = useState("");
  const [partyId, setPartyId] = useState("");
  const [frequency, setFrequency] = useState<RecurringFrequency>("monthly");
  const [startDate, setStartDate] = useState(localToday());
  const [endDate, setEndDate] = useState("");
  const [dueDays, setDueDays] = useState("30");
  const [reference, setReference] = useState("");
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<LineDraft[]>([]);

  const accountChoices = accounts.filter(
    (a) => a.isActive && a.accountType === (kind === "invoice" ? "revenue" : "expense"),
  );

  const load = useCallback(async () => {
    try {
      const all = await api.listRecurringTemplates();
      setTemplates(all.filter((t) => t.kind === kind));
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load recurring templates.");
    }
  }, [kind]);

  useEffect(() => {
    load();
  }, [load]);

  const blankLine = (): LineDraft => ({
    description: "",
    accountId: accountChoices[0]?.id ?? "",
    quantity: "1",
    unitPrice: "",
    taxRatePercent: "0",
  });

  const openNew = () => {
    setName("");
    setPartyId(parties[0]?.id ?? "");
    setFrequency("monthly");
    setStartDate(localToday());
    setEndDate("");
    setDueDays("30");
    setReference("");
    setNotes("");
    setLines([blankLine()]);
    setFormError(null);
    setOpen(true);
  };

  const updateLine = (idx: number, patch: Partial<LineDraft>) =>
    setLines((prev) => prev.map((l, i) => (i === idx ? { ...l, ...patch } : l)));

  const submit = async () => {
    setSaving(true);
    setFormError(null);
    try {
      await api.createRecurringTemplate({
        kind,
        name,
        partyId,
        frequency,
        startDate,
        endDate: endDate || undefined,
        dueDays: Number.parseInt(dueDays, 10) || 0,
        vendorReference: kind === "bill" ? reference || undefined : undefined,
        notes: notes || undefined,
        invoiceLines:
          kind === "invoice"
            ? lines.map((l) => ({
                description: l.description,
                incomeAccountId: l.accountId,
                quantity: l.quantity,
                unitPrice: l.unitPrice,
                taxRatePercent: l.taxRatePercent,
              }))
            : undefined,
        billLines:
          kind === "bill"
            ? lines.map((l) => ({
                description: l.description,
                expenseAccountId: l.accountId,
                quantity: l.quantity,
                unitPrice: l.unitPrice,
                taxRatePercent: l.taxRatePercent,
              }))
            : undefined,
      });
      setOpen(false);
      await load();
    } catch (err) {
      setFormError(typeof err === "string" ? err : "Failed to save template.");
    } finally {
      setSaving(false);
    }
  };

  const generate = async () => {
    setGenerating(true);
    setError(null);
    setNotice(null);
    try {
      const result = await api.generateDueRecurring(localToday());
      const mine = result.created.filter((c) => c.kind === kind);
      setNotice(
        mine.length > 0
          ? `Created ${mine.length} draft ${noun}${mine.length === 1 ? "" : "s"}: ${mine
              .map((c) => c.documentNumber)
              .join(", ")}. Review and post them manually.`
          : `No recurring ${noun}s are due.`,
      );
      if (result.errors.length > 0) setError(result.errors.join(" | "));
      await load();
      onGenerated();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to generate recurring documents.");
    } finally {
      setGenerating(false);
    }
  };

  const toggle = async (t: RecurringTemplate) => {
    try {
      await api.setRecurringTemplateActive(t.id, !t.isActive);
      await load();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to update template.");
    }
  };

  const remove = async (t: RecurringTemplate) => {
    try {
      await api.deleteRecurringTemplate(t.id);
      await load();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to delete template.");
    }
  };

  const partyName = (id: string) => parties.find((p) => p.id === id)?.name ?? "Unknown";

  return (
    <div className="space-y-4">
      {error && (
        <Alert variant="destructive" title="Error">
          {error}
        </Alert>
      )}
      {notice && <Alert variant="success">{notice}</Alert>}

      <Card>
        <CardContent className="space-y-4 pt-5">
          <div className="flex items-center justify-between gap-3">
            <p className="text-xs text-muted-foreground">
              Templates only create <strong>draft</strong> {noun}s on their schedule. Nothing is
              posted automatically — review each draft, then post it.
            </p>
            <div className="flex shrink-0 gap-2">
              <Button size="sm" variant="outline" disabled={generating} onClick={generate}>
                <PlayCircle className="size-4" />
                <span>{generating ? "Generating..." : "Generate Due Drafts"}</span>
              </Button>
              <Button size="sm" onClick={openNew} disabled={parties.length === 0}>
                <PlusCircle className="size-4" />
                <span>New Recurring {kind === "invoice" ? "Invoice" : "Bill"}</span>
              </Button>
            </div>
          </div>

          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Name</TableHead>
                <TableHead>{partyLabel}</TableHead>
                <TableHead>Schedule</TableHead>
                <TableHead>Next run</TableHead>
                <TableHead>Status</TableHead>
                <TableHead className="text-right">Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {templates.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={6} className="py-8 text-center text-muted-foreground">
                    No recurring {noun}s yet.
                  </TableCell>
                </TableRow>
              ) : (
                templates.map((t) => (
                  <TableRow key={t.id}>
                    <TableCell className="font-medium">{t.name}</TableCell>
                    <TableCell>{partyName(t.partyId)}</TableCell>
                    <TableCell>
                      {FREQUENCY_LABEL[t.frequency]}
                      {t.endDate ? ` until ${t.endDate}` : ""}
                    </TableCell>
                    <TableCell className="font-mono text-xs">{t.nextRunDate}</TableCell>
                    <TableCell>
                      <Badge variant={t.isActive ? "success" : "neutral"}>
                        {t.isActive ? "ACTIVE" : "PAUSED"}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-right">
                      <div className="inline-flex items-center gap-1">
                        <Button
                          variant="ghost"
                          size="sm"
                          aria-label={`${t.isActive ? "Pause" : "Resume"} ${t.name}`}
                          onClick={() => toggle(t)}
                        >
                          {t.isActive ? <Pause className="size-3.5" /> : <Play className="size-3.5" />}
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          aria-label={`Delete ${t.name}`}
                          onClick={() => remove(t)}
                        >
                          <Trash2 className="size-3.5 text-destructive" />
                        </Button>
                      </div>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Dialog
        open={open}
        onClose={() => setOpen(false)}
        title={`New Recurring ${kind === "invoice" ? "Invoice" : "Bill"}`}
        description="Drafts are generated from this template; totals and tax are calculated by the Rust engine when each draft is created."
        className="max-w-3xl"
      >
        <div className="space-y-4">
          {formError && <Alert variant="destructive">{formError}</Alert>}
          <div className="grid grid-cols-2 gap-3">
            <FormField id="rec-name" label="Template name" required>
              <Input id="rec-name" value={name} onChange={(e) => setName(e.target.value)} />
            </FormField>
            <FormField id="rec-party" label={partyLabel} required>
              <Select id="rec-party" value={partyId} onChange={(e) => setPartyId(e.target.value)}>
                {parties.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="rec-frequency" label="Frequency" required>
              <Select
                id="rec-frequency"
                value={frequency}
                onChange={(e) => setFrequency(e.target.value as RecurringFrequency)}
              >
                {(Object.keys(FREQUENCY_LABEL) as RecurringFrequency[]).map((f) => (
                  <option key={f} value={f}>
                    {FREQUENCY_LABEL[f]}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="rec-terms" label="Payment terms (days)" required>
              <Input id="rec-terms" value={dueDays} onChange={(e) => setDueDays(e.target.value)} />
            </FormField>
            <FormField id="rec-start" label="First run date" required>
              <Input
                id="rec-start"
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
              />
            </FormField>
            <FormField id="rec-end" label="End date (optional)">
              <Input
                id="rec-end"
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
              />
            </FormField>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-sm font-medium">Lines</span>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setLines((prev) => [...prev, blankLine()])}
              >
                Add Line
              </Button>
            </div>
            <div className="space-y-2 rounded-md border border-border p-3">
              {lines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-12 items-center gap-2">
                  <div className="col-span-4">
                    <Input
                      aria-label={`Line ${idx + 1} description`}
                      placeholder="Description"
                      value={line.description}
                      onChange={(e) => updateLine(idx, { description: e.target.value })}
                    />
                  </div>
                  <div className="col-span-3">
                    <Select
                      aria-label={`Line ${idx + 1} account`}
                      value={line.accountId}
                      onChange={(e) => updateLine(idx, { accountId: e.target.value })}
                    >
                      {accountChoices.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="col-span-1">
                    <Input
                      aria-label={`Line ${idx + 1} quantity`}
                      placeholder="Qty"
                      value={line.quantity}
                      onChange={(e) => updateLine(idx, { quantity: e.target.value })}
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Line ${idx + 1} unit price`}
                      placeholder="Price"
                      value={line.unitPrice}
                      onChange={(e) => updateLine(idx, { unitPrice: e.target.value })}
                    />
                  </div>
                  <div className="col-span-1">
                    <Input
                      aria-label={`Line ${idx + 1} tax %`}
                      placeholder="Tax %"
                      value={line.taxRatePercent}
                      onChange={(e) => updateLine(idx, { taxRatePercent: e.target.value })}
                    />
                  </div>
                  <div className="col-span-1 text-right">
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      aria-label={`Remove line ${idx + 1}`}
                      disabled={lines.length === 1}
                      onClick={() => setLines((prev) => prev.filter((_, i) => i !== idx))}
                    >
                      <Trash2 className="size-3.5 text-destructive" />
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {kind === "bill" && (
            <FormField id="rec-ref" label="Vendor reference (optional)">
              <Input id="rec-ref" value={reference} onChange={(e) => setReference(e.target.value)} />
            </FormField>
          )}
          <FormField id="rec-notes" label="Notes (optional)">
            <Input id="rec-notes" value={notes} onChange={(e) => setNotes(e.target.value)} />
          </FormField>

          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button type="button" size="sm" disabled={saving} onClick={submit}>
              {saving ? "Saving..." : "Save Template"}
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
}
