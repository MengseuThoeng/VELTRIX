import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Account, RecurringTemplate } from "@/lib/api";
import { RecurringTemplatesView } from "./recurring-templates-view";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockedInvoke = vi.mocked(invoke);

const account: Account = {
  id: "a1",
  code: "4000",
  name: "Sales",
  accountType: "revenue",
  normalBalance: "credit",
  description: null,
  isSystem: true,
  isActive: true,
};

const template: RecurringTemplate = {
  id: "t1",
  kind: "invoice",
  name: "Retainer",
  partyId: "c1",
  frequency: "monthly",
  nextRunDate: "2026-12-01",
  endDate: null,
  dueDays: 14,
  isActive: true,
  lastGeneratedOn: null,
  lineCount: 1,
};

describe("RecurringTemplatesView", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it("lists templates for its kind only and states drafts are never auto-posted", async () => {
    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "list_recurring_templates") {
        return [template, { ...template, id: "t2", kind: "bill", name: "Rent" }];
      }
      return undefined;
    });
    render(
      <RecurringTemplatesView
        kind="invoice"
        parties={[{ id: "c1", name: "Bright Co" }]}
        accounts={[account]}
        onGenerated={vi.fn()}
      />,
    );
    expect(await screen.findByText("Retainer")).toBeInTheDocument();
    expect(screen.queryByText("Rent")).toBeNull();
    expect(screen.getByText("Bright Co")).toBeInTheDocument();
    expect(screen.getByText(/nothing is\s+posted automatically/i)).toBeInTheDocument();
  });

  it("generates due drafts using the local date and reports the result", async () => {
    mockedInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "list_recurring_templates") return [template];
      if (cmd === "generate_due_recurring") {
        return {
          created: [
            { templateName: "Retainer", kind: "invoice", documentNumber: "INV-2026-0007", documentDate: "2026-12-01" },
          ],
          errors: [],
        };
      }
      return undefined;
    });
    const onGenerated = vi.fn();
    const user = userEvent.setup();
    render(
      <RecurringTemplatesView
        kind="invoice"
        parties={[{ id: "c1", name: "Bright Co" }]}
        accounts={[account]}
        onGenerated={onGenerated}
      />,
    );
    await screen.findByText("Retainer");
    await user.click(screen.getByRole("button", { name: /generate due drafts/i }));
    await waitFor(() => expect(onGenerated).toHaveBeenCalled());
    expect(screen.getByText(/INV-2026-0007/)).toBeInTheDocument();
    const call = mockedInvoke.mock.calls.find((c) => c[0] === "generate_due_recurring");
    expect((call?.[1] as { today: string }).today).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });
});
