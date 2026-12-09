// The materials of a case on their own, over the demo core: what the list and the header say,
// a file that was read in full and saved at once (with "לבדיקה" and "ביטול"), a file that was
// not read in full (the import window), a file that was refused, the window of one material
// with what will be hidden marked, and deleting, restoring and editing, failures included.
// The demo core cannot read a file through the IPC mock, so the reading is answered here.
// Every name is invented.
import { configure, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { clearKept } from "../../kept";
import { holdNow } from "../../components/Unsaved";
import type { ImportPreview } from "../../ipc/client";
import { a11yViolations } from "../../test/a11y";
import { appApi, CaseHost, Host, serve, type Override } from "../../test/host";
import { MaterialsView, passagesLine } from "./MaterialsView";

configure({ asyncUtilTimeout: 5000 });
vi.setConfig({ testTimeout: 20_000 });

afterEach(() => clearKept());

const read = (over: Partial<ImportPreview> = {}): ImportPreview => ({
  file_name: "סיכום בדוי.docx", format: "docx", pages: 2, title: "  סיכום טיפול בדוי  ", suggested_kind: "prior_report",
  body: "סיכום טיפול בדוי של שנה קודמת.", preview: [{ text: "סיכום טיפול בדוי של שנה קודמת.", mark: null, label: null }],
  suspects: [], auto_hidden: [], hidden: [], left_out: [], name_suggestions: [], warnings: [], ...over,
});

const refused = (message: string) => ({ code: "unsupported", message, details: [] });

async function openMaterials(over?: Override) {
  const served = await serve(over);
  const app = appApi();
  const onWrite = vi.fn();
  const user = userEvent.setup();
  const view = render(
    <Host app={app}>
      <CaseHost caseId={served.caseId}>{(api) => <MaterialsView api={api} onWrite={onWrite} />}</CaseHost>
    </Host>,
  );
  await screen.findByRole("heading", { name: "מה יש בתיק" });
  return { ...served, app, onWrite, user, view };
}

const list = () => screen.getByRole("region", { name: "רשימת החומרים" });
const upload = () => screen.getByLabelText("העלאת מסמך");
const file = (name = "סיכום בדוי.docx") => new File(["תוכן בדוי"], name);
/** The action the last notice offered ("ביטול" after a delete). */
function lastAction(app: ReturnType<typeof appApi>) {
  const call = vi.mocked(app.notify).mock.calls.at(-1);
  return call?.[1] as { label: string; run: () => void } | undefined;
}

describe("the materials of a case", () => {
  it("says what there is, newest first, what is still missing, and passes the accessibility check", async () => {
    const { user, onWrite, view } = await openMaterials();
    expect(screen.getByText("יש חומר ל-10 מתוך 11 סעיפים. הכול נשמר מוצפן.")).toBeInTheDocument();
    expect(within(list()).getByText("4 חומרים")).toBeInTheDocument();
    expect(within(list()).getByText("4 חומרים עוד לא נקראו. הסיכום יופיע אחרי המיון.")).toBeInTheDocument();
    const titles = within(list()).getAllByRole("button").map((b) => within(b).getByText(/./, { selector: ".material-title" }).textContent);
    expect(titles).toEqual(["ציוני WPPSI-IV", "מפגש שני", "שיחה עם הגננת", "אינטייק עם ההורים"]);
    // What is there is marked as there; the one missing slot offers its way in.
    const needs = screen.getByRole("list", { name: "מה עוד חסר" });
    expect(within(needs).getAllByText("יש:")).toHaveLength(4);
    // (jsdom drops the spaces that open the inner spans; a browser reads them.)
    expect(within(needs).getByRole("button", { name: /^אבחונים קודמים ?\(לא חובה\) ?\(העלאת מסמך\)$/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "לכתיבת הדוח ←" }));
    expect(onWrite).toHaveBeenCalledOnce();
    expect(await a11yViolations(view.container)).toEqual([]);
  });

  it("an empty case says so, and offers no way on to writing", async () => {
    await openMaterials((cmd, args, core) => {
      if (cmd !== "case_detail") return undefined;
      return core.handle(cmd, args).then((d) => ({ ...(d as object), inputs: [], routing: [] }));
    });
    expect(screen.getByText("עוד אין חומרים. הכול נשמר מוצפן.")).toBeInTheDocument();
    expect(screen.getByText("מתחילים מאינטייק עם ההורים, או גוררים מסמך.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "לכתיבת הדוח ←" })).toBeNull();
    expect(within(screen.getByRole("list", { name: "מה עוד חסר" })).queryByText("יש:")).toBeNull();
  });

  it("a file read in full is saved at once, trimmed, with “לבדיקה” and “ביטול” beside it", async () => {
    const { user, app, calls } = await openMaterials((cmd) => (cmd === "import_document" ? read() : undefined));
    await user.upload(upload(), file());
    const saved = await screen.findByRole("status");
    expect(saved).toHaveTextContent('"סיכום טיפול בדוי" נשמר בתיק.');
    expect(calls.find((c) => c.cmd === "add_input")?.args).toMatchObject({ kind: "prior_report", title: "סיכום טיפול בדוי", content: "סיכום טיפול בדוי של שנה קודמת." });
    expect(await within(list()).findByText("5 חומרים")).toBeInTheDocument();
    // No window opened for a file that was read in full.
    expect(screen.queryByRole("dialog")).toBeNull();

    await user.click(within(saved).getByRole("button", { name: "ביטול הייבוא" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("הייבוא בוטל."));
    expect(screen.queryByRole("status")).toBeNull();
    expect(within(list()).getByText("4 חומרים")).toBeInTheDocument();
    expect(within(list()).queryByText("סיכום טיפול בדוי")).toBeNull();
  });

  it("“לבדיקה” opens what was saved in its window", async () => {
    const { user } = await openMaterials((cmd) => (cmd === "import_document" ? read() : undefined));
    await user.upload(upload(), file());
    await user.click(within(await screen.findByRole("status")).getByRole("button", { name: "לבדיקה" }));
    const window = await screen.findByRole("dialog", { name: "סיכום טיפול בדוי" });
    expect(within(window).getByText("סיכום טיפול בדוי של שנה קודמת.")).toBeInTheDocument();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("a file chosen from a slot's “+” is saved as that slot's kind, not the guess", async () => {
    const { user, calls } = await openMaterials((cmd) => (cmd === "import_document" ? read({ suggested_kind: "free_text" }) : undefined));
    await user.click(screen.getByRole("button", { name: "הוספה לאבחונים קודמים" }));
    await user.click(await screen.findByRole("menuitem", { name: "העלאת קובץ מהמחשב (וורד, PDF)" }));
    await user.upload(upload(), file());
    await screen.findByRole("status");
    expect(calls.find((c) => c.cmd === "add_input")?.args.kind).toBe("prior_report");
  });

  it("a file not read in full opens the import window with what was left out, and nothing is saved until she says so", async () => {
    const preview = read({
      body: "דנה סיפרה על שנה בדויה.",
      preview: [{ text: "דנה", mark: "replaced", label: "שם אם" }, { text: " סיפרה על שנה בדויה.", mark: null, label: null }],
      left_out: ["כותרת עליונה בדויה"],
    });
    const { user, app, calls } = await openMaterials((cmd) => (cmd === "import_document" ? preview : undefined));
    await user.upload(upload(), file());
    const window = await screen.findByRole("dialog", { name: "ייבוא מסמך" });
    expect(within(window).getByText("לא נקלט מהקובץ")).toBeInTheDocument();
    expect(within(window).getByText("כותרת עליונה בדויה")).toBeInTheDocument();
    // What will be hidden is marked in the text she is about to keep.
    expect(within(window).getByTitle("יוסתר: שם אם")).toHaveTextContent("דנה");
    expect(calls.some((c) => c.cmd === "add_input")).toBe(false);
    expect(screen.queryByRole("status")).toBeNull();
    await user.click(within(window).getByRole("button", { name: "שמירה בתיק" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("המסמך נשמר בתיק."));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(within(list()).getByText("5 חומרים")).toBeInTheDocument();
  });

  it("a file that cannot be read says why in Hebrew, and saves nothing", async () => {
    const why = "בתצוגה בדפדפן אפשר לייבא רק Word (docx) או טקסט.";
    const { user, calls } = await openMaterials((cmd) => {
      if (cmd === "import_document") throw refused(why);
      return undefined;
    });
    await user.upload(upload(), file("סריקה בדויה.heic"));
    expect(await screen.findByRole("alert")).toHaveTextContent(why);
    expect(calls.some((c) => c.cmd === "add_input")).toBe(false);
    expect(screen.getByRole("button", { name: "בוחרים קובץ" })).toBeInTheDocument();
  });

  it("several files chosen at once are read one after another, through the same window, each with its own line (D-147)", async () => {
    const why = "הקובץ מוצפן בסיסמה.";
    let n = 0;
    const { user, calls } = await openMaterials((cmd) => {
      if (cmd !== "import_document") return undefined;
      n += 1;
      if (n === 1) return read({ title: "סיכום א בדוי" });
      if (n === 2) return read({ title: "סיכום ב בדוי", left_out: ["כותרת עליונה בדויה"] });
      throw refused(why);
    });
    await user.upload(upload(), [file("א.docx"), file("ב.docx"), file("ג.docx")]);
    // The second was not read in full: its window opens, and the third waits for it.
    const window = await screen.findByRole("dialog", { name: "ייבוא מסמך" });
    expect(within(window).getByText("כותרת עליונה בדויה")).toBeInTheDocument();
    expect(calls.filter((c) => c.cmd === "import_document")).toHaveLength(2);
    await user.click(within(window).getByRole("button", { name: "שמירה בתיק" }));
    const lines = await screen.findByRole("status", { name: "הקבצים שנבחרו" });
    await within(lines).findByText(/לא נקרא/);
    const items = within(lines).getAllByRole("listitem").map((li) => li.textContent);
    expect(items).toEqual([
      'א.docx: "סיכום א בדוי" נשמר בתיק.ביטול',
      'ב.docx: "סיכום ב בדוי" נשמר בתיק אחרי הבדיקה בחלון.',
      `ג.docx: לא נקרא: ${why}`,
    ]);
    expect(calls.filter((c) => c.cmd === "import_document")).toHaveLength(3);
    expect(calls.filter((c) => c.cmd === "add_input")).toHaveLength(2);
    expect(await within(list()).findByText("6 חומרים")).toBeInTheDocument();

    // The one saved at once has its own way back.
    await user.click(within(lines).getByRole("button", { name: "ביטול" }));
    expect(await within(list()).findByText("5 חומרים")).toBeInTheDocument();
    expect(within(lines).getAllByRole("listitem")[0]).toHaveTextContent("א.docx: הייבוא בוטל.");
    await user.click(within(lines).getByRole("button", { name: "סגירה" }));
    expect(screen.queryByRole("status", { name: "הקבצים שנבחרו" })).toBeNull();
  });

  it("several files dropped together are all read, a window closed without saving keeps nothing", async () => {
    let n = 0;
    const { calls } = await openMaterials((cmd) => {
      if (cmd !== "import_document") return undefined;
      n += 1;
      return n === 1 ? read({ left_out: ["עמוד בדוי"] }) : read({ title: "סיכום שני בדוי" });
    });
    const zone = screen.getByText(/גוררים לכאן/).closest(".dropzone") as HTMLElement;
    fireEvent.drop(zone, { dataTransfer: { files: [file("א.docx"), file("ב.docx")] } });
    const window = await screen.findByRole("dialog", { name: "ייבוא מסמך" });
    fireEvent.click(within(window).getByRole("button", { name: "ביטול" }));
    const lines = await screen.findByRole("status", { name: "הקבצים שנבחרו" });
    await waitFor(() => expect(within(lines).getAllByRole("listitem")).toHaveLength(2));
    expect(within(lines).getAllByRole("listitem")[0]).toHaveTextContent("א.docx: לא נשמר: החלון נסגר בלי שמירה.");
    expect(within(lines).getAllByRole("listitem")[1]).toHaveTextContent('ב.docx: "סיכום שני בדוי" נשמר בתיק.');
    expect(calls.filter((c) => c.cmd === "add_input")).toHaveLength(1);
  });

  it("a material opens in its window from the keyboard, with what will be hidden marked, and Escape closes it", async () => {
    const { user, view } = await openMaterials();
    const intake = within(list()).getByRole("button", { name: /אינטייק עם ההורים/ });
    intake.focus();
    await user.keyboard("{Enter}");
    const window = await screen.findByRole("dialog", { name: "אינטייק עם ההורים" });
    expect(await within(window).findByTitle("יוסתר: שם אם")).toHaveTextContent("דנה");
    expect(within(window).getByTitle("יוסתר: שם גננת / מחנכת")).toHaveTextContent("מיכל");
    expect(within(window).getByText("מזין בדוח:")).toBeInTheDocument();
    expect(within(window).getByText("סיבת הפניה · רקע: הריון, לידה והתפתחות · תיאור תפקוד והתנהגות (לפי ההורים)")).toBeInTheDocument();
    expect(within(window).getByText(/^\(לפי סוג החומר\)/)).toBeInTheDocument();
    expect(await a11yViolations(view.container)).toEqual([]);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("deleting closes the window with a way back; a way back that is gone says why", async () => {
    const { user, app } = await openMaterials();
    await user.click(within(list()).getByRole("button", { name: /מפגש שני/ }));
    await user.click(within(await screen.findByRole("dialog", { name: "מפגש שני" })).getByRole("button", { name: "מחיקה" }));
    await user.click(within(await screen.findByRole("dialog", { name: "מחיקת החומר" })).getByRole("button", { name: "מחיקה" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(app.notify).toHaveBeenCalledWith("החומר נמחק מהתיק.", expect.objectContaining({ label: "ביטול" }));
    expect(within(list()).queryByText("מפגש שני")).toBeNull();
    const undo = lastAction(app);
    undo?.run();
    await waitFor(() => expect(app.notify).toHaveBeenLastCalledWith("החומר הוחזר לתיק."));
    expect(await within(list()).findByText("מפגש שני")).toBeInTheDocument();
    // The same "ביטול" a second time: the material is back already, nothing is held to restore.
    undo?.run();
    expect(await screen.findByRole("alert")).toHaveTextContent("אי אפשר להחזיר את החומר הזה עוד. אפשר להוסיף אותו מחדש.");
  });

  it("a delete that fails is said in the material's window, not behind it, and the material stays", async () => {
    const { user } = await openMaterials((cmd) => {
      if (cmd === "delete_input") throw { code: "io", message: "לא הצלחתי לשמור את השינוי בכספת.", details: [] };
      return undefined;
    });
    await user.click(within(list()).getByRole("button", { name: /שיחה עם הגננת/ }));
    const window = await screen.findByRole("dialog", { name: "שיחה עם הגננת" });
    await user.click(within(window).getByRole("button", { name: "מחיקה" }));
    await user.click(within(await screen.findByRole("dialog", { name: "מחיקת החומר" })).getByRole("button", { name: "מחיקה" }));
    expect(await within(window).findByRole("alert")).toHaveTextContent("לא הצלחתי לשמור את השינוי בכספת.");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(within(list()).getByText("שיחה עם הגננת")).toBeInTheDocument();
  });

  it("editing opens the text in its window and saves the change; a failed save keeps the text and says why", async () => {
    let failOnce = true;
    const { user, app, calls } = await openMaterials((cmd) => {
      if (cmd === "update_input" && failOnce) {
        failOnce = false;
        throw { code: "io", message: "השינוי לא נשמר. אפשר לנסות שוב.", details: [] };
      }
      return undefined;
    });
    await user.click(within(list()).getByRole("button", { name: /שיחה עם הגננת/ }));
    await user.click(within(await screen.findByRole("dialog", { name: "שיחה עם הגננת" })).getByRole("button", { name: "עריכה" }));
    const editor = await screen.findByRole("dialog", { name: "עריכת חומר" });
    // An edit keeps its kind: there is nothing to choose.
    expect(within(editor).queryByLabelText("סוג החומר")).toBeNull();
    const title = within(editor).getByLabelText("כותרת");
    await user.clear(title);
    await user.type(title, "שיחה שנייה עם הגננת");
    await user.click(within(editor).getByRole("button", { name: "שמירה בתיק" }));
    expect(await within(editor).findByRole("alert")).toHaveTextContent("השינוי לא נשמר. אפשר לנסות שוב.");
    expect(title).toHaveValue("שיחה שנייה עם הגננת");
    await user.click(within(editor).getByRole("button", { name: "שמירה בתיק" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("נשמר בתיק."));
    expect(calls.filter((c) => c.cmd === "update_input").at(-1)?.args).toMatchObject({ title: "שיחה שנייה עם הגננת" });
    expect(await within(list()).findByText("שיחה שנייה עם הגננת")).toBeInTheDocument();
  });

  it("a session note that was saved, or closed on purpose, is not held as unsaved for the next lock", async () => {
    const { user, app, calls } = await openMaterials();
    const held = () => calls.filter((c) => c.cmd === "hold_unsaved").at(-1)?.args.edits as unknown[] | undefined;
    const openNote = async () => {
      await user.click(screen.getByRole("button", { name: "הוספה לתצפית ומפגשים" }));
      await user.click(await screen.findByRole("menuitem", { name: "רישום מפגש" }));
    };
    await openNote();
    let editor = await screen.findByRole("dialog", { name: "רישום מפגש" });
    await user.type(within(editor).getByLabelText("הטקסט"), "רישום בדוי של מפגש.");
    await holdNow();
    expect(held()).toHaveLength(1);
    await user.click(within(editor).getByRole("button", { name: "שמירה בתיק" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("נשמר בתיק."));
    await holdNow();
    expect(held()).toEqual([]);
    // And one she closed on purpose (Escape, then "close without saving").
    await openNote();
    editor = await screen.findByRole("dialog", { name: "רישום מפגש" });
    await user.type(within(editor).getByLabelText("הטקסט"), "רישום בדוי אחר.");
    await holdNow();
    expect(held()).toHaveLength(1);
    await user.keyboard("{Escape}");
    await user.click(await screen.findByRole("button", { name: /בלי לשמור/ }));
    await holdNow();
    expect(held()).toEqual([]);
  });

  it("“ביטול” in a typed session note asks first, as Escape and × do, and keeps the note held until she says so", async () => {
    const { user, calls } = await openMaterials();
    const held = () => calls.filter((c) => c.cmd === "hold_unsaved").at(-1)?.args.edits as unknown[] | undefined;
    await user.click(screen.getByRole("button", { name: "הוספה לתצפית ומפגשים" }));
    await user.click(await screen.findByRole("menuitem", { name: "רישום מפגש" }));
    const editor = await screen.findByRole("dialog", { name: "רישום מפגש" });
    await user.type(within(editor).getByLabelText("הטקסט"), "רישום בדוי של מפגש.");
    await holdNow();
    expect(held()).toHaveLength(1);
    await user.click(within(editor).getByRole("button", { name: "ביטול" }));
    // Still open, the note still there, and asked.
    expect(screen.getByRole("dialog", { name: "רישום מפגש" })).toBe(editor);
    expect(within(editor).getByLabelText("הטקסט")).toHaveValue("רישום בדוי של מפגש.");
    await user.click(within(editor).getByRole("button", { name: "לסגור בלי לשמור" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "רישום מפגש" })).toBeNull());
    await holdNow();
    expect(held()).toEqual([]);
  });

  it("the sections a material feeds are hers to change", async () => {
    const { user, app, calls } = await openMaterials();
    await user.click(within(list()).getByRole("button", { name: /שיחה עם הגננת/ }));
    await user.click(within(await screen.findByRole("dialog", { name: "שיחה עם הגננת" })).getByRole("button", { name: "שינוי הסעיפים" }));
    const pick = await screen.findByRole("dialog", { name: "לאילו סעיפים החומר הזה מזין?" });
    expect(within(pick).getByRole("checkbox", { name: /מסגרת חינוכית/ })).toBeChecked();
    expect(within(pick).getByText("לפי סוג החומר")).toBeInTheDocument();
    await user.click(within(pick).getByRole("checkbox", { name: /הופעה והתרשמות/ }));
    await user.click(within(pick).getByRole("button", { name: "שמירה" }));
    await waitFor(() => expect(app.notify).toHaveBeenCalledWith("הסעיפים של החומר עודכנו."));
    expect(calls.find((c) => c.cmd === "set_input_sections")?.args.sections).toEqual(["kindergarten", "appearance"]);
  });

  it("a material is deleted only after she says yes; “ביטול” there keeps it (walk: high)", async () => {
    const { user, calls } = await openMaterials();
    await user.click(within(list()).getByRole("button", { name: /מפגש שני/ }));
    await user.click(within(await screen.findByRole("dialog", { name: "מפגש שני" })).getByRole("button", { name: "מחיקה" }));
    const ask = await screen.findByRole("dialog", { name: "מחיקת החומר" });
    expect(ask).toHaveTextContent('"מפגש שני" יימחק מהתיק.');
    expect(calls.some((c) => c.cmd === "delete_input")).toBe(false);
    await user.click(within(ask).getByRole("button", { name: "ביטול" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "מחיקת החומר" })).toBeNull());
    expect(calls.some((c) => c.cmd === "delete_input")).toBe(false);
    expect(screen.getByRole("dialog", { name: "מפגש שני" })).toBeInTheDocument();
    expect(within(list()).getByText("מפגש שני")).toBeInTheDocument();
  });

  it("deleting the file just saved takes its “נשמר בתיק” band away too", async () => {
    const { user } = await openMaterials((cmd) => (cmd === "import_document" ? read() : undefined));
    await user.upload(upload(), file());
    await user.click(within(await screen.findByRole("status")).getByRole("button", { name: "לבדיקה" }));
    // "לבדיקה" closes the band; save another to keep a band while deleting.
    const window = await screen.findByRole("dialog", { name: "סיכום טיפול בדוי" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(window).not.toBeInTheDocument());
    await user.upload(upload(), file());
    const band = await screen.findByRole("status");
    expect(band).toHaveTextContent('"סיכום טיפול בדוי" נשמר בתיק.');
    const rows = within(list()).getAllByRole("button", { name: /סיכום טיפול בדוי/ });
    await user.click(rows[0] as HTMLElement);
    const opened = await screen.findByRole("dialog", { name: "סיכום טיפול בדוי" });
    await user.click(within(opened).getByRole("button", { name: "מחיקה" }));
    await user.click(within(await screen.findByRole("dialog", { name: "מחיקת החומר" })).getByRole("button", { name: "מחיקה" }));
    await waitFor(() => expect(screen.queryByText('"סיכום טיפול בדוי" נשמר בתיק.')).toBeNull());
  });

  it("the window of a material does not repeat its title and kind, and counts its passages in words", async () => {
    await openMaterials();
    fireEvent.click(within(list()).getByRole("button", { name: /אינטייק עם ההורים/ }));
    const window = await screen.findByRole("dialog", { name: "אינטייק עם ההורים" });
    // Once, as the window's title (the kind is its subtitle, "אינטייק").
    expect(within(window).getAllByText("אינטייק עם ההורים")).toHaveLength(1);
    expect(within(window).getAllByRole("heading", { name: "אינטייק עם ההורים" })).toHaveLength(1);
  });

  it("says how much of a material the sorting uses in words", () => {
    expect(passagesLine(1, 1)).toBe("הקטע היחיד בחומר נכנס לדוח");
    expect(passagesLine(0, 1)).toBe("הקטע היחיד בחומר לא נכנס לדוח");
    expect(passagesLine(0, 3)).toBe("אף אחד מ-3 הקטעים לא נכנס לדוח");
    expect(passagesLine(1, 3)).toBe("קטע אחד מתוך 3 נכנס לדוח");
    expect(passagesLine(2, 3)).toBe("2 מתוך 3 הקטעים נכנסים לדוח");
    expect(passagesLine(3, 3)).toBe("כל 3 הקטעים נכנסים לדוח");
  });

  it("the second click of a double click never opens a request to the AI", async () => {
    await openMaterials();
    const chips = screen.getByRole("group", { name: /בקשה ל-/ });
    const chip = within(chips).getAllByRole("button")[0] as HTMLElement;
    fireEvent.click(chip, { detail: 2 });
    expect(screen.queryByRole("dialog", { name: /^בקשה ל-/ })).toBeNull();
    fireEvent.click(chip, { detail: 1 });
    expect(await screen.findByRole("dialog", { name: /^בקשה ל-/ })).toBeInTheDocument();
  });

  it("a title changed alone is not lost on Escape: the window asks first (UIC-11)", async () => {
    const { user } = await openMaterials();
    await user.click(within(list()).getByRole("button", { name: /שיחה עם הגננת/ }));
    await user.click(within(await screen.findByRole("dialog", { name: "שיחה עם הגננת" })).getByRole("button", { name: "עריכה" }));
    const editor = await screen.findByRole("dialog", { name: "עריכת חומר" });
    const title = within(editor).getByLabelText("כותרת");
    await user.clear(title);
    await user.type(title, "שיחה בדויה אחרת");
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("button", { name: /בלי לשמור/ })).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "עריכת חומר" })).toBeInTheDocument();
  });

  it("the write window is titled by its slot, as the slot's menu says (רישום אינטייק)", async () => {
    const { user } = await openMaterials((cmd, args, core) => {
      if (cmd !== "case_detail") return undefined;
      return core.handle(cmd, args).then((d) => ({ ...(d as object), inputs: [], routing: [] }));
    });
    await user.click(screen.getByRole("button", { name: "הוספה לאינטייק עם ההורים" }));
    await user.click(await screen.findByRole("menuitem", { name: "רישום אינטייק" }));
    expect(await screen.findByRole("dialog", { name: "רישום אינטייק" })).toBeInTheDocument();
  });

  it("a second file dropped while the first is read waits its turn: two windows, one after the other, each with its own text (UIC-3)", async () => {
    let release: (() => void) | null = null;
    let n = 0;
    const { user, calls } = await openMaterials(async (cmd) => {
      if (cmd !== "import_document") return undefined;
      n += 1;
      if (n === 1) {
        await new Promise<void>((r) => { release = r; });
        return read({ title: "סיכום א בדוי", body: "טקסט א בדוי.", left_out: ["עמוד בדוי"] });
      }
      return read({ title: "סיכום ב בדוי", body: "טקסט ב בדוי.", left_out: ["עמוד בדוי"] });
    });
    const zone = screen.getByText(/גוררים לכאן/).closest(".dropzone") as HTMLElement;
    fireEvent.drop(zone, { dataTransfer: { files: [file("א.pdf")] } });
    await waitFor(() => expect(release).not.toBeNull());
    fireEvent.drop(screen.getByText(/קוראת את א.pdf/).closest(".dropzone") as HTMLElement, { dataTransfer: { files: [file("ב.pdf")] } });
    expect(await screen.findByText("עוד קובץ אחד מחכה לתורו.")).toBeInTheDocument();
    (release as unknown as () => void)();
    let window = await screen.findByRole("dialog", { name: "ייבוא מסמך" });
    expect(within(window).getByLabelText("כותרת")).toHaveValue("סיכום א בדוי");
    await user.click(within(window).getByRole("button", { name: "שמירה בתיק" }));
    await waitFor(() => expect(within(screen.getByRole("dialog", { name: "ייבוא מסמך" })).getByLabelText("כותרת")).toHaveValue("סיכום ב בדוי"));
    window = screen.getByRole("dialog", { name: "ייבוא מסמך" });
    await user.click(within(window).getByRole("button", { name: "שמירה בתיק" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    const adds = calls.filter((c) => c.cmd === "add_input").map((c) => c.args.content);
    expect(adds).toEqual(["טקסט א בדוי.", "טקסט ב בדוי."]);
  });
});
