import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { AppContext, type AppApi } from "../App";
import { prepared, status } from "../test/fixtures";
import { detailsLine, namesLine, ReviewDialog } from "./ReviewDialog";
import { Dialog } from "./ui";

function api(over: Partial<ReturnType<typeof status>> = {}): AppApi {
  return { status: status(over), go: vi.fn(), refresh: vi.fn(async () => undefined), notify: vi.fn(), fail: (e) => e.message, lockNow: vi.fn(async () => undefined) };
}

describe("ReviewDialog", () => {
  it("while the request is on its way, Escape, × and “חזרה לעריכה” do not close it", async () => {
    let release: () => void = () => undefined;
    const onSend = vi.fn(() => new Promise<void>((r) => { release = r; }));
    const onClose = vi.fn();
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared()} reprepare={vi.fn()} onSend={onSend} onClose={onClose} />
      </AppContext.Provider>,
    );
    await user.click(screen.getByRole("button", { name: /^שליחה/ }));
    expect(onSend).toHaveBeenCalledTimes(1);
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "סגירה" }));
    const back = screen.getByRole("button", { name: "חזרה לעריכה" });
    expect(back).toBeDisabled();
    await user.click(back);
    expect(onClose).not.toHaveBeenCalled();
    release();
  });

  it("before anything is sent, Escape closes it as before", async () => {
    const onClose = vi.fn();
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared()} reprepare={vi.fn()} onSend={vi.fn()} onClose={onClose} />
      </AppContext.Provider>,
    );
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("shows both sides: the name on the case side, the role on Claude's side", () => {
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared()} reprepare={vi.fn()} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    expect(screen.getByLabelText("מה שכתוב בתיק")).toHaveTextContent("נועם");
    expect(screen.getByLabelText("מה Claude יקבל")).not.toHaveTextContent("נועם");
    expect(screen.getByLabelText("מה Claude יקבל")).toHaveTextContent("ילד");
  });

  it("names the AI she chose (D-040)", () => {
    render(
      <AppContext.Provider value={api({ model: "gemini-2-5-pro", provider: "gemini", ai_name: "Gemini", demo_mode: false })}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared({ demo_mode: false })} reprepare={vi.fn()} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    expect(screen.getByLabelText("מה Gemini יקבל")).toHaveTextContent("ילד");
    expect(screen.getByRole("button", { name: "שליחה ל-Gemini" })).toBeInTheDocument();
    expect(screen.queryByText(/Claude/)).toBeNull();
  });

  it("nothing is asked: what was hidden is on the card, and sending stays open", async () => {
    const calls: { cmd: string; args: unknown }[] = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return cmd === "change_role" ? [] : null;
    });
    const hidden = [
      { token: "רינת", tag: "[גננת_2]", role: "teacher" as const, reason: "אחרי 'הגננת'", uncertain: false, kind: "name" as const },
      { token: "שאלון", tag: "ש[ילד]", role: "child" as const, reason: "שם שמופיע בתיק בתוך מילה", uncertain: true, kind: "declared_in_word" as const },
      { token: "חן", tag: "[אדם_1]", role: "other" as const, reason: "שם שהוא גם מילה", uncertain: true, kind: "name" as const },
    ];
    const reprepare = vi.fn(async () => prepared({ auto_hidden: hidden.slice(0, 1) }));
    reprepare.mockResolvedValueOnce(prepared({ auto_hidden: hidden }));
    const onSend = vi.fn(async () => undefined);
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared({ auto_hidden: hidden })}
          reprepare={reprepare} onSend={onSend} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    expect(screen.queryByRole("alert")).toBeNull();
    const card = screen.getByRole("region", { name: "מה הוסתר אוטומטית" });
    expect(card).toHaveTextContent("הסתרתי אוטומטית 3 פרטים");
    expect(card).toHaveTextContent("אחרי 'הגננת'");
    expect(card).toHaveTextContent("גננת_2");
    // A name inside a word first, then the weaker signs, then the rest.
    const words = Array.from(card.querySelectorAll("li b")).map((b) => b.textContent);
    expect(words).toEqual(["שאלון", "חן", "רינת"]);
    expect(screen.getByRole("button", { name: /שליחה/ })).toBeEnabled();

    await user.selectOptions(screen.getByLabelText("התפקיד של רינת"), "school_teacher");
    expect(calls).toContainEqual({ cmd: "change_role", args: { caseId: "c1", tag: "[גננת_2]", role: "school_teacher" } });

    await user.click(screen.getByRole("button", { name: "להחזיר את חן" }));
    // Asked once first: the word would go out as written in the whole case.
    expect(calls.some((c) => c.cmd === "restore_auto_hidden")).toBe(false);
    await user.click(screen.getByRole("button", { name: "כן, להחזיר את חן" }));
    expect(calls).toContainEqual({ cmd: "restore_auto_hidden", args: { caseId: "c1", token: "חן", tag: "[אדם_1]" } });
    expect(reprepare).toHaveBeenCalledTimes(2);
    expect(await screen.findByText("הסתרתי אוטומטית פרט אחד")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /שליחה/ }));
    expect(onSend).toHaveBeenCalledWith("abc");
  });

  it("a question without a case shows the card without restoring", () => {
    const hidden = [{ token: "רינת", tag: "[אדם_1]", role: "other" as const, reason: "שם פרטי", uncertain: false, kind: "name" as const }];
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId={null} prepared={prepared({ auto_hidden: hidden })}
          reprepare={vi.fn()} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    expect(screen.getByRole("region", { name: "מה הוסתר אוטומטית" })).toHaveTextContent("בשאלה כללית אי אפשר להחזיר");
    expect(screen.queryByRole("button", { name: /להחזיר/ })).toBeNull();
  });

  it("a blocked request says why and cannot be sent", () => {
    const blocked = [{ code: "foreign_tag", message: "תגית שלא שייכת לתיק הזה", detail: "[אדם_9]" }];
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared({ approval_id: null, blocked })}
          reprepare={vi.fn()} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    expect(screen.getByText(/תגית שלא שייכת לתיק הזה/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /שליחה/ })).toBeDisabled();
  });

  it("every block has a button that fixes it or leads to where it is fixed", async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      return 1;
    });
    const app = api();
    const onClose = vi.fn();
    const reprepare = vi.fn(async () => prepared());
    const blocked = [
      { code: "foreign_tag", message: "תגית שלא שייכת לתיק הזה", detail: "[מוסד_1]" },
      { code: "identity", message: "נמצא שם מוצהר בטקסט היוצא", detail: "נועם" },
      { code: "too_large", message: "הבקשה גדולה מהמותר", detail: "3000000" },
    ];
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={app}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared({ approval_id: null, blocked })}
          reprepare={reprepare} onSend={vi.fn()} onClose={onClose} />
      </AppContext.Provider>,
    );
    expect(screen.getAllByRole("button", { name: "חזרה לעריכה" }).length).toBe(2);
    await user.click(screen.getByRole("button", { name: "לפרטי התיק" }));
    expect(app.go).toHaveBeenCalledWith({ name: "case", id: "c1", view: "details" });
    await user.click(screen.getByRole("button", { name: "להחליף במילה רגילה ולהמשיך" }));
    await vi.waitFor(() => expect(calls).toContain("settle_foreign_tags"));
    expect(reprepare).toHaveBeenCalled();
    expect(screen.queryByText(/תגית שלא שייכת/)).toBeNull();
  });
});

