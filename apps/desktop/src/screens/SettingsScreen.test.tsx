// The settings over the demo core: every part opens from the side and passes the accessibility
// check, each kind of row saves and says so, and what she sees when the core refuses. Every
// name is invented.
import { configure, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { a11yViolations } from "../test/a11y";
import { status } from "../test/fixtures";
import { appApi, Host, serve, type Override } from "../test/host";
import { forgetSettingsDrafts, SEARCH_TARGETS, SettingsScreen } from "./SettingsScreen";
import { groupOf, searchSettings, SETTINGS_PANES, type SettingsPane } from "./settingsPanes";

configure({ asyncUtilTimeout: 5000 });
vi.setConfig({ testTimeout: 30_000 });

beforeEach(() => {
  // No daily update check from the top bar while the settings are tested.
  localStorage.setItem("dv.updateAuto", "off");
  forgetSettingsDrafts();
});
afterEach(() => localStorage.removeItem("dv.updateAuto"));

async function openSettings(over?: Override, pane?: SettingsPane, st = status()) {
  const served = await serve(over);
  const app = appApi({ status: st });
  const user = userEvent.setup();
  const view = render(<Host app={app}><SettingsScreen pane={pane} /></Host>);
  const nav = screen.getByRole("navigation", { name: "חלקי ההגדרות" });
  return { ...served, app, user, view, nav };
}

const paneTitle = () => document.querySelector(".settings-pane-title")?.textContent;

describe("settings", () => {
  it("every part opens from the side, is marked as the current one, and passes the accessibility check", async () => {
    const { user, nav, view } = await openSettings();
    for (const p of SETTINGS_PANES) {
      // A part inside a group (the clinic's) is reached by entering the group first, as on a Mac.
      const g = groupOf(p.id);
      if (g && !within(nav).queryByRole("button", { name: p.label })) await user.click(within(nav).getByRole("button", { name: g.label }));
      if (!g && within(nav).queryByRole("button", { name: /כל ההגדרות/ })) await user.click(within(nav).getByRole("button", { name: /כל ההגדרות/ }));
      await user.click(within(nav).getByRole("button", { name: p.label }));
      expect(paneTitle()).toBe(p.label);
      expect(within(nav).getByRole("button", { name: p.label })).toHaveAttribute("aria-current", "page");
      // Each part has its content (the report part once its details have loaded).
      await waitFor(() => expect(document.querySelectorAll(".settings-pane section").length).toBeGreaterThan(0));
      expect(await a11yViolations(view.container), p.label).toEqual([]);
    }
  });

  it("opens on the part it was sent to", async () => {
    const { nav } = await openSettings(undefined, "backup");
    expect(paneTitle()).toBe("גיבוי");
    expect(within(nav).getByRole("button", { name: "גיבוי" })).toHaveAttribute("aria-current", "page");
  });

  it("the gear opens the part she was in last, while the program is open (D-205)", async () => {
    const first = await openSettings();
    expect(paneTitle()).toBe("כללי");
    await first.user.click(within(first.nav).getByRole("button", { name: "הקליניקה" }));
    await first.user.click(within(first.nav).getByRole("button", { name: "פגישות ומחירים" }));
    first.view.unmount();
    // Opened again with no part named: where she was.
    const again = await openSettings();
    expect(paneTitle()).toBe("פגישות ומחירים");
    expect(within(again.nav).getByRole("button", { name: "פגישות ומחירים" })).toHaveAttribute("aria-current", "page");
  });

  it("a group is entered as on a Mac: its parts in the side, the way back, and where she is above the page", async () => {
    const { user, nav } = await openSettings(undefined, "report");
    await user.click(within(nav).getByRole("button", { name: "הקליניקה" }));
    expect(paneTitle()).toBe("יומן ושעות");
    expect(within(nav).queryByRole("button", { name: "גיבוי" })).toBeNull();
    expect(screen.getByRole("navigation", { name: "איפה את בהגדרות" })).toHaveTextContent("הגדרות › הקליניקה › יומן ושעות");
    await user.click(within(nav).getByRole("button", { name: "הודעות ותזכורות" }));
    expect(paneTitle()).toBe("הודעות ותזכורות");
    // Back: to the part she came from, with every part in the side again.
    await user.click(within(nav).getByRole("button", { name: /כל ההגדרות/ }));
    expect(paneTitle()).toBe("הדוח");
    expect(within(nav).getByRole("button", { name: "גיבוי" })).toBeInTheDocument();
    // Entering again opens the part of the group she was in last.
    await user.click(within(nav).getByRole("button", { name: "הקליניקה" }));
    expect(paneTitle()).toBe("הודעות ותזכורות");
    // The line above the page leads back too.
    await user.click(within(screen.getByRole("navigation", { name: "איפה את בהגדרות" })).getByRole("button", { name: "הגדרות" }));
    expect(paneTitle()).toBe("הדוח");
  });

  it("the search finds a setting by its name, also inside a part, and opens it", async () => {
    const { user, nav } = await openSettings();
    const search = within(nav).getByRole("searchbox", { name: "חיפוש בהגדרות" });
    await user.type(search, "חתימה");
    const found = within(nav).getByRole("list", { name: "מה שנמצא" });
    // One answer for each part: what matched, and where it is.
    expect(within(found).getAllByRole("button").map((b) => b.textContent)).toEqual(["חתימההדוח"]);
    await user.click(within(found).getByRole("button"));
    expect(paneTitle()).toBe("הדוח");
    expect(search).toHaveValue("");
    // Inside the clinic too, with the group on the way; Enter opens the first.
    await user.type(search, "מקומות{Enter}");
    expect(paneTitle()).toBe("פגישות ומחירים");
    // Nothing found says so, and Escape empties the box.
    await user.type(within(nav).getByRole("searchbox"), "ממממ");
    expect(within(nav).getByRole("status")).toHaveTextContent("לא נמצאה הגדרה כזו");
    await user.keyboard("{Escape}");
    expect(within(nav).getByRole("searchbox")).toHaveValue("");
  });

  it("the parts are reached from the keyboard", async () => {
    const { user, nav } = await openSettings();
    within(nav).getByRole("button", { name: "כללי" }).focus();
    await user.tab();
    expect(within(nav).getByRole("button", { name: "חיבור ל-AI" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(paneTitle()).toBe("חיבור ל-AI");
  });
});

describe("a row saves and says so", () => {
  it("her names are saved, split at the commas", async () => {
    const { user, calls, app } = await openSettings();
    const names = screen.getByLabelText("השמות שלך");
    expect(names).toHaveValue("רותם בדויה");
    await user.clear(names);
    await user.type(names, "רותם בדויה, ר. בדויה ,");
    await user.click(within(names.closest(".field") as HTMLElement).getByRole("button", { name: "שמירה" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("השמות נשמרו."));
    expect(calls.find((c) => c.cmd === "set_practitioner")?.args).toEqual({ names: ["רותם בדויה", "ר. בדויה"] });
    expect(app.refresh).toHaveBeenCalled();
  });

  it("“show me every request” is one switch that saves at once", async () => {
    const { user, calls, app } = await openSettings(undefined, "privacy");
    const sw = screen.getByRole("switch", { name: "להציג לי כל בקשה לפני שליחה" });
    expect(sw).toHaveAttribute("aria-checked", "false");
    sw.focus();
    await user.keyboard(" ");
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("כל בקשה תוצג לפני שליחה."));
    expect(calls.find((c) => c.cmd === "set_review_always")?.args).toEqual({ on: true });
  });

  it("the lock time is chosen from a short list", async () => {
    const { user, calls, app } = await openSettings(undefined, "privacy");
    const group = screen.getByRole("radiogroup", { name: "נעילה אוטומטית אחרי" });
    expect(within(group).getAllByRole("radio").map((r) => r.textContent)).toEqual(["5", "10", "15", "30"]);
    expect(within(group).getByRole("radio", { name: "10" })).toHaveAttribute("aria-checked", "true");
    await user.click(within(group).getByRole("radio", { name: "15" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("הכספת תינעל אחרי 15 דקות בלי פעילות."));
    expect(calls.find((c) => c.cmd === "set_lock_minutes")?.args).toEqual({ minutes: 15 });
  });

  it("the report's details are saved, without empty signature lines", async () => {
    const { user, calls, app } = await openSettings(undefined, "report");
    const title = await screen.findByLabelText("כותרת");
    await user.clear(title);
    await user.type(title, "דוח אבחון בדוי");
    const signature = screen.getByLabelText("חתימה");
    await user.clear(signature);
    await user.type(signature, "רותם בדויה{Enter}{Enter}פסיכולוגית התפתחותית{Enter}");
    await user.click(within(title.closest("section") as HTMLElement).getByRole("button", { name: "שמירה" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("הגדרות הדוח נשמרו."));
    expect(calls.find((c) => c.cmd === "set_report_settings")?.args.settings).toMatchObject({
      title: "דוח אבחון בדוי", signature: ["רותם בדויה", "פסיכולוגית התפתחותית"],
    });
  });

  it("another model is chosen from the list", async () => {
    const { user, calls, app } = await openSettings(undefined, "ai");
    const model = screen.getByLabelText("דגם");
    const options = within(model).getAllByRole("option") as HTMLOptionElement[];
    const other = options.find((o) => o.value !== "claude-opus-5-5");
    if (!other) throw new Error("the allowed list has a second model");
    await user.selectOptions(model, other.value);
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("הדגם עודכן."));
    expect(calls.find((c) => c.cmd === "set_model")?.args).toEqual({ model: other.value });
  });
});

describe("when the core refuses", () => {
  it("a key that cannot be saved says why, in Hebrew, and is not announced as saved", async () => {
    const { user, app } = await openSettings(undefined, "ai");
    const save = within(screen.getByLabelText("מפתח API").closest(".field") as HTMLElement).getByRole("button", { name: "שמירה" });
    expect(save).toBeDisabled();
    await user.type(screen.getByLabelText("מפתח API"), "sk-ant-בדוי");
    // A provider that keeps data asks for her written ZDR agreement first.
    const ack = screen.queryByRole("checkbox", { name: /יש לי הסכם ZDR בכתב/ });
    if (ack) {
      expect(save).toBeDisabled();
      await user.click(ack);
    }
    await user.click(save);
    expect(await screen.findByRole("alert")).toHaveTextContent("מפתח API מוזן רק בתוכנה המותקנת");
    expect(app.notify).not.toHaveBeenCalled();
  });

  it("a refused change says why, and the line goes when she moves to another part", async () => {
    const { user, nav } = await openSettings((cmd) => {
      if (cmd === "set_practitioner") throw { code: "internal", message: "השמות לא נשמרו.", details: [] };
      return undefined;
    });
    await user.click(within(screen.getByLabelText("השמות שלך").closest(".field") as HTMLElement).getByRole("button", { name: "שמירה" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("השמות לא נשמרו.");
    await user.click(within(nav).getByRole("button", { name: "פרטיות" }));
    expect(screen.queryByText("השמות לא נשמרו.")).toBeNull();
  });

  it("report details that cannot be read say so in the report part, not an empty page", async () => {
    const { user, nav } = await openSettings((cmd) => {
      if (cmd === "report_settings") throw { code: "internal", message: "הגדרות הדוח לא נקראו.", details: [] };
      return undefined;
    });
    await user.click(within(nav).getByRole("button", { name: "הדוח" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("הגדרות הדוח לא נקראו.");
  });
});

describe("the search leads to what is there", () => {
  it("every name the search knows is a heading or a setting in the part it opens", async () => {
    const missing: string[] = [];
    for (const p of SETTINGS_PANES) {
      const { view } = await openSettings(undefined, p.id);
      const shown = () => [...document.querySelectorAll<HTMLElement>(SEARCH_TARGETS)]
        .map((el) => (el.textContent ?? "").replace(/\s+/g, " "));
      // The part has loaded (the clinic's parts load on first use) once its last heading is there.
      await waitFor(() => expect(p.finds.some((f) => shown().some((t) => t.includes(f)))).toBe(true));
      await waitFor(() => expect(document.querySelector(".settings-pane [aria-busy='true']")).toBeNull());
      await new Promise((r) => setTimeout(r, 50));
      for (const want of p.finds) if (!shown().some((t) => t.includes(want))) missing.push(`${want} / ${p.label}`);
      view.unmount();
    }
    expect(missing).toEqual([]);
  });

  it("the lock is found in privacy, and the log in updates and help", () => {
    expect(searchSettings("נעילה אוטומטית").map((f) => f.pane.id)).toEqual(["privacy"]);
    expect(searchSettings("יומן פעולות").map((f) => f.pane.id)).toEqual(["about"]);
  });

  it("“סיסמא” finds the password as “סיסמה”, and a word typed halfway still finds", () => {
    expect(searchSettings("סיסמא").map((f) => f.pane.id)).toContain("security");
    expect(searchSettings("החלפת סיסמא").map((f) => f.inside)).toEqual(["החלפת סיסמה"]);
    expect(searchSettings("חתימ").map((f) => f.inside)).toContain("חתימה");
  });
});

describe("what she left unsaved", () => {
  it("her names and the report's details are kept when she leaves Settings, she is told, and she can drop them", async () => {
    const first = await openSettings(undefined, "report");
    const title = await screen.findByLabelText("כותרת");
    await first.user.clear(title);
    await first.user.type(title, "כותרת בדויה");
    expect(within(title.closest("section") as HTMLElement).getByRole("status")).toHaveTextContent("יש שינויים שעוד לא נשמרו.");
    await first.user.click(within(first.nav).getByRole("button", { name: "כללי" }));
    const names = screen.getByLabelText("השמות שלך");
    await first.user.type(names, ", ר. בדויה");
    first.view.unmount();
    await waitFor(() => expect(first.app.notify).toHaveBeenCalledWith(
      "השינויים ב\"השמות שלך\" (כללי) וב\"פרטי הדוח\" (הדוח) עוד לא נשמרו. הם מחכים בהגדרות, ואפשר לשמור או לבטל אותם שם.",
    ));
    // Back in Settings: as she left them, with a way to drop them.
    const again = await openSettings(undefined, "general");
    expect(screen.getByLabelText("השמות שלך")).toHaveValue("רותם בדויה, ר. בדויה");
    await again.user.click(within(screen.getByLabelText("השמות שלך").closest(".field") as HTMLElement).getByRole("button", { name: "ביטול השינויים" }));
    expect(screen.getByLabelText("השמות שלך")).toHaveValue("רותם בדויה");
    await again.user.click(within(again.nav).getByRole("button", { name: "הדוח" }));
    expect(await screen.findByLabelText("כותרת")).toHaveValue("כותרת בדויה");
    // Saved: nothing waits any more, and leaving says nothing.
    await again.user.click(within(screen.getByLabelText("כותרת").closest("section") as HTMLElement).getByRole("button", { name: "שמירה" }));
    await waitFor(() => expect(again.app.notify).toHaveBeenCalledWith("הגדרות הדוח נשמרו."));
    expect(within(screen.getByLabelText("כותרת").closest("section") as HTMLElement).queryByRole("status")).toBeNull();
    again.view.unmount();
    await new Promise((r) => setTimeout(r, 10));
    expect(again.app.notify).toHaveBeenCalledTimes(1);
  });
});

describe("a refusal is said where the action is", () => {
  it("a logo that is refused says why inside the logo's section (UIA-6)", async () => {
    const { user } = await openSettings((cmd) => {
      if (cmd === "set_report_logo") throw { code: "refused", message: "זו לא תמונת PNG או JPEG.", details: [] };
      return undefined;
    }, "report");
    const logo = await screen.findByRole("region", { name: "לוגו" });
    await user.upload(within(logo).getByLabelText("בחירת לוגו"), new File(["x"], "logo.png", { type: "image/png" }));
    expect(await within(logo).findByRole("alert")).toHaveTextContent("זו לא תמונת PNG או JPEG.");
    expect(within(screen.getByRole("region", { name: "פרטי הדוח" })).queryByRole("alert")).toBeNull();
  });

  it("the originality check names the file, and a failed check of another file takes the answer before away (UIA-7)", async () => {
    let refuse = false;
    const { user } = await openSettings((cmd) => {
      if (cmd === "check_original") {
        if (refuse) throw { code: "refused", message: "הקובץ לא נקרא.", details: [] };
        return 1_790_000_000;
      }
      return undefined;
    }, "report");
    const box = await screen.findByRole("region", { name: "בדיקת מקוריות של קובץ" });
    await user.upload(within(box).getByLabelText("בחירת קובץ"), new File(["a"], "דוח-בדוי-א.pdf", { type: "application/pdf" }));
    expect(await within(box).findByRole("status")).toHaveTextContent("הקובץ \u2068דוח-בדוי-א.pdf\u2069 הוא המקורי");
    refuse = true;
    await user.upload(within(box).getByLabelText("בחירת קובץ"), new File(["b"], "דוח-בדוי-ב.pdf", { type: "application/pdf" }));
    expect(await within(box).findByRole("alert")).toHaveTextContent("הקובץ לא נקרא.");
    expect(within(box).queryByRole("status")).toBeNull();
  });
});
