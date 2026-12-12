import { useCallback, useEffect, useState } from "react";
import {
  CreditCard,
  Pencil,
  PlusCircle,
  Send,
  ShoppingBag,
  Trash2,
  Users,
} from "lucide-react";
import {
  api,
  type Account,
  type BillLineInput,
  type PurchaseBill,
  type Vendor,
  type VendorPayableAging,
  type VendorPayment,
} from "@/lib/api";
import { EmptyState } from "@/components/patterns/empty-state";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RecurringTemplatesView } from "@/components/features/recurring-templates-view";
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

interface PurchasesWorkspaceViewProps {
  hasCompany: boolean;
  currency: string;
  searchQuery: string;
  onDataChanged: () => void;
}

type PurchasesSubTab = "bills" | "recurring" | "payments" | "vendors" | "aging";

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

export function PurchasesWorkspaceView({
  hasCompany,
  currency,
  searchQuery,
  onDataChanged,
}: PurchasesWorkspaceViewProps) {
  const [subTab, setSubTab] = useState<PurchasesSubTab>("bills");
  const [vendors, setVendors] = useState<Vendor[]>([]);
  const [bills, setBills] = useState<PurchaseBill[]>([]);
  const [payments, setPayments] = useState<VendorPayment[]>([]);
  const [aging, setAging] = useState<VendorPayableAging[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Add Vendor Dialog
  const [vendOpen, setVendOpen] = useState(false);
  const [vendCode, setVendCode] = useState("");
  const [vendName, setVendName] = useState("");
  const [vendEmail, setVendEmail] = useState("");
  const [vendError, setVendError] = useState<string | null>(null);

  // Bill Editor Dialog
  const [billOpen, setBillOpen] = useState(false);
  const [editingBillId, setEditingBillId] = useState<string | undefined>();
  const [billVendorId, setBillVendorId] = useState("");
  const [billVendorRef, setBillVendorRef] = useState("");
  const [billDate, setBillDate] = useState(todayIso());
  const [billDueDate, setBillDueDate] = useState(todayIso());
  const [billNotes, setBillNotes] = useState("");
  const [billLines, setBillLines] = useState<BillLineInput[]>([]);
  const [billError, setBillError] = useState<string | null>(null);

  // Vendor Payment Dialog
  const [payOpen, setPayOpen] = useState(false);
  const [payVendorId, setPayVendorId] = useState("");
  const [payDate, setPayDate] = useState(todayIso());
  const [payAcctId, setPayAcctId] = useState("");
  const [payRef, setPayRef] = useState("");
  const [payAllocations, setPayAllocations] = useState<Record<string, string>>({});
  const [payError, setPayError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!hasCompany) return;
    setLoading(true);
    setError(null);
    try {
      const [vendList, billList, payList, agingList, acctList] = await Promise.all([
        api.listVendors(),
        api.listPurchaseBills(),
        api.listVendorPayments(),
        api.getPayablesAging(),
        api.listAccounts(),
      ]);
      setVendors(vendList);
      setBills(billList);
      setPayments(payList);
      setAging(agingList);
      setAccounts(acctList);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load purchases data.");
    } finally {
      setLoading(false);
    }
  }, [hasCompany]);

  useEffect(() => {
    loadAll();
  }, [loadAll]);

  const expenseAccounts = accounts.filter(
    (a) => a.isActive && (a.accountType === "expense" || a.accountType === "asset"),
  );
  const assetAccounts = accounts.filter((a) => a.isActive && a.accountType === "asset");
  const vendorNameById = new Map(vendors.map((v) => [v.id, v.name]));

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Purchases & Payables"
          description="Vendors, purchase bills, disbursements, and payables aging"
        />
        <EmptyState
          icon={ShoppingBag}
          title="Company workspace required"
          description="Create your company workspace in Overview first to manage vendors, bills, and payables."
        />
      </div>
    );
  }

  const handleCreateVendor = async (e: React.FormEvent) => {
    e.preventDefault();
    setVendError(null);
    setSaving(true);
    try {
      await api.createVendor({
        code: vendCode,
        name: vendName,
        email: vendEmail || undefined,
      });
      setVendCode("");
      setVendName("");
      setVendEmail("");
      setVendOpen(false);
      await loadAll();
    } catch (err) {
      setVendError(typeof err === "string" ? err : "Failed to create vendor.");
    } finally {
      setSaving(false);
    }
  };

  const openNewBill = () => {
    setEditingBillId(undefined);
    setBillVendorId(vendors[0]?.id ?? "");
    setBillVendorRef("");
    setBillDate(todayIso());
    setBillDueDate(todayIso());
    setBillNotes("");
    setBillLines([
      {
        description: "",
        expenseAccountId:
          expenseAccounts.find((a) => a.code === "6000")?.id ?? expenseAccounts[0]?.id ?? "",
        quantity: "1",
        unitPrice: "",
        taxRatePercent: "0",
      },
    ]);
    setBillError(null);
    setBillOpen(true);
  };

  const openEditBill = (b: PurchaseBill) => {
    setEditingBillId(b.id);
    setBillVendorId(b.vendorId);
    setBillVendorRef(b.vendorReference ?? "");
    setBillDate(b.billDate);
    setBillDueDate(b.dueDate);
    setBillNotes(b.notes ?? "");
    setBillLines(
      b.lines.map((l) => ({
        description: l.description,
        expenseAccountId: l.expenseAccountId,
        quantity: l.quantity,
        unitPrice: l.unitPrice,
        taxRatePercent: l.taxRatePercent,
      })),
    );
    setBillError(null);
    setBillOpen(true);
  };

  const submitBill = async (postImmediately: boolean) => {
    setBillError(null);
    setSaving(true);
    try {
      await api.savePurchaseBill({
        billId: editingBillId,
        vendorId: billVendorId,
        vendorReference: billVendorRef || undefined,
        billDate,
        dueDate: billDueDate,
        notes: billNotes || undefined,
        postImmediately,
        lines: billLines,
      });
      setBillOpen(false);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setBillError(typeof err === "string" ? err : "Failed to save purchase bill.");
    } finally {
      setSaving(false);
    }
  };

  const handlePostBill = async (id: string) => {
    setError(null);
    try {
      await api.postPurchaseBill(id);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to post bill.");
    }
  };

  const handleDeleteBill = async (id: string) => {
    setError(null);
    try {
      await api.deleteDraftBill(id);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to delete draft bill.");
    }
  };

  const openPaymentForVendor = (vendorId: string, prefillBill?: PurchaseBill) => {
    setPayVendorId(vendorId);
    setPayDate(todayIso());
    setPayAcctId(assetAccounts.find((a) => a.code === "1010")?.id ?? assetAccounts[0]?.id ?? "");
    setPayRef("");
    setPayAllocations(prefillBill ? { [prefillBill.id]: prefillBill.outstanding } : {});
    setPayError(null);
    setPayOpen(true);
  };

  const unpaidVendorBills = bills.filter(
    (b) =>
      b.vendorId === payVendorId && (b.status === "posted" || b.status === "partially_paid"),
  );

  const handleRecordPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    setPayError(null);
    const allocs = Object.entries(payAllocations)
      .filter(([, val]) => Number(val) > 0)
      .map(([billId, amount]) => ({ billId, amount }));

    const total = allocs.reduce((sum, a) => sum + Number(a.amount), 0);
    setSaving(true);
    try {
      await api.recordVendorPayment({
        vendorId: payVendorId,
        paymentDate: payDate,
        paymentAccountId: payAcctId,
        amount: total.toFixed(2),
        reference: payRef || undefined,
        allocations: allocs,
      });
      setPayOpen(false);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setPayError(typeof err === "string" ? err : "Failed to record vendor payment.");
    } finally {
      setSaving(false);
    }
  };

  const q = searchQuery.trim().toLowerCase();

  return (
    <div>
      <PageHeader
        title="Purchases & Payables"
        description="Manage vendors, purchase bills, vendor disbursements, and payables aging"
        actions={
          <div className="inline-flex flex-wrap rounded-md border border-border bg-card p-0.5">
            {(
              [
                { id: "bills", label: "Bills" },
                { id: "recurring", label: "Recurring" },
                { id: "payments", label: "Payments" },
                { id: "vendors", label: "Vendors" },
                { id: "aging", label: "AP Aging" },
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

      {error && (
        <Alert variant="destructive" className="mb-4" title="Error">
          {error}
        </Alert>
      )}

      {loading && bills.length === 0 && vendors.length === 0 ? <LoadingSkeleton rows={5} /> : null}

      {subTab === "recurring" && (
        <RecurringTemplatesView
          kind="bill"
          parties={vendors.filter((v) => v.isActive)}
          accounts={accounts}
          onGenerated={() => {
            void loadAll();
            onDataChanged();
          }}
        />
      )}

      {subTab === "bills" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={openNewBill} disabled={vendors.length === 0}>
              <PlusCircle className="size-4" />
              <span>New Bill</span>
            </Button>
          </div>
          {vendors.length === 0 && (
            <Alert variant="info">
              Add at least one vendor under the <strong>Vendors</strong> tab before entering a
              purchase bill.
            </Alert>
          )}
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Bill #</TableHead>
                <TableHead>Vendor</TableHead>
                <TableHead>Bill Date</TableHead>
                <TableHead>Due Date</TableHead>
                <TableHead>Status</TableHead>
                <TableHead numeric>Total ({currency})</TableHead>
                <TableHead numeric>Balance ({currency})</TableHead>
                <TableHead className="text-right">Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {bills.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={8} className="py-10 text-center text-muted-foreground">
                    No purchase bills yet.
                  </TableCell>
                </TableRow>
              ) : (
                bills
                  .filter((b) =>
                    q
                      ? b.billNumber.toLowerCase().includes(q) ||
                        (vendorNameById.get(b.vendorId) ?? "").toLowerCase().includes(q)
                      : true,
                  )
                  .map((b) => (
                    <TableRow key={b.id}>
                      <TableCell className="font-mono text-xs font-semibold">
                        {b.billNumber}
                      </TableCell>
                      <TableCell>{vendorNameById.get(b.vendorId) ?? "Vendor"}</TableCell>
                      <TableCell className="font-mono text-xs">{b.billDate}</TableCell>
                      <TableCell className="font-mono text-xs">{b.dueDate}</TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            b.status === "paid"
                              ? "success"
                              : b.status === "partially_paid"
                                ? "warning"
                                : b.status === "posted"
                                  ? "default"
                                  : "neutral"
                          }
                        >
                          {b.status.replace("_", " ").toUpperCase()}
                        </Badge>
                      </TableCell>
                      <TableCell numeric>{b.total}</TableCell>
                      <TableCell numeric className="font-semibold">
                        {b.outstanding}
                      </TableCell>
                      <TableCell className="text-right">
                        <div className="inline-flex items-center gap-1">
                          {b.status === "draft" && (
                            <>
                              <Button
                                variant="ghost"
                                size="sm"
                                aria-label={`Edit ${b.billNumber}`}
                                onClick={() => openEditBill(b)}
                              >
                                <Pencil className="size-3.5" />
                              </Button>
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => handlePostBill(b.id)}
                              >
                                <Send className="size-3.5" />
                                <span>Post</span>
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                aria-label={`Delete ${b.billNumber}`}
                                onClick={() => handleDeleteBill(b.id)}
                              >
                                <Trash2 className="size-3.5 text-destructive" />
                              </Button>
                            </>
                          )}
                          {(b.status === "posted" || b.status === "partially_paid") && (
                            <Button
                              variant="outline"
                              size="sm"
                              onClick={() => openPaymentForVendor(b.vendorId, b)}
                            >
                              <CreditCard className="size-3.5" />
                              <span>Pay Bill</span>
                            </Button>
                          )}
                        </div>
                      </TableCell>
                    </TableRow>
                  ))
              )}
            </TableBody>
          </Table>
        </div>
      )}

      {subTab === "payments" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button
              size="sm"
              onClick={() => openPaymentForVendor(vendors[0]?.id ?? "")}
              disabled={vendors.length === 0}
            >
              <CreditCard className="size-4" />
              <span>Record Vendor Payment</span>
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Payment #</TableHead>
                <TableHead>Vendor</TableHead>
                <TableHead>Date</TableHead>
                <TableHead>Reference</TableHead>
                <TableHead numeric>Amount ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {payments.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={5} className="py-10 text-center text-muted-foreground">
                    No vendor payments recorded yet.
                  </TableCell>
                </TableRow>
              ) : (
                payments.map((p) => (
                  <TableRow key={p.id}>
                    <TableCell className="font-mono text-xs font-semibold">
                      {p.paymentNumber}
                    </TableCell>
                    <TableCell>{vendorNameById.get(p.vendorId) ?? "Vendor"}</TableCell>
                    <TableCell className="font-mono text-xs">{p.paymentDate}</TableCell>
                    <TableCell className="text-muted-foreground">{p.reference ?? "—"}</TableCell>
                    <TableCell numeric className="font-semibold">
                      {p.amount}
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </div>
      )}

      {subTab === "vendors" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={() => setVendOpen(true)}>
              <Users className="size-4" />
              <span>Add Vendor</span>
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Vendor Name</TableHead>
                <TableHead>Email</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {vendors.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={4} className="py-10 text-center text-muted-foreground">
                    No vendors created yet.
                  </TableCell>
                </TableRow>
              ) : (
                vendors.map((v) => (
                  <TableRow key={v.id}>
                    <TableCell className="font-mono text-xs font-semibold">{v.code}</TableCell>
                    <TableCell className="font-medium">{v.name}</TableCell>
                    <TableCell className="text-muted-foreground">{v.email ?? "—"}</TableCell>
                    <TableCell>
                      <Badge variant={v.isActive ? "success" : "neutral"}>
                        {v.isActive ? "Active" : "Inactive"}
                      </Badge>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </div>
      )}

      {subTab === "aging" && (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Code</TableHead>
              <TableHead>Vendor</TableHead>
              <TableHead numeric>Current</TableHead>
              <TableHead numeric>1–30 Days</TableHead>
              <TableHead numeric>31–60 Days</TableHead>
              <TableHead numeric>61–90 Days</TableHead>
              <TableHead numeric>90+ Days</TableHead>
              <TableHead numeric>Total ({currency})</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {aging.length === 0 ? (
              <TableRow>
                <TableCell colSpan={8} className="py-10 text-center text-muted-foreground">
                  No open payable balances.
                </TableCell>
              </TableRow>
            ) : (
              aging.map((row) => (
                <TableRow key={row.vendorId}>
                  <TableCell className="font-mono text-xs font-semibold">
                    {row.vendorCode}
                  </TableCell>
                  <TableCell className="font-medium">{row.vendorName}</TableCell>
                  <TableCell numeric>{row.current}</TableCell>
                  <TableCell numeric>{row.days1To30}</TableCell>
                  <TableCell numeric>{row.days31To60}</TableCell>
                  <TableCell numeric>{row.days61To90}</TableCell>
                  <TableCell numeric>{row.daysOver90}</TableCell>
                  <TableCell numeric className="font-semibold">
                    {row.totalOutstanding}
                  </TableCell>
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      )}

      {/* Add Vendor Dialog */}
      <Dialog open={vendOpen} onClose={() => setVendOpen(false)} title="Add Vendor">
        <form onSubmit={handleCreateVendor} className="space-y-4">
          {vendError && <Alert variant="destructive">{vendError}</Alert>}
          <div className="grid grid-cols-2 gap-4">
            <FormField id="vend-code" label="Vendor Code" required>
              <Input
                id="vend-code"
                value={vendCode}
                onChange={(e) => setVendCode(e.target.value)}
                placeholder="VEND-001"
              />
            </FormField>
            <FormField id="vend-name" label="Vendor Name" required>
              <Input
                id="vend-name"
                value={vendName}
                onChange={(e) => setVendName(e.target.value)}
                placeholder="CloudHost Inc"
              />
            </FormField>
          </div>
          <FormField id="vend-email" label="Email">
            <Input
              id="vend-email"
              type="email"
              value={vendEmail}
              onChange={(e) => setVendEmail(e.target.value)}
              placeholder="ar@vendor.com"
            />
          </FormField>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setVendOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              Save Vendor
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Bill Editor Dialog */}
      <Dialog
        open={billOpen}
        onClose={() => setBillOpen(false)}
        title={editingBillId ? "Edit Draft Bill" : "New Purchase Bill"}
        description="Totals and ledger posting (DR Expense, CR Accounts Payable) execute in Rust."
        className="max-w-3xl"
      >
        <div className="space-y-4">
          {billError && <Alert variant="destructive">{billError}</Alert>}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
            <FormField id="bill-vend" label="Vendor" required>
              <Select
                id="bill-vend"
                value={billVendorId}
                onChange={(e) => setBillVendorId(e.target.value)}
              >
                {vendors.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.code} — {v.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="bill-ref" label="Vendor Invoice #">
              <Input
                id="bill-ref"
                value={billVendorRef}
                onChange={(e) => setBillVendorRef(e.target.value)}
                placeholder="EXT-102"
              />
            </FormField>
            <FormField id="bill-date" label="Bill Date" required>
              <Input
                id="bill-date"
                type="date"
                value={billDate}
                onChange={(e) => setBillDate(e.target.value)}
              />
            </FormField>
            <FormField id="bill-due" label="Due Date" required>
              <Input
                id="bill-due"
                type="date"
                value={billDueDate}
                onChange={(e) => setBillDueDate(e.target.value)}
              />
            </FormField>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold">Bill Line Items ({currency})</span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() =>
                  setBillLines((prev) => [
                    ...prev,
                    {
                      description: "",
                      expenseAccountId: expenseAccounts[0]?.id ?? "",
                      quantity: "1",
                      unitPrice: "",
                      taxRatePercent: "0",
                    },
                  ])
                }
              >
                Add Line
              </Button>
            </div>
            <div className="space-y-2 rounded-md border border-border p-3">
              {billLines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-12 items-center gap-2">
                  <div className="col-span-4">
                    <Select
                      aria-label={`Bill line ${idx + 1} account`}
                      value={line.expenseAccountId}
                      onChange={(e) =>
                        setBillLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, expenseAccountId: e.target.value } : l,
                          ),
                        )
                      }
                    >
                      {expenseAccounts.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="col-span-3">
                    <Input
                      aria-label={`Bill line ${idx + 1} description`}
                      placeholder="Description"
                      value={line.description}
                      onChange={(e) =>
                        setBillLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, description: e.target.value } : l,
                          ),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Bill line ${idx + 1} quantity`}
                      placeholder="Qty"
                      value={line.quantity}
                      onChange={(e) =>
                        setBillLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l)),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Bill line ${idx + 1} unit price`}
                      placeholder="Price"
                      value={line.unitPrice}
                      onChange={(e) =>
                        setBillLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, unitPrice: e.target.value } : l,
                          ),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-1">
                    <Input
                      aria-label={`Bill line ${idx + 1} tax %`}
                      placeholder="%"
                      value={line.taxRatePercent}
                      onChange={(e) =>
                        setBillLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, taxRatePercent: e.target.value } : l,
                          ),
                        )
                      }
                    />
                  </div>
                </div>
              ))}
            </div>
          </div>

          <FormField id="bill-notes" label="Notes">
            <Input
              id="bill-notes"
              value={billNotes}
              onChange={(e) => setBillNotes(e.target.value)}
              placeholder="Optional notes..."
            />
          </FormField>

          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setBillOpen(false)}>
              Cancel
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={saving}
              onClick={() => submitBill(false)}
            >
              Save Draft
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={saving}
              onClick={() => submitBill(true)}
            >
              Post Bill
            </Button>
          </div>
        </div>
      </Dialog>

      {/* Record Vendor Payment Dialog */}
      <Dialog
        open={payOpen}
        onClose={() => setPayOpen(false)}
        title="Record Vendor Payment"
        description="Allocates cash/bank disbursement to unpaid posted bills."
        className="max-w-2xl"
      >
        <form onSubmit={handleRecordPayment} className="space-y-4">
          {payError && <Alert variant="destructive">{payError}</Alert>}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <FormField id="vpay-vend" label="Vendor" required>
              <Select
                id="vpay-vend"
                value={payVendorId}
                onChange={(e) => {
                  setPayVendorId(e.target.value);
                  setPayAllocations({});
                }}
              >
                {vendors.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.code} — {v.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="vpay-acct" label="Payment Account" required>
              <Select
                id="vpay-acct"
                value={payAcctId}
                onChange={(e) => setPayAcctId(e.target.value)}
              >
                {assetAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="vpay-date" label="Payment Date" required>
              <Input
                id="vpay-date"
                type="date"
                value={payDate}
                onChange={(e) => setPayDate(e.target.value)}
              />
            </FormField>
          </div>

          <FormField id="vpay-ref" label="Reference">
            <Input
              id="vpay-ref"
              value={payRef}
              onChange={(e) => setPayRef(e.target.value)}
              placeholder="ACH / Wire / Check #"
            />
          </FormField>

          <div className="space-y-2">
            <div className="text-xs font-semibold">Allocate to Unpaid Bills</div>
            {unpaidVendorBills.length === 0 ? (
              <Alert variant="info">This vendor has no unpaid posted bills.</Alert>
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Bill #</TableHead>
                    <TableHead>Due Date</TableHead>
                    <TableHead numeric>Balance Due</TableHead>
                    <TableHead numeric>Payment Amount</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {unpaidVendorBills.map((b) => (
                    <TableRow key={b.id}>
                      <TableCell className="font-mono text-xs font-semibold">
                        {b.billNumber}
                      </TableCell>
                      <TableCell className="font-mono text-xs">{b.dueDate}</TableCell>
                      <TableCell numeric>{b.outstanding}</TableCell>
                      <TableCell numeric>
                        <Input
                          aria-label={`Payment for ${b.billNumber}`}
                          value={payAllocations[b.id] ?? ""}
                          onChange={(e) =>
                            setPayAllocations((prev) => ({ ...prev, [b.id]: e.target.value }))
                          }
                          placeholder="0.00"
                          className="ml-auto w-28 text-right font-mono text-xs"
                        />
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </div>

          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setPayOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving || unpaidVendorBills.length === 0}>
              {saving ? "Recording..." : "Record & Post Payment"}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
