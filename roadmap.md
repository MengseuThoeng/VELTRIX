# VELTRIX --- Product & Engineering Roadmap

> **Product:** VELTRIX Desktop\
> **Category:** Open-source desktop accounting software\
> **Mission:** Give individuals and small businesses a reliable, modern,
> local-first accounting system without subscription fees.\
> **Product principle:** Accurate accounting first. A beautiful
> interface second. Never sacrifice correctness for convenience.

------------------------------------------------------------------------

## 1. Instructions for the AI Agent

You are the engineering agent responsible for helping build VELTRIX.

Follow these rules throughout the project:

1.  Read this roadmap before implementing features.
2.  Inspect the existing repository and preserve working code. Do not
    replace architecture without a clear reason.
3.  Work in small, reviewable milestones. Do not attempt to build the
    entire application in one pass.
4.  Before coding a milestone, summarize the intended changes, affected
    files, assumptions, and acceptance criteria.
5.  Prefer simple, maintainable solutions over unnecessary abstractions.
6.  Never fake accounting data, successful saves, synchronization, or
    completed operations in the UI.
7.  Do not silently change posted accounting transactions. Use auditable
    correction, reversal, or adjustment workflows.
8.  Add tests for business rules and accounting calculations before
    considering a feature complete.
9.  Keep secrets, credentials, and sensitive business data out of logs
    and source control.
10. Update this roadmap and relevant documentation when architecture or
    scope changes.
11. If a requirement is ambiguous or has accounting implications, stop
    and ask for clarification rather than inventing a rule.
12. Do not claim a feature is complete until its acceptance criteria and
    tests pass.

### Definition of done

A feature is done only when: - Its business rules are implemented and
tested. - Inputs are validated on the Rust side, not only in the UI. -
Errors are understandable and actionable. - Loading, empty, success, and
failure states are designed. - Keyboard and accessibility basics are
considered. - Database changes have migrations and safe upgrade
behavior. - Documentation is updated where needed.

------------------------------------------------------------------------

## 2. Product Vision and Scope

VELTRIX is a free, open-source desktop accounting application inspired
by the capabilities and workflows of established accounting products,
while maintaining its own identity and implementation.

### Initial target users

-   Freelancers and independent professionals.
-   Small businesses and shops.
-   Developers and technically comfortable business owners.
-   Organizations that prefer local control of their financial records.

### Product principles

-   **Local-first:** A user can operate the core application without an
    internet connection.
-   **Accounting integrity:** Use proper double-entry accounting and
    immutable posted entries.
-   **Privacy:** Financial data belongs to the user.
-   **Transparent:** No hidden subscription requirement, telemetry by
    default, or misleading claims.
-   **Accessible:** Clear language, keyboard navigation, readable
    contrast, and useful feedback.
-   **Extensible:** Keep modules separated so inventory, payroll, and
    integrations can be added later.
-   **Portable:** Provide documented backup and restore workflows.

### MVP scope

Build these in order:

1.  Company/workspace setup.
2.  Chart of accounts.
3.  Customers and vendors.
4.  Products and services.
5.  Sales invoices and customer payments.
6.  Purchase bills and vendor payments.
7.  Manual journal entries.
8.  General ledger.
9.  Trial balance.
10. Profit and loss statement.
11. Balance sheet.
12. Cash and bank accounts.
13. Transaction search and audit history.
14. Backup and restore.

### Explicitly out of MVP scope

Do not start with: - Payroll. - Full inventory costing and warehouse
management. - Point of sale. - Multi-company consolidation. - Cloud
synchronization. - Banking integrations. - AI-generated accounting
entries. - Complex tax filing integrations.

These may be future modules after the accounting foundation is
dependable.

------------------------------------------------------------------------

## 3. Recommended Technology Stack

### Desktop architecture

