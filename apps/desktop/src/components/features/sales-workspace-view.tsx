import { useCallback, useEffect, useState } from "react";
import {
  CreditCard,
  Package,
  PlusCircle,
  Receipt,
  Send,
  Trash2,
  Users,
  Pencil,
  Printer,
} from "lucide-react";
import {
  api,
  type Account,
  type Customer,
  type CustomerPayment,
  type CustomerReceivableAging,
  type InvoiceLineInput,
  type Item,
  type SalesInvoice,
} from "@/lib/api";
import { EmptyState } from "@/components/patterns/empty-state";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RecurringTemplatesView } from "@/components/features/recurring-templates-view";
import { InvoicePrintDialog } from "@/components/features/invoice-print-dialog";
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

interface SalesWorkspaceViewProps {
  hasCompany: boolean;
  currency: string;
  currencySymbol: string;
  companyName: string;
  companyLegalName: string | null;
  searchQuery: string;
  onDataChanged: () => void;
}

type SalesSubTab = "invoices" | "recurring" | "payments" | "customers" | "items" | "aging";

function todayIso(): string {
  return new Date().toISOString().slice(0, 10);
}

export function SalesWorkspaceView({
  hasCompany,
  currency,
  currencySymbol,
  companyName,
  companyLegalName,
  searchQuery,
  onDataChanged,
}: SalesWorkspaceViewProps) {
  const [subTab, setSubTab] = useState<SalesSubTab>("invoices");
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [items, setItems] = useState<Item[]>([]);
  const [invoices, setInvoices] = useState<SalesInvoice[]>([]);
  const [printInvoice, setPrintInvoice] = useState<SalesInvoice | null>(null);
  const [payments, setPayments] = useState<CustomerPayment[]>([]);
  const [aging, setAging] = useState<CustomerReceivableAging[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Add Customer Dialog
  const [custOpen, setCustOpen] = useState(false);
  const [custCode, setCustCode] = useState("");
  const [custName, setCustName] = useState("");
  const [custEmail, setCustEmail] = useState("");
  const [custError, setCustError] = useState<string | null>(null);

  // Add Item Dialog
  const [itemOpen, setItemOpen] = useState(false);
  const [itemCode, setItemCode] = useState("");
  const [itemName, setItemName] = useState("");
  const [itemKind, setItemKind] = useState("service");
  const [itemPrice, setItemPrice] = useState("");
  const [itemAcctId, setItemAcctId] = useState("");
  const [itemError, setItemError] = useState<string | null>(null);

  // Invoice Editor Dialog
  const [invOpen, setInvOpen] = useState(false);
  const [editingInvId, setEditingInvId] = useState<string | undefined>();
  const [invCustomerId, setInvCustomerId] = useState("");
  const [invIssueDate, setInvIssueDate] = useState(todayIso());
  const [invDueDate, setInvDueDate] = useState(todayIso());
  const [invNotes, setInvNotes] = useState("");
  const [invLines, setInvLines] = useState<InvoiceLineInput[]>([]);
  const [invError, setInvError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Record Payment Dialog
  const [payOpen, setPayOpen] = useState(false);
  const [payCustomerId, setPayCustomerId] = useState("");
  const [payDate, setPayDate] = useState(todayIso());
  const [payDepositAcctId, setPayDepositAcctId] = useState("");
  const [payRef, setPayRef] = useState("");
  const [payAllocations, setPayAllocations] = useState<Record<string, string>>({});
  const [payError, setPayError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    if (!hasCompany) return;
    setLoading(true);
    setError(null);
    try {
      const [custList, itemList, invList, payList, agingList, acctList] = await Promise.all([
        api.listCustomers(),
        api.listItems(),
        api.listSalesInvoices(),
        api.listCustomerPayments(),
        api.getReceivablesAging(),
        api.listAccounts(),
      ]);
      setCustomers(custList);
      setItems(itemList);
      setInvoices(invList);
      setPayments(payList);
      setAging(agingList);
      setAccounts(acctList);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load sales data.");
    } finally {
      setLoading(false);
    }
  }, [hasCompany]);

  useEffect(() => {
    loadAll();
  }, [loadAll]);

  const revenueAccounts = accounts.filter((a) => a.isActive && a.accountType === "revenue");
  const assetAccounts = accounts.filter((a) => a.isActive && a.accountType === "asset");
  const customerNameById = new Map(customers.map((c) => [c.id, c.name]));

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Sales & Receivables"
          description="Customers, items, sales invoices, payments, and AR aging"
        />
        <EmptyState
          icon={Receipt}
          title="Company workspace required"
          description="Create your company workspace in Overview first to manage customers, invoices, and receivables."
        />
      </div>
    );
  }

  const handleCreateCustomer = async (e: React.FormEvent) => {
    e.preventDefault();
    setCustError(null);
    setSaving(true);
    try {
      await api.createCustomer({
        code: custCode,
        name: custName,
        email: custEmail || undefined,
      });
      setCustCode("");
      setCustName("");
      setCustEmail("");
      setCustOpen(false);
      await loadAll();
    } catch (err) {
      setCustError(typeof err === "string" ? err : "Failed to create customer.");
    } finally {
      setSaving(false);
    }
  };

  const handleCreateItem = async (e: React.FormEvent) => {
    e.preventDefault();
    setItemError(null);
    setSaving(true);
    try {
      await api.createItem({
        code: itemCode,
        name: itemName,
        kind: itemKind,
        unitPrice: itemPrice || "0",
        incomeAccountId: itemAcctId || (revenueAccounts[0]?.id ?? ""),
      });
      setItemCode("");
      setItemName("");
      setItemPrice("");
      setItemOpen(false);
      await loadAll();
    } catch (err) {
      setItemError(typeof err === "string" ? err : "Failed to create item.");
    } finally {
      setSaving(false);
    }
  };

  const openNewInvoice = () => {
    setEditingInvId(undefined);
    setInvCustomerId(customers[0]?.id ?? "");
    setInvIssueDate(todayIso());
    setInvDueDate(todayIso());
    setInvNotes("");
    setInvLines([
      {
        itemId: "",
        description: "",
        incomeAccountId: revenueAccounts[0]?.id ?? "",
        quantity: "1",
        unitPrice: "",
        taxRatePercent: "0",
      },
    ]);
    setInvError(null);
    setInvOpen(true);
  };

  const openEditInvoice = (inv: SalesInvoice) => {
    setEditingInvId(inv.id);
    setInvCustomerId(inv.customerId);
    setInvIssueDate(inv.issueDate);
    setInvDueDate(inv.dueDate);
    setInvNotes(inv.notes ?? "");
    setInvLines(
      inv.lines.map((l) => ({
        itemId: l.itemId ?? "",
        description: l.description,
        incomeAccountId: l.incomeAccountId,
        quantity: l.quantity,
        unitPrice: l.unitPrice,
        taxRatePercent: l.taxRatePercent,
      })),
    );
    setInvError(null);
    setInvOpen(true);
  };

  const handleSelectCatalogItem = (idx: number, itemId: string) => {
    const chosen = items.find((i) => i.id === itemId);
    setInvLines((prev) =>
      prev.map((l, i) => {
        if (i !== idx) return l;
        if (!chosen) return { ...l, itemId: "" };
        return {
          ...l,
          itemId: chosen.id,
          description: chosen.name,
          unitPrice: chosen.unitPrice,
          incomeAccountId: chosen.incomeAccountId,
        };
      }),
    );
  };

  const submitInvoice = async (postImmediately: boolean) => {
    setInvError(null);
    setSaving(true);
    try {
      await api.saveSalesInvoice({
        invoiceId: editingInvId,
        customerId: invCustomerId,
        issueDate: invIssueDate,
        dueDate: invDueDate,
        notes: invNotes || undefined,
        postImmediately,
        lines: invLines,
      });
      setInvOpen(false);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setInvError(typeof err === "string" ? err : "Failed to save invoice.");
    } finally {
      setSaving(false);
    }
  };

  const handlePostInvoice = async (id: string) => {
    setError(null);
    try {
      await api.postSalesInvoice(id);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to post invoice.");
    }
  };

  const handleDeleteInvoice = async (id: string) => {
    setError(null);
    try {
      await api.deleteDraftInvoice(id);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to delete draft invoice.");
    }
  };

  const openPaymentForCustomer = (customerId: string, prefillInvoice?: SalesInvoice) => {
    setPayCustomerId(customerId);
    setPayDate(todayIso());
    setPayDepositAcctId(
      assetAccounts.find((a) => a.code === "1010")?.id ?? assetAccounts[0]?.id ?? "",
    );
    setPayRef("");
    setPayAllocations(prefillInvoice ? { [prefillInvoice.id]: prefillInvoice.outstanding } : {});
    setPayError(null);
    setPayOpen(true);
  };

  const unpaidCustomerInvoices = invoices.filter(
    (inv) =>
      inv.customerId === payCustomerId &&
      (inv.status === "posted" || inv.status === "partially_paid"),
  );

  const handleRecordPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    setPayError(null);
    const allocs = Object.entries(payAllocations)
      .filter(([, val]) => Number(val) > 0)
      .map(([invoiceId, amount]) => ({ invoiceId, amount }));

    const total = allocs.reduce((sum, a) => sum + Number(a.amount), 0);
    setSaving(true);
    try {
      await api.recordCustomerPayment({
        customerId: payCustomerId,
        paymentDate: payDate,
        depositAccountId: payDepositAcctId,
        amount: total.toFixed(2),
        reference: payRef || undefined,
        allocations: allocs,
      });
      setPayOpen(false);
      await loadAll();
      onDataChanged();
    } catch (err) {
      setPayError(typeof err === "string" ? err : "Failed to record payment.");
    } finally {
      setSaving(false);
    }
  };

  const q = searchQuery.trim().toLowerCase();

  return (
    <div>
      <PageHeader
        title="Sales & Receivables"
        description="Manage customers, items, sales invoices, payment allocations, and receivables aging"
        actions={
          <div className="inline-flex flex-wrap rounded-md border border-border bg-card p-0.5">
            {(
              [
                { id: "invoices", label: "Invoices" },
                { id: "recurring", label: "Recurring" },
                { id: "payments", label: "Payments" },
                { id: "customers", label: "Customers" },
                { id: "items", label: "Items" },
                { id: "aging", label: "AR Aging" },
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

      {loading && invoices.length === 0 && customers.length === 0 ? (
        <LoadingSkeleton rows={5} />
      ) : null}

      {subTab === "recurring" && (
        <RecurringTemplatesView
          kind="invoice"
          parties={customers.filter((c) => c.isActive)}
          accounts={accounts}
          onGenerated={() => {
            void loadAll();
            onDataChanged();
          }}
        />
      )}

      {subTab === "invoices" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={openNewInvoice} disabled={customers.length === 0}>
              <PlusCircle className="size-4" />
              <span>New Invoice</span>
            </Button>
          </div>
          {customers.length === 0 && (
            <Alert variant="info">
              Add at least one customer under the <strong>Customers</strong> tab before creating an
              invoice.
            </Alert>
          )}
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Invoice #</TableHead>
                <TableHead>Customer</TableHead>
                <TableHead>Issue Date</TableHead>
                <TableHead>Due Date</TableHead>
                <TableHead>Status</TableHead>
                <TableHead numeric>Total ({currency})</TableHead>
                <TableHead numeric>Balance ({currency})</TableHead>
                <TableHead className="text-right">Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {invoices.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={8} className="py-10 text-center text-muted-foreground">
                    No sales invoices yet.
                  </TableCell>
                </TableRow>
              ) : (
                invoices
                  .filter((inv) =>
                    q
                      ? inv.invoiceNumber.toLowerCase().includes(q) ||
                        (customerNameById.get(inv.customerId) ?? "").toLowerCase().includes(q)
                      : true,
                  )
                  .map((inv) => (
                    <TableRow key={inv.id}>
                      <TableCell className="font-mono text-xs font-semibold">
                        {inv.invoiceNumber}
                      </TableCell>
                      <TableCell>{customerNameById.get(inv.customerId) ?? "Customer"}</TableCell>
                      <TableCell className="font-mono text-xs">{inv.issueDate}</TableCell>
                      <TableCell className="font-mono text-xs">{inv.dueDate}</TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            inv.status === "paid"
                              ? "success"
                              : inv.status === "partially_paid"
                                ? "warning"
                                : inv.status === "posted"
                                  ? "default"
                                  : "neutral"
                          }
                        >
                          {inv.status.replace("_", " ").toUpperCase()}
                        </Badge>
                      </TableCell>
                      <TableCell numeric>{inv.total}</TableCell>
                      <TableCell numeric className="font-semibold">
                        {inv.outstanding}
                      </TableCell>
                      <TableCell className="text-right">
                        <div className="inline-flex items-center gap-1">
                          {inv.status === "draft" && (
                            <>
                              <Button
                                variant="ghost"
                                size="sm"
                                aria-label={`Edit ${inv.invoiceNumber}`}
                                onClick={() => openEditInvoice(inv)}
                              >
                                <Pencil className="size-3.5" />
                              </Button>
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => handlePostInvoice(inv.id)}
                              >
                                <Send className="size-3.5" />
                                <span>Post</span>
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                aria-label={`Delete ${inv.invoiceNumber}`}
                                onClick={() => handleDeleteInvoice(inv.id)}
                              >
                                <Trash2 className="size-3.5 text-destructive" />
                              </Button>
                            </>
                          )}
                          {inv.status !== "draft" && (
                            <Button
                              variant="ghost"
                              size="sm"
                              aria-label={`Print ${inv.invoiceNumber}`}
                              onClick={() => setPrintInvoice(inv)}
                            >
                              <Printer className="size-3.5" />
                            </Button>
                          )}
                          {(inv.status === "posted" || inv.status === "partially_paid") && (
                            <Button
                              variant="outline"
                              size="sm"
                              onClick={() => openPaymentForCustomer(inv.customerId, inv)}
                            >
                              <CreditCard className="size-3.5" />
                              <span>Receive Payment</span>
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
              onClick={() => openPaymentForCustomer(customers[0]?.id ?? "")}
              disabled={customers.length === 0}
            >
              <CreditCard className="size-4" />
              <span>Record Payment</span>
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Payment #</TableHead>
                <TableHead>Customer</TableHead>
                <TableHead>Date</TableHead>
                <TableHead>Reference</TableHead>
                <TableHead numeric>Amount ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {payments.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={5} className="py-10 text-center text-muted-foreground">
                    No customer payments recorded yet.
                  </TableCell>
                </TableRow>
              ) : (
                payments.map((p) => (
                  <TableRow key={p.id}>
                    <TableCell className="font-mono text-xs font-semibold">
                      {p.paymentNumber}
                    </TableCell>
                    <TableCell>{customerNameById.get(p.customerId) ?? "Customer"}</TableCell>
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

      {subTab === "customers" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={() => setCustOpen(true)}>
              <Users className="size-4" />
              <span>Add Customer</span>
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Customer Name</TableHead>
                <TableHead>Email</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {customers.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={4} className="py-10 text-center text-muted-foreground">
                    No customers created yet.
                  </TableCell>
                </TableRow>
              ) : (
                customers.map((c) => (
                  <TableRow key={c.id}>
                    <TableCell className="font-mono text-xs font-semibold">{c.code}</TableCell>
                    <TableCell className="font-medium">{c.name}</TableCell>
                    <TableCell className="text-muted-foreground">{c.email ?? "—"}</TableCell>
                    <TableCell>
                      <Badge variant={c.isActive ? "success" : "neutral"}>
                        {c.isActive ? "Active" : "Inactive"}
                      </Badge>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </div>
      )}

      {subTab === "items" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button
              size="sm"
              onClick={() => {
                setItemAcctId(revenueAccounts[0]?.id ?? "");
                setItemOpen(true);
              }}
            >
              <Package className="size-4" />
              <span>Add Item</span>
            </Button>
          </div>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Code</TableHead>
                <TableHead>Name</TableHead>
                <TableHead>Kind</TableHead>
                <TableHead numeric>Unit Price ({currency})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {items.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={4} className="py-10 text-center text-muted-foreground">
                    No products or services created yet.
                  </TableCell>
                </TableRow>
              ) : (
                items.map((it) => (
                  <TableRow key={it.id}>
                    <TableCell className="font-mono text-xs font-semibold">{it.code}</TableCell>
                    <TableCell className="font-medium">{it.name}</TableCell>
                    <TableCell className="capitalize text-muted-foreground">{it.kind}</TableCell>
                    <TableCell numeric>{it.unitPrice}</TableCell>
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
              <TableHead>Customer</TableHead>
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
                  No open receivable balances.
                </TableCell>
              </TableRow>
            ) : (
              aging.map((row) => (
                <TableRow key={row.customerId}>
                  <TableCell className="font-mono text-xs font-semibold">
                    {row.customerCode}
                  </TableCell>
                  <TableCell className="font-medium">{row.customerName}</TableCell>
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

      <InvoicePrintDialog
        invoice={printInvoice}
        customer={customers.find((c) => c.id === printInvoice?.customerId) ?? null}
        companyName={companyName}
        companyLegalName={companyLegalName}
        currencySymbol={currencySymbol}
        onClose={() => setPrintInvoice(null)}
      />

      {/* Add Customer Dialog */}
      <Dialog open={custOpen} onClose={() => setCustOpen(false)} title="Add Customer">
        <form onSubmit={handleCreateCustomer} className="space-y-4">
          {custError && <Alert variant="destructive">{custError}</Alert>}
          <div className="grid grid-cols-2 gap-4">
            <FormField id="cust-code" label="Customer Code" required>
              <Input
                id="cust-code"
                value={custCode}
                onChange={(e) => setCustCode(e.target.value)}
                placeholder="CUST-001"
              />
            </FormField>
            <FormField id="cust-name" label="Customer Name" required>
              <Input
                id="cust-name"
                value={custName}
                onChange={(e) => setCustName(e.target.value)}
                placeholder="Acme Retail"
              />
            </FormField>
          </div>
          <FormField id="cust-email" label="Email">
            <Input
              id="cust-email"
              type="email"
              value={custEmail}
              onChange={(e) => setCustEmail(e.target.value)}
              placeholder="ap@customer.com"
            />
          </FormField>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setCustOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              Save Customer
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Add Item Dialog */}
      <Dialog open={itemOpen} onClose={() => setItemOpen(false)} title="Add Product / Service">
        <form onSubmit={handleCreateItem} className="space-y-4">
          {itemError && <Alert variant="destructive">{itemError}</Alert>}
          <div className="grid grid-cols-2 gap-4">
            <FormField id="item-code" label="Item Code" required>
              <Input
                id="item-code"
                value={itemCode}
                onChange={(e) => setItemCode(e.target.value)}
                placeholder="SVC-001"
              />
            </FormField>
            <FormField id="item-kind" label="Kind" required>
              <Select
                id="item-kind"
                value={itemKind}
                onChange={(e) => setItemKind(e.target.value)}
              >
                <option value="service">Service</option>
                <option value="product">Product</option>
              </Select>
            </FormField>
          </div>
          <FormField id="item-name" label="Item Name" required>
            <Input
              id="item-name"
              value={itemName}
              onChange={(e) => setItemName(e.target.value)}
              placeholder="Consulting Retainer"
            />
          </FormField>
          <div className="grid grid-cols-2 gap-4">
            <FormField id="item-price" label={`Unit Price (${currency})`} required>
              <Input
                id="item-price"
                value={itemPrice}
                onChange={(e) => setItemPrice(e.target.value)}
                placeholder="100.00"
              />
            </FormField>
            <FormField id="item-acct" label="Income Account" required>
              <Select
                id="item-acct"
                value={itemAcctId}
                onChange={(e) => setItemAcctId(e.target.value)}
              >
                {revenueAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </FormField>
          </div>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setItemOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              Save Item
            </Button>
          </div>
        </form>
      </Dialog>

      {/* Invoice Editor Dialog */}
      <Dialog
        open={invOpen}
        onClose={() => setInvOpen(false)}
        title={editingInvId ? "Edit Draft Invoice" : "New Sales Invoice"}
        description="Invoice totals and tax are calculated authoritatively by the Rust domain engine."
        className="max-w-3xl"
      >
        <div className="space-y-4">
          {invError && <Alert variant="destructive">{invError}</Alert>}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <FormField id="inv-cust" label="Customer" required>
              <Select
                id="inv-cust"
                value={invCustomerId}
                onChange={(e) => setInvCustomerId(e.target.value)}
              >
                {customers.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.code} — {c.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="inv-issue" label="Issue Date" required>
              <Input
                id="inv-issue"
                type="date"
                value={invIssueDate}
                onChange={(e) => setInvIssueDate(e.target.value)}
              />
            </FormField>
            <FormField id="inv-due" label="Due Date" required>
              <Input
                id="inv-due"
                type="date"
                value={invDueDate}
                onChange={(e) => setInvDueDate(e.target.value)}
              />
            </FormField>
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold">Line Items ({currency})</span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() =>
                  setInvLines((prev) => [
                    ...prev,
                    {
                      itemId: "",
                      description: "",
                      incomeAccountId: revenueAccounts[0]?.id ?? "",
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
              {invLines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-12 items-center gap-2">
                  <div className="col-span-3">
                    <Select
                      aria-label={`Invoice line ${idx + 1} item`}
                      value={line.itemId ?? ""}
                      onChange={(e) => handleSelectCatalogItem(idx, e.target.value)}
                    >
                      <option value="">Custom line</option>
                      {items.map((it) => (
                        <option key={it.id} value={it.id}>
                          {it.code} — {it.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="col-span-3">
                    <Input
                      aria-label={`Invoice line ${idx + 1} description`}
                      placeholder="Description"
                      value={line.description}
                      onChange={(e) =>
                        setInvLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, description: e.target.value } : l,
                          ),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Invoice line ${idx + 1} quantity`}
                      placeholder="Qty"
                      value={line.quantity}
                      onChange={(e) =>
                        setInvLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l)),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Invoice line ${idx + 1} unit price`}
                      placeholder="Price"
                      value={line.unitPrice}
                      onChange={(e) =>
                        setInvLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, unitPrice: e.target.value } : l,
                          ),
                        )
                      }
                    />
                  </div>
                  <div className="col-span-2">
                    <Input
                      aria-label={`Invoice line ${idx + 1} tax %`}
                      placeholder="Tax %"
                      value={line.taxRatePercent}
                      onChange={(e) =>
                        setInvLines((prev) =>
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

          <FormField id="inv-notes" label="Notes">
            <Input
              id="inv-notes"
              value={invNotes}
              onChange={(e) => setInvNotes(e.target.value)}
              placeholder="Optional payment instructions..."
            />
          </FormField>

          <div className="flex justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setInvOpen(false)}>
              Cancel
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={saving}
              onClick={() => submitInvoice(false)}
            >
              Save Draft
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={saving}
              onClick={() => submitInvoice(true)}
            >
              Post Invoice
            </Button>
          </div>
        </div>
      </Dialog>

      {/* Record Payment Dialog */}
      <Dialog
        open={payOpen}
        onClose={() => setPayOpen(false)}
        title="Record Customer Payment"
        description="Allocates received cash/bank funds to open posted invoices."
        className="max-w-2xl"
      >
        <form onSubmit={handleRecordPayment} className="space-y-4">
          {payError && <Alert variant="destructive">{payError}</Alert>}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <FormField id="pay-cust" label="Customer" required>
              <Select
                id="pay-cust"
                value={payCustomerId}
                onChange={(e) => {
                  setPayCustomerId(e.target.value);
                  setPayAllocations({});
                }}
              >
                {customers.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.code} — {c.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="pay-acct" label="Deposit Account" required>
              <Select
                id="pay-acct"
                value={payDepositAcctId}
                onChange={(e) => setPayDepositAcctId(e.target.value)}
              >
                {assetAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </FormField>
            <FormField id="pay-date" label="Payment Date" required>
              <Input
                id="pay-date"
                type="date"
                value={payDate}
                onChange={(e) => setPayDate(e.target.value)}
              />
            </FormField>
          </div>

          <FormField id="pay-ref" label="Reference">
            <Input
              id="pay-ref"
              value={payRef}
              onChange={(e) => setPayRef(e.target.value)}
              placeholder="Check # or transfer reference"
            />
          </FormField>

          <div className="space-y-2">
            <div className="text-xs font-semibold">Allocate to Unpaid Invoices</div>
            {unpaidCustomerInvoices.length === 0 ? (
              <Alert variant="info">This customer has no unpaid posted invoices.</Alert>
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Invoice #</TableHead>
                    <TableHead>Due Date</TableHead>
                    <TableHead numeric>Balance Due</TableHead>
                    <TableHead numeric>Payment Amount</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {unpaidCustomerInvoices.map((inv) => (
                    <TableRow key={inv.id}>
                      <TableCell className="font-mono text-xs font-semibold">
                        {inv.invoiceNumber}
                      </TableCell>
                      <TableCell className="font-mono text-xs">{inv.dueDate}</TableCell>
                      <TableCell numeric>{inv.outstanding}</TableCell>
                      <TableCell numeric>
                        <Input
                          aria-label={`Payment for ${inv.invoiceNumber}`}
                          value={payAllocations[inv.id] ?? ""}
                          onChange={(e) =>
                            setPayAllocations((prev) => ({ ...prev, [inv.id]: e.target.value }))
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
            <Button type="submit" size="sm" disabled={saving || unpaidCustomerInvoices.length === 0}>
              {saving ? "Recording..." : "Record & Post Payment"}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
