import { useId, useRef, useState, type KeyboardEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useApp } from "../../App";
import { useAi } from "../../ai";
import "../../components/Switch.css";
import { CloseIcon, EditIcon, ErrorLine, PlusIcon, Spinner } from "../../components/ui";
import { ipc, type StyleItem, type StyleKind, type StyleOverview, type StyleProfile, type StyleSectionState } from "../../ipc/client";
import { ItemText } from "./InferenceChain";
import { Interpretations } from "./Interpretations";
import { KIND_LABEL } from "./labels";
import { Learned } from "./Learned";

// הסגנון שלי · section by section (D-234). A clinician thinks of her report by its sections,
// not by "rules", "templates" and "inferences": the list is her report, and choosing a section
// shows everything the program knows about how she writes it, to change on the spot.

/** The row after the sections: how she reads scores, which belongs to no one section. */
export const SCORES_KEY = "scores";
export const GENERAL_KEY = "general";

/** What the kinds of the profile are called here, in the order a section is read. */
const GROUPS: { key: string; title: string; hint: string; kinds: StyleKind[]; add: string; placeholder: string }[] = [
  {
    key: "words", title: "משפטים וביטויים שלך", hint: "ביטויים שחוזרים אצלך ומשפטים שאת כותבת באותו נוסח. מקום ריק במשפט נכתב בסוגריים מסולסלים, למשל {תחום}.",
    kinds: ["phrase", "template"], add: "ביטוי או משפט משלך", placeholder: "למשל: ניכר קושי ב{תחום}, הבא לידי ביטוי ב{דוגמה}",
  },
  {
    key: "rules", title: "כללי כתיבה", hint: "איך לכתוב, ומה את לא כותבת.",
    kinds: ["rule", "avoid"], add: "כלל משלך", placeholder: "למשל: פסקת הסיכום פותחת בחוזקות של הילד",
  },
  {
    key: "thinking", title: "איך את מסיקה ובונה טיעון", hint: "מהממצא למסקנה, חיבור בין כלים וניסוח קריטריון. כלל הסקה משמש רק כשבחומרים של התיק יש ממצא כזה.",
    kinds: ["inference", "argument", "integration", "criterion"], add: "כלל הסקה משלך", placeholder: "בתצפית: הילד עוזב משימה באמצע ← מסקנה: קושי בהתמדה ← ניסוח: ניכר קושי ב{תחום} ← המלצה: תיווך בתחילת משימה",
  },
  {
    key: "example", title: "פסקה לדוגמה בסגנון שלך", hint: "פסקה על ילד בדוי, שמראה את הסגנון. אין בה שום דבר מהדוחות.",
    kinds: ["example"], add: "", placeholder: "",
  },
];

const LEVEL_WORD = ["עוד לא נלמד", "התחלה", "מוכר היטב"] as const;

function Level({ level }: { level: number }) {
  const l = Math.max(0, Math.min(2, level));
  return (
    <span className={`style-level style-level-${l}`}>
      <span className="style-level-dots" aria-hidden="true"><i /><i /><i /></span>
      <span className="style-level-word">{LEVEL_WORD[l]}</span>
    </span>
  );
}

export function SectionBoard({ o, running, onReadScores, start }: {
  o: StyleOverview;
  running: boolean;
  onReadScores: () => void;
  /** The section to open on (a link from a case's section). */
  start?: string | undefined;
}) {
  const known = (key: string | undefined) => key !== undefined && (key === SCORES_KEY || o.board.some((b) => b.key === key));
  const [chosen, setChosen] = useState<string>(known(start) ? (start as string) : GENERAL_KEY);
  const list = useRef<HTMLUListElement>(null);
  const scores = o.interpretations.filter((i) => i.item.approved && i.item.enabled).length;
  const scoresWaiting = o.interpretations.filter((i) => !i.item.approved).length;
  const rows = [
    ...o.board.slice(0, 1),
    // Right under "the whole report": it is about every section with a score in it.
    null,
    ...o.board.slice(1),
  ];

  /** Up and down move along the list, as in a list of files; Tab leaves it. */
  const onKey = (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp" && e.key !== "Home" && e.key !== "End") return;
    const buttons = Array.from(list.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    e.preventDefault();
    const to = e.key === "Home" ? 0 : e.key === "End" ? buttons.length - 1 : Math.max(0, Math.min(buttons.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)));
    buttons[to]?.focus();
    buttons[to]?.click();
  };

  const state = o.board.find((b) => b.key === chosen);
  return (
    <div className="style-board">
      <nav className="card style-sections" aria-label="הדוח שלך, סעיף אחר סעיף">
        <h2 id="style-sections-title">הדוח שלך, סעיף-סעיף</h2>
        <ul ref={list} onKeyDown={onKey}>
          {rows.map((b) => {
            const key = b?.key ?? SCORES_KEY;
            const on = chosen === key;
            const waiting = b ? b.waiting : scoresWaiting;
            return (
              <li key={key}>
                <button type="button" className={on ? "style-section on" : "style-section"} aria-current={on ? "true" : undefined} onClick={() => setChosen(key)}>
                  <span className="style-section-title">{b ? b.title : "פירוש ציונים"}</span>
                  {waiting > 0 && <span className="style-section-waiting">{waiting === 1 ? "אחד מחכה לך" : `${waiting} מחכים לך`}</span>}
                  {b ? <Level level={b.level} /> : <Level level={scores >= 3 ? 2 : scores > 0 ? 1 : 0} />}
                </button>
              </li>
            );
          })}
        </ul>
      </nav>
      {chosen === SCORES_KEY ? (
        <section className="card style-detail" aria-labelledby="style-detail-title">
          <header className="style-detail-head">
            <h2 id="style-detail-title">פירוש ציונים</h2>
            <p className="style-detail-lead">מה את כותבת על תוצאה של כל מבחן ותת-מבחן. שום פירוש לא משמש בדוח לפני שאישרת אותו.</p>
          </header>
          <Interpretations o={o} running={running} onRead={onReadScores} />
        </section>
      ) : state ? (
        <SectionDetail key={state.key} o={o} state={state} running={running} />
      ) : null}
    </div>
  );
}

