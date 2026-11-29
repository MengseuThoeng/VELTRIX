# Product Demo & Sample Data Guide

VELTRIX ships without pre-populated fake numbers on production startup. To explore all accounting workflows immediately in an empty workspace, click **Load Sample Demo Company** on the initial onboarding screen.

## Sample Demo Dataset (`VELTRIX Demo Studio [Demo Data]`)
When loaded via the onboarding button (or `MaintenanceService::seed_demo_company`), VELTRIX executes genuine double-entry transactions in local SQLite and labels the workspace clearly with **`[Demo Data]`** and an active **Sample Demo Workspace Active** banner.

| Workflow | Created Records (Fictional Demo Data) | Ledger & Balance Impact |
| --- | --- | --- |
| **Company & COA** | `VELTRIX Demo Studio [Demo Data]`, Base Currency `USD`, 12 starter accounts, 12 monthly periods | Period 1–12 `Open` |
| **Journal Entry** | Posted owner opening contribution (`JE-YYYY-0001`) | Dr Operating Bank (`1010`) `25,000.00` / Cr Owner's Equity (`3000`) `25,000.00` |
| **Sales & AR** | Customers `Northwind Retail [Demo]`, `Harbor Creative Co [Demo]`; Invoice `INV-YYYY-0001` (`2,400.00` + `240.00` tax) + `1,500.00` partial payment; Draft `INV-YYYY-0002` | Bank `+1,500.00`, AR Open `1,140.00`, Revenue `2,400.00`, Sales Tax Payable `240.00` |
| **Purchases & AP** | Vendor `CloudHost Infrastructure [Demo]`; Paid Bill `BILL-YYYY-0001` (`450.00`); Open Bill `BILL-YYYY-0002` (`1,100.00`) | Bank `-450.00`, Expenses `1,550.00`, AP Open `1,100.00` |

### Verified Reconciled Demo Totals
* **Cash & Bank (`1010`):** `$26,050.00`
* **Trial Balance:** Debits `$28,740.00` = Credits `$28,740.00`
* **Profit & Loss:** Revenue `$2,400.00` − Expenses `$1,550.00` = Net Income `$850.00`
* **Balance Sheet:** Assets `$27,190.00` = Liabilities `$1,340.00` + Equity `$25,850.00`

## Capturing Release Screenshots
Before publishing release notes for a tagged release:
1. Launch `pnpm tauri dev` inside `apps/desktop` against a clean data directory.
2. Click **Load Sample Demo Company** to populate the clearly labeled demo workspace.
3. Capture PNG screenshots in Light and Dark themes covering **Financial Overview**, **Accounting & Ledger**, **Sales & Invoices**, **Financial Reports**, and **Settings & Backup**, storing them under `docs/screenshots/`.
