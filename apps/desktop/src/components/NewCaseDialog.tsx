import { useEffect, useRef, useState } from "react";
import { useShownName } from "../discreet";
import { AgeField, ageError, ageProblem, parseAge } from "./AgeField";
import { DateField, todayIso } from "./DateField";
import { useApp } from "../App";
import { personRoles, roleLabel } from "../i18n/he";
import { ipc, type IdentityInput, type NameMatch } from "../ipc/client";
import type { GrammaticalGender } from "../ipc/generated/GrammaticalGender";
import type { Identity } from "../ipc/generated/Identity";
import type { Role } from "../ipc/generated/Role";
import { CloseIcon, Dialog, ErrorLine } from "./ui";
import "./NewCaseDialog.css";
import { useAi } from "../ai";
import { consentToSave } from "../consentForm";

export interface PersonRow {
  id: string | null;
  role: Role;
  value: string;
  aliases: string;
  /** For a name the filter kept on its own: "נוסף אוטומטית" and why. */
  note?: string;
}

export function toIdentityInputs(rows: PersonRow[]): IdentityInput[] {
  return rows
    .filter((r) => r.value.trim())
    .map((r) => ({
      id: r.id,
      role: r.role,
      value: r.value.trim(),
      aliases: r.aliases.split(",").map((a) => a.trim()).filter(Boolean),
    }));
}

/** After a save: the rows as typed, with the ids the vault gave the people who had none, so
 *  the next save changes those people instead of making them again (the vault would drop the
 *  first and make a second, with a new id and a new tag). A person whose role was changed gets
 *  a new id from the vault too, so a row whose id the vault no longer lists is matched again.
 *  Matched by role and name; a row the vault did not keep (an empty name) stays without an id. */
export function withIds(rows: PersonRow[], saved: Identity[]): PersonRow[] {
  const kept = new Set(saved.map((s) => s.id));
  const taken = new Set(rows.map((r) => r.id).filter((id): id is string => id !== null && kept.has(id)));
  return rows.map((r) => {
    if (r.id !== null && kept.has(r.id)) return r;
    const i = saved.find((s) => !taken.has(s.id) && s.role === r.role && s.value === r.value.trim());
    if (!i) return r;
    taken.add(i.id);
    return { ...r, id: i.id };
  });
}

