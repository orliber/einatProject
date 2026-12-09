// "איך את מפרשת ציונים": editing a wording in place. "ביטול" and Escape over what she typed ask
// first, as on the section's page. Every wording is invented.
import { configure, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { StyleOverview } from "../../ipc/client";
import { appApi, Host, serve } from "../../test/host";
import { Interpretations } from "./Interpretations";

configure({ asyncUtilTimeout: 5000 });

const o = {
  scored_measures: 1,
  interpretations: [{
    instrument_name: "WPPSI-IV", measure_name: "קידוד חיות",
    item: { id: "i1", instrument: "wppsi_iv", measure: "animal_coding", case: "ממוצע נמוך", text: "קושי בדוי במהירות העבודה.", support: 2, approved: true, enabled: true, edited: false },
  }],
} as unknown as StyleOverview;

async function open() {
  const served = await serve();
  const user = userEvent.setup();
  render(<Host app={appApi()}><Interpretations o={o} running={false} onRead={() => undefined} /></Host>);
  await user.click(screen.getByRole("button", { name: "עריכה" }));
  return { ...served, user, box: screen.getByRole("textbox", { name: "הפרשנות" }) };
}

describe("editing an interpretation", () => {
  it("unchanged, Escape closes the editor at once", async () => {
    const { user } = await open();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("textbox", { name: "הפרשנות" })).toBeNull();
  });

  it("over what she typed, “ביטול” and Escape ask first, and only “כן, לבטל” drops it", async () => {
    const { user, box, calls } = await open();
    await user.type(box, " בדוי");
    await user.keyboard("{Escape}");
    const group = () => screen.queryByRole("group", { name: "לבטל את העריכה?" });
    expect(group()).toHaveTextContent("לבטל את מה שכתבת כאן? הטקסט לא נשמר.");
    await user.keyboard("{Escape}");
    expect(group()).toBeNull();
    expect(box).toHaveValue("קושי בדוי במהירות העבודה. בדוי");
    await user.click(screen.getByRole("button", { name: "ביטול" }));
    await user.click(within(group() as HTMLElement).getByRole("button", { name: "להמשיך לערוך" }));
    expect(box).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "ביטול" }));
    await user.click(screen.getByRole("button", { name: "כן, לבטל" }));
    expect(screen.queryByRole("textbox", { name: "הפרשנות" })).toBeNull();
    expect(screen.getByText("קושי בדוי במהירות העבודה.")).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "update_interpretation")).toBe(false);
  });
});
