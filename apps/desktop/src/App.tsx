// The base styles come first, before any component's stylesheet, whatever chunk the bundler
// puts them in: a component rule overrides a base rule by coming later.
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/motion.css";
import { createContext, lazy, Suspense, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ipc, onCoreEvent, type AppStatus, type UiError } from "./ipc/client";
import { LockScreen } from "./screens/LockScreen";
import { CasesScreen } from "./screens/CasesScreen";
import { CaseScreen } from "./screens/CaseScreen";
import { Dialog, dialogOpen, ErrorLine, Toast, type ToastAction } from "./components/ui";
import { IdleWarning } from "./components/IdleWarning";
import { forgetHold, holdNow, UnsavedNotice } from "./components/Unsaved";
import { applyTextSize, readTextSize, stepTextSize } from "./textSize";
import { useHelpSheet } from "./components/ShortcutsSheet";
import { currentHelp } from "./help/where";
import type { HelpId } from "./help/types";
import { isCombo, KEYS } from "./shortcuts";
import { forgetFailures, rememberFailure } from "./errors";
import { resetRuns } from "./screens/case/reportRun";
import { clearKept } from "./kept";
import { unsavedGuard } from "./leaveGuard";
import { noteLockReason } from "./lockReason";
import type { SettingsPane } from "./screens/settingsPanes";
import type { ClinicTab } from "./screens/clinic/tabs";
import { areaOf, homeOf, lastArea, rememberArea } from "./areas";
import { isDiscreet, setDiscreet } from "./discreet";
import { SkipLink, usePageTitle } from "./components/PageAids";

// The pages she opens rarely load on their own, so the first paint and the case pages carry
// only what they need; they are fetched in the background right after the vault opens.
const SetupScreen = lazy(() => import("./screens/SetupScreen").then((m) => ({ default: m.SetupScreen })));
const ConsultScreen = lazy(() => import("./screens/ConsultScreen").then((m) => ({ default: m.ConsultScreen })));
const SettingsScreen = lazy(() => import("./screens/SettingsScreen").then((m) => ({ default: m.SettingsScreen })));
const StyleScreen = lazy(() => import("./screens/StyleScreen").then((m) => ({ default: m.StyleScreen })));
const HelpPanel = lazy(() => import("./help/HelpPanel").then((m) => ({ default: m.HelpPanel })));
const ClinicScreen = lazy(() => import("./screens/clinic/ClinicScreen").then((m) => ({ default: m.ClinicScreen })));
function warmRarePages() {
  // Not under the unit tests: an import still loading when a test file ends is torn down
  // mid-flight and fails the run (it only saves the first open of a rare page in the app).
  if (import.meta.env.MODE === "test") return;
  const load = () => { void import("./screens/SettingsScreen"); void import("./screens/ConsultScreen"); void import("./screens/StyleScreen"); void import("./screens/clinic/ClinicScreen"); };
  // WebKit (the Mac) has no requestIdleCallback.
  if (typeof window.requestIdleCallback === "function") window.requestIdleCallback(load);
  else window.setTimeout(load, 1500);
}
/** While a page's code is fetched: an empty page in its place, never a flash of another page. */
const PageLoading = () => <main className="center-note" aria-busy="true" />;

export type Route =
  | { name: "cases" }
  // `section`: the report opens on it (the cases card's "הסעיף הבא", D-204 §2).
  | { name: "case"; id: string; view: string; section?: string }
  | { name: "consult"; caseId?: string }
  // `section`: the page opens on that section of the report (D-234).
  | { name: "style"; section?: string }
  | { name: "clinic"; tab?: ClinicTab; patientId?: string }
  | { name: "settings"; pane?: SettingsPane };

