// D-229, beside the summary: what is primary and what is secondary. Her report is an
// argument: the referral is about behaviour, emotion or language, and the summary says which
// difficulty is the primary one. That is her decision. It goes with the request for the
// summary and the recommendations in fixed words, and the check before export holds it
// against the DSM outcome. The AI never chooses it.
import { useState } from "react";
import { useApp } from "../App";
import { ipc, type PrimaryAxis } from "../ipc/client";
import { ErrorLine } from "./ui";

export const AXES: [PrimaryAxis, string][] = [
  ["communication", "התקשורת ראשונית; ההתנהגות והרגש משניים או ממסכים"],
  ["emotional", "הרגש ראשוני; קשיי התקשורת משניים"],
  ["language", "השפה ראשונית; קשיי התקשורת משניים לפער השפתי"],
  ["attention", "הקשב והוויסות ראשוניים; קשיי התקשורת משניים"],
];

export function PrimaryAxisPanel(props: { caseId: string; axis?: PrimaryAxis | undefined; onSaved: () => Promise<void> | void }) {
  const { fail } = useApp();
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const change = async (value: string) => {
    setError(null);
    setSaving(true);
    try {
      await ipc.setPrimaryAxis(props.caseId, value ? (value as PrimaryAxis) : null);
      await props.onSaved();
    } catch (e) {
      setError(fail(e as never));
    } finally {
      setSaving(false);
    }
  };
  return (
    <section className="section-guide primary-axis" aria-label="מה ראשוני ומה משני">
      <div className="stack guide-body">
        <div className="field">
          <label htmlFor="primary-axis" className="small"><b>מה ראשוני ומה משני, כפי שקבעת</b></label>
          <select id="primary-axis" className="input" value={props.axis ?? ""} disabled={saving} onChange={(e) => void change(e.target.value)}>
            <option value="">לא נקבע</option>
            {AXES.map(([key, label]) => <option key={key} value={key}>{label}</option>)}
          </select>
        </div>
        <span className="muted small">זו ההכרעה שלך, והיא הלב של הסיכום. הסיכום וההמלצות ינוסחו לפיה, וה-AI לא משנה אותה.</span>
        <ErrorLine error={error} />
      </div>
    </section>
  );
}
