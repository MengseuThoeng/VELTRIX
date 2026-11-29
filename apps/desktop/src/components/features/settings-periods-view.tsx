import { useCallback, useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { Archive, Download, Lock, RefreshCw, RotateCcw, ShieldCheck } from "lucide-react";
import {
  api,
  type AccountingPeriod,
  type BackupFile,
  type Company,
  type DatabaseDiagnostics,
} from "@/lib/api";
import { FormField } from "@/components/patterns/form-field";
import { LoadingSkeleton } from "@/components/patterns/loading-state";
import { PageHeader } from "@/components/patterns/page-header";
import { Alert } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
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

interface SettingsPeriodsViewProps {
  theme: "light" | "dark";
  onChangeTheme: (theme: "light" | "dark") => void;
  company: Company | null;
  onRefreshEngine: () => void;
  onPeriodsChanged: () => void;
}

export function SettingsPeriodsView({
  theme,
  onChangeTheme,
  company,
  onRefreshEngine,
  onPeriodsChanged,
}: SettingsPeriodsViewProps) {
  const [periods, setPeriods] = useState<AccountingPeriod[]>([]);
  const [backups, setBackups] = useState<BackupFile[]>([]);
  const [diagnostics, setDiagnostics] = useState<DatabaseDiagnostics | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [backupNotice, setBackupNotice] = useState<string | null>(null);
  const [backingUp, setBackingUp] = useState(false);

  const [periodToClose, setPeriodToClose] = useState<AccountingPeriod | null>(null);
  const [closing, setClosing] = useState(false);

  const [restoreTargetPath, setRestoreTargetPath] = useState<string | null>(null);
  const [customRestorePath, setCustomRestorePath] = useState("");
  const [restoring, setRestoring] = useState(false);

  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [availableUpdate, setAvailableUpdate] = useState<Update | null>(null);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);

  const handleCheckForUpdates = async () => {
    setCheckingUpdate(true);
    setError(null);
    setUpdateStatus(null);
    try {
      const update = await check();
      if (update) {
        setAvailableUpdate(update);
        setUpdateStatus(`Version ${update.version} is available.`);
      } else {
        setAvailableUpdate(null);
        setUpdateStatus("You are running the latest version.");
      }
    } catch (err) {
      setUpdateStatus(
        typeof err === "string"
          ? err
          : "Unable to check for updates (requires desktop runtime & internet access).",
      );
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (!availableUpdate) return;
    setInstallingUpdate(true);
    setError(null);
    try {
      await availableUpdate.downloadAndInstall();
      await relaunch();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to install update.");
      setInstallingUpdate(false);
    }
  };

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [backupList, diag] = await Promise.all([
        api.listBackups().catch(() => []),
        api.getDiagnosticsInfo().catch(() => null),
      ]);
      setBackups(Array.isArray(backupList) ? backupList : []);
      setDiagnostics(diag);
      if (company) {
        const periodList = await api.listPeriods();
        setPeriods(Array.isArray(periodList) ? periodList : []);
      } else {
        setPeriods([]);
      }
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to load settings data.");
    } finally {
      setLoading(false);
    }
  }, [company]);

  useEffect(() => {
    loadData();
  }, [loadData]);

  const handleConfirmClose = async () => {
    if (!periodToClose) return;
    setClosing(true);
    setError(null);
    try {
      await api.closePeriod(periodToClose.id);
      setPeriodToClose(null);
      await loadData();
      onPeriodsChanged();
    } catch (err) {
      setError(typeof err === "string" ? err : "Could not close accounting period.");
    } finally {
      setClosing(false);
    }
  };

  const handleCreateBackup = async () => {
    setBackingUp(true);
    setError(null);
    setBackupNotice(null);
    try {
      const created = await api.createBackup();
      setBackupNotice(`Created verified backup: ${created.fileName} (${created.sizeBytes} bytes)`);
      await loadData();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to create SQLite backup.");
    } finally {
      setBackingUp(false);
    }
  };

  const handleConfirmRestore = async () => {
    if (!restoreTargetPath) return;
    setRestoring(true);
    setError(null);
    setBackupNotice(null);
    try {
      await api.restoreBackup(restoreTargetPath);
      setRestoreTargetPath(null);
      setCustomRestorePath("");
      setBackupNotice("Database restored and integrity-verified successfully.");
      await loadData();
      onRefreshEngine();
    } catch (err) {
      setError(typeof err === "string" ? err : "Restore failed; original database preserved.");
    } finally {
      setRestoring(false);
    }
  };

  return (
    <div className="max-w-4xl space-y-6">
      <PageHeader
        title="Settings, Backup & Accounting Periods"
        description="Manage workspace preferences, verified SQLite backups, diagnostics, and fiscal period locks"
      />

      {error && (
        <Alert variant="destructive" title="Operation Failed">
          {error}
        </Alert>
      )}
      {backupNotice && (
        <Alert variant="success" title="Backup & Restore">
          {backupNotice}
        </Alert>
      )}

      <div className="grid grid-cols-1 gap-6 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-sm font-semibold text-foreground">Appearance</CardTitle>
          </CardHeader>
          <CardContent>
            <FormField
              id="theme-select"
              label="Color Theme"
              hint="Applies immediately across the desktop workspace."
            >
              <Select
                id="theme-select"
                value={theme}
                onChange={(e) => onChangeTheme(e.target.value as "light" | "dark")}
              >
                <option value="light">Light</option>
                <option value="dark">Dark</option>
              </Select>
            </FormField>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-sm font-semibold text-foreground">
              Database Diagnostics
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {diagnostics ? (
              <div className="space-y-1 font-mono text-xs text-muted-foreground">
                <div>Integrity: {diagnostics.integrityStatus.toUpperCase()}</div>
                <div>Migrations Applied: {diagnostics.appliedMigrationsCount}</div>
                <div>DB Size: {(diagnostics.databaseSizeBytes / 1024).toFixed(1)} KB</div>
                <div className="truncate" title={diagnostics.databasePath}>
                  Path: {diagnostics.databasePath}
                </div>
              </div>
            ) : (
              <p className="text-[13px] text-muted-foreground">
                Verify SQLite connection and Tauri IPC command boundary.
              </p>
            )}
            <Button variant="outline" size="sm" onClick={onRefreshEngine}>
              <RefreshCw className="size-3.5" />
              <span>Re-check Rust Engine</span>
            </Button>
          </CardContent>
        </Card>
      </div>

      {/* Backup & Restore Management */}
      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-3">
          <div className="flex items-center gap-2">
            <ShieldCheck className="size-4 text-primary" />
            <CardTitle className="text-sm font-semibold text-foreground">
              Backup & Safe Restore
            </CardTitle>
          </div>
          <Button size="sm" onClick={handleCreateBackup} disabled={backingUp}>
            <Archive className="size-3.5" />
            <span>{backingUp ? "Creating Snapshot..." : "Create Backup Snapshot"}</span>
          </Button>
        </CardHeader>
        <CardContent className="space-y-4">
          <p className="text-xs text-muted-foreground">
            Backups use atomic SQLite <span className="font-mono">VACUUM INTO</span> snapshots and
            pass integrity verification before replacing any active database. Failed restores
            preserve your original data.
          </p>

          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Backup File</TableHead>
                <TableHead>Created</TableHead>
                <TableHead numeric>Size</TableHead>
                <TableHead className="text-right">Action</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {backups.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={4} className="py-6 text-center text-muted-foreground">
                    No backup snapshots created yet.
                  </TableCell>
                </TableRow>
              ) : (
                backups.map((b) => (
                  <TableRow key={b.fullPath}>
                    <TableCell className="font-mono text-xs font-semibold">{b.fileName}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {b.createdAt.slice(0, 19)}Z
                    </TableCell>
                    <TableCell numeric>{(b.sizeBytes / 1024).toFixed(1)} KB</TableCell>
                    <TableCell className="text-right">
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => setRestoreTargetPath(b.fullPath)}
                      >
                        <RotateCcw className="size-3.5" />
                        <span>Restore</span>
                      </Button>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>

          <div className="flex flex-wrap items-end gap-2 border-t border-border pt-3">
            <div className="min-w-64 flex-1">
              <FormField id="custom-restore-path" label="Restore from Custom Backup Path">
                <Input
                  id="custom-restore-path"
                  value={customRestorePath}
                  onChange={(e) => setCustomRestorePath(e.target.value)}
                  placeholder="Enter full path to .db backup file..."
                />
              </FormField>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={!customRestorePath.trim()}
              onClick={() => setRestoreTargetPath(customRestorePath.trim())}
            >
              Verify & Restore Path
            </Button>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-4">
          <div>
            <CardTitle className="text-sm font-semibold text-foreground">
              Application Updates
            </CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">
              Check GitHub Releases for signed in-app updates without losing local SQLite data.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              disabled={checkingUpdate || installingUpdate}
              onClick={handleCheckForUpdates}
            >
              <RefreshCw className="size-3.5" />
              <span>{checkingUpdate ? "Checking..." : "Check for Updates"}</span>
            </Button>
            {availableUpdate && (
              <Button
                size="sm"
                disabled={installingUpdate}
                onClick={handleInstallUpdate}
              >
                <Download className="size-3.5" />
                <span>
                  {installingUpdate
                    ? "Installing..."
                    : `Install v${availableUpdate.version} & Restart`}
                </span>
              </Button>
            )}
          </div>
        </CardHeader>
        {updateStatus && (
          <CardContent>
            <p className="text-[13px] text-muted-foreground">{updateStatus}</p>
          </CardContent>
        )}
      </Card>

      {company && (
        <>
          <Card>
            <CardHeader>
              <CardTitle className="text-sm font-semibold text-foreground">
                Company Accounting Configuration
              </CardTitle>
            </CardHeader>
            <CardContent className="grid grid-cols-2 gap-4 text-[13px] sm:grid-cols-4">
              <div>
                <div className="text-xs text-muted-foreground">Base Currency</div>
                <div className="font-mono font-semibold">
                  {company.baseCurrency} ({company.currencyPrecision} dec)
                </div>
              </div>
              <div>
                <div className="text-xs text-muted-foreground">Reporting Basis</div>
                <div className="font-semibold capitalize">{company.reportingBasis}</div>
              </div>
              <div>
                <div className="text-xs text-muted-foreground">Tax Mode</div>
                <div className="font-semibold capitalize">{company.taxMode}</div>
              </div>
              <div>
                <div className="text-xs text-muted-foreground">Document Numbering</div>
                <div className="font-semibold">
                  {company.documentPrefixYearly ? "Yearly Prefix" : "Continuous"}
                </div>
              </div>
            </CardContent>
          </Card>

          <div>
            <h2 className="mb-3 text-sm font-semibold text-foreground">Accounting Periods</h2>
            {loading ? (
              <LoadingSkeleton rows={4} />
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Period</TableHead>
                    <TableHead>Fiscal Year</TableHead>
                    <TableHead>Start Date</TableHead>
                    <TableHead>End Date</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead className="text-right">Action</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {periods.map((p) => (
                    <TableRow key={p.id}>
                      <TableCell className="font-mono text-xs font-semibold">{p.name}</TableCell>
                      <TableCell className="tabular-nums">{p.fiscalYear}</TableCell>
                      <TableCell className="font-mono text-xs">{p.startDate}</TableCell>
                      <TableCell className="font-mono text-xs">{p.endDate}</TableCell>
                      <TableCell>
                        <Badge variant={p.status === "open" ? "success" : "neutral"}>
                          {p.status === "open" ? "Open" : "Closed"}
                        </Badge>
                      </TableCell>
                      <TableCell className="text-right">
                        {p.status === "open" ? (
                          <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setPeriodToClose(p)}
                          >
                            <Lock className="size-3.5" />
                            <span>Close Period</span>
                          </Button>
                        ) : (
                          <span className="text-xs text-muted-foreground">Locked</span>
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </div>
        </>
      )}

      {/* Close Period Dialog */}
      <Dialog
        open={Boolean(periodToClose)}
        onClose={() => setPeriodToClose(null)}
        title="Close Accounting Period"
        description="Hard-locking a period prevents posting any new or modified entries inside its date range."
      >
        {periodToClose && (
          <div className="space-y-4">
            <Alert variant="warning" title="Confirm Period Lock">
              You are closing period <strong>{periodToClose.name}</strong> (
              {periodToClose.startDate} to {periodToClose.endDate}). Corrections afterward must be
              posted as reversals in an open period.
            </Alert>
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setPeriodToClose(null)}
              >
                Cancel
              </Button>
              <Button
                type="button"
                variant="destructive"
                size="sm"
                disabled={closing}
                onClick={handleConfirmClose}
              >
                {closing ? "Closing..." : "Confirm Lock Period"}
              </Button>
            </div>
          </div>
        )}
      </Dialog>

      {/* Restore Backup Confirmation Dialog */}
      <Dialog
        open={Boolean(restoreTargetPath)}
        onClose={() => setRestoreTargetPath(null)}
        title="Restore Database Backup"
        description="Replaces the active workspace database after verifying SQLite integrity and migrations."
      >
        {restoreTargetPath && (
          <div className="space-y-4">
            <Alert variant="warning" title="Confirm Database Replacement">
              Restoring <span className="font-mono text-xs">{restoreTargetPath}</span> will replace
              your active ledger with the backup snapshot (a safety backup is created first).
            </Alert>
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setRestoreTargetPath(null)}
              >
                Cancel
              </Button>
              <Button
                type="button"
                variant="destructive"
                size="sm"
                disabled={restoring}
                onClick={handleConfirmRestore}
              >
                {restoring ? "Restoring..." : "Confirm Restore"}
              </Button>
            </div>
          </div>
        )}
      </Dialog>
    </div>
  );
}
