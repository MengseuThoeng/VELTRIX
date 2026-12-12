import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { CommandPalette } from "./command-palette";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue([]) }));

function setup(open = true) {
  const onClose = vi.fn();
  const onNavigate = vi.fn();
  const onToggleTheme = vi.fn();
  render(
    <CommandPalette
      open={open}
      onClose={onClose}
      onNavigate={onNavigate}
      onToggleTheme={onToggleTheme}
      hasWorkspace
    />,
  );
  return { onClose, onNavigate, onToggleTheme };
}

describe("CommandPalette", () => {
  it("renders nothing when closed", () => {
    setup(false);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("filters and runs a navigation command with Enter", async () => {
    const user = userEvent.setup();
    const { onNavigate, onClose } = setup();
    await user.type(screen.getByLabelText(/search commands/i), "reports");
    await user.keyboard("{Enter}");
    expect(onNavigate).toHaveBeenCalledWith("reports");
    expect(onClose).toHaveBeenCalled();
  });

  it("closes on Escape", async () => {
    const user = userEvent.setup();
    const { onClose } = setup();
    await user.type(screen.getByLabelText(/search commands/i), "{Escape}");
    expect(onClose).toHaveBeenCalled();
  });
});
