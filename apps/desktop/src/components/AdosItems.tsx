// D-222, beside the communication section: the ADOS-2 observations as simple choices. In her
// reports the same sentence serves a child who meets the criteria and one who does not, and
// only its ending changes; so for each thing she looks at she picks an ending, and one button
// puts the sentences in the section as her own paragraphs, under the three sub-headings. The
// sentences are fixed wording put together in the core: nothing is sent and no AI writes
// them. Each paragraph ends with the place for her example from the room. Plain text.
// Folded into one quiet line until opened (the writing page stays clean).
import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useKept } from "../kept";
import { useApp } from "../App";
import { ipc, type AdosItem } from "../ipc/client";
import { ErrorLine } from "./ui";
import "./SectionLibrary.css";
import "./AdosItems.css";

/** The items in the order they come, grouped under their parts' headings. */
export function byArea(items: readonly AdosItem[]): [string, AdosItem[]][] {
  const out: [string, AdosItem[]][] = [];
  for (const item of items) {
    const group = out.find(([title]) => title === item.area_title);
    if (group) group[1].push(item);
    else out.push([item.area_title, [item]]);
  }
  return out;
}

export function AdosItemsPanel(props: { caseId: string; onAdded: () => Promise<void> | void }) {
  const { fail, notify } = useApp();
  const [error, setError] = useState<string | null>(null);
  // Kept while the vault is open (memory only): her choices are there when she comes back
  // from another section, as she left them.
  const [picked, setPicked] = useKept<Record<string, string>>(`case:${props.caseId}:ados:picked`, {});
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useKept(`case:${props.caseId}:ados:open`, false);
  const adding = useRef(false);
  const items = useQuery({
    queryKey: ["ados-items", props.caseId],
    queryFn: () => ipc.adosItems(props.caseId),
  });
  const data = items.data;
  if (!data || data.length === 0) return null;

  const choices = data
    .filter((i) => picked[i.key])
    .map((i) => ({ item: i.key, option: picked[i.key] ?? "" }));

  // A second press while the paragraphs are being added does nothing.
  async function add() {
    if (adding.current || choices.length === 0) return;
    adding.current = true;
    setBusy(true);
    setError(null);
    try {
      const count = await ipc.addAdosParagraphs(props.caseId, choices);
      setPicked({});
      // Back to one quiet line: the paragraphs are on the page now.
      setOpen(false);
      notify(count === 1 ? "פסקה אחת נוספה לסעיף." : `${count} פסקאות נוספו לסעיף.`);
      await props.onAdded();
    } catch (e) {
      setError(fail(e as never));
    } finally {
      adding.current = false;
      setBusy(false);
    }
  }

  return (
    <details className="section-library ados-items" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>פריטי ADOS: לבחור משפטים קבועים</summary>
      <div className="stack library-body">
        <p className="muted small">בוחרים לכל פריט מה נצפה, והמשפט הקבוע נכנס לסעיף כפסקה שלך. לא נשלח ולא מנוסח ב-AI. בסוף כל פסקה יש מקום לדוגמה מהחדר.</p>
        {byArea(data).map(([title, group]) => (
          <div key={title} className="stack ados-area">
            <b className="small">{title}</b>
            {group.map((item) => {
              const chosen = item.options.find((o) => o.key === picked[item.key]);
              return (
                <div key={item.key} className="ados-item">
                  <div className="ados-pick">
                    <label htmlFor={`ados-${item.key}`} className="small">{item.title}</label>
                    <select id={`ados-${item.key}`} className="input" value={picked[item.key] ?? ""} disabled={busy}
                      onChange={(e) => setPicked((p) => Object.fromEntries(
                        [...Object.entries(p).filter(([key]) => key !== item.key), ...(e.target.value ? [[item.key, e.target.value]] : [])],
                      ) as Record<string, string>)}>
                      <option value="">לא נבחר</option>
                      {item.options.map((o) => <option key={o.key} value={o.key}>{o.label}</option>)}
                    </select>
                  </div>
                  {chosen && <p className="serif small ados-sentence">{chosen.text}</p>}
                </div>
              );
            })}
          </div>
        ))}
        <div className="row">
          <button type="button" className="btn btn-small btn-primary" disabled={busy || choices.length === 0} onClick={() => void add()}>
            {choices.length > 0 ? `להוסיף לסעיף (${choices.length})` : "להוסיף לסעיף"}
          </button>
          <span className="muted small">{choices.length > 0 ? "המשפטים ייכנסו לפי הסדר שברשימה, תחת שלוש הכותרות." : "פריט שלא נבחר לא נכתב."}</span>
        </div>
        <ErrorLine error={error} />
      </div>
    </details>
  );
}
