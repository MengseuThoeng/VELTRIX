import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Account, Customer, JournalEntry, PurchaseBill, SalesInvoice, Vendor } from "@/lib/api";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: vi.fn().mockResolvedValue(null),
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: vi.fn().mockResolvedValue(undefined),
}));

const mockedInvoke = vi.mocked(invoke);

const MOCK_STATUS = {
  appName: "VELTRIX Desktop",
  version: "0.1.0",
  domainEngineReady: true,
  doubleEntryEnforced: true,
  databaseReady: true,
};

const MOCK_WORKSPACE = {
  company: {
    id: "comp-1",
    name: "Acme Studio",
    legalName: "Acme Studio LLC",
    baseCurrency: "USD",
    currencySymbol: "$",
    currencyPrecision: 2,
    fiscalYearStartMonth: 1,
    reportingBasis: "accrual",
    taxMode: "exclusive",
    documentPrefixYearly: true,
  },
  activeAccountsCount: 2,
  totalAccountsCount: 2,
  openPeriodsCount: 12,
  totalPeriodsCount: 12,
  postedEntriesCount: 0,
  draftEntriesCount: 0,
  cashAndBankBalance: "0.00",
  accountsReceivableTotal: "0.00",
  unpaidInvoicesCount: 0,
  accountsPayableTotal: "0.00",
  unpaidBillsCount: 0,
};

const MOCK_ACCOUNTS: Account[] = [
  {
    id: "acct-1",
    code: "1000",
    name: "Cash on Hand",
    accountType: "asset",
    normalBalance: "debit",
    description: "Primary cash",
    isSystem: true,
    isActive: true,
  },
  {
    id: "acct-2",
    code: "3000",
    name: "Owner's Equity",
    accountType: "equity",
    normalBalance: "credit",
    description: "Capital",
    isSystem: true,
    isActive: true,
  },
];

