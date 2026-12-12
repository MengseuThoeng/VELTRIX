import { createPortal } from "react-dom";
import { Printer } from "lucide-react";
import type { Customer, SalesInvoice } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";

interface InvoicePrintDialogProps {
  invoice: SalesInvoice | null;
  customer: Customer | null;
  companyName: string;
  companyLegalName: string | null;
  currencySymbol: string;
  onClose: () => void;
}

function InvoiceDocument({
  invoice,
  customer,
  companyName,
  companyLegalName,
  currencySymbol,
}: Omit<InvoicePrintDialogProps, "onClose"> & { invoice: SalesInvoice }) {
  const money = (value: string) => `${currencySymbol}${value}`;
  return (
    <div className="invoice-document" data-testid="invoice-document">
      <header className="invoice-head">
        <div>
          <div className="invoice-company">{companyName}</div>
          {companyLegalName && companyLegalName !== companyName && (
            <div className="invoice-muted">{companyLegalName}</div>
          )}
        </div>
        <div className="invoice-title">
          <div className="invoice-heading">INVOICE</div>
          <div className="invoice-number">{invoice.invoiceNumber}</div>
          <div className="invoice-status">{invoice.status.replace("_", " ").toUpperCase()}</div>
        </div>
      </header>

      <section className="invoice-meta">
        <div>
          <div className="invoice-label">Bill to</div>
          <div className="invoice-strong">{customer?.name ?? "Unknown customer"}</div>
          {customer?.address && <div className="invoice-pre">{customer.address}</div>}
          {customer?.email && <div>{customer.email}</div>}
          {customer?.phone && <div>{customer.phone}</div>}
        </div>
        <div className="invoice-dates">
          <div>
            <span className="invoice-label">Issue date</span> {invoice.issueDate}
          </div>
          <div>
            <span className="invoice-label">Due date</span> {invoice.dueDate}
          </div>
          <div>
            <span className="invoice-label">Currency</span> {invoice.currency}
          </div>
        </div>
      </section>

      <table className="invoice-table">
        <thead>
          <tr>
            <th>#</th>
            <th>Description</th>
            <th className="num">Qty</th>
            <th className="num">Unit price</th>
            <th className="num">Tax %</th>
            <th className="num">Amount</th>
          </tr>
        </thead>
        <tbody>
          {invoice.lines.map((line) => (
            <tr key={line.id}>
              <td>{line.lineNumber}</td>
              <td>{line.description}</td>
              <td className="num">{line.quantity}</td>
              <td className="num">{money(line.unitPrice)}</td>
              <td className="num">{line.taxRatePercent}</td>
              <td className="num">{money(line.lineSubtotal)}</td>
            </tr>
          ))}
        </tbody>
      </table>

      <section className="invoice-totals">
        <div>
          <span>Subtotal</span>
          <span>{money(invoice.subtotal)}</span>
        </div>
        <div>
          <span>Tax</span>
          <span>{money(invoice.taxTotal)}</span>
        </div>
        <div className="invoice-total-row">
          <span>Total</span>
          <span>{money(invoice.total)}</span>
        </div>
        <div>
          <span>Paid</span>
          <span>{money(invoice.amountPaid)}</span>
        </div>
        <div className="invoice-strong">
          <span>Balance due</span>
          <span>{money(invoice.outstanding)}</span>
        </div>
      </section>

      {invoice.notes && (
        <section className="invoice-notes">
          <div className="invoice-label">Notes</div>
          <div className="invoice-pre">{invoice.notes}</div>
        </section>
      )}
    </div>
  );
}

/**
 * Preview + print for a sales invoice. The printable copy is portaled to
 * `#invoice-print-root`, which print CSS (index.css) shows alone; use the
 * system dialog's "Save as PDF" destination to produce a PDF.
 */
export function InvoicePrintDialog(props: InvoicePrintDialogProps) {
  const { invoice, onClose } = props;
  if (!invoice) return null;

  return (
    <>
      <Dialog
        open
        onClose={onClose}
        title={`Invoice ${invoice.invoiceNumber}`}
        description="Print or choose “Save as PDF” in the print dialog."
        className="max-w-3xl"
      >
        <div className="max-h-[60vh] overflow-y-auto rounded border border-border bg-white p-6 text-black">
          <InvoiceDocument {...props} invoice={invoice} />
        </div>
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Close
          </Button>
          <Button size="sm" onClick={() => window.print()}>
            <Printer className="size-3.5" />
            <span>Print / Save as PDF</span>
          </Button>
        </div>
      </Dialog>
      {createPortal(
        <div id="invoice-print-root">
          <InvoiceDocument {...props} invoice={invoice} />
        </div>,
        document.body,
      )}
    </>
  );
}
