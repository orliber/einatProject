// How long Claude takes: an estimate learned from the last answers on this computer, and a
// progress line that says how far along a request is and about how long is left.
import { useEffect, useRef, useState } from "react";
import { ipc } from "../ipc/client";
import { RichText } from "./RichText";
import "./Progress.css";

/** Requests to Claude ("draft", "sort", "consult"), and the waits that stay on this computer. */
export type Task = "draft" | "sort" | "consult" | LocalTask;
/** Waits here, measured per computer: preparing a request, reading a file, a backup… */
export type LocalTask = "prepare" | "read" | "check" | "export" | "backup-check" | "restore" | "unlock" | "create" | "rekey" | "update";

/** Seconds a wait usually takes before anything was measured: by answer speed for Claude,
 *  under "any" for the waits on this computer. A first guess, said as one ("בדרך כלל"). */
const DEFAULTS: Record<Task, Partial<Record<string, number>>> = {
  draft: { fast: 15, balanced: 30, thorough: 70 },
  sort: { fast: 20, balanced: 20, thorough: 20 },
  consult: { fast: 10, balanced: 20, thorough: 45 },
  prepare: { any: 4 },
  read: { small: 4, medium: 10, large: 30, any: 8 },
  check: { any: 3 },
  export: { any: 6 },
  "backup-check": { any: 6 },
  restore: { any: 12 },
  unlock: { any: 3 },
  create: { any: 5 },
  rekey: { password: 5, kit: 5, any: 5 },
  update: { any: 45 },
};
const KEY = "dv.timing.v1";
const KEEP = 8;

type Store = Partial<Record<string, number[]>>;

/** Only what this module itself writes is read back: a record of numeric lists. Anything
 *  else in the slot (another version, a damaged value) counts as nothing measured, so a
 *  wait line never throws over it. */
function load(): Store {
  try {
    const raw = localStorage.getItem(KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : {};
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return {};
    const out: Store = {};
    for (const [k, v] of Object.entries(parsed)) {
      if (!Array.isArray(v)) continue;
      const nums = v.filter((n): n is number => typeof n === "number" && Number.isFinite(n));
      if (nums.length) out[k] = nums;
    }
    return out;
  } catch {
    return {};
  }
}

/** Only durations are kept (no text, no case): nothing personal, per computer. */
export function recordDuration(task: Task, speed: string, ms: number) {
  if (!(ms > 0 && ms < 15 * 60_000)) return;
  try {
    const s = load();
    const k = `${task}:${speed}`;
    s[k] = [...(s[k] ?? []), ms].slice(-KEEP);
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    // Private mode or storage off: the defaults are used.
  }
}

/** Expected milliseconds for one request (the median of the last ones, or the default). */
export function estimateMs(task: Task, speed = "any", demo = false): number {
  if (demo) return 1500;
  const seen = [...(load()[`${task}:${speed}`] ?? [])].sort((a, b) => a - b);
  if (seen.length >= 2) return seen[Math.floor(seen.length / 2)] ?? 0;
  const d = DEFAULTS[task];
  // A letter at some answer speed: under its own key, from the drafts' guess at that speed.
  const base = speed.startsWith("letter:") ? speed.slice(7) : speed;
  return (d[base] ?? d.balanced ?? d.any ?? 30) * 1000;
}

/** A file's size, in the few groups its reading time is kept by. */
export function sizeBucket(bytes: number): string {
  return bytes < 300_000 ? "small" : bytes < 3_000_000 ? "medium" : "large";
}

/** Whether the estimate comes from this computer's own past waits, or is still the first guess. */
export function learned(task: Task, speed = "any"): boolean {
  return (load()[`${task}:${speed}`]?.length ?? 0) >= 2;
}

/** Waits for `work` and keeps how long it took when it went well (a failure says nothing
 *  about the next time), so the next wait of this kind can say how long is left. */
export async function timed<T>(task: Task, work: Promise<T>, speed = "any"): Promise<T> {
  const started = Date.now();
  const result = await work;
  recordDuration(task, speed, Date.now() - started);
  return result;
}

export function clock(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** "about 20 seconds" / "about 2 minutes", for what is left. */
export function aboutLeft(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s <= 3) return "עוד רגע";
  if (s < 60) return `נותרו כ-${Math.max(5, Math.round(s / 5) * 5)} שניות`;
  const m = Math.round(s / 60);
  return m === 1 ? "נותרה כדקה" : `נותרו כ-${m} דקות`;
}

export function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [active]);
  return now;
}

/** What the AI has written so far, while a request is on its way: the number of words, and for
 *  a section or a consultation the words themselves, with the names put back on this computer
 *  (D-203). Asked a few times a second, so the text grows as it is written. Shown, never kept. */