Use **Tauri 2** as the desktop shell, with Rust for the native
application layer and React for the user interface.

  -----------------------------------------------------------------------
  Layer                   Technology              Responsibility
  ----------------------- ----------------------- -----------------------
  Desktop shell           Tauri 2                 Window management,
                                                  packaging, OS
                                                  integration

  Application/backend     Rust                    Business rules,
                                                  commands, validation,
                                                  accounting

  Frontend                React + TypeScript      Screens, forms, tables,
                                                  interactions

  UI components           shadcn/ui               Accessible, composable
                                                  UI primitives

  Styling                 Tailwind CSS            Design tokens, layout,
                                                  responsive styling

  Icons                   Lucide                  Consistent interface
                                                  iconography

  Build tooling           Vite + pnpm             Frontend development
                                                  and build

  Database                SQLite                  Local persistent data

  Data access             SQLx                    Typed SQL queries and
                                                  migrations

  Serialization           Serde                   Typed command payloads
                                                  and responses

  Validation              Rust domain validation  Authoritative business
                                                  validation

  Testing                 Rust tests + frontend   Domain, integration,
                          tests                   and UI behavior
  -----------------------------------------------------------------------

**Why this stack?**

-   Rust provides memory safety and strong performance for core business
    logic.
-   Tauri provides a lightweight desktop application shell.
-   React and shadcn/ui provide a mature path to a polished, modern
    desktop interface.
-   SQLite makes the initial product easy to install and operate
    offline.
-   SQLx keeps database access explicit and testable.

Do not build the frontend UI directly in Rust just to use Rust
everywhere. The React/shadcn ecosystem is the practical choice for the
desired interface.

### Suggested supporting tools

-   Formatting and linting: `rustfmt`, `clippy`, ESLint, Prettier.
-   Frontend forms: React Hook Form + Zod for UI feedback; repeat
    authoritative validation in Rust.
-   Tables: TanStack Table.
-   Charts: choose a lightweight React chart library only when reports
    need it.
-   Date handling: use explicit date types and avoid ambiguous
    local-time conversions.
-   Packaging: Tauri bundler for supported operating systems.
-   CI: GitHub Actions for formatting, linting, tests, and build checks.

Pin dependency versions and review security advisories before upgrades.

------------------------------------------------------------------------

## 4. High-Level Architecture

``` text
+------------------------------------------------------+
|                  VELTRIX DESKTOP                     |
+------------------------------------------------------+
|                 React + TypeScript                   |
|                                                      |
|  Dashboard | Sales | Purchases | Banking | Reports   |
|  shadcn/ui | Tailwind | TanStack Table | Forms       |
+--------------------------+---------------------------+
                           |
                    Tauri Commands
                    Typed DTOs
                           |
+--------------------------v---------------------------+
|                    Rust Application                  |
|                                                      |
|  Command/API Layer                                   |
|       |                                              |
|  Application Services                                |
|       |                                              |
|  Domain Layer                                        |
|  Accounting | Invoicing | Payments | Reporting       |
|       |                                              |
|  Repository / SQLx Layer                             |
+--------------------------+---------------------------+
                           |
+--------------------------v---------------------------+
|                       SQLite                         |
|                                                      |
|  Migrations | Constraints | Indexes | Transactions   |
+------------------------------------------------------+
```

### Architectural boundaries

-   **Frontend:** Presentation and user interaction. It must not be the
    authority for accounting calculations.
-   **Tauri commands:** A narrow, typed boundary between frontend and
    Rust. Expose only necessary operations.
-   **Application services:** Coordinate use cases, transactions,
    permissions, and repositories.
-   **Domain:** Own accounting rules, money calculations, posting rules,
    and invariants. Avoid UI dependencies.
-   **Persistence:** SQLx repositories and migrations. Keep SQL explicit
    and parameterized.

Do not expose arbitrary SQL execution to the frontend.

### Suggested Rust workspace

``` text
veltrix/
├── apps/
│   └── desktop/
│       ├── src/
│       ├── src-tauri/
│       │   ├── src/
│       │   ├── capabilities/
│       │   └── tauri.conf.json
│       └── package.json
├── crates/
│   ├── veltrix-domain/
│   ├── veltrix-application/
│   ├── veltrix-infrastructure/
│   └── veltrix-shared/
├── docs/
│   ├── architecture.md
│   ├── accounting-model.md
│   ├── database-schema.md
│   └── decisions/
├── ROADMAP.md
├── README.md
├── CONTRIBUTING.md
└── LICENSE
```

Adjust this structure to the actual repository. Do not create
unnecessary crates before there is a real boundary to justify them.

------------------------------------------------------------------------

## 5. Accounting Foundation --- Non-Negotiable Rules

Accounting correctness is the most important part of VELTRIX.

