import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Customer, SalesInvoice } from "@/lib/api";
import { InvoicePrintDialog } from "./invoice-print-dialog";

const invoice: SalesInvoice = {
  id: "i1",
  invoiceNumber: "INV-2026-0001",
  customerId: "c1",
  issueDate: "2026-12-01",
  dueDate: "2026-12-31",
  status: "posted",
  currency: "USD",
  subtotal: "100.00",
  taxTotal: "10.00",
  total: "110.00",
  amountPaid: "0.00",
  outstanding: "110.00",
  notes: "Thank you",
  journalEntryId: null,
  lines: [
    {
      id: "l1",
      lineNumber: 1,
      itemId: null,
      description: "Consulting",
      incomeAccountId: "a1",
      quantity: "1",
      unitPrice: "100.00",
      taxRatePercent: "10",
      lineSubtotal: "100.00",
      lineTax: "10.00",
      lineTotal: "110.00",
    },
  ],
};

const customer: Customer = {
  id: "c1",
  code: "C001",
  name: "Bright Co",
  email: "a@b.co",
  phone: null,
  address: null,
  isActive: true,
};

describe("InvoicePrintDialog", () => {
  it("renders nothing without an invoice", () => {
    const { container } = render(
      <InvoicePrintDialog
        invoice={null}
        customer={null}
        companyName="Acme"
        companyLegalName={null}
        currencySymbol="$"
        onClose={vi.fn()}
      />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("shows invoice details and a print portal", () => {
    render(
      <InvoicePrintDialog
        invoice={invoice}
        customer={customer}
        companyName="Acme"
        companyLegalName="Acme LLC"
        currencySymbol="$"
        onClose={vi.fn()}
      />,
    );
    expect(screen.getAllByText("INV-2026-0001").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Bright Co").length).toBeGreaterThan(0);
    expect(screen.getAllByText("$110.00").length).toBeGreaterThan(0);
    expect(document.getElementById("invoice-print-root")).not.toBeNull();
    expect(screen.getByRole("button", { name: /print/i })).toBeInTheDocument();
  });
});
