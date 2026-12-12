import { useCallback, useEffect, useRef, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { api } from "@/lib/api";

export interface UpdaterState {
  checking: boolean;
  installing: boolean;
  available: Update | null;
  status: string | null;
  error: string | null;
  /** Download progress 0-100, or null when unknown / not downloading. */
  progress: number | null;
  checkForUpdates: () => Promise<void>;
  installUpdate: () => Promise<void>;
}

/**
 * Shared updater state. Runs one silent check on launch; failures (offline,
 * non-desktop runtime) are ignored there and only surfaced for manual checks.
 */
export function useAppUpdater(): UpdaterState {
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [available, setAvailable] = useState<Update | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const launchChecked = useRef(false);

  const runCheck = useCallback(async (silent: boolean) => {
    setChecking(true);
    setError(null);
    if (!silent) setStatus(null);
    try {
      const update = await check();
      if (update) {
        setAvailable(update);
        setStatus(`Version ${update.version} is available.`);
      } else {
        setAvailable(null);
        if (!silent) setStatus("You are running the latest version.");
      }
    } catch (err) {
      if (!silent) {
        setStatus(
          typeof err === "string"
            ? err
            : "Unable to check for updates (requires desktop runtime & internet access).",
        );
      }
    } finally {
      setChecking(false);
    }
  }, []);

  useEffect(() => {
    if (launchChecked.current) return;
    launchChecked.current = true;
    void runCheck(true);
  }, [runCheck]);

  const installUpdate = useCallback(async () => {
    if (!available) return;
    setInstalling(true);
    setError(null);
    setProgress(null);
    try {
      setStatus("Creating a safety backup before updating...");
      try {
        await api.createBackup();
      } catch (err) {
        throw typeof err === "string"
          ? `Update cancelled: safety backup failed (${err}).`
          : "Update cancelled: safety backup failed.";
      }

      let total = 0;
      let received = 0;
      setStatus(`Downloading v${available.version}...`);
      await available.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
          setProgress(0);
        } else if (event.event === "Progress") {
          received += event.data.chunkLength;
          if (total > 0) setProgress(Math.min(100, Math.round((received / total) * 100)));
        } else if (event.event === "Finished") {
          setProgress(100);
          setStatus("Installing update...");
        }
      });
      await relaunch();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to install update.");
      setInstalling(false);
      setProgress(null);
    }
  }, [available]);

  return {
    checking,
    installing,
    available,
    status,
    error,
    progress,
    checkForUpdates: () => runCheck(false),
    installUpdate,
  };
}
