import { scrollGlide } from "../motionPref";
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { useDiscreet, useShownName } from "../discreet";
import { getKept, useKept } from "../kept";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useApp } from "../App";
import { TopBar } from "../components/TopBar";
import { ReviewDialog } from "../components/ReviewDialog";
import { CasePicker } from "../components/CasePicker";
import { ErrorLine, CloseIcon } from "../components/ui";
import { clock as elapsedClock, estimateMs, learned, leftText, LiveText, recordDuration, timed, useLive, WaitLine, wordsSoFar } from "../components/Progress";
import { useHoldUnsaved } from "../components/Unsaved";
import { LocalText, type LocalTextHandle } from "../components/LocalText";
import { plainText, RichText } from "../components/RichText";
import { ConfirmDialog } from "./library/LibraryDialogs";
import { ipc, type ConsultationSummary, type Prepared } from "../ipc/client";
import { useRotating, useRotatingPlaceholder } from "../components/Rotating";
import { CONSULT_HINTS, CONSULT_IDEAS } from "../i18n/suggestions";
import "./ConsultScreen.css";
import { useAi } from "../ai";
import { notSentMessage } from "../sending";

interface Turn {
  role: "user" | "assistant";
  text: string;
  /** What the filter hid before sending (user turns). */
  hidden?: string[];
  demo?: boolean;
  /** Unix seconds. */
  at: number;
  /** A user turn still waiting for the review screen or for the answer. */
  pending?: boolean;
}

const now = () => Math.floor(Date.now() / 1000);

function clock(at: number): string {
  return new Date(at * 1000).toLocaleTimeString("he-IL", { hour: "2-digit", minute: "2-digit" });
}

/** When the protected clipboard lets go of a copy (the app says how long: 20 s on a Mac). */
function clearsIn(seconds: number): string {
  return seconds === 60 ? "יימחק מהלוח בעוד דקה" : `יימחק מהלוח בעוד ${seconds} שניות`;
}