function basis(state: StyleSectionState): string {
  const general = state.key === GENERAL_KEY;
  if (state.reports === 0) {
    return general
      ? "עוד אין דוחות ללמוד מהם. אפשר כבר עכשיו לכתוב כללים משלך."
      : "הסעיף הזה עוד לא הופיע באף דוח שלך. דוח שכולל אותו ילמד את התוכנה, ואפשר כבר עכשיו לכתוב כללים משלך.";
  }
  const more = state.level < 2 ? " עוד דוח או שניים יחדדו את התמונה." : "";
  if (general) return `${state.reports === 1 ? "נלמד מדוח אחד." : `נלמד מ-${state.reports} דוחות.`}${more}`;
  return `${state.reports === 1 ? "הסעיף מופיע בדוח אחד שלך." : `הסעיף מופיע ב-${state.reports} דוחות שלך.`}${more}`;
}

function SectionDetail({ o, state, running }: { o: StyleOverview; state: StyleSectionState; running: boolean }) {
  const ai = useAi();
  const general = state.key === GENERAL_KEY;
  const scope = general ? null : state.key;
  const facts = state.rhythm.length > 0 || state.order.length > 0 || state.openings.length > 0 || state.closings.length > 0;
  return (
    <section className="card style-detail" aria-labelledby="style-detail-title">
      <header className="style-detail-head">
        <div className="style-detail-title">
          <h2 id="style-detail-title">{general ? "מה נכון לכל הדוח" : state.title}</h2>
          <Level level={state.level} />
        </div>
        <p className="style-detail-lead">
          {basis(state)}
          {state.fit != null && ` הטיוטות ש-${ai} כתב כאן קרובות לכתיבה שלך ב-${state.fit} מתוך 100.`}
        </p>
      </header>

      {facts && (
        <div className="style-facts" role="group" aria-label="מה התוכנה מצאה בדוחות שלך">
          <h3>כך את כותבת {general ? "" : "את הסעיף הזה"}</h3>
          <dl>
            {state.order.length > 0 && (
              <div><dt>סדר הנושאים</dt><dd>{state.order.join(" ← ")}</dd></div>
            )}
            {state.openings.length > 0 && (
              <div><dt>את פותחת ב</dt><dd>{state.openings.map((t) => `«${t}…»`).join(" · ")}</dd></div>
            )}
            {state.closings.length > 0 && (
              <div><dt>את מסיימת ב</dt><dd>{state.closings.map((t) => `«${t}…»`).join(" · ")}</dd></div>
            )}
            {state.rhythm.length > 0 && (
              <div><dt>הקצב שלך</dt><dd><ul className="style-rhythm">{state.rhythm.map((t) => <li key={t}>{t}</li>)}</ul></dd></div>
            )}
          </dl>
          <p className="hint">נמצא במחשב שלך, בלי לשלוח דבר. {state.order.length > 0 && "הסדר משמש כהנחיה לסעיף כל עוד לא כתבת הנחיה משלך."}</p>
        </div>
      )}

      <Items o={o} scope={scope} running={running} />

      {general && <Learned o={o} />}
      <Preview o={o} sectionKey={state.key} general={general} />
    </section>
  );
}

/** The profile's items for one section, each changed on the spot: a switch, the wording,
 * removal, and items of her own. Every change is in use at once (a new version behind the
 * scenes); removal can be undone from the notice. */
