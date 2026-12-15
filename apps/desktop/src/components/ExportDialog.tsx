import { useEffect, useState } from "react";
import { useApp, type Route } from "../App";
import { useShownName } from "../discreet";
import { ipc, type ExportCheck } from "../ipc/client";
import type { CaseApi } from "../screens/CaseScreen";
import { Switch } from "./Switch";
import { Dialog, ErrorLine, Spinner } from "./ui";
import { timed, WaitLine } from "./Progress";
import { editRoute, editSectionTitle, openEdits } from "./Unsaved";
import { useKeptValue } from "../kept";
import { leftNotesKey, scoreNotesOpen } from "../screens/case/FinishView";
import "./ExportDialog.css";

/** "דוח אבחון X.docx" → "דוח אבחון X - להורים.docx", as the core names the parents' file. */
export function parentsFileName(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot < 0 ? `${name} - להורים` : `${name.slice(0, dot)} - להורים${name.slice(dot)}`;
}

/** The name as the file will be saved: a PDF takes the Word name's stem, as the core saves it. */
export function shownFileName(name: string, pdf: boolean): string {
  const dot = name.lastIndexOf(".");
  return pdf ? `${dot < 0 ? name : name.slice(0, dot)}.pdf` : name;
}

/** The file name in a right-to-left line: the name and its extension each isolated, so the
 *  extension stays at the end ("תיק-1024.pdf", never "תיק-pdf.1024"). */
function FileName({ name }: { name: string }) {
  const dot = name.lastIndexOf(".");
  const stem = dot < 0 ? name : name.slice(0, dot);
  const ext = dot < 0 ? "" : name.slice(dot);
  return <span className="export-file-name"><bdi>{stem}</bdi>{ext && <bdi dir="ltr">{ext}</bdi>}</span>;
}

/** The report, or with `letter` the short letter (EX-4), into the downloads folder. The files
 *  open without a password, as she asked (D-081); the PDF is still print-only. Beside the full
 *  report, a version for the parents (round 55, D-095): the same approved sections, a simple
 *  chart instead of the score tables, her opening sentence, and no numbers unless she turns
 *  them on here. It is made on this computer; nothing is sent for it. */