### Double-entry bookkeeping

Every posted journal entry must: - Contain at least two lines. - Have a
debit total equal to its credit total. - Reference valid accounts. - Use
the same transaction currency unless a deliberate multi-currency model
is implemented. - Be committed atomically. - Have a transaction date and
a unique identifier. - Be traceable to its source document when
applicable.

The system must reject an unbalanced entry.

### Money and precision

-   Never use floating-point types (`f32` or `f64`) for money.
-   Store monetary values as integer minor units where currency
    precision permits, or use an explicitly designed decimal
    representation.
-   Store currency codes explicitly (for example, USD or KHR).
-   Define rounding rules and currency precision centrally.
-   Never assume every currency has two decimal places.
-   Test large values, fractional values, rounding, and conversion
    boundaries.

### Posting and corrections

-   Draft documents can be edited.
-   Posted journal entries must not be silently edited or deleted.
-   Correct posted transactions using reversal and replacement or a
    documented adjustment workflow.
-   Keep timestamps, user/action metadata where available, and source
    references.
-   Preserve audit history.

### Accounting reports

Reports must be generated from posted accounting data, not from UI
totals or unverified document status.

Minimum reports: - General ledger. - Trial balance. - Profit and loss. -
Balance sheet. - Cash/bank activity. - Accounts receivable aging. -
Accounts payable aging.

### Accounting decisions to document before implementation

The agent must not guess these: - Supported currencies and precision. -
Fiscal year start and accounting periods. - Cash or accrual basis
reporting policy. - Tax configuration and inclusive/exclusive tax
behavior. - Whether negative inventory is allowed in a future inventory
module. - Document numbering and reset rules. - Date locking and period
closing behavior. - Multi-currency exchange-rate source and
realized/unrealized gain/loss policy.

For jurisdiction-specific tax or compliance requirements, obtain
qualified local accounting guidance before presenting the product as
compliant.

------------------------------------------------------------------------

## 6. Initial Data Model

Start with a normalized schema and document relationships before
implementing screens.

### Core tables

  Table                   Purpose
  ----------------------- ------------------------------------------------------------
  `companies`             Business/workspace profile
  `users`                 Local application users, if multi-user access is supported
  `accounts`              Chart of accounts
  `accounting_periods`    Fiscal and closing periods
  `journal_entries`       Journal entry header
  `journal_lines`         Debit/credit lines
  `customers`             Customer records
  `vendors`               Supplier records
  `items`                 Products and services
  `sales_invoices`        Sales invoice header
  `sales_invoice_lines`   Invoice line items
  `customer_payments`     Customer payment records
  `purchase_bills`        Vendor bill header
  `purchase_bill_lines`   Bill line items
  `vendor_payments`       Vendor payment records
  `bank_accounts`         Cash/bank account details
  `audit_events`          Auditable business actions
  `document_sequences`    Document numbering
  `app_settings`          Application and company settings

### Data model requirements

-   Use primary keys and foreign keys.
-   Add unique constraints for document numbers within their intended
    scope.
-   Add indexes for common filters: dates, account IDs, customer/vendor
    IDs, statuses, and document references.
-   Use explicit status values and valid state transitions.
-   Store timestamps in a consistent format, preferably UTC, and present
    dates in the user's configured locale/time zone.
-   Use migrations for every schema change.
-   Enable and verify SQLite foreign-key enforcement.
-   Use database transactions for multi-table accounting operations.
-   Design backup/restore before users depend on the database.

Do not add every possible field in advance. Build the smallest correct
model and evolve it through migrations.

------------------------------------------------------------------------

## 7. UI/UX Design System

The interface must look like a carefully designed professional desktop
product---not a generic AI-generated dashboard.

### Visual direction

-   Modern, calm, precise, and professional.
-   Desktop-first layout with responsive behavior where practical.
-   Neutral surfaces with one intentional accent color.
-   Strong typography hierarchy.
-   Clear spacing and alignment.
-   Dense data tables that remain readable.
-   Restrained use of shadows, borders, gradients, and decorative
    elements.
-   Consistent iconography using Lucide.

### Design tokens

Create centralized tokens for: - Background and foreground. - Surface
and elevated surface. - Primary/accent and accent foreground. - Muted
and muted foreground. - Border and input. - Destructive, success, and
warning states. - Sidebar and navigation. - Radius, spacing, typography,
and focus rings.

