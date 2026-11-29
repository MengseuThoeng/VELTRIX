import { useCallback, useEffect, useMemo, useState } from "react";
import { BookOpen, PlusCircle } from "lucide-react";
import { api, type Account } from "@/lib/api";
import { EmptyState } from "@/components/patterns/empty-state";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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

interface ChartOfAccountsViewProps {
  hasCompany: boolean;
  searchQuery: string;
  onAccountsChanged: () => void;
  embedded?: boolean;
}

export function ChartOfAccountsView({
  hasCompany,
  searchQuery,
  onAccountsChanged,
  embedded = false,
}: ChartOfAccountsViewProps) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [typeFilter, setTypeFilter] = useState<string>("all");
  const [sortAsc, setSortAsc] = useState(true);

  const [createOpen, setCreateOpen] = useState(false);
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [accountType, setAccountType] = useState("expense");
  const [description, setDescription] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [codeError, setCodeError] = useState<string | undefined>();
  const [nameError, setNameError] = useState<string | undefined>();
  const [saving, setSaving] = useState(false);

  const loadAccounts = useCallback(async () => {
    if (!hasCompany) return;
    setLoading(true);
    setError(null);
    try {
      const data = await api.listAccounts();
      setAccounts(data);
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load chart of accounts.");
    } finally {
      setLoading(false);
    }
  }, [hasCompany]);

  useEffect(() => {
    loadAccounts();
  }, [loadAccounts]);

  const filteredAccounts = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return accounts
      .filter((a) => (typeFilter === "all" ? true : a.accountType === typeFilter))
      .filter((a) =>
        q
          ? a.code.toLowerCase().includes(q) ||
            a.name.toLowerCase().includes(q) ||
            (a.description ?? "").toLowerCase().includes(q)
          : true,
      )
      .sort((a, b) =>
        sortAsc ? a.code.localeCompare(b.code) : b.code.localeCompare(a.code),
      );
  }, [accounts, searchQuery, typeFilter, sortAsc]);

  const handleCreateAccount = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanCode = code.trim();
    const cleanName = name.trim();
    let hasErr = false;

    if (!cleanCode) {
      setCodeError("Account code is required.");
      hasErr = true;
    } else {
      setCodeError(undefined);
    }

    if (!cleanName) {
      setNameError("Account name is required.");
      hasErr = true;
    } else {
      setNameError(undefined);
    }

    if (hasErr) return;

    setSaving(true);
    setFormError(null);
    try {
      await api.createAccount({
        code: cleanCode,
        name: cleanName,
        accountType,
        description: description.trim() || undefined,
      });
      setCode("");
      setName("");
      setDescription("");
      setCreateOpen(false);
      await loadAccounts();
      onAccountsChanged();
    } catch (err) {
      setFormError(typeof err === "string" ? err : "Could not create account.");
    } finally {
      setSaving(false);
    }
  };

  const handleToggleActive = async (acct: Account) => {
    setError(null);
    try {
      await api.toggleAccountActive(acct.id, !acct.isActive);
      await loadAccounts();
      onAccountsChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to update account status.");
    }
  };

  if (!hasCompany) {
    return (
      <div>
        <PageHeader
          title="Chart of Accounts"
          description="Asset, liability, equity, revenue, and expense accounts"
        />
        <EmptyState
          icon={BookOpen}
          title="Company workspace required"
          description="Create your company workspace in Overview first to generate the starter Chart of Accounts."
        />
      </div>
    );
  }

  return (
    <div>
      {!embedded && (
        <PageHeader
          title="Chart of Accounts"
          description="Manage ledger accounts, normal balances, and active statuses"
          actions={
            <Button size="sm" onClick={() => setCreateOpen(true)}>
              <PlusCircle className="size-4" />
              <span>Add Account</span>
            </Button>
          }
        />
      )}

      {error && (
        <Alert variant="destructive" className="mb-4" title="Error">
          {error}
        </Alert>
      )}

      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <span className="text-xs font-medium text-muted-foreground">Type:</span>
          <div className="w-44">
            <Select
              aria-label="Filter by account type"
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value)}
            >
              <option value="all">All Types ({accounts.length})</option>
              <option value="asset">Asset</option>
              <option value="liability">Liability</option>
              <option value="equity">Equity</option>
              <option value="revenue">Revenue</option>
              <option value="expense">Expense</option>
            </Select>
          </div>
        </div>
        <div className="flex items-center gap-3">
          <span className="text-xs text-muted-foreground">
            Showing {filteredAccounts.length} of {accounts.length} accounts
          </span>
          {embedded && (
            <Button size="sm" onClick={() => setCreateOpen(true)}>
              <PlusCircle className="size-4" />
              <span>Add Account</span>
            </Button>
          )}
        </div>
      </div>

      {loading ? (
        <LoadingSkeleton rows={6} />
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead
                sortDirection={sortAsc ? "asc" : "desc"}
                onSort={() => setSortAsc((prev) => !prev)}
              >
                Code
              </TableHead>
              <TableHead>Account Name</TableHead>
              <TableHead>Type</TableHead>
              <TableHead>Normal Balance</TableHead>
              <TableHead>Status</TableHead>
              <TableHead className="text-right">Action</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {filteredAccounts.length === 0 ? (
              <TableRow>
                <TableCell colSpan={6} className="py-8 text-center text-muted-foreground">
                  No accounts match your filter.
                </TableCell>
              </TableRow>
            ) : (
              filteredAccounts.map((acct) => (
                <TableRow key={acct.id}>
                  <TableCell className="font-mono text-xs font-semibold">{acct.code}</TableCell>
                  <TableCell>
                    <div className="font-medium">{acct.name}</div>
                    {acct.description && (
                      <div className="text-xs text-muted-foreground">{acct.description}</div>
                    )}
                  </TableCell>
                  <TableCell className="capitalize">{acct.accountType}</TableCell>
                  <TableCell className="capitalize text-muted-foreground">
                    {acct.normalBalance}
                  </TableCell>
                  <TableCell>
                    <Badge variant={acct.isActive ? "success" : "neutral"}>
                      {acct.isActive ? "Active" : "Inactive"}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-right">
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => handleToggleActive(acct)}
                    >
                      {acct.isActive ? "Deactivate" : "Activate"}
                    </Button>
                  </TableCell>
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      )}

      <Dialog
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        title="Add Ledger Account"
        description="Account codes must be unique within your company."
      >
        <form onSubmit={handleCreateAccount} className="space-y-4">
          {formError && <Alert variant="destructive">{formError}</Alert>}

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <FormField id="acct-code" label="Account Code" required error={codeError}>
              <Input
                id="acct-code"
                value={code}
                hasError={Boolean(codeError)}
                onChange={(e) => {
                  setCode(e.target.value);
                  if (codeError) setCodeError(undefined);
                }}
                placeholder="e.g. 6300"
              />
            </FormField>

            <FormField id="acct-type" label="Account Type" required>
              <Select
                id="acct-type"
                value={accountType}
                onChange={(e) => setAccountType(e.target.value)}
              >
                <option value="asset">Asset (Debit)</option>
                <option value="liability">Liability (Credit)</option>
                <option value="equity">Equity (Credit)</option>
                <option value="revenue">Revenue (Credit)</option>
                <option value="expense">Expense (Debit)</option>
              </Select>
            </FormField>
          </div>

          <FormField id="acct-name" label="Account Name" required error={nameError}>
            <Input
              id="acct-name"
              value={name}
              hasError={Boolean(nameError)}
              onChange={(e) => {
                setName(e.target.value);
                if (nameError) setNameError(undefined);
              }}
              placeholder="e.g. Marketing & Advertising"
            />
          </FormField>

          <FormField id="acct-desc" label="Description">
            <Input
              id="acct-desc"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional usage notes..."
            />
          </FormField>

          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" variant="outline" size="sm" onClick={() => setCreateOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" size="sm" disabled={saving}>
              {saving ? "Saving..." : "Create Account"}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