export function ExportDialog({ api, onClose, letter }: { api: CaseApi; onClose: () => void; letter?: "parents" | "school" }) {
  const { fail, go } = useApp();
  const shown = useShownName();
  const [check, setCheck] = useState<ExportCheck | null>(null);
  const [pdf, setPdf] = useState(false);
  const [parents, setParents] = useState(false);
  // Off every time the dialog opens: numbers go to the parents only when she says so here.
  const [numbers, setNumbers] = useState(false);
  // Off every time the dialog opens: the score tables go at the end only when she asks here
  // (Einat, 2026-12-09).
  const [appendix, setAppendix] = useState(false);
  const [opening, setOpening] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  /** The file made, with what it is: what was chosen when she pressed, not what is chosen now. */
  const [saved, setSaved] = useState<{ path: string; parents: boolean } | null>(null);
  /** A PDF with "[חסר: …]" left in: she said once that it goes out so. */
  const [pdfMarksOk, setPdfMarksOk] = useState(false);
  const [askPdfMarks, setAskPdfMarks] = useState(false);
  // A paragraph editor of the report open with her text not saved: the file waits for it.
  const [unsaved] = useState(() => (letter ? [] : openEdits(api.caseId)));
  const leftKeys = useKeptValue<string[]>(leftNotesKey(api.caseId)) ?? [];
  const [error, setError] = useState<string | null>(null);

  // The check runs when the dialog opens, and again from "לנסות שוב" when it failed: the
  // dialog never waits for an answer that is not coming.
  const [checkRun, setCheckRun] = useState(0);
  const [checkError, setCheckError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    timed("check", ipc.checkExport(api.caseId))
      .then((c) => alive && setCheck(c))
      .catch((e) => alive && setCheckError(fail(e as never)));
    return () => {
      alive = false;
    };
  }, [api.caseId, fail, checkRun]);

  const exportKind = letter ? "letter" : pdf ? "pdf" : "word";

  useEffect(() => {
    if (letter) return;
    ipc.reportSettings().then((s) => setOpening(s.parents_opening)).catch(() => setOpening(null));
  }, [letter]);

  /** `confirmed`: she answered "כן" to the PDF with marks left in it. */
  async function run(confirmed = false) {
    if (busy) return;
    // A PDF cannot be completed afterwards: asked once before it goes with the marks in it.
    if (!letter && pdf && (check?.to_complete.length ?? 0) > 0 && !pdfMarksOk && !confirmed) {
      setAskPdfMarks(true);
      return;
    }
    if (confirmed) setPdfMarksOk(true);
    setAskPdfMarks(false);
    setBusy(true);
    setError(null);
    const forThem = parents && !letter;
    try {
      const version = parents ? { show_numbers: numbers } : null;
      const withTables = appendix && !parents;
      const path = await timed("export", letter ? ipc.exportLetter(api.caseId, letter, null) : pdf ? ipc.exportPdf(api.caseId, null, version, withTables) : ipc.exportReport(api.caseId, null, version, withTables), exportKind);
      setSaved({ path, parents: forThem });
    } catch (e) {
      setError(fail(e as never));
    } finally {
      setBusy(false);
    }
  }

  const blocked = !letter && ((check?.blocking.length ?? 0) > 0 || unsaved.length > 0);
  const forParents = parents && !letter;
  const scoreSections = letter ? [] : scoreNotesOpen(api.detail.sections, leftKeys);
  const firstUnsaved = unsaved.map(editSectionTitle).find((t) => t !== null);
  const unsavedKey = firstUnsaved ? api.detail.sections.find((s) => s.title === firstUnsaved)?.key : undefined;
  // Back to the editor itself: the report page on its section, or the section's page when it is
  // open there (a section's key alone opens that page, not the report's editor).
  const backTo: Route = unsavedKey ? editRoute(api.caseId, unsavedKey)
    : { name: "case", id: api.caseId, view: unsaved.length > 0 ? "finish" : api.detail.sections[0]?.key ?? "materials" };
  const child = api.detail.identities.find((i) => i.role === "child")?.value;

  if (saved) {
    return (
      <Dialog narrow title={letter ? "המכתב מוכן" : saved.parents ? "הגרסה להורים מוכנה" : "הדוח מוכן"} onClose={onClose}
        footer={<><span className="grow" /><button type="button" className="btn btn-primary" onClick={onClose}>סגירה</button></>}>
        <div className="stack">
          <p>הקובץ נשמר:</p>
          <p className="saved-path" dir="ltr">{saved.path}</p>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog help="export" title={letter ? "הפקת מכתב Word" : pdf ? "הפקת דוח PDF" : "הפקת דוח Word"} subtitle={`${api.detail.meta.code}${child ? ` · ${shown(child)}` : ""} · רק פסקאות שאישרת נכנסות ל${letter ? "מכתב" : "דוח"}`}
      // While the file is being made the window stays: it says when it is ready, and where.
      {...(busy ? {} : { onClose })}
      footer={
        <>
          <span className="grow" />
          <button type="button" className="btn" disabled={busy} onClick={onClose}>ביטול</button>
          <button type="button" className="btn btn-primary" disabled={!check || blocked || busy} onClick={() => void run(askPdfMarks)}>
            {busy ? <><Spinner /> בהפקה…</> : askPdfMarks ? "כן, להפיק PDF עם הסימונים" : letter ? "הפקת המכתב" : forParents ? "הפקת הגרסה להורים" : "הפקת הדוח"}
          </button>
        </>
      }>
      <div className="export">
        <div className="stack grow">
          {!letter && (
            <div className="row" role="radiogroup" aria-label="איזה דוח">
              <label className="row small"><input type="radio" name="version" checked={!parents} disabled={busy} onChange={() => setParents(false)} /> הדוח המלא</label>
              <label className="row small"><input type="radio" name="version" checked={parents} disabled={busy} onChange={() => setParents(true)} /> גרסה להורים</label>
            </div>
          )}
          {forParents && (
            <div className="parents-version stack">
              <span className="small">אותם סעיפים מאושרים, בלי טבלאות הציונים. במקומן טבלה פשוטה: חזק / בטווח הגיל / קשה יותר, מחושבת מהציונים. נבנית במחשב הזה, שום דבר לא נשלח.</span>
              <Switch id="parents-numbers" label="להציג ציונים בגרסה להורים" checked={numbers} disabled={busy} onChange={setNumbers}
                hint={numbers ? "הציונים יופיעו בטבלה ובטקסט." : "בלי ציונים: משפט עם ציון יוצא מהגרסה להורים."} />
              {opening !== null && (
                <p className="small">
                  <b>משפט הפתיחה:</b> {opening.trim() ? opening : <span className="muted">(ריק)</span>}{" "}
                  <span className="muted">· משנים בהגדרות ← הדוח</span>
                </p>
              )}
            </div>
          )}
          {!check && !checkError && <WaitLine task="check" label="בדיקת הדוח" />}
          {!check && <ErrorLine error={checkError} retry={() => { setCheckError(null); setCheckRun((n) => n + 1); }} />}
          {busy && <WaitLine key={exportKind} task="export" speed={exportKind} label={letter ? "הפקת המכתב" : pdf ? "הפקת ה-PDF" : "הפקת קובץ ה-Word"} />}
          {check && !letter && (
            <ul className="checklist">
              {unsaved.map((e) => {
                const title = editSectionTitle(e);
                return (
                  <li key={e.place} className="bad">
                    <span aria-hidden="true">!</span>
                    <span>{title ? `יש עריכה שלא נשמרה בסעיף "${title}". שומרים או מבטלים אותה, ואז מפיקים.` : "יש תיקון שלא נשמר בשלב הסיום. שומרים או מבטלים אותו, ואז מפיקים."}</span>
                  </li>
                );
              })}
              {scoreSections.length > 0 && (
                <li className="warn">
                  <span aria-hidden="true">!</span>
                  <span>מספר שלא תואם את טבלת הציונים: {scoreSections.join(" · ")}. כדאי לבדוק לפני ההפקה.</span>
                </li>
              )}
              <li className={check.included_sections > 0 ? "ok" : "bad"}>
                <span aria-hidden="true">{check.included_sections > 0 ? "✓" : "!"}</span>
                <span>{check.included_sections} סעיפים עם פסקאות מאושרות</span>
              </li>
              {check.parents_chart_rows > 0 && forParents && (
                <li className="ok">
                  <span aria-hidden="true">✓</span>
                  <span>במקום טבלאות הציונים: טבלה פשוטה של חזק / בטווח הגיל / קשה יותר</span>
                </li>
              )}
              {check.parents_left_out > 0 && forParents && !numbers && (
                <li className="warn">
                  <span aria-hidden="true">!</span>
                  <span>
                    {check.parents_left_out === 1 ? "משפט אחד הושמט" : `${check.parents_left_out} משפטים הושמטו`} כי היה בהם מספר שנראה כמו ציון. כדי להשאיר אותם: לנסח בלי המספר, או להציג ציונים.
                  </span>
                </li>
              )}
              {check.score_tables > 0 && !forParents && (
                <li className="ok">
                  <Switch id="score-appendix" label="לצרף נספח טבלאות ציונים" checked={appendix} disabled={busy} onChange={setAppendix}
                    hint={appendix
                      ? (check.score_tables === 1 ? "טבלת הציונים תצורף בסוף הדוח." : `${check.score_tables} טבלאות ציונים יצורפו בסוף הדוח.`)
                      : "בלי נספח: הציונים מופיעים רק במה שכתבת בדוח."} />
                </li>
              )}
              {check.blocking.length === 0 ? (
                check.to_complete.length > 0 ? (
                  // The file goes out with these marks in it as they are: say so, not the opposite.
                  <li className="warn">
                    <span aria-hidden="true">!</span>
                    <span>
                      {check.to_complete.length === 1 ? "נשאר סימון אחד של [חסר: …] בדוח, והוא ייכנס לקובץ כמו שהוא" : `נשארו ${check.to_complete.length} סימונים של [חסר: …] בדוח, והם ייכנסו לקובץ כמו שהם`}
                      : {check.to_complete.join(" · ")}
                    </span>
                  </li>
                ) : (
                  <li className="ok"><span aria-hidden="true">✓</span><span>השמות חזרו, ולא נשארו תפקידים או "חסר מידע"</span></li>
                )
              ) : (
                check.blocking.map((b, i) => <li key={i} className="bad"><span aria-hidden="true">!</span><span>{b}</span></li>)
              )}
              {!letter && (check.completeness ?? []).length > 0 && (
                <li className="warn">
                  <span aria-hidden="true">!</span>
                  <details className="grow empty-list">
                    <summary>{check.completeness.length === 1 ? "בדיקת השלמות מצאה דבר אחד שכדאי לבדוק" : `בדיקת השלמות מצאה ${check.completeness.length} דברים שכדאי לבדוק`}</summary>
                    <ul className="small">{check.completeness.map((n, i) => <li key={i}>{n.text}</li>)}</ul>
                  </details>
                </li>
              )}
              {check.empty_sections.length > 0 && (
                <li className="warn">
                  <span aria-hidden="true">!</span>
                  <details className="grow empty-list">
                    <summary>{check.empty_sections.length === 1 ? "סעיף אחד ריק לא ייכלל בדוח" : `${check.empty_sections.length} סעיפים ריקים לא ייכללו בדוח`}</summary>
                    <span className="small muted">{check.empty_sections.join(" · ")}</span>
                  </details>
                </li>
              )}
            </ul>
          )}

          {!letter && (
            <div className="row" role="radiogroup" aria-label="סוג הקובץ">
              <label className="row small"><input type="radio" name="file-type" checked={!pdf} disabled={busy} onChange={() => { setPdf(false); setAskPdfMarks(false); }} /> Word (אפשר להמשיך לערוך)</label>
              <label className="row small"><input type="radio" name="file-type" checked={pdf} disabled={busy} onChange={() => setPdf(true)} /> PDF להדפסה בלבד (אי אפשר לשנות)</label>
            </div>
          )}
          {pdf && !letter && <span className="small muted">את ה-PDF אי אפשר לשנות. בהגדרות אפשר לבדוק אם עותק הוא המקורי.</span>}
          {pdf && !letter && check && check.to_complete.length > 0 && (
            <p className={askPdfMarks ? "small warn-text" : "small"} role={askPdfMarks ? "alert" : undefined}>
              ב-PDF אי אפשר להשלים אחר כך: {check.to_complete.length === 1 ? "הסימון [חסר: …] יישאר בקובץ" : "הסימונים [חסר: …] יישארו בקובץ"} כמו שהוא.
              {askPdfMarks && " להפיק בכל זאת?"}
            </p>
          )}
          {/* D-081: the file goes out without a password, and she is told so. */}
          <span className="small muted">הקובץ נפתח בלי סיסמה: כל מי שיקבל אותו יוכל לקרוא אותו.</span>
          {check && !letter && (
            <p className="small"><b>שם הקובץ:</b> <FileName name={shownFileName(forParents ? parentsFileName(check.file_name) : check.file_name, pdf)} /> <span className="muted">(בלי שם הילד)</span></p>
          )}
          {blocked && (
            <button type="button" className="btn btn-small align-start" onClick={() => { onClose(); go(backTo); }}>{unsaved.length > 0 ? "חזרה לעריכה" : "לסעיפים"}</button>
          )}
          <ErrorLine error={error} />
        </div>
        <aside className="page-preview" aria-hidden="true">
          <div className="mini-page serif">
            <span className="mini-conf">חסוי – מידע רפואי</span>
            <span className="mini-title">{forParents ? "דוח אבחון – גרסה להורים" : api.detail.meta.template === "emotional-v1" ? "דוח הערכה רגשית" : "דוח אבחון פסיכולוגי"}</span>
            {forParents && (
              <span className="mini-bands">
                <i className="on" /><i /><i />
                <i /><i className="on" /><i />
                <i /><i /><i className="on" />
              </span>
            )}
            {api.detail.sections.filter((s) => s.approved).slice(0, 5).map((s) => (
              <span key={s.key} className="mini-section">
                <b>{s.title}</b>
                <i /><i /><i className="short" />
              </span>
            ))}
            <span className="mini-foot">עמוד 1</span>
          </div>
        </aside>
      </div>
    </Dialog>
  );
}
