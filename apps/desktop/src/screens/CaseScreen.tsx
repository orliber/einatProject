import { cardOfCaseQuery } from "./case/ClinicRecords";
import { ReadDocsDialog } from "../components/ReadDocs";
import { Fragment, useCallback, useEffect, useRef, useState } from "react";
import { useApp } from "../App";
import { sortInParts } from "./case/sortParts";
import { ipc, type CaseDetail, type Prepared, type SortResult, type UiError } from "../ipc/client";
import { ReviewDialog } from "../components/ReviewDialog";
import { ExportDialog } from "../components/ExportDialog";
import { ReportRunDialog } from "../components/ReportRunDialog";
import { ProgressLine, estimateMs, recordDuration, timed, WaitLine, type Task } from "../components/Progress";
import { ErrorLine, CloseIcon, Skeleton, dialogOpen, SearchIcon, FullPageIcon, ChatIcon, HelpIcon } from "../components/ui";
import { useDailyUpdateCheck } from "../components/Update";
import { SendStoppedSign } from "../components/TopBar";
import { ActionsMenu, type MenuItem } from "../components/Menu";
import { SampleGuide } from "./case/SampleGuide";
import { CaseSearch } from "./case/CaseSearch";
import { ageOf } from "../components/AgeField";
import { MaterialsView } from "./case/MaterialsView";
import { SectionWork } from "./case/SectionWork";
import { DetailsView } from "./case/DetailsView";
import { SentHistoryDialog } from "../components/SentHistory";
import { ReportView, firstFocus } from "./case/ReportView";
import { isClean } from "./case/notes";
import { emptyClosing } from "./case/closing";
import { FinishView } from "./case/FinishView";
import { isCombo, isTyping, KEYS, MOD } from "../shortcuts";
import { useKept } from "../kept";
import "./CaseScreen.css";
import { useAi } from "../ai";
import { useShownName } from "../discreet";
import { notSentMessage } from "../sending";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { forgetRun, isRunning, runLine, runWholeReport, showingCase, stopRun, useRun } from "./case/reportRun";

export interface ReviewRequest {
  title: string;
  prepared: Prepared;
  reprepare: () => Promise<Prepared>;
  onSend: (approvalId: string) => Promise<void>;
}

/** A request Claude is working on: shown with how long it has taken and about how long is left. */
export interface Job {
  id: number;
  label: string;
  task: Task;
  /** The section it writes, if any. */
  section?: string;
  /** The approved request on its way: its words written so far are shown. */
  approval?: string;
  started: number;
  estimate: number;
}

/** What a case view needs from the screen. */
export interface CaseApi {
  caseId: string;
  detail: CaseDetail;
  reload: () => Promise<void>;
  /** Show "what leaves the computer" (or send right away when the policy allows). Resolves
   *  once the answer is in (true) or the psychologist went back without sending (false); the
   *  review closes as soon as she sends, and the job shows its progress meanwhile. */
  review: (r: ReviewRequest) => Promise<boolean>;
  /** Sort the materials not sorted yet into sections (D-022). */
  sort: () => Promise<void>;
  /** Requests on their way to Claude and back. */
  jobs: Job[];
  /** `then`: what the screen does with the answer. A failure that offers a retry can then be
   *  sent again from the strip, and its answer is taken in the same way (F6). */
  track: <T>(job: { label: string; task: Task; section?: string; approval?: string }, run: () => Promise<T>, then?: (out: T) => Promise<void> | void) => Promise<T>;
  /** A draft for a section, from anywhere (the report page, the section): prepare, the
   *  review, and the writing with its progress. Resolves when it is in, or she went back. */
  draft: (sectionKey: string, instruction?: string, replaces?: string, points?: boolean) => Promise<boolean>;
  /** D-212: open a document to read beside the report: the material with this id, or, with
   *  none, the list of the case's materials and her own reports. */
  readDoc?: (inputId?: string) => void;
}

let jobSeq = 0;
/** Narrower than this (a small window, larger text), the case bar's side buttons ("דף מלא",
 *  "חיפוש", "התייעצות") move into its "⋯" menu, so nothing in the bar is cut. */
const NARROW_BAR = 800;

/** Whether the element is at most `width` wide, as it is resized (and the text zoomed). */
function useNarrow(el: HTMLElement | null, width: number): boolean {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    if (!el || typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w !== undefined) setNarrow(w > 0 && w <= width);
    });
    watch.observe(el);
    return () => watch.disconnect();
  }, [el, width]);
  return narrow;
}

/** "דף מלא", kept while the program runs. */
let fullPageOn = false;
/** "לנסות שוב" for a failure in the strip, by its id: memory only, so it survives leaving the
 *  case and coming back (as the strip does), but not a reload. */
const retries = new Map<number, () => void>();

/** The screen's `track`, for a retry from the strip after she left the case and came back. */
let currentTrack: CaseApi["track"] | null = null;
/** The screen's `review`, for "לנסות שוב" on a request that did not go (built again). */
let currentReview: CaseApi["review"] | null = null;
/** Where she is now, in which case: an answer that lands after she left says so where she is. */
let showing: { caseId: string; view: string } | null = null;
/** How long the line of a finished run stays (it then gives its place back to the page). */
const RUN_LINE_MS = 8000;

/** One line for the result of a sorting, in plain words. */
export function sortSummary(r: SortResult): string {
  const lead = r.demo ? "מצב הדגמה: מיון לפי מילות מפתח, בלי שליחה. " : "";
  // D-157: a summary that came back too long is not kept; the material can be read again.
  const long = r.too_long === 0 ? ""
    : r.too_long === 1 ? " הסיכום של חומר אחד יצא ארוך מדי ולא נשמר. אפשר ללחוץ שוב על \"למיין את החומרים\"."
    : ` הסיכום של ${r.too_long} חומרים יצא ארוך מדי ולא נשמר. אפשר ללחוץ שוב על "למיין את החומרים".`;
  if (r.sorted === 0) return `${lead}לא נמצאו קטעים לשייך. החומרים נשארים בסעיפי ברירת המחדל.${long}`;
  const what = r.sorted === 1 ? "חומר אחד מוין" : `${r.sorted} חומרים מוינו`;
  const rest = r.unchanged > 0 ? ` ${r.unchanged} נשארו לפי ברירת המחדל.` : "";
  // A line the check left out (D-082) may be why a material stayed where it was.
  const left = r.left_out ? " קטע מהחומרים לא נשלח, כי הבדיקה לא הייתה בטוחה שאין בו שם." : "";
  return `${lead}${what} לסעיפים. אפשר לשנות בכרטיס החומר.${rest}${left}${long}`;
}