export interface AppApi {
  status: AppStatus;
  /** Where she is now; lets an error offer the next step on this case. */
  route?: Route;
  go: (r: Route) => void;
  refresh: () => Promise<void>;
  /** A short notice; with an action (such as "ביטול") it stays longer. */
  notify: (text: string, action?: ToastAction) => void;
  /** Shows the error; a "locked" error returns to the lock screen. */
  fail: (e: UiError) => string;
  lockNow: () => Promise<void>;
  /** The help of what is on the screen (also F1), or of a given topic (D-206). */
  showHelp?: (id?: HelpId) => void;
}

export const AppContext = createContext<AppApi | null>(null);

/** A notice on its way to the screen. `seq` tells two notices apart even when their words
 *  are the same, so the second starts its own timer instead of ending with the first's. */
export interface ToastNotice {
  seq: number;
  text: string;
  action?: ToastAction | undefined;
}

// The first-run steps after the password (Google, the backup, "הפרטים שלך") run only while
// the page remembers them: a lock on the way (the idle lock while she signs in to Google in the
// browser, the computer going to sleep) reloads the page. A yes or no on this computer, nothing
// about a case, says they were not finished, and the next opening says where they wait (UIA-12).
const SETUP_KEY = "dv.setupUnfinished";
function setupUnfinished(on?: boolean): boolean {
  try {
    if (on === true) localStorage.setItem(SETUP_KEY, "1");
    else if (on === false) localStorage.removeItem(SETUP_KEY);
    return localStorage.getItem(SETUP_KEY) === "1";
  } catch {
    return false;
  }
}

let toastSeq = 0;

/** The next notice: "נשמר" twice in a row is two notices, not one cut short. */
export function toastOf(text: string, action?: ToastAction): ToastNotice {
  toastSeq += 1;
  return { seq: toastSeq, text, action };
}

/** Data from the core, cached while the vault is open (D-023). Cleared on every lock. */
export const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false, staleTime: 5_000 } },
});

/** The idle countdown changes on every read; everything else in the status changes rarely.
 *  Two statuses that differ only in the countdown are the same for the screens (F3). */
export function sameStatus(a: AppStatus | null, b: AppStatus): boolean {
  if (a === null) return false;
  const without = (s: AppStatus) => JSON.stringify({ ...s, idle_lock_in: null });
  return without(a) === without(b);
}

/** With events, the poll is a safety net only: the core announces a lock or the last minute.
 *  Without them (a refused grant, the preview) the poll is all there is, so it runs often. */
export const STATUS_POLL_MS = 60_000;
/** The idle warning shows from this many seconds before the lock. */
const IDLE_WARNING_SECONDS = 75;
export const STATUS_POLL_NO_EVENTS_MS = 15_000;

export function useApp(): AppApi {
  const api = useContext(AppContext);
  if (!api) throw new Error("useApp outside App");
  return api;
}

