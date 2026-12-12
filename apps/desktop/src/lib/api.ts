import { invoke } from "@tauri-apps/api/core";

export interface SystemStatus {
  appName: string;
  version: string;
  domainEngineReady: boolean;
  doubleEntryEnforced: boolean;
  databaseReady: boolean;
}

export interface Company {
  id: string;
  name: string;
  legalName: string | null;
  baseCurrency: string;
  currencySymbol: string;
  currencyPrecision: number;
  fiscalYearStartMonth: number;
  reportingBasis: string;
  taxMode: string;
  documentPrefixYearly: boolean;
}

export interface WorkspaceOverview {
  company: Company;
  activeAccountsCount: number;
  totalAccountsCount: number;
  openPeriodsCount: number;
  totalPeriodsCount: number;
  postedEntriesCount: number;
  draftEntriesCount: number;
  cashAndBankBalance: string;
  accountsReceivableTotal: string;
  unpaidInvoicesCount: number;
  accountsPayableTotal: string;
  unpaidBillsCount: number;
}

export interface Account {
  id: string;
  code: string;
  name: string;
  accountType: "asset" | "liability" | "equity" | "revenue" | "expense";
  normalBalance: "debit" | "credit";
  description: string | null;
  isSystem: boolean;
  isActive: boolean;
}

export interface AccountingPeriod {
  id: string;
  fiscalYear: number;
  periodNumber: number;
  name: string;
  startDate: string;
  endDate: string;
  status: "open" | "closed";
}

export interface JournalLine {
  id: string;
  lineNumber: number;
  accountId: string;
  debit: string;
  credit: string;
  description: string | null;
}

export interface JournalEntry {
  id: string;
  entryNumber: string;
  entryDate: string;
  status: "draft" | "posted" | "reversed";
  currency: string;
  memo: string;
  totalDebit: string;
  totalCredit: string;
  reversalOfId: string | null;
  reversedById: string | null;
  postedAt: string | null;
  lines: JournalLine[];
}

export interface AccountBalance {
  accountId: string;
  code: string;
  name: string;
  accountType: string;
  normalBalance: string;
  debitTotal: string;
  creditTotal: string;
  netBalance: string;
  currency: string;
}

export interface GeneralLedgerRow {
  entryId: string;
  entryNumber: string;
  entryDate: string;
  status: string;
  memo: string;
  lineDescription: string | null;
  accountId: string;
  accountCode: string;
  accountName: string;
  debit: string;
  credit: string;
  runningBalance: string;
  currency: string;
}

export interface Customer {
  id: string;
  code: string;
  name: string;
  email: string | null;
  phone: string | null;
  address: string | null;
  isActive: boolean;
}

export interface Item {
  id: string;
  code: string;
  name: string;
  kind: "product" | "service";
  unitPrice: string;
  currency: string;
  incomeAccountId: string;
  description: string | null;
  isActive: boolean;
}

export interface SalesInvoiceLine {
  id: string;
  lineNumber: number;
  itemId: string | null;
  description: string;
  incomeAccountId: string;
  quantity: string;
  unitPrice: string;
  taxRatePercent: string;
  lineSubtotal: string;
  lineTax: string;
  lineTotal: string;
}

export interface SalesInvoice {
  id: string;
  invoiceNumber: string;
  customerId: string;
  issueDate: string;
  dueDate: string;
  status: "draft" | "posted" | "partially_paid" | "paid" | "void";
  currency: string;
  subtotal: string;
  taxTotal: string;
  total: string;
  amountPaid: string;
  outstanding: string;
  notes: string | null;
  journalEntryId: string | null;
  lines: SalesInvoiceLine[];
}

export interface CustomerPayment {
  id: string;
  paymentNumber: string;
  customerId: string;
  paymentDate: string;
  depositAccountId: string;
  currency: string;
  amount: string;
  reference: string | null;
  journalEntryId: string | null;
}

