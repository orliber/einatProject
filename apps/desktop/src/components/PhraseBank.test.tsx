import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { AppContext, type AppApi } from "../App";
import { status } from "../test/fixtures";
import type { BankGroup } from "../ipc/client";
import bank from "../web/phraseBank.json";
import { PhraseBankPanel, choicesOf } from "./PhraseBank";

const groups = bank as BankGroup[];

function api(notify = vi.fn()): AppApi {
  return { status: status(), go: vi.fn(), refresh: vi.fn(async () => undefined), notify, fail: (e) => e.message, lockNow: vi.fn(async () => undefined) };
}

function panel(sectionKey: string, added = vi.fn(async () => undefined), notify = vi.fn()) {
  return (
    <QueryClientProvider client={new QueryClient()}>
      <AppContext.Provider value={api(notify)}>
        <PhraseBankPanel caseId="c1" sectionKey={sectionKey} onAdded={added} />
      </AppContext.Provider>
    </QueryClientProvider>
  );
}

describe("PhraseBankPanel", () => {
  it("lists her picks in the bank's order, whatever order she picked them in", () => {
    const dsm = groups.filter((g) => g.section === "dsm");
    const picked = { "dsm_rest/closing": "asd", "dsm_opening/opening": "met_short" };
    expect(choicesOf(dsm, picked)).toEqual([
      { group: "dsm_opening", item: "opening", option: "met_short" },
      { group: "dsm_rest", item: "closing", option: "asd" },
    ]);
  });

  it("shows only the section's decisions, the sentence of what she picks, and adds only that", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return cmd === "phrase_bank" ? groups : 2;
    });
    const added = vi.fn(async () => undefined);
    const notify = vi.fn();
    const user = userEvent.setup();
    render(panel("dsm", added, notify));
    await user.click(await screen.findByText("הניסוחים שלי: לבחור נוסח קבוע"));
    expect(screen.queryByText("בנק ההמלצות")).not.toBeInTheDocument();
    const add = screen.getByRole("button", { name: "להוסיף לסעיף" });
    expect(add).toBeDisabled();
    await user.selectOptions(screen.getByLabelText("ההכרעה"), "not_met");
    expect(screen.getByText(/אינו עונה על הקריטריונים/)).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("תחומי עניין מוגבלים"), "not_met");
    await user.click(screen.getByRole("button", { name: "להוסיף לסעיף (2)" }));
    expect(calls).toContainEqual(["add_bank_paragraphs", {
      caseId: "c1", sectionKey: "dsm",
      choices: [
        { group: "dsm_opening", item: "opening", option: "not_met" },
        { group: "dsm_b", item: "interests", option: "not_met" },
      ],
    }]);
    expect(notify).toHaveBeenCalledWith("2 פסקאות נוספו לסעיף.");
    expect(added).toHaveBeenCalledTimes(1);
  });

  it("offers a decision with one wording as a box to tick", async () => {
    mockIPC((cmd) => (cmd === "phrase_bank" ? groups : 1));
    const user = userEvent.setup();
    render(panel("recommendations"));
    await user.click(await screen.findByText("הניסוחים שלי: לבחור נוסח קבוע"));
    await user.click(screen.getByLabelText("קבוצה חברתית"));
    expect(screen.getByText("קבוצת מיומנויות חברתיות.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "להוסיף לסעיף (1)" })).toBeEnabled();
  });

  it("shows nothing beside a section the bank has nothing for", async () => {
    mockIPC((cmd) => (cmd === "phrase_bank" ? groups : 1));
    const { container } = render(panel("signature"));
    await new Promise((r) => setTimeout(r, 20));
    expect(container).toBeEmptyDOMElement();
  });
});
