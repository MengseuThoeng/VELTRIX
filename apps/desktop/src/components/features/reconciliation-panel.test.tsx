import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Account, ReconciliationWorkspace } from "@/lib/api";
import { ReconciliationPanel } from "./reconciliation-panel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockedInvoke = vi.mocked(invoke);

const bank: Account = {
  id: "a1",
  code: "1010",
  name: "Bank",
  accountType: "asset",
  normalBalance: "debit",
  description: null,
  isSystem: true,
  isActive: true,
};

function workspace(cleared: boolean, difference: string): ReconciliationWorkspace {
  return {
    reconciliation: {
      id: "r1",
      accountId: "a1",
      statementDate: "2026-12-31",
      endingBalance: "100.00",
      status: "draft",
      completedAt: null,
    },
    openingBalance: "0.00",
    clearedTotal: cleared ? "100.00" : "0.00",
    difference,
    canComplete: difference === "0.00",
    lines: [
      {
        journalLineId: "l1",
        entryNumber: "JE-2026-0001",
        entryDate: "2026-12-01",
        memo: "Customer deposit",
        amount: "100.00",
        cleared,
      },
    ],
  };
}

describe("ReconciliationPanel", () => {
  beforeEach(() => mockedInvoke.mockReset());

  it("starts a reconciliation, ticks a line and enables Complete at zero difference", async () => {
    let cleared = false;
    mockedInvoke.mockImplementation(async (cmd: string) => {
      switch (cmd) {
        case "list_accounts":
          return [bank];
        case "list_reconciliations":
          return [];
        case "start_reconciliation":
          return workspace(false, "100.00");
        case "set_reconciliation_line_cleared":
          cleared = true;
          return workspace(true, "0.00");
        default:
          return undefined;
      }
    });
    const user = userEvent.setup();
    render(<ReconciliationPanel currencySymbol="$" />);

    await screen.findByText(/No reconciliations yet/i);
    await user.type(screen.getByLabelText(/statement ending balance/i), "100.00");
    await user.click(screen.getByRole("button", { name: /start reconciliation/i }));

    const complete = await screen.findByRole("button", { name: /complete/i });
    expect(complete).toBeDisabled();

    await user.click(screen.getByLabelText(/clear JE-2026-0001/i));
    await waitFor(() => expect(cleared).toBe(true));
    await waitFor(() => expect(screen.getByRole("button", { name: /complete/i })).toBeEnabled());
  });

  it("surfaces backend errors", async () => {
    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "list_accounts") return [bank];
      if (cmd === "list_reconciliations") return [];
      if (cmd === "start_reconciliation") throw "Only asset accounts can be reconciled";
      return undefined;
    });
    const user = userEvent.setup();
    render(<ReconciliationPanel currencySymbol="$" />);
    await screen.findByText(/No reconciliations yet/i);
    await user.type(screen.getByLabelText(/statement ending balance/i), "5");
    await user.click(screen.getByRole("button", { name: /start reconciliation/i }));
    expect(await screen.findByText(/Only asset accounts/)).toBeInTheDocument();
  });
});