export interface CustomerReceivableAging {
  customerId: string;
  customerCode: string;
  customerName: string;
  currency: string;
  current: string;
  days1To30: string;
  days31To60: string;
  days61To90: string;
  daysOver90: string;
  totalOutstanding: string;
}

export interface CreateCompanyInput {
  name: string;
  legalName?: string;
  baseCurrency: string;
  fiscalYearStartMonth: number;
  fiscalYear?: number;
}

export interface CreateAccountInput {
  code: string;
  name: string;
  accountType: string;
  description?: string;
}

export interface JournalLineInput {
  accountId: string;
  debit: string;
  credit: string;
  description?: string;
}

export interface SaveJournalEntryInput {
  entryId?: string;
  entryDate: string;
  memo: string;
  postImmediately: boolean;
  lines: JournalLineInput[];
}

export interface CreateCustomerInput {
  code: string;
  name: string;
  email?: string;
  phone?: string;
  address?: string;
}

export interface CreateItemInput {
  code: string;
  name: string;
  kind: string;
  unitPrice: string;
  incomeAccountId: string;
  description?: string;
}

export interface InvoiceLineInput {
  itemId?: string;
  description: string;
  incomeAccountId: string;
  quantity: string;
  unitPrice: string;
  taxRatePercent: string;
}

export interface SaveInvoiceInput {
  invoiceId?: string;
  customerId: string;
  issueDate: string;
  dueDate: string;
  notes?: string;
  postImmediately: boolean;
  lines: InvoiceLineInput[];
}

export interface RecordCustomerPaymentInput {
  customerId: string;
  paymentDate: string;
  depositAccountId: string;
  amount: string;
  reference?: string;
  allocations: { invoiceId: string; amount: string }[];
}