describe("VELTRIX Phase 3 Ledger & Workspace", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
    document.documentElement.classList.remove("dark");
  });

  it("shows Company Setup when no workspace exists and initializes company", async () => {
    const user = userEvent.setup();
    let companyCreated = false;

    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return companyCreated ? MOCK_WORKSPACE : null;
      if (cmd === "setup_company") {
        companyCreated = true;
        return MOCK_WORKSPACE;
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Initialize Company Workspace")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Create Company & Starter Accounts" }));
    expect(screen.getByText("Company name is required.")).toBeInTheDocument();

    await user.type(screen.getByLabelText(/Company \/ Workspace Name/i), "Acme Studio");
    await user.click(screen.getByRole("button", { name: "Create Company & Starter Accounts" }));

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });
  });

  it("creates, posts, and reverses a journal entry and queries general ledger", async () => {
    const user = userEvent.setup();
    const entries: JournalEntry[] = [];

    mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") {
        return {
          ...MOCK_WORKSPACE,
          postedEntriesCount: entries.filter((e) => e.status !== "draft").length,
        };
      }
      if (cmd === "list_accounts") return MOCK_ACCOUNTS;
      if (cmd === "list_journal_entries") return [...entries];
      if (cmd === "save_journal_entry") {
        const created: JournalEntry = {
          id: "je-1",
          entryNumber: "JE-2026-0001",
          entryDate: "2026-11-29",
          status: "posted",
          currency: "USD",
          memo: "Owner funding",
          totalDebit: "500.00",
          totalCredit: "500.00",
          reversalOfId: null,
          reversedById: null,
          postedAt: "2026-11-29T00:00:00Z",
          lines: [],
        };
        entries.push(created);
        return created;
      }
      if (cmd === "reverse_journal_entry") {
        const payload = args as { entryId: string; reversalDate: string };
        entries[0] = { ...entries[0], status: "reversed", reversedById: "je-2" };
        const rev: JournalEntry = {
          id: "je-2",
          entryNumber: "JE-2026-0002",
          entryDate: payload.reversalDate,
          status: "posted",
          currency: "USD",
          memo: "Reversal of JE-2026-0001: Owner funding",
          totalDebit: "500.00",
          totalCredit: "500.00",
          reversalOfId: payload.entryId,
          reversedById: null,
          postedAt: "2026-11-29T00:00:00Z",
          lines: [],
        };
        entries.push(rev);
        return rev;
      }
      if (cmd === "get_account_balances") {
        return [
          {
            accountId: "acct-1",
            code: "1000",
            name: "Cash on Hand",
            accountType: "asset",
            normalBalance: "debit",
            debitTotal: "500.00",
            creditTotal: "500.00",
            netBalance: "0.00",
            currency: "USD",
          },
        ];
      }
      if (cmd === "get_general_ledger") {
        return [
          {
            entryId: "je-1",
            entryNumber: "JE-2026-0001",
            entryDate: "2026-11-29",
            status: "reversed",
            memo: "Owner funding",
            lineDescription: null,
            accountId: "acct-1",
            accountCode: "1000",
            accountName: "Cash on Hand",
            debit: "500.00",
            credit: "0.00",
            runningBalance: "500.00",
            currency: "USD",
          },
        ];
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Accounting & Ledger" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "New Journal Entry" })).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "New Journal Entry" }));
    await user.type(screen.getByLabelText(/Memo \/ Description/i), "Owner funding");
    await user.type(screen.getByLabelText("Line 1 debit"), "500.00");
    await user.type(screen.getByLabelText("Line 2 credit"), "500.00");
    await user.click(screen.getByRole("button", { name: "Post Entry" }));

    await waitFor(() => {
      expect(screen.getByText("JE-2026-0001")).toBeInTheDocument();
    });

    // Reverse the posted entry
    await user.click(screen.getByRole("button", { name: "Reverse" }));
    await user.click(screen.getByRole("button", { name: "Confirm Reversal" }));

    await waitFor(() => {
      expect(screen.getByText("JE-2026-0002")).toBeInTheDocument();
    });

    // Switch to General Ledger sub-tab
    await user.click(screen.getByRole("button", { name: "General Ledger" }));
    await waitFor(() => {
      expect(screen.getByText("Posted Account Balances (USD)")).toBeInTheDocument();
    });
    expect(screen.getByText("Owner funding")).toBeInTheDocument();
  });

  it("switches to Chart of Accounts sub-tab and creates an account", async () => {
    const user = userEvent.setup();
    const accounts: Account[] = [...MOCK_ACCOUNTS];

    mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "list_accounts") return [...accounts];
      if (cmd === "list_journal_entries") return [];
      if (cmd === "create_account") {
        const payload = args as {
          input: { code: string; name: string; accountType: Account["accountType"] };
        };
        const created: Account = {
          id: "acct-3",
          code: payload.input.code,
          name: payload.input.name,
          accountType: payload.input.accountType,
          normalBalance: "debit",
          description: null,
          isSystem: false,
          isActive: true,
        };
        accounts.push(created);
        return created;
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Accounting & Ledger" }));
    await user.click(screen.getByRole("button", { name: "Chart of Accounts" }));

    await waitFor(() => {
      expect(screen.getByText("Cash on Hand")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Add Account" }));
    await user.type(screen.getByLabelText(/Account Code/i), "6300");
    await user.type(screen.getByLabelText(/Account Name/i), "Marketing");
    await user.click(screen.getByRole("button", { name: "Create Account" }));

    await waitFor(() => {
      expect(screen.getByText("Marketing")).toBeInTheDocument();
    });
  });

  it("displays Accounting Periods in Settings and locks period after confirmation", async () => {
    const user = userEvent.setup();
    const periods = [
      {
        id: "per-1",
        fiscalYear: 2026,
        periodNumber: 1,
        name: "2026-01",
        startDate: "2026-01-01",
        endDate: "2026-01-31",
        status: "open",
      },
    ];

    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "list_periods") return [...periods];
      if (cmd === "close_period") {
        periods[0] = { ...periods[0], status: "closed" };
        return periods[0];
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Settings & Backup" }));
    await waitFor(() => {
      expect(screen.getByText("2026-01")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Close Period" }));
    await user.click(screen.getByRole("button", { name: "Confirm Lock Period" }));

    await waitFor(() => {
      expect(screen.getByText("Locked")).toBeInTheDocument();
    });
  });
});

describe("VELTRIX Phase 4 Sales & Receivables", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
  });

  it("creates customer, posts invoice, records payment, and renders AR aging", async () => {
    const user = userEvent.setup();
    const customers: Customer[] = [];
    const invoices: SalesInvoice[] = [];

    mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "list_accounts") {
        return [
          ...MOCK_ACCOUNTS,
          {
            id: "acct-rev",
            code: "4000",
            name: "Sales Revenue",
            accountType: "revenue",
            normalBalance: "credit",
            description: null,
            isSystem: true,
            isActive: true,
          },
        ];
      }
      if (cmd === "list_customers") return [...customers];
      if (cmd === "create_customer") {
        const payload = args as { input: { code: string; name: string } };
        const created: Customer = {
          id: "cust-1",
          code: payload.input.code,
          name: payload.input.name,
          email: null,
          phone: null,
          address: null,
          isActive: true,
        };
        customers.push(created);
        return created;
      }
      if (cmd === "list_items") return [];
      if (cmd === "list_sales_invoices") return [...invoices];
      if (cmd === "list_customer_payments") return [];
      if (cmd === "get_receivables_aging") {
        const unpaid = invoices.filter((i) => i.status === "partially_paid");
        if (unpaid.length === 0) return [];
        return [
          {
            customerId: "cust-1",
            customerCode: "CUST-01",
            customerName: "Harbor Co",
            currency: "USD",
            current: "600.00",
            days1To30: "0.00",
            days31To60: "0.00",
            days61To90: "0.00",
            daysOver90: "0.00",
            totalOutstanding: "600.00",
          },
        ];
      }
      if (cmd === "save_sales_invoice") {
        const created: SalesInvoice = {
          id: "inv-1",
          invoiceNumber: "INV-2026-0001",
          customerId: "cust-1",
          issueDate: "2026-11-29",
          dueDate: "2026-12-29",
          status: "posted",
          currency: "USD",
          subtotal: "1000.00",
          taxTotal: "0.00",
          total: "1000.00",
          amountPaid: "0.00",
          outstanding: "1000.00",
          notes: null,
          journalEntryId: "je-10",
          lines: [],
        };
        invoices.push(created);
        return created;
      }
      if (cmd === "record_customer_payment") {
        invoices[0] = {
          ...invoices[0],
          status: "partially_paid",
          amountPaid: "400.00",
          outstanding: "600.00",
        };
        return {
          id: "pay-1",
          paymentNumber: "PAY-2026-0001",
          customerId: "cust-1",
          paymentDate: "2026-11-29",
          depositAccountId: "acct-1",
          currency: "USD",
          amount: "400.00",
          reference: null,
          journalEntryId: "je-11",
        };
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Sales & Invoices" }));

    // Add customer
    await user.click(screen.getByRole("button", { name: "Customers" }));
    await user.click(screen.getByRole("button", { name: "Add Customer" }));
    await user.type(screen.getByLabelText(/Customer Code/i), "CUST-01");
    await user.type(screen.getByLabelText(/Customer Name/i), "Harbor Co");
    await user.click(screen.getByRole("button", { name: "Save Customer" }));

    await waitFor(() => {
      expect(screen.getByText("Harbor Co")).toBeInTheDocument();
    });

    // Post an invoice
    await user.click(screen.getByRole("button", { name: "Invoices" }));
    await user.click(screen.getByRole("button", { name: "New Invoice" }));
    await user.type(screen.getByLabelText("Invoice line 1 description"), "Consulting");
    await user.type(screen.getByLabelText("Invoice line 1 unit price"), "1000.00");
    await user.click(screen.getByRole("button", { name: "Post Invoice" }));

    await waitFor(() => {
      expect(screen.getByText("INV-2026-0001")).toBeInTheDocument();
    });

    // Record partial payment
    await user.click(screen.getByRole("button", { name: "Receive Payment" }));
    const allocInput = screen.getByLabelText("Payment for INV-2026-0001");
    await user.clear(allocInput);
    await user.type(allocInput, "400.00");
    await user.click(screen.getByRole("button", { name: "Record & Post Payment" }));

    await waitFor(() => {
      expect(screen.getByText("600.00")).toBeInTheDocument();
    });

    // Check AR Aging tab
    await user.click(screen.getByRole("button", { name: "AR Aging" }));
    await waitFor(() => {
      expect(screen.getByText("CUST-01")).toBeInTheDocument();
    });
  });
});

describe("VELTRIX Phase 5 Purchases & Payables", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
  });

  it("creates vendor, posts bill, records payment, and renders AP aging", async () => {
    const user = userEvent.setup();
    const vendors: Vendor[] = [];
    const bills: PurchaseBill[] = [];

    mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "list_accounts") {
        return [
          ...MOCK_ACCOUNTS,
          {
            id: "acct-exp",
            code: "6000",
            name: "Operating Expenses",
            accountType: "expense",
            normalBalance: "debit",
            description: null,
            isSystem: true,
            isActive: true,
          },
        ];
      }
      if (cmd === "list_vendors") return [...vendors];
      if (cmd === "create_vendor") {
        const payload = args as { input: { code: string; name: string } };
        const created: Vendor = {
          id: "vend-1",
          code: payload.input.code,
          name: payload.input.name,
          email: null,
          phone: null,
          address: null,
          isActive: true,
        };
        vendors.push(created);
        return created;
      }
      if (cmd === "list_purchase_bills") return [...bills];
      if (cmd === "list_vendor_payments") return [];
      if (cmd === "get_payables_aging") {
        const unpaid = bills.filter((b) => b.status === "partially_paid");
        if (unpaid.length === 0) return [];
        return [
          {
            vendorId: "vend-1",
            vendorCode: "VEND-01",
            vendorName: "CloudHost Inc",
            currency: "USD",
            current: "500.00",
            days1To30: "0.00",
            days31To60: "0.00",
            days61To90: "0.00",
            daysOver90: "0.00",
            totalOutstanding: "500.00",
          },
        ];
      }
      if (cmd === "save_purchase_bill") {
        const created: PurchaseBill = {
          id: "bill-1",
          billNumber: "BILL-2026-0001",
          vendorReference: "CH-1",
          vendorId: "vend-1",
          billDate: "2026-11-29",
          dueDate: "2026-12-29",
          status: "posted",
          currency: "USD",
          subtotal: "800.00",
          taxTotal: "0.00",
          total: "800.00",
          amountPaid: "0.00",
          outstanding: "800.00",
          notes: null,
          journalEntryId: "je-20",
          lines: [],
        };
        bills.push(created);
        return created;
      }
      if (cmd === "record_vendor_payment") {
        bills[0] = {
          ...bills[0],
          status: "partially_paid",
          amountPaid: "300.00",
          outstanding: "500.00",
        };
        return {
          id: "vpay-1",
          paymentNumber: "VPAY-2026-0001",
          vendorId: "vend-1",
          paymentDate: "2026-11-29",
          paymentAccountId: "acct-1",
          currency: "USD",
          amount: "300.00",
          reference: null,
          journalEntryId: "je-21",
        };
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Purchases & Bills" }));

    // Add vendor
    await user.click(screen.getByRole("button", { name: "Vendors" }));
    await user.click(screen.getByRole("button", { name: "Add Vendor" }));
    await user.type(screen.getByLabelText(/Vendor Code/i), "VEND-01");
    await user.type(screen.getByLabelText(/Vendor Name/i), "CloudHost Inc");
    await user.click(screen.getByRole("button", { name: "Save Vendor" }));

    await waitFor(() => {
      expect(screen.getByText("CloudHost Inc")).toBeInTheDocument();
    });

    // Post a bill
    await user.click(screen.getByRole("button", { name: "Bills" }));
    await user.click(screen.getByRole("button", { name: "New Bill" }));
    await user.type(screen.getByLabelText("Bill line 1 description"), "Server hosting");
    await user.type(screen.getByLabelText("Bill line 1 unit price"), "800.00");
    await user.click(screen.getByRole("button", { name: "Post Bill" }));

    await waitFor(() => {
      expect(screen.getByText("BILL-2026-0001")).toBeInTheDocument();
    });

    // Partial payment
    await user.click(screen.getByRole("button", { name: "Pay Bill" }));
    const allocInput = screen.getByLabelText("Payment for BILL-2026-0001");
    await user.clear(allocInput);
    await user.type(allocInput, "300.00");
    await user.click(screen.getByRole("button", { name: "Record & Post Payment" }));

    await waitFor(() => {
      expect(screen.getByText("500.00")).toBeInTheDocument();
    });

    // Check AP Aging tab
    await user.click(screen.getByRole("button", { name: "AP Aging" }));
    await waitFor(() => {
      expect(screen.getByText("VEND-01")).toBeInTheDocument();
    });
  });
});

