import { useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { AgeField, ageError, ageProblem, parseAge } from "../../components/AgeField";
import { DateField, isoToHe, todayIso } from "../../components/DateField";
import { useApp } from "../../App";
import { ipc } from "../../ipc/client";
import type { GrammaticalGender } from "../../ipc/generated/GrammaticalGender";
import { PeopleEditor, toIdentityInputs, withIds, type PersonRow } from "../../components/NewCaseDialog";
import { Dialog, ErrorLine } from "../../components/ui";
import type { CaseApi } from "../CaseScreen";
import { useAi } from "../../ai";
import { CasePrivacyCard } from "../../components/CasePrivacy";
import type { Identity } from "../../ipc/generated/Identity";
import { setLeaveGuard } from "../../leaveGuard";
import { CONSENT_FORM_VERSION, consentToSave, olderFormNote } from "../../consentForm";

/** The case's details, consent and the names hidden before every send. */
export function DetailsView({ api }: { api: CaseApi }) {
  const { fail, notify, go } = useApp();
  const qc = useQueryClient();
  const ai = useAi();
  const { detail, caseId, reload } = api;
  const m = detail.meta;
  const [code, setCode] = useState(m.code);
  const [gender, setGender] = useState<GrammaticalGender | null>(m.child_gender);
  const [years, setYears] = useState(m.age ? String(m.age.years) : "");
  const [months, setMonths] = useState(m.age ? String(m.age.months) : "");
  const [consent, setConsent] = useState(m.consent !== null);
  const [consentDate, setConsentDate] = useState(m.consent?.given_on ?? todayIso());
  const [consentBy, setConsentBy] = useState(m.consent?.given_by ?? "שני ההורים");
  // The parents signed today's form again: recorded only when she says so (D-115).
  const [resigned, setResigned] = useState(false);
  const olderForm = olderFormNote(m.consent);
  const [ownRetention, setOwnRetention] = useState(m.retention_until !== null);
  const [retention, setRetention] = useState(m.retention_until ?? detail.retention_default);
  const [rows, setRows] = useState<PersonRow[]>(() => {
    const r: PersonRow[] = detail.identities.map((i) => ({
      id: i.id, role: i.role, value: i.value, aliases: i.aliases.join(", "),
      ...(i.source === "manual" ? {} : { note: i.source === "metadata" ? i.reason || "מתכונות הקובץ או משולי המסמך" : i.reason }),
    }));
    return r.some((x) => x.role === "child") ? r : [{ id: null, role: "child", value: "", aliases: "" }, ...r];
  });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Set at once, before the screen is drawn again: the second click of a double click finds it.
  const working = useRef(false);

  // What the fields hold, to tell a change from what was last saved (or what she opened).
  const fieldsWith = (people: PersonRow[]) => JSON.stringify([code, gender, years, months, consent, consentDate, consentBy, resigned,
    ownRetention, retention, people.map((r) => [r.role, r.value, r.aliases])]);
  const fields = fieldsWith(rows);
  const [savedFields, setSavedFields] = useState(fields);
  const dirty = fields !== savedFields;

  /** After a change on the privacy card: what the vault now holds, keeping what she is typing.
   *  A name brought back leaves the list; a confirmed one is hers; a new role shows. */
  async function namesChanged(fresh: Identity[]) {
    const next = rows.flatMap((r): PersonRow[] => {
      if (r.id === null) return [r];
      const i = fresh.find((x) => x.id === r.id);
      if (!i) return [];
      return [i.source === "manual" ? { id: r.id, role: i.role, value: r.value, aliases: r.aliases } : { ...r, role: i.role }];
    });
    setRows(next);
    // The card saved this itself: it is not a change waiting for the save button.
    if (!dirty) setSavedFields(fieldsWith(next));
    await reload();
  }
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [typed, setTyped] = useState("");
  /** The question closed without deleting: what she typed goes with it, so a next time starts empty. */
  const closeDelete = () => {
    setConfirmDelete(false);
    setTyped("");
  };

  /** Saves; `false` when it did not (the reason is on the screen). */
  async function save(): Promise<boolean> {
    if (working.current) return false;
    setError(null);
    const refuse = (why: string) => {
      setError(why);
      return false;
    };
    // A wrong age is refused and said: saving it as "no age" would erase the age on file.
    const badAge = ageProblem(years, months);
    if (badAge) return refuse(ageError(badAge));
    if (consent && !consentDate) return refuse("צריך את תאריך החתימה על ההסכמה (יום.חודש.שנה).");
    if (ownRetention && !retention) return refuse("צריך תאריך לתזכורת השמירה (יום.חודש.שנה).");
    // As in a new case: without the child's name the vault drops the child, and the name is no longer hidden.
    const hadChild = detail.identities.some((i) => i.role === "child");
    if (hadChild && !rows.find((r) => r.role === "child")?.value.trim()) return refuse("צריך את שם הילד/ה, כדי שיוסתר בכל מקום.");
    working.current = true;
    setBusy(true);
    try {
      await ipc.updateCase(caseId, {
        ...m,
        code: code.trim(),
        child_gender: gender,
        age: parseAge(years, months),
        consent: consentToSave(m.consent, consent, consentDate, consentBy, resigned),
        retention_until: ownRetention ? retention : null,
      });
      const saved = await ipc.setIdentities(caseId, toIdentityInputs(rows));
      // The people added here now have ids: the next save changes them, not makes them again.
      setRows((now) => withIds(now, saved));
      setSavedFields(fields);
      await reload();
      notify("פרטי התיק נשמרו.");
      return true;
    } catch (e) {
      setError(fail(e as never));
      return false;
    } finally {
      working.current = false;
      setBusy(false);
    }
  }
  // Leaving with changes asks first (the stage buttons, "→ תיקים", the top bar).
  const guard = useRef({ dirty, save });
  useEffect(() => {
    guard.current = { dirty, save };
  });
  useEffect(() => setLeaveGuard({ dirty: () => guard.current.dirty, save: () => guard.current.save() }), []);

  async function remove() {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    try {
      await ipc.deleteCase(caseId);
      // The list she goes back to, and the recycle bin, are read again: the case is not left
      // in the list (or in "להמשיך") as if it were still open.
      await Promise.all(["cases", "trash"].map((k) => qc.invalidateQueries({ queryKey: [k] })));
      notify("התיק הועבר לסל המחזור (30 יום לשחזור).");
      // The case is gone: nothing here is left to save.
      guard.current = { dirty: false, save };
      go({ name: "cases" });
    } catch (e) {
      setError(fail(e as never));
      working.current = false;
      setBusy(false);
    }
  }
  // An empty code cannot be typed back; the word stands in for it.
  const deleteWord = m.code.trim() || "מחיקה";

  return (
    <div className="view">
      <div className="view-head">
        <div className="stack" style={{ gap: 4 }}>
          <h1>פרטי התיק ושמות להסתרה</h1>
          <p className="muted small">כל שם כאן מוחלף בתפקיד לפני שליחה, גם עם תחיליות וכתיב שונה.</p>
        </div>
        <button type="button" className="btn btn-primary btn-big" disabled={busy} onClick={() => void save()}>שמירת השינויים</button>
      </div>
      <div className="view-body details">
        <div className="card details-card stack grow names-card">
          <span className="label">שמות שיוסתרו</span>
          <p className="hint">אנשים ומקומות (גן, יישוב). כינויים וכתיב נוסף בפסיקים.</p>
          <PeopleEditor rows={rows} onChange={setRows} />
        </div>
        <div className="stack details-col">
          <div className="card details-card stack">
            <div className="row wrap">
              <div className="field">
                <label htmlFor="d-code">קוד התיק</label>
                <input id="d-code" className="input" value={code} onChange={(e) => setCode(e.target.value)} />
              </div>
              <fieldset className="field plain">
                <legend className="label">מין (להתאמה דקדוקית)</legend>
                <div className="row">
                  <label className="radio"><input type="radio" name="dg" checked={gender === "male"} onChange={() => setGender("male")} /> בן</label>
                  <label className="radio"><input type="radio" name="dg" checked={gender === "female"} onChange={() => setGender("female")} /> בת</label>
                </div>
              </fieldset>
              <AgeField idPrefix="d" years={years} months={months} onChange={(y, m) => { setYears(y); setMonths(m); }} />
            </div>
          </div>
          <div className="card consent">
            <label className="row"><input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />
              <b>ההורים חתמו על הסכמה לשימוש ב-{ai} בכתיבת הדוח</b></label>
            {consent && (
              <div className="row wrap">
                <div className="field">
                  <label htmlFor="d-cd">תאריך</label>
                  {/* Signed again: a fresh field, showing the date it now holds (the field keeps what was typed). */}
                  <DateField key={resigned ? "resigned" : "recorded"} id="d-cd" value={consentDate} onChange={setConsentDate} notAfterToday />
                </div>
                <div className="field grow">
                  <label htmlFor="d-cb">מי חתם (תפקיד, לא שם)</label>
                  <input id="d-cb" className="input" value={consentBy} onChange={(e) => setConsentBy(e.target.value)} />
                </div>
              </div>
            )}
            {consent && olderForm && (
              <div className="stack" style={{ gap: 4 }}>
                <p className="hint">
                  {resigned
                    ? `בשמירה ההסכמה תירשם לפי הנוסח הנוכחי (${CONSENT_FORM_VERSION}), עם תאריך החתימה החדש.`
                    : olderForm}
                </p>
                {!resigned && (
                  <button type="button" className="link-small align-start"
                    onClick={() => { setResigned(true); setConsentDate(todayIso()); }}>
                    ההורים חתמו מחדש על הנוסח הנוכחי
                  </button>
                )}
              </div>
            )}
          </div>
          <div className="card details-card stack">
            <b>תקופת השמירה</b>
            <p className="small muted">
              {ownRetention ? "תזכורת בתאריך שבחרת." : `תזכורת ב-${isoToHe(detail.retention_default)} (7 שנים, או גיל 25, המאוחר).`}
              {" "}התוכנה לא מוחקת לבד.
            </p>
            <label className="row"><input type="checkbox" checked={ownRetention} onChange={(e) => setOwnRetention(e.target.checked)} /> תאריך אחר</label>
            {ownRetention && (
              <div className="field">
                <label htmlFor="d-ret">תזכורת ב-</label>
                <DateField id="d-ret" value={retention} onChange={setRetention} />
              </div>
            )}
          </div>
          <CasePrivacyCard caseId={caseId} identities={detail.identities} onChanged={namesChanged} />
          <div className="card details-card stack danger-zone">
            <b>מחיקת התיק</b>
            <p className="small muted">נשמר בסל המחזור 30 יום, ואז נמחק לצמיתות (אחרי שנשמר גיבוי).</p>
            <button type="button" className="btn btn-danger-quiet" onClick={() => setConfirmDelete(true)}>מחיקת התיק…</button>
          </div>
        </div>
      </div>
      <ErrorLine error={error} />
      {confirmDelete && (
        <Dialog narrow title="מחיקת התיק" onClose={closeDelete}
          footer={<><span className="grow" /><button type="button" className="btn" onClick={closeDelete}>ביטול</button>
            <button type="button" className="btn btn-danger" disabled={busy || typed.trim() !== deleteWord} onClick={() => void remove()}>מחיקה</button></>}>
          <div className="stack">
            <p>{m.code.trim() ? "כדי לוודא, הקלידי את קוד התיק: " : "כדי לוודא, הקלידי את המילה: "}<b>{deleteWord}</b></p>
            <label className="visually-hidden" htmlFor="del-code">{m.code.trim() ? "קוד התיק" : "המילה מחיקה"}</label>
            <input id="del-code" className="input" value={typed} onChange={(e) => setTyped(e.target.value)} autoFocus />
          </div>
        </Dialog>
      )}
    </div>
  );
}
