import { useState } from "react";
import { Building2 } from "lucide-react";
import { api, type WorkspaceOverview } from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";

interface CompanySetupProps {
  onComplete: (overview: WorkspaceOverview) => void;
}

const MONTHS = [
  { value: 1, label: "January (Calendar Year)" },
  { value: 2, label: "February" },
  { value: 3, label: "March" },
  { value: 4, label: "April" },
  { value: 5, label: "May" },
  { value: 6, label: "June" },
  { value: 7, label: "July" },
  { value: 8, label: "August" },
  { value: 9, label: "September" },
  { value: 10, label: "October" },
  { value: 11, label: "November" },
  { value: 12, label: "December" },
];

export function CompanySetup({ onComplete }: CompanySetupProps) {
  const [name, setName] = useState("");
  const [legalName, setLegalName] = useState("");
  const [baseCurrency, setBaseCurrency] = useState("USD");
  const [fiscalMonth, setFiscalMonth] = useState("1");
  const [nameError, setNameError] = useState<string | undefined>();
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [seedingDemo, setSeedingDemo] = useState(false);

  const handleLoadDemo = async () => {
    setSubmitError(null);
    setSeedingDemo(true);
    try {
      const overview = await api.seedDemoCompany();
      onComplete(overview);
    } catch (err) {
      setSubmitError(typeof err === "string" ? err : "Failed to load sample demo company.");
    } finally {
      setSeedingDemo(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanName = name.trim();
    if (!cleanName) {
      setNameError("Company name is required.");
      return;
    }
    setNameError(undefined);
    setSubmitError(null);
    setSubmitting(true);

    try {
      const overview = await api.setupCompany({
        name: cleanName,
        legalName: legalName.trim() || undefined,
        baseCurrency,
        fiscalYearStartMonth: Number(fiscalMonth),
      });
      onComplete(overview);
    } catch (err) {
      setSubmitError(typeof err === "string" ? err : "Failed to initialize company workspace.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Card className="max-w-2xl">
      <CardHeader className="border-b border-border pb-4">
        <div className="flex items-center gap-2.5">
          <Building2 className="size-5 text-primary" aria-hidden="true" />
          <CardTitle className="text-base font-semibold text-foreground">
            Initialize Company Workspace
          </CardTitle>
        </div>
        <p className="mt-1 text-[13px] text-muted-foreground">
          Configure your local SQLite ledger, base currency, and initial 12 monthly fiscal periods.
        </p>
      </CardHeader>

      <CardContent className="pt-5">
        <form onSubmit={handleSubmit} className="space-y-4">
          {submitError && (
            <Alert variant="destructive" title="Setup Error">
              {submitError}
            </Alert>
          )}

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <FormField id="company-name" label="Company / Workspace Name" required error={nameError}>
              <Input
                id="company-name"
                value={name}
                hasError={Boolean(nameError)}
                onChange={(e) => {
                  setName(e.target.value);
                  if (nameError) setNameError(undefined);
                }}
                placeholder="e.g. Acme Studio"
              />
            </FormField>

            <FormField
              id="company-legal-name"
              label="Legal Business Name"
              hint="Optional formal name for invoices and reports."
            >
              <Input
                id="company-legal-name"
                value={legalName}
                onChange={(e) => setLegalName(e.target.value)}
                placeholder="e.g. Acme Studio Co., Ltd."
              />
            </FormField>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <FormField
              id="company-currency"
              label="Base Currency"
              required
              hint="Precision is enforced centrally (USD=2 dec, KHR=0 dec)."
            >
              <Select
                id="company-currency"
                value={baseCurrency}
                onChange={(e) => setBaseCurrency(e.target.value)}
              >
                <option value="USD">USD — US Dollar ($)</option>
                <option value="KHR">KHR — Cambodian Riel (៛)</option>
                <option value="EUR">EUR — Euro (€)</option>
                <option value="GBP">GBP — British Pound (£)</option>
                <option value="CAD">CAD — Canadian Dollar (CA$)</option>
                <option value="AUD">AUD — Australian Dollar (A$)</option>
              </Select>
            </FormField>

            <FormField
              id="fiscal-start-month"
              label="Fiscal Year Start Month"
              required
              hint="Generates 12 consecutive monthly periods."
            >
              <Select
                id="fiscal-start-month"
                value={fiscalMonth}
                onChange={(e) => setFiscalMonth(e.target.value)}
              >
                {MONTHS.map((m) => (
                  <option key={m.value} value={m.value}>
                    {m.label}
                  </option>
                ))}
              </Select>
            </FormField>
          </div>

          <Alert variant="info" title="Confirmed Accounting Policies">
            <span className="text-xs">
              Reporting basis: <strong>Accrual</strong> · Tax pricing:{" "}
              <strong>Tax-Exclusive</strong> · Period locking: <strong>Hard Lock</strong> ·
              Document numbers: <strong>Yearly Prefix (e.g. INV-2026-0001)</strong>
            </span>
          </Alert>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
            <Button
              type="button"
              variant="outline"
              disabled={submitting || seedingDemo}
              onClick={handleLoadDemo}
            >
              {seedingDemo ? "Loading Sample Demo..." : "Load Sample Demo Company"}
            </Button>
            <Button type="submit" disabled={submitting || seedingDemo}>
              {submitting ? "Creating Workspace..." : "Create Company & Starter Accounts"}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  );
}