export const api = {
  getSystemStatus: () => invoke<SystemStatus>("get_system_status"),
  getWorkspaceOverview: () => invoke<WorkspaceOverview | null>("get_workspace_overview"),
  setupCompany: (input: CreateCompanyInput) =>
    invoke<WorkspaceOverview>("setup_company", { input }),
  listAccounts: () => invoke<Account[]>("list_accounts"),
  createAccount: (input: CreateAccountInput) => invoke<Account>("create_account", { input }),
  toggleAccountActive: (accountId: string, isActive: boolean) =>
    invoke<Account>("toggle_account_active", { accountId, isActive }),
  listPeriods: () => invoke<AccountingPeriod[]>("list_periods"),
  closePeriod: (periodId: string) => invoke<AccountingPeriod>("close_period", { periodId }),
  listJournalEntries: () => invoke<JournalEntry[]>("list_journal_entries"),
  saveJournalEntry: (input: SaveJournalEntryInput) =>
    invoke<JournalEntry>("save_journal_entry", { input }),
  postJournalEntry: (entryId: string) => invoke<JournalEntry>("post_journal_entry", { entryId }),
  deleteJournalDraft: (entryId: string) => invoke<void>("delete_journal_draft", { entryId }),
  reverseJournalEntry: (entryId: string, reversalDate: string) =>
    invoke<JournalEntry>("reverse_journal_entry", { entryId, reversalDate }),
  getAccountBalances: (asOfDate?: string) =>
    invoke<AccountBalance[]>("get_account_balances", { asOfDate }),
  getGeneralLedger: (accountId: string, startDate?: string, endDate?: string) =>
    invoke<GeneralLedgerRow[]>("get_general_ledger", { accountId, startDate, endDate }),
  listCustomers: () => invoke<Customer[]>("list_customers"),
  createCustomer: (input: CreateCustomerInput) => invoke<Customer>("create_customer", { input }),
  listItems: () => invoke<Item[]>("list_items"),
  createItem: (input: CreateItemInput) => invoke<Item>("create_item", { input }),
  listSalesInvoices: () => invoke<SalesInvoice[]>("list_sales_invoices"),
  saveSalesInvoice: (input: SaveInvoiceInput) =>
    invoke<SalesInvoice>("save_sales_invoice", { input }),
  postSalesInvoice: (invoiceId: string) => invoke<SalesInvoice>("post_sales_invoice", { invoiceId }),
  deleteDraftInvoice: (invoiceId: string) => invoke<void>("delete_draft_invoice", { invoiceId }),
  listCustomerPayments: () => invoke<CustomerPayment[]>("list_customer_payments"),
  recordCustomerPayment: (input: RecordCustomerPaymentInput) =>
    invoke<CustomerPayment>("record_customer_payment", { input }),
  getReceivablesAging: (asOfDate?: string) =>
    invoke<CustomerReceivableAging[]>("get_receivables_aging", { asOfDate }),
  listVendors: () => invoke<Vendor[]>("list_vendors"),
  createVendor: (input: CreateVendorInput) => invoke<Vendor>("create_vendor", { input }),
  listPurchaseBills: () => invoke<PurchaseBill[]>("list_purchase_bills"),
  savePurchaseBill: (input: SaveBillInput) => invoke<PurchaseBill>("save_purchase_bill", { input }),
  postPurchaseBill: (billId: string) => invoke<PurchaseBill>("post_purchase_bill", { billId }),
  deleteDraftBill: (billId: string) => invoke<void>("delete_draft_bill", { billId }),
  listVendorPayments: () => invoke<VendorPayment[]>("list_vendor_payments"),
  recordVendorPayment: (input: RecordVendorPaymentInput) =>
    invoke<VendorPayment>("record_vendor_payment", { input }),
  getPayablesAging: (asOfDate?: string) =>
    invoke<VendorPayableAging[]>("get_payables_aging", { asOfDate }),
  listRecurringTemplates: () => invoke<RecurringTemplate[]>("list_recurring_templates"),
  createRecurringTemplate: (input: CreateRecurringTemplateInput) =>
    invoke<RecurringTemplate>("create_recurring_template", { input }),
  setRecurringTemplateActive: (templateId: string, active: boolean) =>
    invoke<void>("set_recurring_template_active", { templateId, active }),
  deleteRecurringTemplate: (templateId: string) =>
    invoke<void>("delete_recurring_template", { templateId }),
  generateDueRecurring: (today?: string) =>
    invoke<GenerateRecurringResult>("generate_due_recurring", { today }),
  listReconciliations: () => invoke<Reconciliation[]>("list_reconciliations"),
  startReconciliation: (input: StartReconciliationInput) =>
    invoke<ReconciliationWorkspace>("start_reconciliation", { input }),
  getReconciliation: (reconciliationId: string) =>
    invoke<ReconciliationWorkspace>("get_reconciliation", { reconciliationId }),
  setReconciliationLineCleared: (
    reconciliationId: string,
    journalLineId: string,
    cleared: boolean,
  ) =>
    invoke<ReconciliationWorkspace>("set_reconciliation_line_cleared", {
      reconciliationId,
      journalLineId,
      cleared,
    }),
  importReconciliationCsv: (reconciliationId: string, csvText: string) =>
    invoke<CsvMatchResult>("import_reconciliation_csv", { reconciliationId, csvText }),
  completeReconciliation: (reconciliationId: string) =>
    invoke<ReconciliationWorkspace>("complete_reconciliation", { reconciliationId }),
  discardReconciliation: (reconciliationId: string) =>
    invoke<void>("discard_reconciliation", { reconciliationId }),
  getDashboardSummary: () => invoke<DashboardSummary>("get_dashboard_summary"),
  getTrialBalance: (asOfDate?: string) =>
    invoke<TrialBalanceReport>("get_trial_balance", { asOfDate }),
  getProfitAndLoss: (startDate: string, endDate: string) =>
    invoke<ProfitAndLossReport>("get_profit_and_loss", { startDate, endDate }),
  getBalanceSheet: (asOfDate?: string) =>
    invoke<BalanceSheetReport>("get_balance_sheet", { asOfDate }),
  getCashBankActivity: (startDate: string, endDate: string) =>
    invoke<CashBankActivityReport>("get_cash_bank_activity", { startDate, endDate }),
  exportReportCsv: (
    reportType: string,
    startDate?: string,
    endDate?: string,
    asOfDate?: string,
  ) => invoke<string>("export_report_csv", { reportType, startDate, endDate, asOfDate }),
  createBackup: (customPath?: string) => invoke<BackupFile>("create_backup", { customPath }),
  listBackups: () => invoke<BackupFile[]>("list_backups"),
  restoreBackup: (backupPath: string) => invoke<void>("restore_backup", { backupPath }),
  getDiagnosticsInfo: () => invoke<DatabaseDiagnostics>("get_diagnostics_info"),
  listAuditEvents: (limit?: number) => invoke<AuditEvent[]>("list_audit_events", { limit }),
  searchTransactions: (query: string) =>
    invoke<TransactionSearchHit[]>("search_transactions", { query }),
  seedDemoCompany: () => invoke<WorkspaceOverview>("seed_demo_company"),
};