/** What "approve all" will do, asked once: "5 פסקאות ב-3 סעיפים יאושרו וייכנסו לדוח." */
export function confirmLine(paragraphs: number, sections: number, held: number): string {
  const what = paragraphs === 1 ? "פסקה אחת" : `${paragraphs} פסקאות`;
  const where = sections === 1 ? "בסעיף אחד" : `ב-${sections} סעיפים`;
  const verb = paragraphs === 1 ? "תאושר ותיכנס" : "יאושרו וייכנסו";
  const rest = held === 0 ? "" : held === 1 ? " פסקה אחת עם הערה נשארת לבדיקה שלך." : ` ${held} פסקאות עם הערה נשארות לבדיקה שלך.`;
  return `${what} ${where} ${verb} לדוח.${rest}`;
}

/** After "approve all": how many went into the report, and how many wait for her eye. */
export function approvedLine(approved: number, held: number): string {
  const went = approved === 1 ? "אושרה פסקה אחת" : `אושרו ${approved} פסקאות`;
  if (held === 0) return went;
  return `${went} · ${held === 1 ? "אחת נשארה" : `${held} נשארו`} לבדיקה שלך`;
}

type SectionState = "approved" | "pending" | "empty";

function sectionState(s: CaseDetail["sections"][number]): SectionState {
  if (s.paragraphs.some((p) => p.status === "proposed")) return "pending";
  if (s.approved) return "approved";
  return "empty";
}