Use semantic tokens rather than hardcoding colors throughout components.
Support light and dark themes. Ensure contrast and focus visibility.

### Core application layout

``` text
+------------------------------------------------------+
| VELTRIX       Company: Example Co.       Search  User |
+-------------------+----------------------------------+
| Sidebar           | Page title                       |
|                   | Short useful page description    |
| Overview          |                                  |
| Sales             | Main content                     |
| Purchases         |                                  |
| Banking           | Tables / Forms / Reports         |
| Accounting        |                                  |
| Reports           |                                  |
| Settings          |                                  |
+-------------------+----------------------------------+
```

### Initial screens

1.  Welcome and company setup.
2.  Dashboard.
3.  Chart of accounts.
4.  Customer list and customer detail.
5.  Vendor list and vendor detail.
6.  Item/service list.
7.  Invoice list and invoice editor.
8.  Bill list and bill editor.
9.  Payment entry.
10. Journal entry editor.
11. General ledger.
12. Financial reports.
13. Settings and backup/restore.

### Dashboard guidance

Show useful, trustworthy information: - Cash/bank balance. -
Receivables. - Payables. - Income and expenses for a clearly stated
period. - Recent transactions. - Outstanding invoices.

Every metric must state its date range or as-of date. Do not use
fabricated sample metrics in production. Use clearly labeled demo data
only in previews or onboarding.

------------------------------------------------------------------------

## 8. 20 Ways to Unslop AI Designs

These are mandatory design-review principles for every screen and
component. Use them as a checklist, not as an excuse to add visual
decoration.

1.  **Delete filler badges.** Badges must communicate meaningful status
    or priority.
2.  **Drop redundant labels.** Do not repeat information already obvious
    from context.
3.  **Unitalicize random words.** Use italics only for a real semantic
    reason.
4.  **Mono only where needed.** Reserve monospace for codes, IDs,
    amounts when appropriate, and technical values.
5.  **Use a design system.** Reuse shared tokens, components, and
    interaction patterns.
6.  **Show the actual product.** Build real screens with realistic data
    structures, not decorative mock dashboards.
7.  **Enlarge the main feature.** Give the primary task or key content
    visual priority.
8.  **Group with spacing.** Use consistent spacing to express
    relationships and hierarchy.
9.  **Make headlines specific.** Prefer "Outstanding invoices" over
    vague headings like "Your overview."
10. **Emphasize the CTA.** Make the primary action obvious without
    making every button loud.
11. **Add an accent colour.** Use one deliberate accent color
    consistently.
12. **Keep icons consistent.** Use Lucide icons with consistent size,
    stroke, and meaning.
13. **Remove embellishments.** Avoid unnecessary gradients, glass
    effects, floating decorations, and ornamental shapes.
14. **Inner radius = outer radius − padding.** Keep nested corner radii
    visually coherent.
15. **Improve text contrast.** Secondary text must remain readable;
    never use faint gray for important information.
16. **Wrap headlines properly.** Avoid awkward line breaks and cramped
    title layouts.
17. **Align by eye, not pixels.** Prioritize optical balance and visual
    rhythm.
18. **Use tabular nums.** Align financial amounts and numeric columns
    using tabular figures.
19. **Add loading states.** Use skeletons or clear progress indicators
    for real asynchronous work.
20. **Animate useful feedback.** Use restrained motion for confirmation,
    state changes, and navigation---not decoration.

### Design review checklist

Before marking a screen complete, verify: - \[ \] No meaningless badges
or duplicate labels. - \[ \] One clear primary action. - \[ \]
Consistent design tokens and component variants. - \[ \] Consistent icon
set and sizing. - \[ \] Financial values use tabular numerals and align
correctly. - \[ \] Good contrast in both themes. - \[ \] Loading, empty,
error, and success states exist. - \[ \] Forms explain validation errors
near the relevant field. - \[ \] Tables support useful sorting,
filtering, and empty states. - \[ \] No fake metrics, fake
notifications, or non-functional controls. - \[ \] Keyboard focus and
basic accessibility work. - \[ \] Motion communicates useful feedback
and respects reduced-motion preferences.

------------------------------------------------------------------------

## 9. Security, Privacy, and Reliability

