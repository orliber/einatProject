// D-227, beside a section: her recurring wording, by the clinical decision that calls for it.
// In her reports a decision has a fixed sentence ("the ADOS is negative", "the score does not
// show the ability", "communication is primary and the behaviour masks it"). She picks, and
// one button puts the sentences in the section as her own paragraphs. The wording is put
// together in the core, with the child's name and the scores of the case's tables: nothing
// is sent and no AI writes it. What only she knows stays as a "[חסר: …]" marker.
// Folded into one quiet line until opened (the writing page stays clean). Plain text.
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useKept } from "../kept";
import { useApp } from "../App";
import { ipc, type BankGroup } from "../ipc/client";
import { ErrorLine } from "./ui";
import "./SectionLibrary.css";
import "./AdosItems.css";
import "./PhraseBank.css";

/** `group/item` → the option she picked. */
type Picked = Record<string, string>;

const idOf = (group: string, item: string) => `${group}/${item}`;

/** Her picks as the core takes them, in the bank's order. */
export function choicesOf(groups: readonly BankGroup[], picked: Picked) {
  return groups.flatMap((g) => g.items
    .filter((i) => picked[idOf(g.key, i.key)])
    .map((i) => ({ group: g.key, item: i.key, option: picked[idOf(g.key, i.key)] ?? "" })));
}

export function PhraseBankPanel(props: { caseId: string; sectionKey: string; onAdded: () => Promise<void> | void }) {
  const { fail, notify } = useApp();
  const [error, setError] = useState<string | null>(null);
  // Kept while the vault is open (memory only): her picks are there when she comes back.
  const [picked, setPicked] = useKept<Picked>(`case:${props.caseId}:bank:${props.sectionKey}:picked`, {});
  const [open, setOpen] = useKept(`case:${props.caseId}:bank:${props.sectionKey}:open`, false);
  const [busy, setBusy] = useState(false);
  const adding = useRef(false);
  const panel = useRef<HTMLDetailsElement>(null);
  const client = useQueryClient();
  const bank = useQuery({
    queryKey: ["phrase-bank", props.caseId],
    queryFn: () => ipc.phraseBank(props.caseId),
  });
  const groups = (bank.data ?? []).filter((g) => g.section === props.sectionKey);
  if (groups.length === 0) return null;
  const choices = choicesOf(groups, picked);

  const pick = (id: string, option: string) => setPicked((p) => Object.fromEntries(
    [...Object.entries(p).filter(([key]) => key !== id), ...(option ? [[id, option]] : [])],
  ) as Picked);

  // A second press while the paragraphs are being added does nothing.
  async function add() {
    if (adding.current || choices.length === 0) return;
    adding.current = true;
    setBusy(true);
    setError(null);
    try {
      const count = await ipc.addBankParagraphs(props.caseId, props.sectionKey, choices);
      setPicked({});
      setOpen(false);
      notify(count === 1 ? "פסקה אחת נוספה לסעיף." : `${count} פסקאות נוספו לסעיף.`);
      await props.onAdded();
      // The panel folds, and the page under it moves up: the section stays in front of her.
      panel.current?.scrollIntoView({ block: "center" });
      // The scores may have changed since: the wording is read again next time.
      void client.invalidateQueries({ queryKey: ["phrase-bank", props.caseId] });
    } catch (e) {
      setError(fail(e as never));
    } finally {
      adding.current = false;
      setBusy(false);
    }
  }

  return (
    <details ref={panel} className="section-library phrase-bank" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>הניסוחים שלי: לבחור נוסח קבוע</summary>
      <div className="stack library-body">
        <p className="muted small">בוחרים מה הוחלט, והנוסח הקבוע שלך נכנס לסעיף כפסקה שלך, עם שם הילד/ה והציונים מהטבלה. לא נשלח ולא מנוסח ב-AI. מה שרק את יודעת מסומן [חסר: …] להשלמה.</p>
        {groups.map((g) => (
          <fieldset key={g.key} className="stack ados-area bank-group">
            <legend className="small"><b>{g.title}</b></legend>
            {g.hint && <span className="muted small">{g.hint}</span>}
            {g.items.map((item) => {
              const id = idOf(g.key, item.key);
              const chosen = item.options.find((o) => o.key === picked[id]);
              const only = item.options.length === 1 ? item.options[0] : undefined;
              return (
                <div key={item.key} className="ados-item">
                  {only ? (
                    <label className="bank-check small">
                      <input type="checkbox" checked={picked[id] === only.key} disabled={busy}
                        onChange={(e) => pick(id, e.target.checked ? only.key : "")} />
                      <span>{item.title}</span>
                    </label>
                  ) : (
                    <div className="ados-pick">
                      <label htmlFor={`bank-${id}`} className="small">{item.title}</label>
                      <select id={`bank-${id}`} className="input" value={picked[id] ?? ""} disabled={busy}
                        onChange={(e) => pick(id, e.target.value)}>
                        <option value="">לא נבחר</option>
                        {item.options.map((o) => <option key={o.key} value={o.key}>{o.label}</option>)}
                      </select>
                    </div>
                  )}
                  {chosen && <p className="serif small ados-sentence bank-sentence">{chosen.text}</p>}
                </div>
              );
            })}
          </fieldset>
        ))}
        <div className="row">
          <button type="button" className="btn btn-small btn-primary" disabled={busy || choices.length === 0} onClick={() => void add()}>
            {choices.length > 0 ? `להוסיף לסעיף (${choices.length})` : "להוסיף לסעיף"}
          </button>
          <span className="muted small">{choices.length > 0 ? "הנוסחים ייכנסו לפי הסדר הקבוע שלך, בסוף הסעיף." : "מה שלא נבחר לא נכתב."}</span>
        </div>
        <ErrorLine error={error} />
      </div>
    </details>
  );
}
