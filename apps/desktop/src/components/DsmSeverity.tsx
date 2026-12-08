// The DSM-5 severity (round 43): one level for each domain, as she decides it. It goes with the
// DSM section's request in fixed words, and a paragraph that names another level gets a note.
// The AI never chooses it.
//
// D-221: above the levels, what she decided about the criteria: met, not met, or a suspicion
// left open. It goes with the section's request in fixed words too. A level is written only
// with criteria that are met, so the two level boxes are shown only then (or while she has
// decided nothing, as before).
import { useState } from "react";
import { useApp } from "../App";
import { ipc, type DsmOutcome, type DsmSeverity } from "../ipc/client";
import { ErrorLine } from "./ui";

const LEVELS: [number, string][] = [
  [1, "דרגה 1: נדרשת תמיכה"],
  [2, "דרגה 2: נדרשת תמיכה משמעותית"],
  [3, "דרגה 3: נדרשת תמיכה משמעותית מאוד"],
];

/** Her decision about the criteria, in the words of the list. */
export const OUTCOMES: [DsmOutcome, string][] = [
  ["met", "הקריטריונים מתקיימים"],
  ["not_met", "הקריטריונים אינם מתקיימים"],
  ["suspected", "נשאר חשד, בלי הכרעה"],
];

/** The words of an outcome, for the folded line. */
export function outcomeWords(outcome: DsmOutcome | null | undefined): string | null {
  return OUTCOMES.find(([key]) => key === outcome)?.[1] ?? null;
}

const DOMAINS = [
  ["social", "תקשורת חברתית ואינטראקציה חברתית"],
  ["restricted", "דפוסי התנהגות, תחומי עניין ופעילויות מוגבלים וחוזרים"],
] as const;

export function DsmSeverityPanel(props: { caseId: string; severity?: DsmSeverity | undefined; outcome?: DsmOutcome | undefined; onSaved: () => Promise<void> | void }) {
  const { fail } = useApp();
  const [error, setError] = useState<string | null>(null);
  // What she chose, until the case reloads: a second change goes out with the first one's
  // value for the other domain, and nothing changes while one is being saved.
  const [mine, setMine] = useState<{ social: number | null; restricted: number | null } | null>(null);
  const [saving, setSaving] = useState(false);
  const now = mine ?? { social: props.severity?.social ?? null, restricted: props.severity?.restricted ?? null };
  const change = async (domain: "social" | "restricted", value: string) => {
    setError(null);
    const next = { ...now, [domain]: value ? Number(value) : null };
    setMine(next);
    setSaving(true);
    try {
      await ipc.setDsmSeverity(props.caseId, next.social, next.restricted);
      await props.onSaved();
    } catch (e) {
      setError(fail(e as never));
    } finally {
      setMine(null);
      setSaving(false);
    }
  };
  const outcome = props.outcome ?? null;
  const changeOutcome = async (value: string) => {
    setError(null);
    setSaving(true);
    try {
      await ipc.setDsmOutcome(props.caseId, value ? (value as DsmOutcome) : null);
      await props.onSaved();
    } catch (e) {
      setError(fail(e as never));
    } finally {
      setSaving(false);
    }
  };
  const withLevels = outcome === null || outcome === "met";
  return (
    <section className="section-guide dsm-severity" aria-label="ההכרעה ורמת החומרה">
      <div className="stack guide-body">
        <div className="field">
          <label htmlFor="dsm-outcome" className="small"><b>ההכרעה, כפי שקבעת</b></label>
          <select id="dsm-outcome" className="input" value={outcome ?? ""} disabled={saving} onChange={(e) => void changeOutcome(e.target.value)}>
            <option value="">לא נקבעה</option>
            {OUTCOMES.map(([key, words]) => <option key={key} value={key}>{words}</option>)}
          </select>
        </div>
        {outcome === "not_met" && <p className="muted small">הסעיף נכתב באותו מבנה, קריטריון אחר קריטריון, עם הממצא שמראה שהוא אינו מתקיים, ובלי רמת חומרה.</p>}
        {outcome === "suspected" && <p className="muted small">הסעיף נכתב בלשון של חשד, עם מה שנדרש כדי להכריע, ובלי רמת חומרה.</p>}
        {withLevels && <b className="small">רמת החומרה, כפי שקבעת</b>}
        {withLevels && DOMAINS.map(([key, label]) => (
          <div key={key} className="field">
            <label htmlFor={`dsm-${key}`} className="small">{label}</label>
            <select id={`dsm-${key}`} className="input" value={now[key] ?? ""} disabled={saving} onChange={(e) => void change(key, e.target.value)}>
              <option value="">לא נקבעה</option>
              {LEVELS.map(([n, words]) => <option key={n} value={n}>{words}</option>)}
            </select>
          </div>
        ))}
        {withLevels && <p className="muted small">הדרגה נכתבת בסעיף בדיוק כפי שבחרת. פסקה שכתובה בה דרגה אחרת מקבלת הערה.</p>}
        <ErrorLine error={error} />
      </div>
    </section>
  );
}