-   Keep Tauri capabilities and permissions minimal.
-   Do not expose filesystem, shell, or database capabilities
    unnecessarily.
-   Validate every command input in Rust.
-   Use parameterized SQL queries.
-   Avoid logging financial details or personal data.
-   Store secrets using an appropriate OS credential facility if secrets
    are introduced.
-   Make telemetry opt-in, clearly disclosed, and disabled by default.
-   Document local database encryption limitations and evaluate a
    suitable approach before claiming encrypted-at-rest protection.
-   Provide a backup workflow and test restoration, not only backup
    creation.
-   Use atomic file replacement and safe handling for backup exports.
-   Protect against corrupted, incomplete, or incompatible database
    migrations.
-   Keep dependency updates and security advisories in the maintenance
    process.

A local desktop application is not automatically secure simply because
it uses Rust.

------------------------------------------------------------------------

## 10. Development Roadmap

Build sequentially. Each phase should produce a working, reviewable
result.

### Phase 0 --- Repository and product foundation

**Goals** - Confirm product scope and initial platform targets. - Create
repository structure. - Initialize Tauri 2, Rust, React, TypeScript,
Vite, Tailwind, and shadcn/ui. - Add formatting, linting, and CI
checks. - Create architecture and accounting decision documents.

**Acceptance criteria** - Desktop app starts locally. - Frontend and
Rust command boundary works. - CI runs formatting, linting, and basic
tests. - README explains prerequisites and development commands.

### Phase 1 --- Design system and application shell

**Goals** - Define typography, color, spacing, radius, and semantic
tokens. - Build sidebar, top bar, page layout, navigation, and theme
switching. - Add reusable buttons, inputs, dialogs, dropdowns, tables,
and form patterns. - Create loading, empty, error, and success patterns.

**Acceptance criteria** - Navigation works. - Light and dark themes
work. - Shared components are reused instead of duplicated. - The shell
is polished without fake accounting data.

### Phase 2 --- Database and domain foundation

**Goals** - Add SQLite and SQLx. - Add migration management. - Implement
company setup and settings. - Implement accounts and accounting
periods. - Define money/currency types and domain errors. - Add
repository and application-service boundaries.

**Acceptance criteria** - Database initializes reliably. - Migrations
work on a fresh database and an existing test database. - Foreign keys
are enforced. - Money is never represented with binary floating point. -
Domain tests cover core invariants.

### Phase 3 --- Double-entry accounting engine

**Goals** - Implement journal entry creation and validation. - Implement
posting and reversal workflows. - Implement account balances and general
ledger queries. - Implement fiscal-period and date validation.

**Acceptance criteria** - Unbalanced entries cannot be posted. - Posted
entries cannot be silently modified or deleted. - Reversal entries
preserve traceability. - Multi-line posting is atomic. - Tests cover
debit/credit equality, rounding, dates, and invalid account references.

### Phase 4 --- Sales and receivables

**Goals** - Customer management. - Item/service management. - Invoice
drafts and posting. - Customer payments and payment allocation. -
Receivables balances and aging.

**Acceptance criteria** - Invoice totals are calculated by the domain
layer. - Posting an invoice creates the correct journal impact. -
Payments can be allocated and outstanding balances update correctly. -
Draft and posted states are distinct. - Tests cover partial payments,
full payments, rounding, and invalid transitions.

### Phase 5 --- Purchases and payables

**Goals** - Vendor management. - Purchase bills. - Vendor payments and
allocation. - Payables balances and aging.

**Acceptance criteria** - Bill posting creates the correct journal
impact. - Vendor payments reduce outstanding balances correctly. -
Partial and full payments are tested. - Invalid state transitions are
rejected.

### Phase 6 --- Reports and dashboard

**Goals** - General ledger. - Trial balance. - Profit and loss. -
Balance sheet. - Cash/bank activity. - Receivable and payable aging. -
Dashboard backed by actual posted data.

**Acceptance criteria** - Reports reconcile with the underlying
ledger. - Date filters and as-of dates are explicit. - Debit and credit
totals reconcile. - Report calculations are covered by integration
tests. - Export behavior is documented and tested.

### Phase 7 --- Backup, restore, and release hardening