function Items({ o, scope, running }: { o: StyleOverview; scope: string | null; running: boolean }) {
  const { fail, notify } = useApp();
  const qc = useQueryClient();
  const ids = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [adding, setAdding] = useState<string | null>(null);
  const [fresh, setFresh] = useState("");
  // While a build runs its draft is on the way: a change here would race with it.
  const locked = o.draft !== null || running;
  const profile: StyleProfile = o.active?.profile ?? { items: [], reports: 0 };
  const mine = profile.items.filter((i) => i.section === scope);

  /** `items` is the whole list, or a change to the list as it is when the change runs (an
   * undo runs later, over whatever she did meanwhile). */
  async function apply(items: StyleItem[] | ((now: StyleItem[]) => StyleItem[]), done?: { text: string; undo?: StyleItem }): Promise<boolean> {
    if (busy) return false;
    setBusy(true);
    setError(null);
    try {
      const now = qc.getQueryData<StyleOverview>(["style"])?.active?.profile ?? profile;
      await ipc.applyStyleProfile({ items: typeof items === "function" ? items(now.items) : items, reports: now.reports });
      await qc.invalidateQueries({ queryKey: ["style"] });
      await qc.invalidateQueries({ queryKey: ["style-preview"] });
      if (done) {
        const back = done.undo;
        notify(done.text, back ? { label: "ביטול", run: () => void apply((list) => (list.some((x) => x.id === back.id) ? list : [...list, back])) } : undefined);
      }
      return true;
    } catch (e) {
      setError(fail(e as never));
      return false;
    } finally {
      setBusy(false);
    }
  }
  const change = (item: StyleItem, to: Partial<StyleItem>) => profile.items.map((x) => (x.id === item.id ? { ...x, ...to } : x));

  return (
    <div className="style-groups">
      {locked && <p className="hint" role="note">{running ? "הבנייה רצה עכשיו. כשתסתיים אפשר לשנות כאן." : "טיוטת פרופיל מחכה לאישור שלך למעלה. אחרי האישור אפשר לשנות כאן."}</p>}
      {GROUPS.map((g) => {
        const list = mine.filter((i) => g.kinds.includes(i.kind));
        if (list.length === 0 && !g.add) return null;
        const headId = `${ids}-${g.key}`;
        return (
          <section key={g.key} className="style-group2" aria-labelledby={headId}>
            <div className="style-group2-head">
              <h3 id={headId}>{g.title}</h3>
              <span className="style-group2-count">{list.filter((i) => i.enabled).length > 0 ? `${list.filter((i) => i.enabled).length} בשימוש` : "עוד אין"}</span>
            </div>
            <p className="hint">{g.hint}</p>
            {list.length > 0 && (
              <ul className="style-rows">
                {list.map((item) => {
                  const textId = `${ids}-t-${item.id}`;
                  const isEditing = editing === item.id;
                  const save = async () => {
                    const t = text.trim();
                    if (!t || t === item.text) { setEditing(null); return; }
                    if (await apply(change(item, { text: t }), { text: "הנוסח נשמר ונכנס לשימוש." })) setEditing(null);
                  };
                  return (
                    <li key={item.id} className={item.enabled ? "style-row" : "style-row style-row-off"}>
                      <button type="button" role="switch" aria-checked={item.enabled} aria-label="בשימוש" aria-describedby={textId}
                        className={item.enabled ? "switch on" : "switch"} disabled={busy || locked}
                        onClick={() => void apply(change(item, { enabled: !item.enabled }), { text: item.enabled ? "כובה. לא ייכנס לטיוטות." : "הודלק. ייכנס לטיוטות." })}>
                        <span className="switch-knob" aria-hidden="true" />
                      </button>
                      <div className="style-row-body">
                        {isEditing ? (
                          <>
                            <textarea className="textarea" aria-label="הנוסח" rows={item.kind === "example" || item.kind === "inference" ? 4 : 2} maxLength={1200} autoFocus value={text}
                              onChange={(e) => setText(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === "Escape") { e.stopPropagation(); setEditing(null); }
                                else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void save(); }
                              }} />
                            <div className="row style-row-edit">
                              <button type="button" className="btn btn-primary btn-small" disabled={busy || !text.trim()} onClick={() => void save()}>שמירה</button>
                              <button type="button" className="btn btn-small btn-ghost" disabled={busy} onClick={() => setEditing(null)}>ביטול</button>
                            </div>
                          </>
                        ) : (
                          <>
                            <span id={textId} className={item.kind === "example" ? "style-row-text style-example" : "style-row-text"}><ItemText item={item} /></span>
                            <span className="style-row-meta">
                              {item.kind !== g.kinds[0] && <span>{KIND_LABEL[item.kind]}</span>}
                              {item.origin === "edits" && <span>מהתיקונים שלך</span>}
                              {item.origin === "manual" && <span>כתבת בעצמך</span>}
                              {item.origin === "edited" && <span>בניסוח שלך</span>}
                              {item.origin === "accepted" && <span>אישרת</span>}
                              {item.origin === "reports" && item.support > 1 && <span>ב-{item.support} דוחות</span>}
                              {!item.enabled && <span>כבוי</span>}
                            </span>
                          </>
                        )}
                      </div>
                      {!isEditing && !locked && (
                        <span className="style-row-actions">
                          <button type="button" className="btn icon-btn" aria-label="עריכת הנוסח" aria-describedby={textId} disabled={busy}
                            onClick={() => { setEditing(item.id); setText(item.text); }}><EditIcon /></button>
                          <button type="button" className="btn icon-btn" aria-label="הסרה" aria-describedby={textId} disabled={busy}
                            onClick={() => void apply(profile.items.filter((x) => x.id !== item.id), { text: "הוסר. לא יחזור גם בבנייה הבאה.", undo: item })}><CloseIcon /></button>
                        </span>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
            {g.add && !locked && (adding === g.key ? (
              <form className="style-add2" onSubmit={(e) => {
                e.preventDefault();
                const t = fresh.trim();
                const kind = g.kinds[0];
                if (!t || !kind) return;
                const item: StyleItem = { id: "", section: scope, kind, text: t, enabled: true, origin: "manual", support: 0 };
                void apply([...profile.items, item], { text: "נוסף ונכנס לשימוש." }).then((ok) => { if (ok) { setFresh(""); setAdding(null); } });
              }}>
                <label htmlFor={`${headId}-new`} className="visually-hidden">{g.add}</label>
                <textarea id={`${headId}-new`} className="textarea" rows={2} maxLength={1200} autoFocus value={fresh} placeholder={g.placeholder}
                  onChange={(e) => setFresh(e.target.value)}
                  onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); setAdding(null); } }} />
                <div className="row style-row-edit">
                  <button type="submit" className="btn btn-primary btn-small" disabled={busy || !fresh.trim()}>הוספה</button>
                  <button type="button" className="btn btn-small btn-ghost" onClick={() => setAdding(null)}>ביטול</button>
                </div>
              </form>
            ) : (
              <button type="button" className="btn btn-ghost btn-small style-add" disabled={busy} onClick={() => { setAdding(g.key); setFresh(""); }}>
                <PlusIcon size={15} /> {g.add}
              </button>
            ))}
          </section>
        );
      })}
      <ErrorLine error={error} />
    </div>
  );
}

/** Word for word what a drafting request is told about her style here. Read on her computer;
 * opening it sends nothing. */
function Preview({ o, sectionKey, general }: { o: StyleOverview; sectionKey: string; general: boolean }) {
  const { fail } = useApp();
  const ai = useAi();
  const [open, setOpen] = useState(false);
  const q = useQuery({
    queryKey: ["style-preview", sectionKey, o.active?.id ?? "", o.enabled],
    queryFn: () => ipc.styleSectionPreview(sectionKey),
    enabled: open,
  });
  const id = useId();
  return (
    <div className="style-preview">
      <button type="button" className="btn btn-ghost btn-small" aria-expanded={open} aria-controls={id} onClick={() => setOpen((v) => !v)}>
        {open ? "להסתיר" : `מה ${ai} מקבל על הסגנון שלך ${general ? "בכל סעיף" : "בסעיף הזה"}`}
      </button>
      {open && (
        <div id={id} className="style-preview-body" role="region" aria-label={`מה ${ai} מקבל על הסגנון שלך`}>
          {q.isPending && <p className="muted"><Spinner /> קורא…</p>}
          {q.error && <ErrorLine error={fail(q.error as never)} />}
          {q.data && (
            <>
              <p className="hint">
                {q.data.default_style
                  ? "עוד אין כאן משהו משלך (או שהסגנון כבוי), ולכן נשלחים כללי ברירת המחדל של התוכנה:"
                  : "אלה המילים שנשלחות עם כל בקשת ניסוח, בלי שום פרט מהתיקים. מרשימה ארוכה נבחר בכל בקשה מה שהכי מתאים לחומר של התיק, ובסעיף שנכתב מציונים מצטרפות הפרשנויות שאישרת לציונים של אותו תיק."}
              </p>
              <ol className="style-preview-lines">
                {q.data.lines.map((l, i) => <li key={i} className={l.startsWith("- ") ? "style-preview-item" : "style-preview-head"}>{l.startsWith("- ") ? l.slice(2) : l}</li>)}
              </ol>
            </>
          )}
        </div>
      )}
    </div>
  );
}