describe("a name the gate refused", () => {
  it("a blocked name can be decided on the spot, then the request is rebuilt (F1)", async () => {
    const calls: { cmd: string; args: unknown }[] = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return null;
    });
    const blocked = prepared({ approval_id: null, blocked: [{ code: "unknown_name", message: "נמצא שם שלא הוחלט לגביו", detail: "דנה" }] });
    const reprepare = vi.fn(async () => prepared());
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={api()}>
        <ReviewDialog title="t" caseId="c1" prepared={blocked} reprepare={reprepare} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    await user.click(screen.getByRole("button", { name: "זה שם: להסתיר ולהמשיך" }));
    expect(calls.find((c) => c.cmd === "decide_suspect")?.args).toMatchObject({ caseId: "c1", token: "דנה", decision: { decision: "hide" } });
    expect(reprepare).toHaveBeenCalled();
    expect(screen.queryByText(/נמצא שם שלא הוחלט/)).toBeNull();
  });

  it("Escape asks before dropping typed text (F6)", async () => {
    const onClose = vi.fn();
    const user = userEvent.setup();
    render(<Dialog title="d" onClose={onClose} dirty><p>x</p></Dialog>);
    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "לסגור בלי לשמור" }));
    expect(onClose).toHaveBeenCalled();
  });
});

describe("ReviewDialog: 'show this screen before every send'", () => {
  it("a failure to save it is said on the error line, and the box shows what the core holds (regression)", async () => {
    mockIPC((cmd) => {
      if (cmd === "set_review_always") throw { code: "vault", message: "ההגדרה לא נשמרה: הכספת לא זמינה כרגע.", details: [], action: { kind: "dismiss" } };
      return null;
    });
    const app = api({ review_always: false });
    const user = userEvent.setup();
    render(
      <AppContext.Provider value={app}>
        <ReviewDialog title="t" caseId="c1" prepared={prepared()} reprepare={vi.fn()} onSend={vi.fn()} onClose={vi.fn()} />
      </AppContext.Provider>,
    );
    const box = screen.getByRole("checkbox", { name: "להציג את המסך הזה לפני כל שליחה" });
    expect(box).not.toBeChecked();
    await user.click(box);
    expect(await screen.findByRole("alert")).toHaveTextContent("ההגדרה לא נשמרה: הכספת לא זמינה כרגע.");
    // Not left ticked as if it were saved: the status (what the core holds) is read again.
    expect(box).not.toBeChecked();
    expect(app.refresh).toHaveBeenCalled();
  });
});

describe("the checklist before sending", () => {
  it("says one and many in Hebrew, and marks the quoted words as examples", () => {
    expect(namesLine(0)).toBe("אין שמות מהתיק בטקסט");
    expect(namesLine(1)).toBe('שם אחד יוחלף בתפקיד (למשל "הילד", "האם")');
    expect(namesLine(3)).toBe('3 שמות יוחלפו בתפקיד (למשל "הילד", "האם")');
    expect(detailsLine(0)).toBe('אין ת"ז, טלפון או תאריך');
    expect(detailsLine(1)).toBe('פרט מזהה אחד יוחלף (למשל תאריך ב"לפני כחודש")');
    expect(detailsLine(2)).toBe('2 פרטים מזהים יוחלפו (למשל תאריך ב"לפני כחודש")');
  });
});