export function CaseScreen({ caseId, view, section }: { caseId: string; view: string; section?: string }) {
  const { go, fail, lockNow, status, notify, showHelp } = useApp();
  const qc = useQueryClient();
  const shown = useShownName();
  // The case bar shows no app status (D-204 §3): demo mode and a new version are in the top bar
  // and on the lock screen. The hourly look for a version still runs while a case is open.
  useDailyUpdateCheck();
  // The clinic card linked to this case, if any (D-195). Quiet: a failure only hides the link.
  const clinicCard = useQuery(cardOfCaseQuery(caseId));
  const ai = useAi();
  const [detail, setDetail] = useState<CaseDetail | null>(null);
  const detailRef = useRef<CaseDetail | null>(null);
  useEffect(() => {
    detailRef.current = detail;
  }, [detail]);
  const [error, setError] = useState<string | null>(null);
  const [review, setReview] = useState<{ seq: number; r: ReviewRequest; done: (sent: boolean) => void; failed: (e: unknown) => void } | null>(null);
  // Kept while she is in another case or screen: the requests still running there, so they
  // show (and one section is not asked twice) when she comes back.
  const [jobs, setJobs] = useKept<Job[]>(`case:${caseId}:jobs`, []);
  const [exporting, setExporting] = useState(false);
  const [fullDraft, setFullDraft] = useState(false);
  /** "מה יצא מהמחשב": open for one section (its key), or the whole case (""). */
  const [sentFor, setSentFor] = useState<string | null>(null);
  /** D-212: a document open to read beside the report (a material's id, or the list). */
  const [readingDoc, setReadingDoc] = useState<{ id?: string | undefined } | null>(null);
  const readDoc = useCallback((inputId?: string) => setReadingDoc({ id: inputId }), []);
  /** The section in focus on the report page (round 48); `move` brings it into view. It starts
   *  on `section` when one was asked for (the cases card's "הסעיף הבא", D-204 §2). */
  const [focus, setFocus] = useState<{ key: string; at: number; move: boolean; para?: string } | null>(
    () => (section ? { key: section, at: Date.now(), move: true } : null));
  const [searching, setSearching] = useState(false);
  // The bar is there only once the case is read: its element, not a ref, so the watch starts then.
  const [bar, setBar] = useState<HTMLElement | null>(null);
  const narrowBar = useNarrow(bar, NARROW_BAR);
  const [throwing, setThrowing] = useState(false);
  // Round 42: "full page" hides the contents beside the report, for every case until she
  // turns it off (memory only).
  const [fullPage, setFullPageState] = useState(fullPageOn);
  const setFullPage = (on: boolean) => {
    fullPageOn = on;
    setFullPageState(on);
  };

  // Sections written side by side reload at about the same time: an answer that arrives
  // after a newer one is older, and never puts back a section that is already there.
  const reloadSeq = useRef(0);
  const reload = useCallback(async () => {
    const seq = ++reloadSeq.current;
    try {
      const d = await ipc.caseDetail(caseId);
      if (seq === reloadSeq.current) setDetail(d);
    } catch (e) {
      setError(fail(e as never));
    }
  }, [caseId, fail]);

  useEffect(() => {
    let alive = true;
    ipc
      .caseDetail(caseId)
      .then((d) => alive && setDetail(d))
      .catch((e: unknown) => alive && setError(fail(e as never)));
    return () => {
      alive = false;
    };
  }, [caseId, fail]);

  // Where she is now: a job that ends while she works elsewhere says so where she is.
  const viewRef = useRef(view);
  useEffect(() => {
    viewRef.current = view;
    showing = { caseId, view };
    return () => {
      showing = null;
    };
  }, [caseId, view]);
  // Alt+↓ / Alt+↑: the next or previous section, on the report page or section by section (UX-5).
  const focusRef = useRef(focus);
  useEffect(() => {
    focusRef.current = focus;
  }, [focus]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const down = isCombo(e, KEYS.nextSection);
      if (!down && !isCombo(e, KEYS.prevSection)) return;
      // Not under a dialog, and not while she types in a field.
      if (dialogOpen() || isTyping(e.target)) return;
      const d = detailRef.current;
      const v = viewRef.current;
      const keys = (d?.sections ?? []).filter((s) => s.key !== "signature").map((s) => s.key);
      if (!keys.length || (v !== "report" && !keys.includes(v))) return;
      e.preventDefault();
      const from = keys.includes(v) ? v : focusRef.current?.key ?? firstFocus(d?.sections ?? []);
      const at = from ? keys.indexOf(from) + (down ? 1 : -1) : 0;
      const key = keys[Math.max(0, Math.min(keys.length - 1, at))] ?? keys[0] ?? "";
      if (v === "report") {
        setFocus({ key, at: Date.now(), move: true });
      } else {
        go({ name: "case", id: caseId, view: key });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [caseId, go]);

  const [failures, setFailures] = useKept<{ id: number; label: string; section?: string; approval?: string; again?: string; message: string }[]>(`case:${caseId}:failures`, []);
  const track = useCallback(
    async <T,>(job: { label: string; task: Task; section?: string; approval?: string }, run: () => Promise<T>, then?: (out: T) => Promise<void> | void): Promise<T> => {
      const j: Job = { ...job, id: ++jobSeq, started: Date.now(), estimate: estimateMs(job.task, status.speed, status.demo_mode) };
      setJobs((js) => [...js, j]);
      let answered = false;
      try {
        const out = await run();
        answered = true;
        if (!status.demo_mode) recordDuration(job.task, status.speed, Date.now() - j.started);
        const title = detailRef.current?.sections.find((s) => s.key === job.section)?.title;
        const here = showing?.caseId === caseId ? showing.view : null;
        if (job.section && here !== job.section && here !== "report" && title) notify(`הטיוטה ל"${title}" מוכנה לאישור.`);
        // The same request sent again and answered: its earlier failure is over.
        if (job.approval) setFailures((f) => f.filter((x) => x.approval !== job.approval));
        await then?.(out);
        return out;
      } catch (e) {
        // A failure taking in the answer is the screen's, not the request's.
        if (answered) throw e;
        // Never lost silently, wherever she is by then. A send the core kept the approval
        // for can go again from the strip, and its answer is taken in by the same `then` (F6).
        const err = e as UiError;
        const action = err.action;
        if (action?.kind === "retry") retries.set(j.id, () => void currentTrack?.(job, run, then).catch(() => undefined));
        // The monthly ceiling: one click raises it and sends the same request (round 26).
        if (action?.kind === "raise_cap") {
          retries.set(j.id, () => void ipc.setMonthlyCap(action.to_usd).then(() => currentTrack?.(job, run, then)).catch(() => undefined));
        }
        const again = action?.kind === "raise_cap" ? { again: `להעלות ל-$${action.to_usd} ולהמשיך` } : {};
        setFailures((f) => [...f, { id: j.id, label: job.label, ...(job.section ? { section: job.section } : {}), ...(job.approval ? { approval: job.approval } : {}), ...again, message: fail(e as never) }]);
        throw e;
      } finally {
        setJobs((js) => js.filter((x) => x.id !== j.id));
      }
    },
    [caseId, status.speed, status.demo_mode, notify, fail, setJobs, setFailures],
  );
  useEffect(() => {
    currentTrack = track;
  }, [track]);

  const startReview = useCallback(
    (r: ReviewRequest) =>
      new Promise<boolean>((resolve, reject) => {
        // Round 26: what the gate cleared goes at once; the review only when she asked for it.
        if (!status.review_always) {
          if (r.prepared.approval_id) {
            r.onSend(r.prepared.approval_id).then(() => resolve(true), reject);
            return;
          }
          // Refused after the fix loop: a line in the strip, with "לנסות שוב" (built again).
          const id = ++jobSeq;
          retries.set(id, () => void r.reprepare().then((prepared) => currentReview?.({ ...r, prepared })).catch((e: unknown) => {
            setFailures((f) => [...f, { id: ++jobSeq, label: r.title, message: fail(e as never) }]);
          }));
          setFailures((f) => [...f, { id, label: r.title, message: notSentMessage(r.prepared) }]);
          resolve(false);
          return;
        }
        // One review at a time: one that is replaced counts as "went back", so whoever
        // waited for it is never left waiting (and never stuck "busy").
        setReview((prev) => {
          if (prev) queueMicrotask(() => prev.done(false));
          return { seq: ++jobSeq, r, done: resolve, failed: reject };
        });
      }),
    [status.review_always, setFailures, fail],
  );
  useEffect(() => {
    currentReview = startReview;
  }, [startReview]);

  const draft = useCallback(
    async (key: string, instruction?: string, replaces?: string, points = false) => {
      const section = detailRef.current?.sections.find((s) => s.key === key);
      const title = section?.title ?? key;
      const derivedKey = ["summary", "diagnoses", "recommendations", "dsm"].includes(key);
      const text = instruction ?? (derivedKey ? "כתבי טיוטה לסעיף מתוך הסעיפים שאושרו." : "כתבי טיוטה לסעיף מתוך המקורות, עם מקור לכל פסקה.");
      // Her own section (round 30): only her points go, worded in her style (D-140).
      const prepare = () => points ? ipc.prepareFromPoints(caseId, key, text) : ipc.prepareSection(caseId, key, text, replaces);
      const prepared = await timed("prepare", prepare(), "section");
      return startReview({
        title: `טיוטה לסעיף ${title}`,
        prepared,
        reprepare: prepare,
        onSend: async (id) => {
          await track({ label: `${ai} כותב את "${title}"`, task: "draft", section: key, approval: id }, () => ipc.sendSection(id), () => reload());
        },
      });
    },
    [caseId, startReview, track, reload, ai],
  );

  /** D-139: every clean draft approved in one call; a draft with a note waits for her eye.
   *  The core checks again which ones are still clean; a second press waits for the first. */
  const [approvingAll, setApprovingAll] = useState(false);
  /** After "approve all" (D-161): how many went in, and the drafts she saw that were held
   *  back; which of them still wait is read from the case as it is now. */
  const [approvedAll, setApprovedAll] = useState<{ approved: number; seen: string[] } | null>(null);
  const approveAll = async (ids: string[], heldIds: string[]) => {
    const held = heldIds.length;
    if (approvingAll) return;
    setError(null);
    setApprovingAll(true);
    try {
      const n = await ipc.approveCleanParagraphs(caseId, ids);
      await reload();
      // A finished run's line ("N סעיפים מחכים לאישורך") is no longer true; one with something
      // to fix (a failure, a check that did not run) keeps its "לנסות שוב".
      if (runOver) forgetRun(caseId);
      const waiting = ids.length + held - n;
      setApprovedAll({ approved: n, seen: [...ids, ...heldIds] });
      // With the contents hidden ("דף מלא") the line has no place: said where she is.
      if (fullPage) notify(approvedLine(n, waiting));
    } catch (e) {
      setError(fail(e as never));
    } finally {
      setApprovingAll(false);
    }
  };

  /** `quiet`: the reading that runs by itself after a material was added (round 31): when
   *  there is nothing to read, or it cannot be built now, it says nothing; the button stays. */
  const [preparingSort, setPreparingSort] = useState(false);
  /** UIC-2: the sorting on its way, whoever started it (the quiet reading, a button): one at a
   *  time per case, so a material is never sent twice while its first answer is still out. */
  const sorting = useRef<Promise<boolean> | null>(null);
  /** Resolves true when the sorting was sent (or the run does it), false when she went back. */
  const startSort = async (quiet = false): Promise<boolean> => {
    // While the whole report is written, its run does the sorting: never a second request.
    if (isRunning(caseId)) return true;
    const inFlight = sorting.current;
    if (inFlight) {
      const sent = await inFlight.catch(() => false);
      // The quiet reading goes on with what was added meanwhile (the core says quietly when
      // nothing is left); a button waits for the sorting on its way and goes on with it, and
      // asks again itself only when that one did not go (its failure is said then).
      if (quiet || !sent) return startSort(quiet);
      return sent;
    }
    const mine = runSort(quiet);
    sorting.current = mine;
    try {
      return await mine;
    } finally {
      if (sorting.current === mine) sorting.current = null;
    }
  };
  const runSort = async (quiet: boolean): Promise<boolean> => {
    if (!quiet) setError(null);
    setPreparingSort(true);
    try {
      // D-134: one request per material, side by side; the materials fill in as each lands.
      const { sent, result } = await sortInParts(
        { caseId, review: startReview, track, reload },
        { title: "מיון החומרים לסעיפים", label: `${ai} קורא את החומרים ומשייך קטעים לסעיפים`, quiet, prepared: () => setPreparingSort(false) },
      ).finally(() => setPreparingSort(false));
      if (sent) notify(sortSummary(result));
      return sent;
    } catch (e) {
      if (!quiet) setError(fail(e as never));
      return false;
    }
  };

  // Round 31: a material added while she works is read (sorted and summed up) by itself, when
  // requests go without the review screen. Not on opening a case: only after an addition. A
  // material added while one reading runs (several files at once, D-147) is read right after
  // it, so the report page has everything sorted when she gets there.
  const reading = useRef<{ count: number; busy: boolean; again: boolean }>({ count: -1, busy: false, again: false });
  const inputCount = detail?.inputs.length ?? -1;
  const unreadNow = detail?.routing.filter((r) => r.needs_sorting).length ?? 0;
  const consented = Boolean(detail?.meta.consent);
  useEffect(() => {
    const before = reading.current.count;
    reading.current.count = inputCount;
    if (before < 0 || inputCount <= before) return;
    if (status.review_always || !consented || unreadNow === 0) return;
    if (reading.current.busy) {
      reading.current.again = true;
      return;
    }
    const readAll = () => {
      reading.current.busy = true;
      reading.current.again = false;
      void startSort(true).finally(() => {
        reading.current.busy = false;
        // What was added meanwhile; with nothing left to read the core says so quietly.
        if (reading.current.again) readAll();
      });
    };
    readAll();
    // startSort is rebuilt on every render; the count decides when this runs.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [inputCount]);

  // Round 41: "write the whole report" runs in the background, in one line.
  const verifyOn = useQuery({ queryKey: ["verify-stage"], queryFn: ipc.verifyStageOn, enabled: !status.review_always }).data === true;
  const run = useRun(caseId);
  const api: CaseApi | null = detail ? { caseId, detail, reload, review: startReview, sort: () => startSort().then(() => undefined), jobs, track, draft, readDoc } : null;
  // The run sees this screen, wherever it was started from (she may have left and come back).
  useEffect(() => {
    if (!api) return;
    showingCase(caseId, api);
    return () => showingCase(caseId, null);
  });
  // The page follows the run: each section written, each check and each phase reloads it, on
  // the screen showing the case now (not the one the run was started from).
  const runStep = run ? `${run.phase}:${run.done}:${run.checked}` : "";
  useEffect(() => {
    if (runStep) void reload();
  }, [runStep, reload]);
  // A finished run's line steps aside after a moment; one with something to fix stays.
  const runOver = run !== undefined && !isRunning(caseId) && run.failed === 0 && run.uncheckedFailed === 0 && run.error === null;
  useEffect(() => {
    if (!runOver) return;
    const t = setTimeout(() => forgetRun(caseId), RUN_LINE_MS);
    return () => clearTimeout(t);
  }, [runOver, caseId]);

  if (!detail || !api) {
    return error ? (
      <main className="center-note"><ErrorLine error={error} retry={() => { setError(null); void reload(); }} /></main>
    ) : (
      <main className="skeleton-page" aria-label="טוען את התיק">
        <Skeleton lines={2} label="טוען את התיק" />
        <Skeleton card lines={5} label="טוען" />
        <Skeleton card lines={3} label="טוען" />
      </main>
    );
  }

  // With "show me every request" on (advanced), the window that shows each one; otherwise the
  // background run.
  const writeAll = () => (status.review_always ? setFullDraft(true) : void runWholeReport(api, { verify: verifyOn, ai }));
  const running = isRunning(caseId);
  const unsorted = detail.routing.filter((r) => r.needs_sorting).length;
  const fed = detail.sections.filter((s) => s.source_count > 0);
  const pending = detail.sections.filter((s) => s.paragraphs.some((p) => p.status === "proposed"));
  // What "write the whole report" writes: sections from materials with nothing written yet.
  const undrafted = fed.filter((s) => s.sortable && s.paragraphs.length === 0);
  const hasMaterials = detail.inputs.length > 0;
  // D-163: the summary, the diagnoses and the recommendations are part of a finished report;
  // while one is empty the writing is not done (the file can still go out without it).
  const closingEmpty = emptyClosing(detail.sections);
  const closingNames = closingEmpty.map((s) => s.title).join(", ");
  const pendingCount = pending.reduce((n, s) => n + s.paragraphs.filter((p) => p.status === "proposed").length, 0);
  const child = detail.identities.find((i) => i.role === "child")?.value ?? "";
  const cardId = clinicCard.data ?? null;
  const age = ageOf(detail.meta.age, detail.meta.child_gender);
  const current = detail.sections.find((s) => s.key === view);
  // Three stages: materials, writing (the report page and each section), taking the report out.
  const stage = view === "materials" ? 1 : view === "finish" ? 3 : view === "details" ? 0 : 2;
  const toReport = (key?: string, para?: string) => {
    if (key) setFocus({ key, at: Date.now(), move: true, ...(para ? { para } : {}) });
    go({ name: "case", id: caseId, view: "report" });
  };
  const toWriting = async () => {
    // Sorting happens on the way to writing, so each section gets only its passages.
    // "חזרה לעריכה" in the review means: stay here, nothing was sent.
    if (unsorted > 0 && detail.meta.consent && !(await startSort())) return;
    toReport();
  };
  // The section in focus on the report page: the one she chose, else the first draft waiting.
  const focusKey = focus && detail.sections.some((s) => s.key === focus.key) ? focus.key : firstFocus(detail.sections);
  const next: { title: string; note: string; action: string; run: () => void; sends?: boolean } | null =
    stage === 0 || stage === 3
      ? null
      : !detail.meta.consent
        ? { title: `לפני שליחה ל-${ai} צריך לרשום את הסכמת ההורים.`, note: "", action: "רישום ההסכמה", run: () => go({ name: "case", id: caseId, view: "details" }) }
        // Round 49: on the materials page, "לכתיבת הדוח ←" sits at the top of the page; round 48:
        // on the report page what is next is in the contents beside it (in "דף מלא", with the
        // contents hidden, the bar comes back).
        : stage === 1 || (view === "report" && !fullPage)
          ? null
          : pendingCount > 0
            ? { title: pendingCount === 1 ? "טיוטה אחת מחכה לאישור שלך" : `${pendingCount} פסקאות מחכות לאישור שלך`, note: "", action: `לטיוטה ב"${pending[0]?.title ?? ""}" ←`, run: () => toReport(pending[0]?.key) }
            : unsorted > 0
              ? { title: unsorted === 1 ? "חומר אחד עוד לא מוין לסעיפים" : `${unsorted} חומרים עוד לא מוינו לסעיפים`, note: "", action: "מיון החומרים", run: () => void startSort(), sends: true }
              : undrafted.length > 0
                ? { title: `${undrafted.length} סעיפים עם חומר עוד לא נכתבו`, note: "", action: `✦ לכתוב את ${undrafted.length} הסעיפים`, run: writeAll, sends: true }
                : fed.length > 0 && fed.every((s) => s.approved)
                  ? closingEmpty.length > 0
                    ? { title: `הסעיפים שיש להם חומר אושרו. נשאר לכתוב: ${closingNames}`, note: "אפשר גם להוציא את הדוח בלעדיהם, משלב הוצאת הדוח.", action: `ל"${closingEmpty[0]?.title ?? ""}" ←`, run: () => toReport(closingEmpty[0]?.key) }
                    : { title: "כל הסעיפים שיש להם חומר אושרו", note: "", action: "להוצאת הדוח ←", run: () => go({ name: "case", id: caseId, view: "finish" }) }
                  : null;
  // A section shows its own job, and so does the report page; the rest run in the strip.
  // While the whole report is written, its one line stands for its requests.
  const elsewhere = running ? [] : jobs.filter((j) => !j.section || (j.section !== view && view !== "report"));
  const stages: { n: number; label: string; view: string; done: boolean }[] = [
    { n: 1, label: "חומרים", view: "materials", done: hasMaterials && unsorted === 0 },
    { n: 2, label: "כתיבה", view: "report", done: fed.length > 0 && fed.every((s) => s.approved) && pendingCount === 0 && closingEmpty.length === 0 },
    { n: 3, label: "הוצאת הדוח", view: "finish", done: false },
  ];
  const more: MenuItem[] = [
    ...(narrowBar
      ? [
          ...(stage === 2 ? [{ label: fullPage ? "להחזיר את תוכן הדוח שבצד" : "דף מלא", run: () => setFullPage(!fullPage) }] : []),
          { label: "חיפוש", run: () => setSearching(true) },
          { label: "התייעצות", run: () => go({ name: "consult", caseId }) },
        ]
      : []),
    { label: "פרטים ושמות להסתרה", run: () => go({ name: "case", id: caseId, view: "details" }) },
    // D-195: from the case to the child's card in the clinic, when the two are linked.
    ...(cardId ? [{ label: "כרטיס המטופל בקליניקה", run: () => go({ name: "clinic", tab: "patients", patientId: cardId }) }] : []),
    { label: "מסמכים לקריאה: חומרי התיק והדוחות שלי", run: () => setReadingDoc({}) },
    { label: current ? `מה יצא מהמחשב בסעיף "${current.title}"` : "מה יצא מהמחשב בתיק הזה", run: () => setSentFor(current?.key ?? "") },
    { label: `כתיבת כל הדוח עם ${ai}`, run: writeAll },
    ...(showHelp && narrowBar ? [{ label: "עזרה למסך הזה (F1)", run: () => showHelp() }] : []),
    { label: "נעילה (Ctrl+L)", run: () => void lockNow() },
  ];

  return (
    <div className="case case-v2">
      <header className="case-bar" ref={setBar}>
        <button type="button" className="case-back" onClick={() => go({ name: "cases" })}>→ תיקים</button>
        <span className="case-sep" aria-hidden="true" />
        <button type="button" className="case-id" title="פרטים ושמות להסתרה" onClick={() => go({ name: "case", id: caseId, view: "details" })}>
          <span className="case-child" title={child ? shown(child) : detail.meta.code}>{child ? shown(child) : detail.meta.code}</span>
          {age && <span className="case-age">{age}</span>}
          <span className={detail.meta.consent ? "chip chip-ok" : "chip chip-warn"}>{detail.meta.consent ? "✓ הסכמה" : "חסרה הסכמה"}</span>
          {detail.meta.follows && <span className="chip chip-sand">מעקב</span>}
        </button>
        {/* D-204 §3: the stages joined by a line, green once done; the lines are drawing only,
            and a finished stage says so in words to a screen reader. */}
        <nav className="stages" aria-label="שלבי התיק">
          {stages.map((st, i) => {
            const shownDone = st.done && stage !== st.n;
            const prev = stages[i - 1];
            return (
              <Fragment key={st.n}>
                {prev && <span className={prev.done && stage !== prev.n ? "step-link step-link-done" : "step-link"} aria-hidden="true" />}
                <button type="button" className={stage === st.n ? "stage on" : shownDone ? "stage done" : "stage"} aria-current={stage === st.n ? "step" : undefined}
                  onClick={() => (st.n === 2 ? toReport() : go({ name: "case", id: caseId, view: st.view }))}>
                  <span className={shownDone ? "stage-dot done" : "stage-dot"} aria-hidden="true">{shownDone ? "✓" : st.n}</span>
                  {st.label}
                  {/* The space outside the hidden word, so the name reads "חומרים (הושלם)". */}
                  {shownDone && <>{" "}<span className="visually-hidden">(הושלם)</span></>}
                </button>
              </Fragment>
            );
          })}
        </nav>
        {/* The emergency stop is on: the same sign as the top bar's, which this page does not have. */}
        <SendStoppedSign />
        {/* D-204 §3: one quiet family of tools, each an icon with its name. */}
        <div className="case-tools">
          {stage === 2 && !narrowBar && (
            <button type="button" className="btn btn-quiet" aria-pressed={fullPage} title={fullPage ? "להחזיר את תוכן הדוח שבצד" : "להסתיר את תוכן הדוח שבצד"} onClick={() => setFullPage(!fullPage)}>
              <FullPageIcon />דף מלא
            </button>
          )}
          {!narrowBar && <button type="button" className="btn btn-quiet" onClick={() => setSearching(true)}><SearchIcon />חיפוש</button>}
          {!narrowBar && <button type="button" className="btn btn-quiet" onClick={() => go({ name: "consult", caseId })}><ChatIcon />התייעצות</button>}
          {/* D-206: the help of the stage she is in, a quiet icon like the top bar's. */}
          {showHelp && !narrowBar && (
            <button type="button" className="btn icon-btn" aria-label="עזרה למסך הזה (F1)" title="עזרה למסך הזה (F1)" onClick={() => showHelp()}>
              <HelpIcon size={20} />
            </button>
          )}
          <ActionsMenu items={more} label="עוד פעולות: פרטים ושמות, כתיבת כל הדוח, נעילה" />
        </div>
      </header>
      <ErrorLine error={error} />
      {detail.sample && (
        <SampleGuide view={view} busy={throwing}
          onNext={(from) => (from === "details" ? go({ name: "case", id: caseId, view: "materials" }) : from === "materials" ? toReport() : go({ name: "case", id: caseId, view: "finish" }))}
          onDelete={() => {
            setThrowing(true);
            // The lists read again before the way back to them: the deleted sample is not left there
            // (nor in "להמשיך"), and the recycle bin shows it.
            ipc.deleteCase(caseId)
              .then(() => Promise.all(["cases", "trash"].map((k) => qc.invalidateQueries({ queryKey: [k] }))))
              .then(() => go({ name: "cases" }), (e: unknown) => { setThrowing(false); setError(fail(e as never)); });
          }} />
      )}
      {(elsewhere.length > 0 || failures.length > 0 || run || preparingSort) && (
        <section className="jobs-strip" aria-label={`${ai} עובד`}>
          {run && (
            <div className="run-line" role="status">
              <span className="grow">{runLine(run)}</span>
              {running && (
                <button type="button" className="btn btn-small" disabled={run.stopping} onClick={() => stopRun(caseId)}>לעצור</button>
              )}
              {!running && run.error && (
                <button type="button" className="btn btn-small" onClick={() => {
                  forgetRun(caseId);
                  writeAll();
                }}>לנסות שוב</button>
              )}
              {!running && (
                <button type="button" className="icon-btn" aria-label="סגירה" onClick={() => forgetRun(caseId)}><CloseIcon /></button>
              )}
            </div>
          )}
          {preparingSort && <WaitLine task="prepare" speed="sort" label="מכינה את בקשת המיון: מסתירה שמות ובודקת מה יוצא" />}
          {elsewhere.map((j) => <ProgressLine key={j.id} started={j.started} estimate={j.estimate} label={j.label} approval={j.approval} />)}
          {failures.map((f) => (
            <div key={f.id} className="job-failed" role="alert">
              <span className="grow"><b>{f.label}: לא הצליח.</b> {f.message} שום דבר לא נכנס לדוח.</span>
              {f.section && f.section !== view && (
                <button type="button" className="btn btn-small" onClick={() => toReport(f.section)}>לסעיף</button>
              )}
              {retries.has(f.id) && (
                <button type="button" className="btn btn-small" onClick={() => {
                  const again = retries.get(f.id);
                  retries.delete(f.id);
                  setFailures((all) => all.filter((x) => x.id !== f.id));
                  again?.();
                }}>{f.again ?? "לנסות שוב"}</button>
              )}
              <button type="button" className="icon-btn" aria-label="סגירה" onClick={() => {
                retries.delete(f.id);
                setFailures((all) => all.filter((x) => x.id !== f.id));
              }}><CloseIcon /></button>
            </div>
          ))}
        </section>
      )}

      <div className="case-body">
        {stage === 2 && !fullPage && (
          <Contents detail={detail} jobs={jobs} view={view} current={view === "report" ? focusKey : null} onOpen={(key) => toReport(key)} onWriteAll={running ? undefined : writeAll}
            onSort={running ? undefined : () => void startSort()} onConsent={() => go({ name: "case", id: caseId, view: "details" })}
            onFinish={() => go({ name: "case", id: caseId, view: "finish" })}
            onApproveAll={(ids, held) => void approveAll(ids, held)} approvingAll={approvingAll}
            approvedAll={approvedAll} onOpenParagraph={(key, para) => toReport(key, para)} />
        )}
        <div className="work" role="main">
          {view === "materials" && <MaterialsView api={api} onWrite={() => void toWriting()} />}
          {view === "details" && <DetailsView api={api} />}
          {view === "report" && <ReportView api={api} onWriteAll={writeAll} focus={focus} current={focusKey}
            onPick={(key, move = false) => setFocus({ key, at: Date.now(), move })} />}
          {view === "finish" && <FinishView api={api} onExport={() => setExporting(true)} onOpen={(key) => toReport(key)} />}
          {searching && (
            <CaseSearch detail={detail} onClose={() => setSearching(false)}
              onOpen={(hit) => {
                setSearching(false);
                if (hit.where === "paragraph") toReport(hit.target);
                else go({ name: "case", id: caseId, view: "materials" });
              }} />
          )}
          {current && (
            <>
              <button type="button" className="link-small back-to-report" onClick={() => toReport(current.key)}>→ חזרה לדוח</button>
              <SectionWork key={current.key} api={api} section={current} />
            </>
          )}
        </div>
      </div>

      {next && (
        <footer className="next-bar" aria-label="הצעד הבא">
          <div className="grow stack" style={{ gap: 2 }}>
            <b className="next-title">{next.title}</b>
            {next.note && <span className="small muted">{next.note}</span>}
          </div>
          {/* While the whole report is written, nothing here sends a second request. */}
          <button type="button" className="btn btn-primary btn-big" disabled={running && next.sends === true} onClick={next.run}>{next.action}</button>
        </footer>
      )}

      {exporting && <ExportDialog api={api} onClose={() => setExporting(false)} />}
      {fullDraft && <ReportRunDialog api={api} onClose={() => setFullDraft(false)} />}
      {readingDoc && detail && <ReadDocsDialog inputs={detail.inputs} first={readingDoc.id} onClose={() => setReadingDoc(null)} />}
      {sentFor !== null && <SentHistoryDialog caseId={caseId} {...(sentFor ? { place: sentFor } : {})} {...(detail ? { titles: new Map(detail.sections.map((x) => [x.key, x.title])) } : {})} onClose={() => setSentFor(null)} />}
      {/* Last, so it opens above the dialog that asked for it. */}
      {review && (
        <ReviewDialog key={review.seq} title={review.r.title} caseId={caseId} prepared={review.r.prepared} reprepare={review.r.reprepare}
          onClose={() => {
            review.done(false);
            setReview(null);
          }}
          onSend={async (id) => {
            // The review closes as soon as she sends; the progress shows where the work is.
            const current = review;
            setReview(null);
            current.r.onSend(id).then(() => current.done(true), current.failed);
          }} />
      )}
    </div>
  );
}

/** The report's table of contents (round 48): every section with its state, one click to it on
 *  the page. At the top how far the report is, at the bottom what is left and the two keys. */
function Contents(props: {
  detail: CaseDetail;
  jobs: Job[];
  view: string;
  /** The section in focus on the report page. */
  current: string | null;
  onOpen: (key: string) => void;
  /** Absent while the whole report is written: nothing here sends a second request. */
  onWriteAll: (() => void) | undefined;
  onSort: (() => void) | undefined;
  onConsent: () => void;
  onFinish: () => void;
  /** Every draft waiting, approved in one call: the ones with nothing to look at (D-139). */
  onApproveAll: (ids: string[], held: string[]) => void;
  approvingAll: boolean;
  /** What the last "approve all" did (D-161): said in one quiet line under the button. */
  approvedAll: { approved: number; seen: string[] } | null;
  /** To a paragraph on the report page. */
  onOpenParagraph: (key: string, para: string) => void;
}) {
  const { detail, jobs, view } = props;
  const ai = useAi();
  /** "לאשר את כל הטיוטות" asks once (no undo for an approval): the drafts as they were when she
   *  pressed, so a draft that lands meanwhile is never approved unseen. */
  const [confirmAll, setConfirmAll] = useState<{ ids: string[]; held: string[]; sections: number } | null>(null);
  const content = detail.sections.filter((s) => s.key !== "signature");
  const approved = content.filter((s) => s.approved && !s.paragraphs.some((p) => p.status === "proposed")).length;
  const waiting = content.filter((s) => s.paragraphs.some((p) => p.status === "proposed")).length;
  const empty = content.filter((s) => s.paragraphs.length === 0);
  // The same sections "write the whole report" writes (the summary and the like come after
  // approval, from the approved sections).
  const writable = empty.filter((s) => s.sortable && s.source_count > 0).length;
  const unsorted = detail.routing.filter((r) => r.needs_sorting).length;
  const fed = detail.sections.filter((s) => s.source_count > 0);
  const done = fed.length > 0 && fed.every((s) => s.approved) && waiting === 0;
  // D-163: with the body approved, the closing sections still empty are named; the way to
  // the file stays open.
  const closingEmpty = done ? emptyClosing(detail.sections) : [];
  // A new wording beside an approved paragraph, or a paragraph with a note (from the check
  // against the sources, or a name the answer held), still waits for her eyes.
  const proposed = content.flatMap((s) => s.paragraphs.filter((p) => p.status === "proposed" && !p.replaces));
  // D-161: anything to look at holds a draft back: a warning, what the answer's scan found,
  // a verdict of the check against the sources. Proofreading does not.
  const readyIds = proposed.filter(isClean).map((p) => p.id);
  const heldIds = proposed.filter((p) => !isClean(p)).map((p) => p.id);
  // Of the drafts the last "approve all" saw, the ones still waiting, in the report's order.
  const seen = new Set(props.approvedAll?.seen ?? []);
  const stillHeld = content.flatMap((s) => s.paragraphs.filter((p) => p.status === "proposed" && seen.has(p.id)).map((p) => ({ key: s.key, id: p.id })));
  // Counted as the line above counts them ("N טיוטות מחכות לך"): one draft per section, however
  // many paragraphs it has; the message after the press counts the paragraphs.
  const readyDrafts = content.filter((s) => s.paragraphs.some((p) => readyIds.includes(p.id))).length;
  const parts = Array.from(new Set(detail.sections.map((s) => s.part)));
  // Sections marked "חסר חומר" now; sorting may still give some of them material.
  const missing = empty.filter((s) => s.sortable && s.source_count === 0 && s.mode !== "self").length;
  return (
    <aside className="contents" aria-label="תוכן הדוח">
      <div className="contents-head">
        <span className="contents-label">תוכן הדוח</span>
        <span className="contents-count"><b>{approved}</b> / {content.length} מאושרים</span>
        <div className="contents-bar" aria-hidden="true"><div style={{ width: `${Math.round((approved / Math.max(content.length, 1)) * 100)}%` }} /></div>
        {waiting > 0 && <span className="contents-waiting">{waiting === 1 ? "טיוטה אחת מחכה לך" : `${waiting} טיוטות מחכות לך`}</span>}
      </div>
      <nav className="contents-list">
        {parts.map((part) => (
          <div key={part} className="contents-part">
            <span className="contents-part-title">{part}</span>
            {detail.sections.filter((s) => s.part === part).map((s) => {
              const writing = jobs.some((j) => j.section === s.key);
              const state = sectionState(s);
              const st = writing ? "writing" : state === "empty" && s.mode === "self" ? "mine" : state;
              const noMaterial = st === "empty" && s.sortable && s.source_count === 0;
              const here = view === s.key || props.current === s.key;
              return (
                <button key={s.key} type="button" className={`contents-item st-${st}`} aria-current={here ? "location" : undefined} onClick={() => props.onOpen(s.key)}>
                  <span className="dot" aria-hidden="true" />
                  <span className="grow">{s.title}</span>
                  {st === "pending" && <span className="contents-tag">לאישור</span>}
                  {st === "writing" && <span className="contents-tag writing">כותב…</span>}
                  {noMaterial && <span className="contents-tag missing">חסר חומר</span>}
                  <span className="visually-hidden">{st === "approved" ? "אושר" : st === "pending" ? "ממתין לאישור" : st === "writing" ? "נכתב עכשיו" : st === "mine" ? "את כותבת" : "ריק"}</span>
                </button>
              );
            })}
          </div>
        ))}
      </nav>
      <div className="contents-foot">
        {/* D-114: material not sorted yet goes into no draft, so it is said above the writing,
            with what to do. D-204 §3: one quiet line with a dot; what it means is in its title
            and, for a screen reader, in words. While the whole report is written its run sorts
            first, so the line steps aside. */}
        {unsorted > 0 && props.onSort && (
          <p className="contents-alert" role="status">
            <span className="contents-alert-dot" aria-hidden="true" />
            <span>{unsorted === 1 ? "חומר אחד עוד לא מוין לסעיפים." : `${unsorted} חומרים עוד לא מוינו לסעיפים.`}</span>
            {/* Its own leading space, so a screen reader never runs the two sentences together. */}
            <span className="visually-hidden">
              {detail.meta.consent
                ? ` חומר שלא מוין לא נכנס לטיוטות.${missing > 0 ? " אחרי המיון יתברר גם איפה באמת חסר חומר." : ""}`
                : ` המיון שולח את החומרים, בלי שמות, ל-${ai}. קודם רושמים את הסכמת ההורים.`}
            </span>
            <button type="button" className="link-btn" title={detail.meta.consent ? "חומר שלא מוין לא נכנס לטיוטות" : "קודם רושמים את הסכמת ההורים"}
              onClick={detail.meta.consent ? props.onSort : props.onConsent}>
              {detail.meta.consent ? "למיין" : "רישום ההסכמה"}
            </button>
          </p>
        )}
        {readyDrafts > 1 && !confirmAll && (
          <button type="button" className="btn btn-primary" disabled={props.approvingAll}
            onClick={() => setConfirmAll({ ids: readyIds, held: heldIds, sections: readyDrafts })}>
            ✓ לאשר את כל הטיוטות ({readyDrafts})
          </button>
        )}
        {confirmAll && (
          <div className="contents-confirm" role="group" aria-label="לאשר את כל הטיוטות?">
            <span>{confirmLine(confirmAll.ids.length, confirmAll.sections, confirmAll.held.length)}</span>
            <div className="row">
              <button type="button" className="btn btn-primary btn-small" autoFocus disabled={props.approvingAll}
                onClick={() => { props.onApproveAll(confirmAll.ids, confirmAll.held); setConfirmAll(null); }}>כן, לאשר</button>
              <button type="button" className="btn btn-small" onClick={() => setConfirmAll(null)}>ביטול</button>
            </div>
          </div>
        )}
        {props.approvedAll && (
          stillHeld[0] ? (
            <button type="button" className="contents-approved" title="לפסקה הראשונה שנשארה לבדיקה"
              onClick={() => { const first = stillHeld[0]; if (first) props.onOpenParagraph(first.key, first.id); }}>
              {approvedLine(props.approvedAll.approved, stillHeld.length)} ←
            </button>
          ) : <span className="contents-approved" role="status">{approvedLine(props.approvedAll.approved, 0)}</span>
        )}
        {writable > 0 && props.onWriteAll && (
          <button type="button" className="btn contents-write" onClick={props.onWriteAll}>✦ לכתוב את {writable} הריקים</button>
        )}
        {closingEmpty[0] && (
          <button type="button" className="contents-approved" onClick={() => props.onOpen(closingEmpty[0]?.key ?? "")}>
            נשאר לכתוב: {closingEmpty.map((s) => s.title).join(", ")} ←
          </button>
        )}
        {done && <button type="button" className={closingEmpty.length ? "btn" : "btn btn-primary"} onClick={props.onFinish}>להוצאת הדוח ←</button>}
        {/* The keys mean one thing on a section's heading and another on a paragraph: each pair
            says where it works, as the shortcuts list does. */}
        <p className="contents-keys">
          <span className="contents-keys-where">על כותרת הסעיף:</span>
          <span><kbd>Enter</kbd> לאשר ולעבור הלאה</span>
          <span><kbd>{MOD}+Enter</kbd> לשנות</span>
          <span className="contents-keys-where">על פסקה:</span>
          <span><kbd>Enter</kbd> לערוך</span>
          <span><kbd>{MOD}+Enter</kbd> לאשר</span>
        </p>
      </div>
    </aside>
  );
}