**Goals** - Create backup and restore workflows. - Add safe application
upgrades and database migration handling. - Improve error reporting and
diagnostics. - Package desktop builds for the supported operating
systems. - Write installation, upgrade, backup, and recovery
documentation.

**Acceptance criteria** - A backup can be restored into a working
database. - Failed restore does not destroy the original data. - Fresh
installation and upgrade paths are tested. - Release builds are
reproducible through documented CI steps. - Known limitations are
documented.

### Phase 8 --- Public open-source release

**Goals** - Publish source code and contribution guidelines. - Add issue
templates and a security reporting policy. - Add screenshots and a
product demo using clearly identified demo data. - Publish release notes
and versioning policy. - Collect feedback and prioritize fixes.

**Acceptance criteria** - License is present and dependencies are
reviewed for compatibility. - README includes installation and build
instructions. - Contributors can run tests locally. - Release artifacts
and checksums are published where supported.

### Future modules --- Only after the accounting MVP is stable

-   Inventory and stock movements.
-   Purchase orders and sales orders.
-   Point of sale.
-   Payroll.
-   Multi-currency accounting.
-   Tax configuration and jurisdiction-specific reports.
-   Import/export integrations.
-   Optional encrypted backup synchronization.
-   Plugin and extension system.
-   Multi-user and role-based access.

------------------------------------------------------------------------

## 11. Testing Strategy

### Rust unit tests

Test: - Money arithmetic and rounding. - Debit/credit balancing. -
Posting and reversal rules. - Account validation. - Invoice and bill
calculations. - Payment allocation. - Period restrictions. - Report
calculations.

### Database integration tests

Test: - Fresh migrations. - Foreign-key constraints. - Atomic posting
and rollback. - Unique document numbers. - Repository queries. - Backup
and restore. - Upgrade from previous schema versions.

### Frontend tests

Test: - Form validation and error display. - Navigation. - Dialog and
confirmation behavior. - Loading, empty, success, and failure states. -
Table filtering and sorting. - Keyboard interaction for key workflows.

### End-to-end scenarios

At minimum, verify these complete flows:

1.  Create a company and chart of accounts.
2.  Create a customer and issue an invoice.
3.  Post the invoice and verify its ledger impact.
4.  Record a partial payment and verify the receivable balance.
5.  Record the remaining payment and verify settlement.
6.  Create a vendor bill and pay it.
7.  Create a manual journal entry and reject an unbalanced entry.
8.  Generate trial balance, profit and loss, and balance sheet.
9.  Back up the company database and restore it successfully.

------------------------------------------------------------------------

## 12. AI Agent Working Protocol

For every implementation task:

1.  Inspect the repository and relevant documentation.
2.  Identify the current milestone and acceptance criteria.
3.  Propose a short implementation plan.
4.  Implement only the agreed scope.
5.  Add or update tests.
6.  Run formatter, linter, tests, and relevant build checks.
7.  Report changed files, commands executed, results, and known
    limitations.
8.  Update the roadmap only when progress is verified.

### Avoid these failure patterns

-   Generating a huge application in one response.
-   Building a decorative dashboard before the accounting model exists.
-   Putting accounting calculations in React components.
-   Using floating-point numbers for currency.
-   Treating invoices as the ledger itself.
-   Allowing posted records to be edited without an audit trail.
-   Adding non-functional buttons or fake interactions.
-   Creating abstractions without a real need.
-   Adding cloud services before the local-first MVP works.
-   Claiming tax or legal compliance without validated requirements.

------------------------------------------------------------------------

## 13. First Task for the AI Agent

Start with **Phase 0 only**.

First inspect the repository and report: - Existing files and project
state. - Whether a Rust or frontend project already exists. - Available
development tools and versions. - Any blockers or compatibility
concerns.

Then propose the exact setup plan for Tauri 2 + Rust + React +
TypeScript + Vite + Tailwind + shadcn/ui.

Do not implement accounting features yet. Wait for approval before
making large structural changes.

------------------------------------------------------------------------

## 14. Product Definition

**Name:** VELTRIX\
**Desktop product:** VELTRIX Desktop\
**Short description:** Free, open-source desktop accounting software for
individuals and small businesses.\
**Tagline:** Your finances. Your control.\
**Core promise:** Reliable accounting, local control, and a modern
interface---without subscription fees.

> Build a trustworthy accounting product, not just a dashboard that
> looks like one.