export function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  // The program opens in the part she worked in last (D-191).
  const [route, setRoute] = useState<Route>(() => homeOf(lastArea()));
  const [toast, setToast] = useState<ToastNotice | null>(null);
  const [coreDown, setCoreDown] = useState(false);
  // Setup stays on screen until it is finished, even though the vault exists (and is
  // unlocked) as soon as it is created: the recovery kit must never be skipped.
  const [inSetup, setInSetup] = useState(false);

  // The seconds before the idle lock live apart from the status: a changing countdown must
  // not redraw every screen, and a field she is typing in must never lose the keyboard.
  const [idleIn, setIdleIn] = useState<number | null>(null);
  const apply = useCallback((s: AppStatus) => {
    setIdleIn(s.idle_lock_in);
    setStatus((prev) => (sameStatus(prev, s) ? prev : s));
    setCoreDown(false);
  }, []);

  const refresh = useCallback(async () => {
    try {
      apply(await ipc.status());
    } catch {
      setCoreDown(true);
    }
  }, [apply]);

  useEffect(() => {
    let alive = true;
    const tick = () =>
      ipc
        .status()
        .then((s) => alive && apply(s))
        .catch(() => alive && setCoreDown(true));
    void tick();
    // Poll often until events are known to arrive; then the poll only backs them up.
    let t = window.setInterval(() => void tick(), STATUS_POLL_NO_EVENTS_MS);
    let stop: (() => void) | null = null;
    void onCoreEvent((e) => {
      if (!alive) return;
      // The window's ×: what she was typing reaches the core, and the lock that follows
      // closes the program (D-218). The core does not wait long for it.
      if (e.kind === "closing") {
        void holdNow().then(() => ipc.lock()).catch(() => undefined);
        return;
      }
      if (e.kind === "idle_soon") setIdleIn(e.seconds);
      // A backup made on its own: the reminder and the settings read the backup again.
      if (e.kind === "backed_up") {
        for (const key of ["backup", "readiness", "drive-backup"]) void queryClient.invalidateQueries({ queryKey: [key] });
      }
      void tick();
    }).then((unlisten) => {
      if (unlisten === null) return;
      if (!alive) {
        unlisten();
        return;
      }
      stop = unlisten;
      window.clearInterval(t);
      t = window.setInterval(() => void tick(), STATUS_POLL_MS);
    });
    return () => {
      alive = false;
      window.clearInterval(t);
      stop?.();
    };
  }, [apply]);

  const fail = useCallback(
    (e: UiError) => {
      rememberFailure(e);
      if (e.code === "locked") void refresh();
      return e.message;
    },
    [refresh],
  );

  const lockNow = useCallback(async () => {
    // What she was typing a moment ago reaches the core first, which keeps it as it locks.
    await holdNow();
    await ipc.lock().catch(() => undefined);
    setRoute(homeOf(lastArea()));
    await refresh();
  }, [refresh]);

  // Ctrl+L (⌘L on Mac) locks at once: stepping away from the desk should take one key.
  const unlocked = status?.unlocked === true;

  const warnedRef = useRef(false);
  useEffect(() => {
    warnedRef.current = idleIn != null && idleIn <= IDLE_WARNING_SECONDS;
  }, [idleIn]);

  // Once the vault locks (by hand or when idle), reload the page: names shown on screen
  // must not stay in the page's memory. Only in the built app (tests and dev keep state).
  const wasUnlocked = useRef(false);
  useEffect(() => {
    // The lock screen says "locked after N minutes" only when that is what happened (no case data).
    if (wasUnlocked.current && !unlocked) noteLockReason(warnedRef.current);
    if (wasUnlocked.current && !unlocked && import.meta.env.PROD) window.location.reload();
    // Names must not stay in memory once the vault is locked.
    if (!unlocked) {
      queryClient.clear();
      clearKept();
      // And the failures kept for "לנסות שוב": they were for the vault just closed.
      forgetFailures();
      forgetHold();
      // And "write the whole report": its line was for the vault just closed (the next step
      // offers what is still unwritten once it is open again).
      resetRuns();
    }
    wasUnlocked.current = unlocked;
  }, [unlocked]);
  useEffect(() => {
    if (unlocked) warmRarePages();
  }, [unlocked]);
  useEffect(() => {
    // Not during the first-run steps: a lock there would cut them short (UIA-12).
    if (!unlocked || inSetup) return;
    const onKey = (e: KeyboardEvent) => {
      // By the physical key: with the Hebrew layout on, Ctrl+L is "ך" (UX-5).
      if (isCombo(e, KEYS.lock)) {
        e.preventDefault();
        void lockNow();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [unlocked, inSetup, lockNow]);

  // Typing a long paragraph never calls the core, so the window reports activity itself
  // (at most every 30 seconds): the idle lock must not throw away work in progress.
  useEffect(() => {
    if (!unlocked) return;
    let last = 0;
    const onActivity = () => {
      const now = Date.now();
      // While the warning shows, her first key or click takes it down at once: the core is
      // told, and the countdown is read again (it would otherwise stay up to a minute).
      const warned = warnedRef.current;
      if (!warned && now - last < 30_000) return;
      last = now;
      void ipc.touch().then(() => (warned ? refresh() : undefined), () => undefined);
    };
    const events = ["keydown", "pointerdown", "wheel", "input"] as const;
    events.forEach((e) => window.addEventListener(e, onActivity, { passive: true }));
    return () => events.forEach((e) => window.removeEventListener(e, onActivity));
  }, [unlocked, refresh]);

  // Ctrl + / Ctrl − / Ctrl 0 change the text size, as in a browser.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const now = readTextSize();
      let next: number | null = null;
      if (e.key === "+" || e.key === "=" || e.code === "Equal" || e.code === "NumpadAdd") next = stepTextSize(now, 1);
      else if (e.key === "-" || e.code === "Minus" || e.code === "NumpadSubtract") next = stepTextSize(now, -1);
      else if (e.key === "0" || e.code === "Digit0" || e.code === "Numpad0") next = 100;
      if (next === null) return;
      e.preventDefault();
      applyTextSize(next);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // The help opens on what is on the screen at that moment (D-206).
  const routeNow = useRef(route);
  useEffect(() => {
    routeNow.current = route;
  }, [route]);
  const here = useCallback(() => currentHelp(routeNow.current), []);
  const sheet = useHelpSheet(unlocked, here);

  const keepWorking = useCallback(async () => {
    await ipc.touch().catch(() => undefined);
    await refresh();
  }, [refresh]);

  if (coreDown && !status) {
    return <main className="center-note"><ErrorLine error="אין חיבור לליבה המאובטחת. אפשר לנסות שוב, ואם זה חוזר, לסגור ולפתוח את התוכנה." retry={() => window.location.reload()} report /></main>;
  }
  if (!status) return <main className="center-note" aria-busy="true" />;
  if (!status.vault_exists || inSetup) {
    return (
      <Suspense fallback={<PageLoading />}>
        <SetupScreen status={status}
          onCreated={() => { setupUnfinished(true); setInSetup(true); void refresh(); }}
          onDone={async () => { setupUnfinished(false); setInSetup(false); await refresh(); }}
          onRestored={(s) => { setupUnfinished(false); setInSetup(false); setStatus(s); setRoute(homeOf(lastArea())); }} />
      </Suspense>
    );
  }
  if (!status.unlocked) {
    return <LockScreen status={status} onUnlocked={(s) => {
      setStatus(s);
      if (setupUnfinished()) {
        // Said once, where the steps that were cut short are done now.
        setupUnfinished(false);
        setRoute({ name: "settings", pane: "general" });
        setToast(toastOf("ההגדרה הראשונה נקטעה לפני הסוף. כאן משלימים את \"השמות שלך\", ובהגדרות גם את הגיבוי ואת הכניסה עם גוגל."));
      } else {
        setRoute(homeOf(lastArea()));
      }
    }} />;
  }

  return (
    <Shell status={status} route={route} setRoute={setRoute} refresh={refresh} setToast={setToast} fail={fail} lockNow={lockNow}
      showHelp={sheet.show} toast={toast} sheet={sheet} idleIn={idleIn} keepWorking={keepWorking} />
  );
}

/** The unlocked app. The context value is kept while nothing in it changed, so a toast or a
 *  countdown does not redraw the case she is working in. */
function Shell(props: {
  status: AppStatus;
  route: Route;
  setRoute: (r: Route) => void;
  refresh: () => Promise<void>;
  setToast: (t: ToastNotice | null) => void;
  fail: (e: UiError) => string;
  lockNow: () => Promise<void>;
  showHelp: (id?: HelpId) => void;
  toast: ToastNotice | null;
  sheet: { open: HelpId | null; close: () => void };
  idleIn: number | null;
  keepWorking: () => Promise<void>;
}) {
  const { status, route, setRoute, refresh, setToast, fail, lockNow, showHelp, toast, sheet, idleIn, keepWorking } = props;
  const notify = useCallback((text: string, action?: ToastAction) => setToast(toastOf(text, action)), [setToast]);
  // Where she asked to go while a screen held changes that only its button saves.
  const [leaving, setLeaving] = useState<Route | null>(null);
  const [savingLeave, setSavingLeave] = useState(false);
  const go = useCallback((r: Route) => {
    if (unsavedGuard()) setLeaving(r);
    else setRoute(r);
  }, [setRoute]);
  // Ctrl+1 and Ctrl+2 go to the two parts; Ctrl+Shift+D turns discreet mode on or off (also
  // while typing: a family may walk in at any moment).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isCombo(e, KEYS.discreet)) {
        e.preventDefault();
        setDiscreet(!isDiscreet());
      } else if (isCombo(e, KEYS.reportsPart) || isCombo(e, KEYS.clinicPart)) {
        // Not over a dialog: leaving the page would close it and lose what she typed there.
        if (dialogOpen()) return;
        e.preventDefault();
        go(homeOf(isCombo(e, KEYS.clinicPart) ? "clinic" : "reports"));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);
  // The part she is in is where the program opens next time (the settings belong to neither).
  useEffect(() => {
    const area = areaOf(route.name);
    if (area) rememberArea(area);
  }, [route.name]);
  usePageTitle(route);
  const api = useMemo<AppApi>(
    () => ({ status, route, go, refresh, notify, fail, lockNow, showHelp }),
    [status, route, go, refresh, notify, fail, lockNow, showHelp],
  );
  const saveAndLeave = async () => {
    const to = leaving;
    const g = unsavedGuard();
    setSavingLeave(true);
    const saved = g ? await g.save().catch(() => false) : true;
    setSavingLeave(false);
    setLeaving(null);
    if (saved && to) setRoute(to);
  };
  return (
    <QueryClientProvider client={queryClient}>
    <AppContext.Provider value={api}>
      <SkipLink />
      {route.name === "cases" && <CasesScreen />}
      {route.name === "case" && <CaseScreen key={route.id} caseId={route.id} view={route.view} {...(route.section ? { section: route.section } : {})} />}
      <Suspense fallback={<PageLoading />}>
        {route.name === "consult" && <ConsultScreen caseId={route.caseId} />}
        {route.name === "style" && <StyleScreen section={route.section} />}
        {route.name === "clinic" && <ClinicScreen tab={route.tab} patientId={route.patientId} />}
        {route.name === "settings" && <SettingsScreen key={route.pane ?? ""} pane={route.pane} />}
      </Suspense>
      {/* Keyed by notice: the same words again are a new toast with a fresh timer. */}
      {toast && <Toast key={toast.seq} text={toast.text} action={toast.action} onDone={() => setToast(null)} />}
      <UnsavedNotice />
      {leaving && (
        <Dialog narrow title="יש שינויים שלא נשמרו" {...(savingLeave ? {} : { onClose: () => setLeaving(null) })}
          footer={<>
            <button type="button" className="btn" disabled={savingLeave} onClick={() => { const to = leaving; setLeaving(null); setRoute(to); }}>לצאת בלי לשמור</button>
            <span className="grow" />
            <button type="button" className="btn" disabled={savingLeave} onClick={() => setLeaving(null)}>להישאר</button>
            <button type="button" className="btn btn-primary" disabled={savingLeave} onClick={() => void saveAndLeave()}>לשמור ולהמשיך</button>
          </>}>
          <p>מה ששינית בפרטי התיק עדיין לא נשמר.</p>
        </Dialog>
      )}
      {sheet.open && <Suspense fallback={null}><HelpPanel key={sheet.open} start={sheet.open} onClose={sheet.close} /></Suspense>}
      {idleIn != null && idleIn <= IDLE_WARNING_SECONDS && <IdleWarning seconds={idleIn} onKeep={() => void keepWorking()} />}
    </AppContext.Provider>
    </QueryClientProvider>
  );
}