export function useLive(approval: string | undefined): { words: number; text: string } {
  // Kept with the request it belongs to, so another request never shows the last one's text.
  const [live, setLive] = useState({ of: "", words: 0, text: "" });
  useEffect(() => {
    if (!approval) return;
    let alive = true;
    const ask = () =>
      ipc
        .sendProgress(approval)
        .then((p) => {
          if (!alive) return;
          // A moment the core was busy: what was shown stays. Otherwise the answer is what
          // is shown, and nothing after a lock.
          setLive((was) => {
            const kept = was.of === approval && p.words >= was.words ? was.text : "";
            return { of: approval, words: p.words, text: p.busy ? kept : p.text };
          });
        })
        .catch(() => undefined);
    const t = setInterval(() => void ask(), 400);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [approval]);
  return approval && live.of === approval ? { words: live.words, text: live.text } : { words: 0, text: "" };
}

/** How many words the AI has written so far. */
export function useWords(approval: string | undefined): number {
  return useLive(approval).words;
}

/** Where the shown text may end, when the pace allows `want` characters of `target`: at the end
 *  of a word, so no half word and no half mark ("**") flickers on the page. The whole text once
 *  the pace reaches its end; `from` again when the next word is not yet due. */
export function wordEnd(target: string, from: number, want: number): number {
  if (want >= target.length) return target.length;
  for (let i = Math.floor(want); i > from; i -= 1) {
    if (/\s/.test(target.charAt(i))) return i;
  }
  return from;
}

/** Seconds in which the words that came but are not yet shown flow in: about one poll and a
 *  half, so the text keeps moving between two polls and never falls far behind the answer. */
const FLOW_SECONDS = 0.6;
/** Characters a second at the least, so the last words of an answer do not crawl. */
const FLOW_MIN = 45;

function calm(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** The text as it should be on the page right now. The answer comes a few times a second, in
 *  pieces of a line or two; shown as they come, the text jumps. Here the new words flow in one
 *  after the other, at the pace the answer is written. Only ever a beginning of `text` (nothing
 *  is added or changed), and never anything `text` no longer starts with: an answer that starts
 *  over, or is taken off after a lock, is off the page in the same render. With "reduce motion"
 *  on in the system the text is shown as it comes. */
export function useFlow(text: string): string {
  const [shown, setShown] = useState(0);
  const still = calm() || typeof requestAnimationFrame !== "function";
  // What is on the page is a beginning of what came; anything else starts from the first word.
  const [last, setLast] = useState(text);
  let at = shown;
  if (last !== text) {
    setLast(text);
    if (!text.startsWith(last.slice(0, shown))) {
      at = 0;
      setShown(0);
    }
  }
  at = Math.min(at, text.length);
  useEffect(() => {
    if (still || at >= text.length) return;
    let frame = 0;
    let before = performance.now();
    let place = at;
    const step = (now: number) => {
      const seconds = Math.min(0.1, Math.max(0, (now - before) / 1000));
      before = now;
      place = Math.min(text.length, place + Math.max(FLOW_MIN, (text.length - place) / FLOW_SECONDS) * seconds);
      const end = place;
      setShown((was) => Math.max(was, wordEnd(text, Math.min(was, text.length), end)));
      if (place < text.length) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
    // `at` only says where this text starts from; the frames carry it on from there.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, still]);
  return still ? text : text.slice(0, at);
}

/** A "**" that was opened in the line being written and not yet closed: closed here, so the
 *  words are bold from the first one and the two stars never show as text. */
export function closeBold(text: string): string {
  const line = text.slice(text.lastIndexOf("\n") + 1);
  if ((line.match(/\*\*/g)?.length ?? 0) % 2 === 0) return text;
  return /\*\*\s*$/.test(line) ? text.replace(/\*\*\s*$/, "") : `${text.trimEnd()}**`;
}

/** The words being written, as text only (never markup), flowing in word by word and read like
 *  the finished text: the report's own letters, a paragraph for a paragraph, and a quiet mark
 *  where the next word comes. The newest line stays in view, unless she scrolled up to read.
 *  `rich`: laid out like the finished answer (headings, bold, lists; React nodes, never HTML).
 *  `onGrow`: told after every new word, for a page that follows the answer down. */
export function LiveText({ text, className = "", rich = false, onGrow }: { text: string; className?: string; rich?: boolean; onGrow?: (() => void) | undefined }) {
  const box = useRef<HTMLDivElement>(null);
  // Following the newest line, until she scrolls up; again once she is back at the end.
  const follow = useRef(true);
  const [scrolled, setScrolled] = useState(false);
  const shown = useFlow(text);
  useEffect(() => {
    const el = box.current;
    if (el && follow.current) el.scrollTop = el.scrollHeight;
    if (shown) onGrow?.();
  }, [shown, onGrow]);
  if (!text) return null;
  const onScroll = () => {
    const el = box.current;
    if (!el) return;
    follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 32;
    setScrolled(el.scrollTop > 2);
  };
  const paragraphs = shown.split(/\n{2,}/).filter((p) => p.trim());
  return (
    <div ref={box} className={`live-text ${scrolled ? "is-scrolled " : ""}${className}`.trim()} dir="auto" aria-live="off" onScroll={onScroll}>
      {rich ? <RichText text={closeBold(shown)} /> : paragraphs.length ? paragraphs.map((p, i) => <p key={i}>{p}</p>) : <p />}
    </div>
  );
}

/** "כ-120 מילים עד עכשיו", once there are any. */
export function wordsSoFar(n: number): string {
  if (n < 5) return "";
  return `נכתבו כ-${Math.round(n / 10) * 10 || n} מילים`;
}

/** "about 20 seconds" / "about 2 minutes", for a whole wait. */
export function aboutTotal(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `כ-${Math.max(5, Math.round(s / 5) * 5)} שניות`;
  const m = Math.round(s / 60);
  return m === 1 ? "כדקה" : `כ-${m} דקות`;
}

/** What is left, said honestly: from past waits, a first guess, or past the usual time. */
export function leftText(elapsed: number, estimate: number, known = true): string {
  if (elapsed > estimate) return known ? "לוקח קצת יותר מהרגיל, עוד מעט" : "עדיין עובדת, בפעם הראשונה זה לוקח יותר";
  return known ? aboutLeft(estimate - elapsed) : `בדרך כלל ${aboutTotal(estimate)}`;
}

/** A bar that fills toward the estimate and then waits, never claiming to be done early. */
export function ProgressLine({ started, estimate, label, approval, known = true, small = false }: { started: number; estimate: number; label: string; approval?: string | undefined; known?: boolean; small?: boolean }) {
  const now = useNow(true);
  const { words, text } = useLive(approval);
  const elapsed = now - started;
  const share = Math.min(0.95, elapsed / Math.max(estimate, 1));
  const over = elapsed > estimate;
  return (
    <div className={small ? "progress-line small" : "progress-line"} role="status" aria-live="polite">
      <div className="progress-text">
        <span className="progress-label">{label}</span>
        <span className="progress-time">
          {clock(elapsed)} · {words >= 5 ? `${wordsSoFar(words)}${over ? "" : ` · ${aboutLeft(estimate - elapsed)}`}` : leftText(elapsed, estimate, known)}
        </span>
      </div>
      <div className="progress-track" aria-hidden="true">
        <div className={over ? "progress-fill waiting" : "progress-fill"} style={{ width: `${Math.round(share * 100)}%` }} />
      </div>
      <LiveText text={text} />
    </div>
  );
}

/**
 * The one wait line for every wait in the app: what is happening now, the time so far and
 * about how long is left, learned from this computer's past waits of the same kind. Shown
 * only after a moment, so a quick step does not flash a bar. `started` is when the wait began
 * (the default: when the line appeared), so a line shown again keeps counting. Before this
 * kind of wait was measured twice, it says "בדרך כלל" and never pretends to know.
 */
export function WaitLine({ task, label, speed = "any", demo = false, started, approval, delay = 700, guess }: { task: Task; label: string; speed?: string; demo?: boolean; started?: number; approval?: string | undefined; delay?: number; guess?: number }) {
  const [since] = useState(() => started ?? Date.now());
  // `guess`: a first guess from what is known of this wait (a download's size), until it was measured.
  const [estimate] = useState(() => (guess !== undefined && !learned(task, speed) ? guess : estimateMs(task, speed, demo)));
  const [known] = useState(() => demo || learned(task, speed));
  const [shown, setShown] = useState(delay <= 0);
  useEffect(() => {
    if (shown) return;
    const t = setTimeout(() => setShown(true), Math.max(0, delay - (Date.now() - since)));
    return () => clearTimeout(t);
  }, [shown, delay, since]);
  if (!shown) return <span className="visually-hidden" role="status">{label}</span>;
  return <ProgressLine started={since} estimate={estimate} label={label} approval={approval} known={known} small />;
}

/** "45% · נותרו כ-2 דקות", for a download that says how many bytes came: by its own pace. */
export function byPace(started: number, now: number, done: number, total: number): string {
  if (total <= 0) return "";
  const percent = Math.floor((done * 100) / total);
  const elapsed = now - started;
  if (done <= 0 || elapsed < 3000) return `${percent}%`;
  return `${percent}% · ${aboutLeft(((total - done) * elapsed) / done)}`;
}
