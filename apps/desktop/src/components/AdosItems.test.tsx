import { render, screen } from "@testing-library/react";
import { forgetKept } from "../kept";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { mockIPC } from "@tauri-apps/api/mocks";
import { AppContext, type AppApi } from "../App";
import { status } from "../test/fixtures";
import items from "../web/adosItems.json";
import { AdosItemsPanel, byArea } from "./AdosItems";

function api(notify = vi.fn()): AppApi {
  return { status: status(), go: vi.fn(), refresh: vi.fn(async () => undefined), notify, fail: (e) => e.message, lockNow: vi.fn(async () => undefined) };
}

describe("AdosItemsPanel", () => {
  it("groups the items under the three headings of the section", () => {
    expect(byArea(items).map(([title]) => title)).toEqual(["שפה ותקשורת", "אינטראקציה חברתית הדדית", "משחק והתנהגויות סטריאוטיפיות"]);
  });

  it("shows the sentence of the ending she picks, and adds only what she picked", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return cmd === "ados_items" ? items : 1;
    });
    const added = vi.fn(async () => undefined);
    const notify = vi.fn();
    const user = userEvent.setup();
    render(
      <QueryClientProvider client={new QueryClient()}>
        <AppContext.Provider value={api(notify)}>
          <AdosItemsPanel caseId="c1" onAdded={added} />
        </AppContext.Provider>
      </QueryClientProvider>,
    );
    await user.click(await screen.findByText("פריטי ADOS: לבחור משפטים קבועים"));
    const add = screen.getByRole("button", { name: "להוסיף לסעיף" });
    expect(add).toBeDisabled();
    await user.selectOptions(screen.getByLabelText("קשר עין"), "inconsistent");
    expect(screen.getByText(/אולם לא מתוכלל באופן עקבי/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "להוסיף לסעיף (1)" }));
    expect(calls).toContainEqual(["add_ados_paragraphs", { caseId: "c1", choices: [{ item: "eye_contact", option: "inconsistent" }] }]);
    expect(notify).toHaveBeenCalledWith("פסקה אחת נוספה לסעיף.");
    expect(added).toHaveBeenCalledTimes(1);
    expect(screen.getByLabelText("קשר עין")).toHaveValue("");
  });

  it("keeps her choices when she leaves the section and comes back (the panel goes and returns)", async () => {
    forgetKept("case:c2:ados:picked");
    forgetKept("case:c2:ados:open");
    mockIPC((cmd) => (cmd === "ados_items" ? items : 1));
    const user = userEvent.setup();
    const panel = () => (
      <QueryClientProvider client={new QueryClient()}>
        <AppContext.Provider value={api()}>
          <AdosItemsPanel caseId="c2" onAdded={vi.fn()} />
        </AppContext.Provider>
      </QueryClientProvider>
    );
    const first = render(panel());
    await user.click(await screen.findByText("פריטי ADOS: לבחור משפטים קבועים"));
    await user.selectOptions(screen.getByLabelText("קשר עין"), "inconsistent");
    first.unmount();
    render(panel());
    expect(await screen.findByLabelText("קשר עין")).toHaveValue("inconsistent");
    expect(screen.getByRole("button", { name: "להוסיף לסעיף (1)" })).toBeEnabled();
  });
});