/** Days between `at` and today, by the calendar (0 = today). */
function daysAgo(at: number): number {
  const d = new Date(at * 1000);
  return Math.round((new Date(new Date().toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86_400_000);
}

/** The time today, "אתמול", or the date, for the list of conversations. */
function when(at: number): string {
  const days = daysAgo(at);
  if (days <= 0) return clock(at);
  if (days === 1) return "אתמול";
  return new Date(at * 1000).toLocaleDateString("he-IL");
}

/** The list of conversations in three groups, like a mail client (round 45). */
const GROUPS: { id: string; label: string; of: (days: number) => boolean }[] = [
  { id: "today", label: "היום", of: (d) => d <= 0 },
  { id: "yesterday", label: "אתמול", of: (d) => d === 1 },
  { id: "earlier", label: "קודם", of: (d) => d > 1 },
];

/** The first question, shortened, as the conversation's name. */
function titleOf(turns: Turn[]): string {
  const first = turns.find((t) => t.role === "user")?.text.trim().replace(/\s+/g, " ") ?? "";
  return first.length > 40 ? `${first.slice(0, 40).trimEnd()}…` : first;
}

/** "Claude is writing…" with the seconds waited, so a long answer never looks stuck; and the
 *  answer itself as it is written, with the names put back on this computer (D-203). */
function Typing({ since, approval, follow }: { since: number; approval: string | null; follow?: () => void }) {
  const ai = useAi();
  const { status } = useApp();
  const { words, text } = useLive(approval ?? undefined);
  // About how long an answer takes here, at this answer speed (measured on this computer).
  const [estimate] = useState(() => estimateMs("consult", status.speed, status.demo_mode));
  const [known] = useState(() => status.demo_mode || learned("consult", status.speed));
  const [t, setT] = useState(() => Date.now());
  useEffect(() => {
    const i = window.setInterval(() => setT(Date.now()), 1000);
    return () => window.clearInterval(i);
  }, []);
  const elapsed = Math.max(0, t - since);
  return (
    <div className="chat-row chat-row-ai" role="status">
      <span className="chat-avatar" aria-hidden="true">{ai.charAt(0)}</span>
      <div className={text ? "chat-bubble chat-bubble-ai chat-live" : "chat-bubble chat-bubble-ai chat-typing"}>
        {/* The conversation follows the answer down word by word, like any chat. */}
        <LiveText text={text} className="live-text-chat serif" rich onGrow={follow} />
        {!text && <span className="dots" aria-hidden="true"><i /><i /><i /></span>}
        {/* A screen reader hears "כותב" once: the clock that moves every second is for the eyes
            only, or it would be read again and again while she waits (UID-12). */}
        <span className="muted small">
          {ai} כותב<span aria-hidden="true">{elapsed >= 2000 ? ` · ${elapsedClock(elapsed)} · ${leftText(elapsed, estimate, known)}` : "…"}{words >= 5 ? ` · ${wordsSoFar(words)}` : ""}</span>
        </span>
      </div>
    </div>
  );
}

export function ConsultScreen({ caseId }: { caseId?: string | undefined }) {
  const { fail, status, go } = useApp();
  const shown = useShownName();
  const discreet = useDiscreet();
  const ai = useAi();
  const qc = useQueryClient();
  const cases = useQuery({ queryKey: ["cases"], queryFn: ipc.listCases });
  const saved = useQuery({ queryKey: ["consultations"], queryFn: ipc.consultations });
  // The case a new conversation is about (null: a general question).
  // Kept while she works elsewhere: a question on its way, and its answer, are here when she
  // comes back (the answer arrives even if this screen is closed).
  const [scope, setScope] = useKept<string | null>("consult:scope", caseId ?? null);
  const [conversation, setConversation] = useKept<string | null>("consult:conversation", null);
  const [turns, setTurns] = useKept<Turn[]>("consult:turns", []);
  // The question being typed lives in its box (F1a); `message` is the kept, debounced copy.
  const [message, setMessage] = useKept("consult:message", "");
  const [messageEmpty, setMessageEmpty] = useState(() => !message.trim());
  /** The last text the box reported, to tell its own reports from changes made elsewhere. */
  const reported = useRef(message);
  const [busy, setBusy] = useKept("consult:busy", false);
  const [waitingSince, setWaitingSince] = useKept<number | null>("consult:waiting", null);
  const [sending, setSending] = useKept<string | null>("consult:sending", null);
  const hint = `${useRotatingPlaceholder(CONSULT_HINTS, !messageEmpty)} · שמות יוסתרו אוטומטית`;
  const [review, setReview] = useKept<{ prepared: Prepared; text: string } | null>("consult:review", null);
  // A question typed (or waiting in the review) is kept in the vault if it locks meanwhile.
  // By the box's emptiness, which flips at the first key: typing without a pause is held too.
  const typed = !messageEmpty ? message : (review?.text ?? null);
  const holdLive = useHoldUnsaved(scope, `שאלה בשיחה עם ${ai}`, typed, "consult");
  const [copied, setCopied] = useState<{ i: number; seconds: number } | null>(null);
  const [deleting, setDeleting] = useState<ConsultationSummary | null>(null);
  const [error, setError] = useKept<string | null>("consult:error", null);
  // A line of the question the check left out (D-082): said under the answer.
  const [leftOut, setLeftOut] = useState(false);
  const end = useRef<HTMLDivElement>(null);
  const input = useRef<LocalTextHandle>(null);
  const caseList = cases.data ?? [];
  const selectedCase = caseList.find((c) => c.id === scope);
  // What the conversation is about, by its scope, never by whether the case list has it: a case
  // in the trash, or a list still loading, must not turn it into "no case data" (review of #109).
  // D-192: a case is named by the child's initials while discreet mode is on, here and in the
  // list of earlier conversations (the core's label is "name · code").
  const caseLabel = (caseId: string | null, label: string | null | undefined): string | null => {
    const c = caseId ? caseList.find((k) => k.id === caseId) : undefined;
    if (c) return c.child_name ? `${shown(c.child_name)} · ${c.meta.code}` : c.meta.code;
    if (!label) return null;
    const cut = label.lastIndexOf(" · ");
    return cut > 0 ? `${shown(label.slice(0, cut))}${label.slice(cut)}` : label;
  };
  const backCase = caseId !== undefined ? caseList.find((c) => c.id === caseId) : undefined;
  const backName = backCase ? (backCase.child_name ? shown(backCase.child_name) : backCase.meta.code) : null;
  const savedOne = saved.data?.find((c) => c.id === conversation);
  const savedLabel = savedOne ? caseLabel(savedOne.case_id, savedOne.case_label) : null;
  const scopeLabel = scope === null
    ? "שאלה כללית · בלי פרט מתיק"
    : selectedCase ? `על התיק של ${selectedCase.child_name ? shown(selectedCase.child_name) : selectedCase.meta.code}`
      : savedLabel ? `על התיק של ${savedLabel}` : "על תיק שכבר לא ברשימה";
  // The title of an earlier conversation is the first line of her question, which can hold a
  // name: in discreet mode it is "שיחה" and the date.
  const historyTitle = (c: { title: string }) => (discreet ? "שיחה" : c.title || "שיחה");

  // The answer was written before her eyes: the finished one takes its place without sliding in.
  const sawLive = useRef(false);
  const [settled, setSettled] = useState<number | null>(null);
  const followDown = useCallback(() => {
    sawLive.current = true;
    end.current?.scrollIntoView({ block: "end" });
  }, []);
  // Follow the conversation down, like any chat.
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end", behavior: scrollGlide() });
  }, [turns.length, waitingSince]);
  // The kept question changed elsewhere (given back after a failed preparation, maybe while
  // another visit of this screen was open): the box takes it, unless she has typed in it since.
  useEffect(() => {
    const box = input.current;
    if (!box || message === reported.current) return;
    if (box.value() === reported.current) box.set(message);
    else reported.current = message;
  }, [message]);

  function startNew(nextScope: string | null = scope) {
    setConversation(null);
    setTurns([]);
    setScope(nextScope);
    setError(null);
    input.current?.focus();
  }

  // Opened from another case: a new conversation about it, unless a question is still on its way.
  useEffect(() => {
    if (caseId === undefined || caseId === getKept<string | null>("consult:scope", null)) return;
    if (getKept("consult:busy", false) || getKept<number | null>("consult:waiting", null) !== null || getKept<unknown>("consult:review", null) !== null) return;
    setConversation(null);
    setTurns([]);
    setScope(caseId);
    setError(null);
  }, [caseId, setConversation, setTurns, setScope, setError]);

  async function open(c: ConsultationSummary) {
    setError(null);
    try {
      const view = await ipc.consultation(c.id);
      setConversation(view.id);
      setScope(view.case_id);
      setTurns(view.turns.map((t) => ({ role: t.role === "user" ? "user" : "assistant", text: t.text, hidden: t.hidden, demo: t.demo, at: t.at })));
    } catch (e) {
      setError(fail(e as never));
    }
  }

  const dropPending = () => setTurns((all) => all.filter((t) => !t.pending));

  async function send(approvalId: string, hidden: string[]) {
    const started = Date.now();
    setWaitingSince(started);
    setSending(approvalId);
    try {
      const r = await ipc.sendConsult(approvalId);
      if (!status.demo_mode) recordDuration("consult", status.speed, Date.now() - started);
      setLeftOut(r.left_out);
      setConversation(r.conversation_id);
      const at = now();
      setTurns((all) => [
        ...all.map((t) => (t.pending ? { ...t, pending: false, hidden } : t)),
        { role: "assistant", text: r.answer, demo: r.demo, at },
      ]);
      // The finished answer and the one being written are never on the page together.
      setWaitingSince(null);
      setSending(null);
      if (sawLive.current) setSettled(at);
      sawLive.current = false;
      await qc.invalidateQueries({ queryKey: ["consultations"] });
    } catch (err) {
      dropPending();
      setError(fail(err as never));
    } finally {
      setWaitingSince(null);
      setSending(null);
      input.current?.focus();
    }
  }

  async function ask(e?: FormEvent) {
    e?.preventDefault();
    // What is in the box now, never the debounced copy.
    const text = (input.current?.value() ?? message).trim();
    if (!text || busy || waitingSince) return;
    setError(null);
    setBusy(true);
    // The question shows at once, as in any chat; it is marked until it is sent.
    setTurns((all) => [...all, { role: "user", text, at: now(), pending: true }]);
    if (input.current) input.current.set("");
    else setMessage("");
    try {
      const prepared = await timed("prepare", ipc.prepareConsult(scope, conversation, text), "consult");
      // Round 26: what the gate cleared goes at once; the review only when she asked for it.
      if (status.review_always) {
        setReview({ prepared, text });
      } else if (prepared.approval_id) {
        await send(prepared.approval_id, prepared.hidden);
      } else {
        dropPending();
        setMessage(text);
        if (input.current) input.current.set(text);
        setError(notSentMessage(prepared));
      }
    } catch (err) {
      dropPending();
      setMessage(text);
      setError(fail(err as never));
    } finally {
      setBusy(false);
    }
  }

  async function copy(i: number, text: string) {
    // Answers about a case may hold names: only the protected clipboard (out of clipboard
    // history, cleared after a minute, 20 seconds on a Mac). No fallback to the ordinary one.
    // The marks stay out.
    let seconds: number;
    try {
      seconds = await ipc.copySecret(plainText(text));
    } catch (err) {
      setError(fail(err as never));
      return;
    }
    setCopied({ i, seconds });
    window.setTimeout(() => setCopied((c) => (c?.i === i ? null : c)), 4000);
  }

  const locked = conversation !== null; // An open conversation stays with its case.
  // While a question is on its way, the conversation on screen must stay the same one.
  const inFlight = busy || waitingSince !== null || review !== null;
  const title = selectedCase ? `שאלה על ${selectedCase.child_name ? shown(selectedCase.child_name) : selectedCase.meta.code}` : "שאלה מקצועית";

  return (
    <div className="page page-fit">
      <TopBar active="consult" />
      <div className="consult">
        <aside className="consult-side">
          <div className="row consult-side-head">
            <h1 className="grow">התייעצות</h1>
            <button type="button" className="btn btn-small" disabled={inFlight} onClick={() => startNew(null)}>+ שיחה חדשה</button>
          </div>

          <div className="stack consult-scope" role="radiogroup" aria-label="על מה השאלה?">
            <span className="label">על מה השאלה?</span>
            <button type="button" role="radio" aria-checked={scope === null} disabled={locked || inFlight}
              className={scope === null ? "scope on" : "scope"} onClick={() => setScope(null)}>
              <b>שאלה מקצועית כללית</b><span className="small muted">בלי שום פרט מתיק</span>
            </button>
            <button type="button" role="radio" aria-checked={scope !== null} disabled={locked || inFlight || !caseList.length}
              className={scope !== null ? "scope on" : "scope"} onClick={() => setScope(scope ?? caseList[0]?.id ?? null)}>
              <b>על תיק</b>
              <span className="small muted">{caseList.length ? "נשלחים רק סעיפים שאישרת, אחרי הסתרה" : cases.isLoading ? "טוען את התיקים…" : "עוד אין תיקים"}</span>
            </button>
            {scope !== null && !locked && (
              <div className="field consult-case">
                <label htmlFor="consult-case">התיק</label>
                <CasePicker id="consult-case" value={scope} onChange={setScope} />
              </div>
            )}
            {locked && <span className="hint">שיחה שמורה נשארת עם התיק שלה. לשאלה על תיק אחר: "שיחה חדשה".</span>}
          </div>

          <nav className="consult-history" aria-label="שיחות קודמות">
            <span className="label">שיחות קודמות</span>
            {saved.data?.length === 0 && <span className="muted small">השיחות נשמרות כאן, מוצפנות בכספת.</span>}
            {GROUPS.map((g) => {
              const list = (saved.data ?? []).filter((c) => g.of(daysAgo(c.updated_at)));
              if (!list.length) return null;
              return (
                <div key={g.id} className="history-group">
                  <span className="history-group-label small">{g.label}</span>
                  <ul aria-label={g.label}>
                    {list.map((c) => (
                      <li key={c.id} className={c.id === conversation ? "on" : undefined}>
                        <button type="button" className="history-item" disabled={inFlight} onClick={() => void open(c)} aria-current={c.id === conversation ? "true" : undefined}>
                          <span className="history-title">{historyTitle(c)}</span>
                          <span className="history-meta">{c.case_label ? `על התיק של ${caseLabel(c.case_id, c.case_label) ?? ""}` : "שאלה כללית"}{g.id !== "yesterday" ? ` · ${when(c.updated_at)}` : ""}</span>
                        </button>
                        <button type="button" className="icon-btn history-delete" disabled={inFlight} aria-label={`מחיקת השיחה ${historyTitle(c)}`} onClick={() => setDeleting(c)}><CloseIcon /></button>
                      </li>
                    ))}
                  </ul>
                </div>
              );
            })}
          </nav>
        </aside>

        {/* The page's main, with no box of its own: the conversation keeps its name as a region. */}
        <div role="main" className="consult-main">
        <section className="card consult-chat" aria-label="השיחה" data-page-content="">
          {/* Opened from a case: the way back to it, one click (the case's header and steps are
              not on this screen). */}
          {caseId !== undefined && (
            <button type="button" className="link-btn align-start consult-back" onClick={() => go({ name: "case", id: caseId, view: "report" })}>
              → חזרה לתיק{backName ? ` של ${backName}` : ""}
            </button>
          )}
          {turns.length > 0 && (
            <div className="consult-head">
              <strong className="consult-head-title">{titleOf(turns) || title}</strong>
              <span className="chip chip-sand">{scopeLabel}</span>
            </div>
          )}
          <div className="consult-body" aria-live="polite">
            {turns.length === 0 && (
              <div className="consult-empty">
                <h2>{title}</h2>
                <p className="muted">כלי אבחון, ניסוח, ספרות או שיקולים קליניים. ההחלטה המקצועית נשארת שלך.</p>
                <span className="label ideas-label">אפשר להתחיל מאחת מאלה</span>
                <Ideas onPick={(q) => { if (input.current) input.current.set(q); else setMessage(q); input.current?.focus(); }} />
              </div>
            )}
            {turns.map((t, i) =>
              t.role === "user" ? (
                <div key={i} className={t.pending ? "chat-row chat-row-me pending" : "chat-row chat-row-me"}>
                  <div className="chat-col">
                    <div className="chat-bubble chat-bubble-me">{t.text}</div>
                    <span className="chat-meta">
                      {t.pending ? "ממתינה לשליחה…" : clock(t.at)}
                      {!t.pending && t.hidden && (
                        <> · <span className="shield-note">🔒 {t.hidden.length ? `הוסתרו לפני השליחה: ${t.hidden.join(", ")}` : "לא נמצאו פרטים מזהים"}</span></>
                      )}
                    </span>
                  </div>
                </div>
              ) : (
                <div key={i} className={settled === t.at ? "chat-row chat-row-ai chat-settled" : "chat-row chat-row-ai"}>
                  <span className="chat-avatar" aria-hidden="true">{ai.charAt(0)}</span>
                  <div className="chat-col">
                    <div className="chat-bubble chat-bubble-ai serif">
                      {t.demo && <span className="chip chip-sand chat-demo">הדגמה</span>}
                      <RichText text={t.text} />
                    </div>
                    <span className="chat-meta">
                      {ai} · {clock(t.at)}
                      <button type="button" className="link-btn chat-copy" onClick={() => void copy(i, t.text)}>{copied?.i === i ? "הועתק ✓" : "העתקה"}</button>
                      {copied?.i === i && <span className="chat-copy-note" role="status">{clearsIn(copied.seconds)}</span>}
                    </span>
                  </div>
                </div>
              ),
            )}
            {waitingSince && <Typing since={waitingSince} approval={sending} follow={followDown} />}
            {busy && !waitingSince && !review && (
              <div className="chat-row chat-row-ai">
                <span className="chat-avatar" aria-hidden="true">{ai.charAt(0)}</span>
                <div className="chat-bubble chat-bubble-ai chat-typing grow"><WaitLine task="prepare" speed="consult" delay={0} label="מסתירה שמות ובודקת מה יוצא מהמחשב" /></div>
              </div>
            )}
            <div ref={end} />
          </div>
          <form className="chat-composer" onSubmit={(e) => void ask(e)}>
            <label htmlFor="consult-q" className="visually-hidden">שאלה ל-{ai}</label>
            <div className="chat-input">
              <LocalText id="consult-q" ref={input} rows={1} className="grow" placeholder={hint}
                initial={message} resize={fitHeight} onEmptyChange={setMessageEmpty} onLive={holdLive}
                onText={(text) => { reported.current = text; setMessage(text); }}
                onKeyDown={(e) => {
                  // Enter sends, Shift+Enter is a new line (as in every chat).
                  if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                    e.preventDefault();
                    void ask();
                  }
                }} />
              <button type="submit" className="chat-send" aria-label="שליחה" disabled={busy || !!waitingSince || messageEmpty}>
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M19 12H5M11 6l-6 6 6 6" /></svg>
              </button>
            </div>
            <span className="chat-hint muted small">Enter לשליחה · Shift+Enter לשורה חדשה</span>
          </form>
          {leftOut && <p className="hint" role="status">קטע מהשאלה לא נשלח, כי הבדיקה לא הייתה בטוחה שאין בו שם. אם הוא חשוב, אפשר לנסח אותו בלי פרטים מזהים.</p>}
          <ErrorLine error={error} />
        </section>
        </div>
      </div>
      {review && (
        <ReviewDialog title={scope ? "שאלה על תיק" : "שאלה כללית"} caseId={scope} prepared={review.prepared}
          reprepare={() => ipc.prepareConsult(scope, conversation, review.text)}
          onClose={() => { dropPending(); if (input.current) input.current.set(review.text); else setMessage(review.text); setReview(null); }}
          onSend={async (id) => { const hidden = review.prepared.hidden; setReview(null); await send(id, hidden); }} />
      )}
      {deleting && (
        <ConfirmDialog danger title="מחיקת שיחה" action="מחיקה"
          text={`השיחה "${historyTitle(deleting)}" תימחק מהכספת. אי אפשר לשחזר אותה.`}
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            await ipc.deleteConsultation(deleting.id);
            if (deleting.id === conversation) startNew();
            setDeleting(null);
            await qc.invalidateQueries({ queryKey: ["consultations"] });
          }} />
      )}
    </div>
  );
}

/** The question box grows with the text, up to a few lines. */
function fitHeight(box: HTMLTextAreaElement) {
  box.style.height = "auto";
  box.style.height = `${Math.min(box.scrollHeight, 180)}px`;
}

/** Three opening ideas at a time, changing every few seconds; still while the mouse is on them. */
function Ideas({ onPick }: { onPick: (q: string) => void }) {
  const [hover, setHover] = useState(false);
  const ideas = useRotating(CONSULT_IDEAS, 3, 9000, hover);
  return (
    <div className="ideas" onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)} onFocus={() => setHover(true)} onBlur={() => setHover(false)}>
      {ideas.map((q) => (
        <button key={q} type="button" className="idea" onClick={() => onPick(q)}>{q}</button>
      ))}
    </div>
  );
}