export interface Vendor {
  id: string;
  code: string;
  name: string;
  email: string | null;
  phone: string | null;
  address: string | null;
  isActive: boolean;
}

export interface PurchaseBillLine {
  id: string;
  lineNumber: number;
  description: string;
  expenseAccountId: string;
  quantity: string;
  unitPrice: string;
  taxRatePercent: string;
  lineSubtotal: string;
  lineTax: string;
  lineTotal: string;
}

export interface PurchaseBill {
  id: string;
  billNumber: string;
  vendorReference: string | null;
  vendorId: string;
  billDate: string;
  dueDate: string;
  status: "draft" | "posted" | "partially_paid" | "paid" | "void";
  currency: string;
  subtotal: string;
  taxTotal: string;
  total: string;
  amountPaid: string;
  outstanding: string;
  notes: string | null;
  journalEntryId: string | null;
  lines: PurchaseBillLine[];
}

export interface VendorPayment {
  id: string;
  paymentNumber: string;
  vendorId: string;
  paymentDate: string;
  paymentAccountId: string;
  currency: string;
  amount: string;
  reference: string | null;
  journalEntryId: string | null;
}

export interface VendorPayableAging {
  vendorId: string;
  vendorCode: string;
  vendorName: string;
  currency: string;
  current: string;
  days1To30: string;
  days31To60: string;
  days61To90: string;
  daysOver90: string;
  totalOutstanding: string;
}

export interface CreateVendorInput {
  code: string;
  name: string;
  email?: string;
  phone?: string;
  address?: string;
}

export interface BillLineInput {
  description: string;
  expenseAccountId: string;
  quantity: string;
  unitPrice: string;
  taxRatePercent: string;
}

export type RecurringFrequency = "weekly" | "monthly" | "quarterly" | "yearly";

export interface RecurringTemplate {
  id: string;
  kind: "invoice" | "bill";
  name: string;
  partyId: string;
  frequency: RecurringFrequency;
  nextRunDate: string;
  endDate: string | null;
  dueDays: number;
  isActive: boolean;
  lastGeneratedOn: string | null;
  lineCount: number;
}

export interface CreateRecurringTemplateInput {
  kind: "invoice" | "bill";
  name: string;
  partyId: string;
  frequency: RecurringFrequency;
  startDate: string;
  endDate?: string;
  dueDays: number;
  vendorReference?: string;
  notes?: string;
  invoiceLines?: InvoiceLineInput[];
  billLines?: BillLineInput[];
}

export interface GenerateRecurringResult {
  created: { templateName: string; kind: string; documentNumber: string; documentDate: string }[];
  errors: string[];
}

export interface Reconciliation {
  id: string;
  accountId: string;
  statementDate: string;
  endingBalance: string;
  status: "draft" | "completed";
  completedAt: string | null;
}

