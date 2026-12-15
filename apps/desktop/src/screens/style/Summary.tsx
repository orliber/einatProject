import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useApp } from "../../App";
import { useAi } from "../../ai";
import { Switch } from "../../components/Switch";
import { ErrorLine, UploadIcon } from "../../components/ui";
import { ipc, type StyleOverview } from "../../ipc/client";
import { RECOMMENDED } from "./labels";

// הסגנון שלי · where things stand (D-234)

/** The number of things the program knows and uses: the profile's items in use and the approved interpretations. */
export function knownCount(o: StyleOverview): number {
  return (o.active?.profile.items.filter((i) => i.enabled).length ?? 0)
    + o.interpretations.filter((i) => i.item.approved && i.item.enabled).length;
}

/** What is worth doing now, in one line and one button; `null` when nothing waits. */
export type NextStep = { line: string; action: string; run: () => void; disabled: boolean };

/** The page's top card: three figures in words, the one switch, and the one thing worth
 * doing now. It takes the place of the four-stage strip: the stages are how the program
 * works, and what she needs is where she stands. */
export function Summary({ o, next, onAdd, adding }: {
  o: StyleOverview;
  next: NextStep | null;
  onAdd: () => void;
  adding: boolean;
}) {
  const { fail, notify } = useApp();
  const ai = useAi();
  const qc = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const uploaded = o.sources.filter((s) => !s.finished).length;
  const finished = o.sources.length - uploaded;
  const known = knownCount(o);
  const fit = o.learned.fit_recent;

  async function toggleUse(on: boolean) {
    setError(null);
    try {
      await ipc.setStyleEnabled(on);
      notify(on ? "הסגנון שלך חזר לשימוש." : "הניסוח חזר לסגנון ברירת המחדל.");
      await qc.invalidateQueries({ queryKey: ["style"] });
    } catch (e) {
      setError(fail(e as never));
    }
  }

  return (
    <section className="card style-summary" aria-label="איפה הדברים עומדים">
      <dl className="style-figures">
        <div className="style-figure">
          <dt>הדוחות שלך</dt>
          <dd>
            <b>{o.sources.length}</b>
            <span>
              {finished > 0
                ? `${uploaded} שהעלית, ${finished === 1 ? "ואחד שסיימת" : `ו-${finished} שסיימת`} בתוכנה`
                : o.sources.length < RECOMMENDED ? `מומלץ ${RECOMMENDED} לפחות` : "מהם התוכנה לומדת"}
            </span>
          </dd>
        </div>
        <div className="style-figure">
          <dt>בשימוש בכל טיוטה</dt>
          <dd>
            <b>{known}</b>
            <span>{known === 1 ? "דבר אחד שהתוכנה יודעת עלייך" : "דברים שהתוכנה יודעת עלייך"}</span>
          </dd>
        </div>
        <div className="style-figure">
          <dt>קרבה לכתיבה שלך</dt>
          <dd>
            {fit != null ? (
              <>
                <b>{fit}<small> מתוך 100</small></b>
                <span>
                  {o.learned.fit_earlier != null
                    ? fit > o.learned.fit_earlier ? `עלה מ-${o.learned.fit_earlier}` : fit < o.learned.fit_earlier ? `ירד מ-${o.learned.fit_earlier}` : "בלי שינוי"
                    : `ב-${o.learned.fit_count} פסקאות ש-${ai} כתב`}
                </span>
              </>
            ) : (
              <>
                <b aria-hidden="true">–</b>
                <span>יימדד אחרי הטיוטות הראשונות</span>
              </>
            )}
          </dd>
        </div>
      </dl>
      <div className="style-summary-foot">
        {next ? (
          <p className="style-next" role="status">
            <span className="style-next-line">{next.line}</span>
            <button type="button" className="btn btn-primary" disabled={next.disabled} onClick={next.run}>{next.action}</button>
          </p>
        ) : (
          <p className="style-next style-next-calm" role="status">
            <span className="style-next-line">הכול מעודכן. דוח נוסף תמיד מחדד את התמונה.</span>
            <button type="button" className="btn" disabled={adding} onClick={onAdd}><UploadIcon /> הוספת דוח</button>
          </p>
        )}
        {o.active && (
          <Switch id="style-use" label="לכתוב בסגנון שלי" hint={o.enabled ? "כל טיוטה נכתבת לפי מה שמופיע כאן." : "כבוי: הטיוטות נכתבות בסגנון ברירת המחדל."}
            checked={o.enabled} onChange={(on) => void toggleUse(on)} />
        )}
      </div>
      <ErrorLine error={error} />
    </section>
  );
}