describe("VELTRIX Phase 6 Reports & Dashboard", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
  });

  it("renders Financial Reports (Trial Balance, P&L, Balance Sheet) and Banking activity", async () => {
    const user = userEvent.setup();

    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "get_dashboard_summary") {
        return {
          asOfDate: "2026-11-29",
          periodStart: "2026-01-01",
          periodEnd: "2026-11-29",
          currency: "USD",
          periodIncome: "1000.00",
          periodExpenses: "300.00",
          periodNetIncome: "700.00",
          recentTransactions: [],
          outstandingInvoices: [],
        };
      }
      if (cmd === "get_trial_balance") {
        return {
          asOfDate: "2026-11-29",
          currency: "USD",
          rows: [
            {
              accountId: "acct-1",
              code: "1000",
              name: "Cash on Hand",
              accountType: "asset",
              debitBalance: "700.00",
              creditBalance: "0.00",
            },
            {
              accountId: "acct-rev",
              code: "4000",
              name: "Sales Revenue",
              accountType: "revenue",
              debitBalance: "0.00",
              creditBalance: "700.00",
            },
          ],
          totalDebits: "700.00",
          totalCredits: "700.00",
          isBalanced: true,
        };
      }
      if (cmd === "get_profit_and_loss") {
        return {
          startDate: "2026-01-01",
          endDate: "2026-11-29",
          currency: "USD",
          revenueRows: [
            {
              accountId: "acct-rev",
              code: "4000",
              name: "Sales Revenue",
              accountType: "revenue",
              amount: "1000.00",
            },
          ],
          expenseRows: [
            {
              accountId: "acct-exp",
              code: "6100",
              name: "Rent & Utilities",
              accountType: "expense",
              amount: "300.00",
            },
          ],
          totalRevenue: "1000.00",
          totalExpenses: "300.00",
          netIncome: "700.00",
        };
      }
      if (cmd === "get_balance_sheet") {
        return {
          asOfDate: "2026-11-29",
          currency: "USD",
          assetRows: [
            {
              accountId: "acct-1",
              code: "1000",
              name: "Cash on Hand",
              accountType: "asset",
              amount: "700.00",
            },
          ],
          liabilityRows: [],
          equityRows: [],
          totalAssets: "700.00",
          totalLiabilities: "0.00",
          currentEarnings: "700.00",
          totalEquity: "700.00",
          totalLiabilitiesAndEquity: "700.00",
          isBalanced: true,
        };
      }
      if (cmd === "get_cash_bank_activity") {
        return {
          startDate: "2026-01-01",
          endDate: "2026-11-29",
          currency: "USD",
          accounts: [
            {
              accountId: "acct-1",
              code: "1000",
              name: "Cash on Hand",
              openingBalance: "0.00",
              totalInflows: "1000.00",
              totalOutflows: "300.00",
              closingBalance: "700.00",
            },
          ],
          transactions: [],
          totalCashClosing: "700.00",
        };
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Net Income (YTD)")).toBeInTheDocument();
    });
    expect(screen.getByText("$700.00")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Financial Reports" }));
    await waitFor(() => {
      expect(screen.getByText("Debits = Credits (Balanced)")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Profit & Loss" }));
    await waitFor(() => {
      expect(screen.getByText("Total Revenue")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Balance Sheet" }));
    await waitFor(() => {
      expect(screen.getByText("Assets = Liabilities + Equity")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Cash & Banking" }));
    await waitFor(() => {
      expect(screen.getByText(/Total Cash & Bank/i)).toBeInTheDocument();
    });
  });
});

describe("VELTRIX Phase 7 Backup, Restore, Audit & Search", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
  });

  it("creates backup, restores snapshot, views audit log, and searches transactions", async () => {
    const user = userEvent.setup();
    const backups = [
      {
        fileName: "veltrix-backup-20261129-120000.db",
        fullPath: "C:/Users/test/AppData/Roaming/com.veltrix.desktop/backups/veltrix-backup-20261129-120000.db",
        sizeBytes: 65536,
        createdAt: "2026-11-29T12:00:00Z",
      },
    ];

    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return MOCK_WORKSPACE;
      if (cmd === "list_backups") return [...backups];
      if (cmd === "get_diagnostics_info") {
        return {
          databasePath: "C:/Users/test/veltrix.db",
          backupsDir: "C:/Users/test/backups",
          databaseSizeBytes: 65536,
          appliedMigrationsCount: 4,
          integrityStatus: "ok",
        };
      }
      if (cmd === "list_periods") return [];
      if (cmd === "create_backup") {
        const snap = {
          fileName: "veltrix-backup-20261129-123000.db",
          fullPath: "C:/Users/test/backups/veltrix-backup-20261129-123000.db",
          sizeBytes: 69632,
          createdAt: "2026-11-29T12:30:00Z",
        };
        backups.unshift(snap);
        return snap;
      }
      if (cmd === "restore_backup") return null;
      if (cmd === "list_audit_events") {
        return [
          {
            id: "aud-1",
            eventType: "company.initialized",
            entityType: "company",
            entityId: "comp-1",
            summary: "Initialized company Acme Studio",
            createdAt: "2026-11-29T10:00:00Z",
          },
        ];
      }
      if (cmd === "search_transactions") {
        return [
          {
            kind: "journal_entry",
            id: "je-1",
            referenceNumber: "JE-2026-0001",
            date: "2026-11-29",
            status: "posted",
            summary: "Owner funding",
          },
        ];
      }
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("SQLite Database & Domain Engine Active")).toBeInTheDocument();
    });

    // Global search
    await user.type(screen.getByLabelText("Global workspace search"), "JE-2026");
    await waitFor(() => {
      expect(screen.getByText("JE-2026-0001")).toBeInTheDocument();
    });

    // Audit History
    await user.click(screen.getByRole("button", { name: "Accounting & Ledger" }));
    await user.click(screen.getByRole("button", { name: "Audit History" }));
    await waitFor(() => {
      expect(screen.getByText("Initialized company Acme Studio")).toBeInTheDocument();
    });

    // Backup & Restore in Settings
    await user.click(screen.getByRole("button", { name: "Settings & Backup" }));
    await waitFor(() => {
      expect(screen.getByText("Integrity: OK")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Create Backup Snapshot" }));
    await waitFor(() => {
      expect(screen.getByText(/Created verified backup:/i)).toBeInTheDocument();
    });

    const restoreBtns = screen.getAllByRole("button", { name: "Restore" });
    await user.click(restoreBtns[0]);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirm Restore" }));

    await waitFor(() => {
      expect(
        screen.getByText("Database restored and integrity-verified successfully."),
      ).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Check for Updates" }));
    await waitFor(() => {
      expect(screen.getByText("You are running the latest version.")).toBeInTheDocument();
    });
  });

  it("loads clearly labeled Sample Demo Company from onboarding screen", async () => {
    const user = userEvent.setup();
    let seeded = false;
    const demoWorkspace = {
      ...MOCK_WORKSPACE,
      company: {
        ...MOCK_WORKSPACE.company,
        name: "VELTRIX Demo Studio [Demo Data]",
      },
      cashAndBankBalance: "26050.00",
      accountsReceivableTotal: "1140.00",
      accountsPayableTotal: "1100.00",
    };

    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_system_status") return MOCK_STATUS;
      if (cmd === "get_workspace_overview") return seeded ? demoWorkspace : null;
      if (cmd === "seed_demo_company") {
        seeded = true;
        return demoWorkspace;
      }
      if (cmd === "get_dashboard_summary") return null;
      return null;
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Load Sample Demo Company" })).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: "Load Sample Demo Company" }));

    await waitFor(() => {
      expect(screen.getByText("Sample Demo Workspace Active")).toBeInTheDocument();
      expect(screen.getByText("VELTRIX Demo Studio [Demo Data]")).toBeInTheDocument();
    });
  });
});