export interface ReconciliationLine {
  journalLineId: string;
  entryNumber: string;
  entryDate: string;
  memo: string;
  amount: string;
  cleared: boolean;
}

export interface ReconciliationWorkspace {
  reconciliation: Reconciliation;
  openingBalance: string;
  clearedTotal: string;
  difference: string;
  canComplete: boolean;
  lines: ReconciliationLine[];
}

export interface CsvMatchResult {
  matched: number;
  unmatched: { sourceLine: number; date: string; description: string; amount: string }[];
  workspace: ReconciliationWorkspace;
}

export interface StartReconciliationInput {
  accountId: string;
  statementDate: string;
  endingBalance: string;
}

export interface SaveBillInput {
  billId?: string;
  vendorId: string;
  vendorReference?: string;
  billDate: string;
  dueDate: string;
  notes?: string;
  postImmediately: boolean;
  lines: BillLineInput[];
}

export interface RecordVendorPaymentInput {
  vendorId: string;
  paymentDate: string;
  paymentAccountId: string;
  amount: string;
  reference?: string;
  allocations: { billId: string; amount: string }[];
}

export interface TrialBalanceRow {
  accountId: string;
  code: string;
  name: string;
  accountType: string;
  debitBalance: string;
  creditBalance: string;
}

export interface TrialBalanceReport {
  asOfDate: string;
  currency: string;
  rows: TrialBalanceRow[];
  totalDebits: string;
  totalCredits: string;
  isBalanced: boolean;
}

export interface ReportAccountRow {
  accountId: string;
  code: string;
  name: string;
  accountType: string;
  amount: string;
}

export interface ProfitAndLossReport {
  startDate: string;
  endDate: string;
  currency: string;
  revenueRows: ReportAccountRow[];
  expenseRows: ReportAccountRow[];
  totalRevenue: string;
  totalExpenses: string;
  netIncome: string;
}

export interface BalanceSheetReport {
  asOfDate: string;
  currency: string;
  assetRows: ReportAccountRow[];
  liabilityRows: ReportAccountRow[];
  equityRows: ReportAccountRow[];
  totalAssets: string;
  totalLiabilities: string;
  currentEarnings: string;
  totalEquity: string;
  totalLiabilitiesAndEquity: string;
  isBalanced: boolean;
}

export interface CashAccountSummary {
  accountId: string;
  code: string;
  name: string;
  openingBalance: string;
  totalInflows: string;
  totalOutflows: string;
  closingBalance: string;
}

export interface CashActivityTransaction {
  entryId: string;
  entryNumber: string;
  entryDate: string;
  accountCode: string;
  accountName: string;
  memo: string;
  inflow: string;
  outflow: string;
}

export interface CashBankActivityReport {
  startDate: string;
  endDate: string;
  currency: string;
  accounts: CashAccountSummary[];
  transactions: CashActivityTransaction[];
  totalCashClosing: string;
}

export interface OutstandingInvoiceSummary {
  invoice: SalesInvoice;
  customerName: string;
}

export interface DashboardSummary {
  asOfDate: string;
  periodStart: string;
  periodEnd: string;
  currency: string;
  periodIncome: string;
  periodExpenses: string;
  periodNetIncome: string;
  recentTransactions: JournalEntry[];
  outstandingInvoices: OutstandingInvoiceSummary[];
}

export interface BackupFile {
  fileName: string;
  fullPath: string;
  sizeBytes: number;
  createdAt: string;
}

export interface DatabaseDiagnostics {
  databasePath: string;
  backupsDir: string;
  databaseSizeBytes: number;
  appliedMigrationsCount: number;
  integrityStatus: string;
}

export interface AuditEvent {
  id: string;
  eventType: string;
  entityType: string;
  entityId: string;
  summary: string;
  createdAt: string;
}

export interface TransactionSearchHit {
  kind: string;
  id: string;
  referenceNumber: string;
  date: string;
  status: string;
  summary: string;
}