/** Rows of people whose names are hidden: role, name, other spellings or nicknames. */
export function PeopleEditor({ rows, onChange, childMissing = false }: { rows: PersonRow[]; onChange: (rows: PersonRow[]) => void; childMissing?: boolean }) {
  const set = (i: number, patch: Partial<PersonRow>) => onChange(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  return (
    <div className="people">
      <div className="person-row person-head" aria-hidden="true">
        <span>תפקיד</span><span>שם</span><span>כינויים וכתיב נוסף</span><span />
      </div>
      {rows.map((r, i) => (
        <div key={i} className="person-row">
          {r.note && <span className="person-note small muted"><span className="chip chip-sand">נוסף אוטומטית</span> {r.note}</span>}
          <label className="visually-hidden" htmlFor={`role-${i}`}>תפקיד</label>
          <select id={`role-${i}`} className="select" value={r.role} onChange={(e) => set(i, { role: e.target.value as Role })}
            disabled={r.role === "child"}>
            {(r.role === "child" ? (["child"] as Role[]) : personRoles).map((role) => (
              <option key={role} value={role}>{roleLabel[role]}</option>
            ))}
          </select>
          <label className="visually-hidden" htmlFor={`name-${i}`}>שם</label>
          <input id={`name-${i}`} className={r.role === "child" && childMissing ? "input bad" : "input"} placeholder={r.role === "child" ? "למשל: נועם" : "שם"} value={r.value}
            aria-invalid={r.role === "child" && childMissing ? true : undefined} onChange={(e) => set(i, { value: e.target.value })} />
          <label className="visually-hidden" htmlFor={`alias-${i}`}>כינויים</label>
          <input id={`alias-${i}`} className="input" placeholder={r.role === "child" ? "למשל: נועמי, נעמי" : "בפסיקים, לא חובה"} value={r.aliases}
            onChange={(e) => set(i, { aliases: e.target.value })} />
          {r.role !== "child" ? (
            <button type="button" className="btn icon-btn" aria-label={`הסרת ${roleLabel[r.role]}`} title="הסרה" onClick={() => onChange(rows.filter((_, j) => j !== i))}><CloseIcon /></button>
          ) : <span />}
        </div>
      ))}
      <button type="button" className="btn btn-small add-person"
        onClick={() => onChange([...rows, { id: null, role: "mother", value: "", aliases: "" }])}>+ הוספת אדם</button>
    </div>
  );
}

function nextCode(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}${String(d.getDate()).padStart(2, "0")}`;
}

/** Names already in another case (D-023): a sibling, a family seen before, the same child twice. */
export function useNameMatches(caseId: string | null, rows: PersonRow[]): NameMatch[] {
  const [found, setFound] = useState<NameMatch[]>([]);
  const names = rows.flatMap((r) => [r.value, ...r.aliases.split(",")]).map((n) => n.trim()).filter((n) => n.length >= 2);
  const key = names.join("|");
  useEffect(() => {
    let alive = true;
    const t = window.setTimeout(() => {
      const list = key ? key.split("|") : [];
      (list.length ? ipc.findNameMatches(caseId, list) : Promise.resolve([]))
        .then((m) => alive && setFound(m))
        .catch(() => undefined);
    }, 350);
    return () => {
      alive = false;
      window.clearTimeout(t);
    };
  }, [caseId, key]);
  return found;
}

/** "בתיק 1024", and "בתיק-1024" for a code that already says "תיק" (no "בתיק תיק-1024"). */
export function inCase(code: string): string {
  return code.startsWith("תיק") ? `ב${code}` : `בתיק ${code}`;
}

export function NameMatches({ found }: { found: NameMatch[] }) {
  // Another case's child is named by initials in discreet mode (D-192); what she typed stays.
  const shown = useShownName();
  if (!found.length) return null;
  return (
    <div className="name-matches" role="status">
      <b>שמות שכבר מופיעים בתיקים אחרים</b>
      <ul>
        {found.slice(0, 6).map((m) => (
          <li key={`${m.case_id}-${m.typed}-${m.value}`}>
            "{m.typed}": {roleLabel[m.role]} {inCase(m.case_code)}{m.child_name ? ` (${shown(m.child_name)})` : ""}{m.trashed ? ", בסל המחזור" : ""}
          </li>
        ))}
      </ul>
      <span className="small">אם זו אותה משפחה, כדאי לבדוק את התיק הקודם.</span>
    </div>
  );
}

/** The template of an emotional evaluation, as the core names it. */
export const EMOTIONAL_TEMPLATE = "emotional-v1";

export function NewCaseDialog({ onClose, onCreated, folderId = null }: { onClose: () => void; onCreated: (id: string) => void; folderId?: string | null }) {
  const { fail } = useApp();
  const ai = useAi();
  const [code, setCode] = useState(`תיק-${nextCode()}`);
  const [gender, setGender] = useState<GrammaticalGender>("male");
  /** D-228: a full assessment, or an emotional evaluation (a report of another kind). */
  const [kind, setKind] = useState<"full" | "emotional">("full");
  const [years, setYears] = useState("");
  const [months, setMonths] = useState("");
  const [consent, setConsent] = useState(false);
  const [consentDate, setConsentDate] = useState(todayIso());
  const [consentBy, setConsentBy] = useState("שני ההורים");
  const [rows, setRows] = useState<PersonRow[]>([
    { id: null, role: "child", value: "", aliases: "" },
    { id: null, role: "mother", value: "", aliases: "" },
    { id: null, role: "father", value: "", aliases: "" },
  ]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** D-155: opening without consent is asked once more; a case left without one waits for it. */
  const [askConsent, setAskConsent] = useState(false);
  const consentBox = useRef<HTMLInputElement>(null);
  const [childMissing, setChildMissing] = useState(false);
  const matches = useNameMatches(null, rows);

  async function submit(e: { preventDefault: () => void }, withoutConsent = false) {
    e.preventDefault();
    setError(null);
    if (!rows[0]?.value.trim()) {
      // The field itself is marked, and the keyboard goes to it: the line is beside the button.
      setChildMissing(true);
      document.getElementById("name-0")?.focus();
      return setError("צריך את שם הילד/ה, כדי שיוסתר בכל מקום.");
    }
    const badAge = ageProblem(years, months);
    if (badAge) return setError(ageError(badAge));
    if (consent && !consentDate) return setError("צריך את תאריך החתימה על ההסכמה (יום.חודש.שנה).");
    if (!consent && !withoutConsent) return setAskConsent(true);
    setBusy(true);
    try {
      const id = await ipc.createCase(
        {
          code: code.trim(),
          age: parseAge(years, months),
          child_gender: gender,
          current_section: null,
          retention_until: null,
          consent: consentToSave(null, consent, consentDate, consentBy),
          ...(kind === "emotional" ? { template: EMOTIONAL_TEMPLATE } : {}),
        },
        toIdentityInputs(rows),
      );
      if (folderId) await ipc.moveCase(id, folderId);
      onCreated(id);
    } catch (err) {
      setError(fail(err as never));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog help="new-case" title="תיק חדש" subtitle={`השמות נשמרים מוצפנים ומוסתרים לפני כל שליחה ל-${ai}.`} onClose={onClose}
      dirty={!busy && (years !== "" || months !== "" || rows.some((r) => r.value.trim() !== ""))}
      footer={(close) => (
        <>
          {/* What stops the case from opening is said here, beside the button she pressed, and
              never below the fold of a long form. */}
          <div className="grow new-case-say">
            {askConsent && !consent ? (
              <div className="stack consent-ask" role="alert" style={{ gap: 8 }}>
                <span className="warn-text">עוד לא סומנה הסכמת ההורים. בלי הסכמה שום דבר לא נשלח ל-{ai}. לפתוח את התיק בכל זאת?</span>
                <div className="row wrap-row">
                  <button type="button" className="btn btn-small" onClick={() => { setAskConsent(false); consentBox.current?.focus(); }}>לסמן הסכמה</button>
                  <button type="button" className="btn btn-small" disabled={busy} onClick={(e) => { setAskConsent(false); void submit(e, true); }}>לפתוח בלי הסכמה</button>
                </div>
              </div>
            ) : <ErrorLine error={error} />}
          </div>
          <button type="button" className="btn" onClick={close}>ביטול</button>
          <button type="submit" form="new-case" className="btn btn-primary" disabled={busy}>פתיחת התיק</button>
        </>
      )}>
      <form id="new-case" className="stack form-grid" onSubmit={submit}>
        <div className="row wrap">
          <div className="field">
            <label htmlFor="code">קוד התיק</label>
            <input id="code" className="input" value={code} onChange={(e) => setCode(e.target.value)} />
          </div>
          <fieldset className="field plain">
            <legend className="label">מין (להתאמה דקדוקית בדוח)</legend>
            <div className="row">
              <label className="radio"><input type="radio" name="g" checked={gender === "male"} onChange={() => setGender("male")} /> בן</label>
              <label className="radio"><input type="radio" name="g" checked={gender === "female"} onChange={() => setGender("female")} /> בת</label>
            </div>
          </fieldset>
          <AgeField idPrefix="nc" years={years} months={months} onChange={(y, m) => { setYears(y); setMonths(m); }} />
        </div>

        <fieldset className="field plain">
          <legend className="label">סוג הדוח</legend>
          <div className="row wrap">
            <label className="radio"><input type="radio" name="kind" checked={kind === "full"} onChange={() => setKind("full")} /> אבחון פסיכולוגי מלא</label>
            <label className="radio"><input type="radio" name="kind" checked={kind === "emotional"} onChange={() => setKind("emotional")} /> הערכה רגשית</label>
          </div>
          {kind === "emotional" && <p className="hint">דוח קצר יותר: בלי כלים, ציונים, DSM ורשימת אבחנות, ועם תצפית משפחתית. סוג הדוח נקבע בפתיחת התיק ואינו משתנה אחר כך.</p>}
        </fieldset>

        <div className="stack" style={{ gap: 8 }}>
          <span className="label">שמות שיוסתרו</span>
          <p className="hint">כל מי שמופיע בחומרים. גם כינויים וכתיב נוסף מוסתרים.</p>
          <PeopleEditor rows={rows} childMissing={childMissing && !rows[0]?.value.trim()} onChange={setRows} />
          <NameMatches found={matches} />
        </div>

        <div className="card consent">
          <label className="row"><input ref={consentBox} type="checkbox" checked={consent} onChange={(e) => { setConsent(e.target.checked); setAskConsent(false); }} />
            <b>ההורים חתמו על הסכמה לשימוש ב-{ai} בכתיבת הדוח</b></label>
          <p className="hint">בלי הסכמה אין שליחה ל-{ai}.</p>
          {consent && (
            <div className="row wrap">
              <div className="field">
                <label htmlFor="cdate">תאריך</label>
                <DateField id="cdate" value={consentDate} onChange={setConsentDate} notAfterToday />
              </div>
              <div className="field grow">
                <label htmlFor="cby">מי חתם (תפקיד, לא שם)</label>
                <input id="cby" className="input" value={consentBy} onChange={(e) => setConsentBy(e.target.value)} />
              </div>
            </div>
          )}
        </div>
      </form>
    </Dialog>
  );
}
