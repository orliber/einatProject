// Browser preview only: an in-memory stand-in for the Rust core, with fabricated cases. Nothing is
// stored and nothing leaves the page; "Claude" answers come from local demo text, like the app's
// demo mode. The installed app is the only place where real work happens (D-021).
import type { ActivityEntry } from "../ipc/generated/ActivityEntry";
import type { AppStatus } from "../ipc/generated/AppStatus";
import type { BackupStatus } from "../ipc/generated/BackupStatus";
import type { GoogleStatus } from "../ipc/generated/GoogleStatus";
import type { NetPart } from "../ipc/generated/NetPart";
import type { SafetyNet } from "../ipc/generated/SafetyNet";
import type { DriveBackupStatus } from "../ipc/generated/DriveBackupStatus";
import type { CalendarOff } from "../ipc/generated/CalendarOff";
import type { CalendarStatus } from "../ipc/generated/CalendarStatus";
import type { Channel } from "../ipc/generated/Channel";
import type { Handed } from "../ipc/generated/Handed";
import type { DriveCleanupResult } from "../ipc/generated/DriveCleanupResult";
import type { StagedBackup } from "../ipc/generated/StagedBackup";
import type { CaseDetail } from "../ipc/generated/CaseDetail";
import type { CaseInput } from "../ipc/generated/CaseInput";
import type { CaseMeta } from "../ipc/generated/CaseMeta";
import type { CaseSummary } from "../ipc/generated/CaseSummary";
import type { ChatView } from "../ipc/generated/ChatView";
import type { DraftStatus } from "../ipc/generated/DraftStatus";
import type { NoteKind } from "../ipc/generated/NoteKind";
import type { ParagraphNote } from "../ipc/generated/ParagraphNote";
import type { ExportCheck } from "../ipc/generated/ExportCheck";
import type { Identity } from "../ipc/generated/Identity";
import type { IdentityInput } from "../ipc/generated/IdentityInput";
import type { ImportPreview } from "../ipc/generated/ImportPreview";
import type { InputKind } from "../ipc/generated/InputKind";
import type { MaterialRouting } from "../ipc/generated/MaterialRouting";
import type { Folder } from "../ipc/generated/Folder";
import type { NameMatch } from "../ipc/generated/NameMatch";
import type { Prepared } from "../ipc/generated/Prepared";
import type { ReportSettings } from "../ipc/generated/ReportSettings";
import type { LogoView } from "../ipc/generated/LogoView";
import type { TemplateView } from "../ipc/generated/TemplateView";
import type { ReviewPart } from "../ipc/generated/ReviewPart";
import type { Role } from "../ipc/generated/Role";
import type { ScoreSheet } from "../ipc/generated/ScoreSheet";
import type { CriticalValue } from "../ipc/generated/CriticalValue";
import type { RelativeSet } from "../ipc/generated/RelativeSet";
import type { SectionResult } from "../ipc/generated/SectionResult";
import type { SectionMode } from "../ipc/generated/SectionMode";
import type { AutoHidden } from "../ipc/generated/AutoHidden";
import type { IdentitySource } from "../ipc/generated/IdentitySource";
import type { SuspectDecision } from "../ipc/generated/SuspectDecision";
import type { UiError } from "../ipc/generated/UiError";
import type { CheckLine } from "../ipc/generated/CheckLine";
import type { SystemCheck } from "../ipc/generated/SystemCheck";
import type { SystemCheckResult } from "../ipc/generated/SystemCheckResult";
import { daysAgo, kindLabel } from "../i18n/he";
import institute from "../../../../templates/institute-v1.json";
import structure from "../../../../templates/report_structure.json";
import emotional from "../../../../templates/emotional-v1.json";
import phraseBank from "./phraseBank.json";
import adosItems from "./adosItems.json";
import type { AdosChoice } from "../ipc/generated/AdosChoice";
import type { BankChoice } from "../ipc/generated/BankChoice";
import type { BankGroup } from "../ipc/generated/BankGroup";
import type { CompletenessNote } from "../ipc/generated/CompletenessNote";
import type { PrimaryAxis } from "../ipc/generated/PrimaryAxis";
import type { AdosItem } from "../ipc/generated/AdosItem";
import type { DsmOutcome } from "../ipc/generated/DsmOutcome";
import { readDocx } from "./docx";

/** The ADOS-2 items of the core (D-222), in the masculine wording; checked by a Rust test. */
const ADOS_ITEMS = adosItems as AdosItem[];
import { filter, restore, type Person } from "./filter";
import { FakeStyle } from "./fakeStyle";
import { FakeClinic } from "./fakeClinic";
import type { ClinicReply } from "../ipc/generated/ClinicReply";
import type { ClinicRequest } from "../ipc/generated/ClinicRequest";
import type { MessageKind } from "../ipc/generated/MessageKind";
import { compareSheets, comparisonText, formatSheet, instruments } from "./scores";
import * as R from "./routing";
import { PROVIDERS, providerOf } from "../providers";
import type { SortResult } from "../ipc/generated/SortResult";
import type { SentCursor } from "../ipc/generated/SentCursor";
import type { SentItem } from "../ipc/generated/SentItem";
import type { SentPage } from "../ipc/generated/SentPage";
import type { SentText } from "../ipc/generated/SentText";

type Args = Record<string, unknown>;

interface Draft {
  id: string;
  section: string;
  /** Tagged, like the vault stores it. */
  text: string;
  status: DraftStatus;
  byAi: boolean;
  sources: string[];
  /** A new wording of this approved paragraph (D-032). */
  replaces?: string;
  /** Earlier wordings, newest first (D-046). */
  versions?: { id: string; at: number; byAi: boolean; text: string }[];
  /** The demo's notes (D-161): each stays while the words it is about are in the paragraph. */
  notes?: DemoNote[];
}

interface DemoNote {
  kind: NoteKind;
  text: string;
  /** The words the note is about, as she reads them. */
  about: string;
}

/** The notes that still hold for the paragraph as it reads now. */
function notesOf(d: Draft, shown: string): ParagraphNote[] {
  return (d.notes ?? []).filter((n) => shown.includes(n.about)).map(({ kind, text }) => ({ kind, text }));
}

/** Keep the paragraph's wording before it changes in place (D-046). */
function keepVersion(d: Draft, next: string) {
  if (d.text === next) return;
  d.versions = [{ id: newId("v"), at: Math.floor(Date.now() / 1000), byAi: d.byAi, text: d.text }, ...(d.versions ?? [])];
}

/** Its earlier wordings, then those of the approved paragraphs it took over from. */
function versionsOf(drafts: Draft[], d: Draft): NonNullable<Draft["versions"]> {
  const out = [...(d.versions ?? [])];
  let from = d.replaces && d.status === "approved" ? drafts.find((x) => x.id === d.replaces) : undefined;
  for (let i = 0; from && i < 50; i++) {
    out.push({ id: from.id, at: 0, byAi: from.byAi, text: from.text }, ...(from.versions ?? []));
    from = from.replaces ? drafts.find((x) => x.id === from?.replaces) : undefined;
  }
  return out;
}

interface Case {
  id: string;
  meta: CaseMeta;
  people: (Person & { id: string })[];
  inputs: CaseInput[];
  drafts: Draft[];
  chat: Record<string, ChatView[]>;
  sheets: Map<string, ScoreSheet>;
  allowed: Set<string>;
  /** D-022: where each material goes (by input id). */
  routing: Map<string, R.Routing>;
  folderId: string | null;
  deletedAt: number | null;
  created: number;
  updated: number;
}

type Pending =
  | { type: "verify"; caseId: string; section: string; draftIds: string[] }
  | { type: "report_check"; caseId: string; sections: string[]; texts: string[] }
  | { type: "section"; caseId: string; section: string; refs: { sid: string; label: string; tagged: string }[]; instruction: string; replaces: string | null; points?: string }
  | { type: "consult"; question: string; shown: string; hidden: string[]; caseId: string | null; conversationId: string | null }
  | { type: "sort"; caseId: string; materials: { id: string; count: number; content: string }[] };

const SECTIONS = structure.parts.flatMap((p) => p.sections.map((s) => ({ ...s, part: p.title, inputs: s.inputs as InputKind[] })));
/** An emotional evaluation's sections (D-228): a report of its own. */
const EMOTIONAL_SECTIONS = emotional.parts.flatMap((p) => p.sections.map((s) => ({ ...s, part: p.title, inputs: s.inputs as InputKind[] })));
const EMOTIONAL_GUIDES = new Map<string, string>(EMOTIONAL_SECTIONS.map((s) => [s.key, "guide" in s ? String(s.guide) : ""] as const));
const EMOTIONAL_TEMPLATE = "emotional-v1";
/** The sections of a case's report, by the template it was opened with. */
function sectionsOf(meta: CaseMeta) {
  return meta.template === EMOTIONAL_TEMPLATE ? EMOTIONAL_SECTIONS : SECTIONS;
}
/** Her bank of wording (D-227), as the core words it with no case (masculine). */
const PHRASE_BANK = phraseBank as BankGroup[];
/** The check of the whole report (D-230), the few rules the preview shows. */
function completenessOf(meta: CaseMeta, text: (key: string) => string): CompletenessNote[] {
  const out: CompletenessNote[] = [];
  if (text("dsm") && !meta.dsm_outcome) out.push({ section: "dsm", text: "עוד לא סימנת את ההכרעה לפי DSM-5 (עונה, אינו עונה או חשד). בלי הסימון התוכנה אינה בודקת שהסעיף והסיכום תואמים אותה." });
  if (/אינטנסיבי וחריג[:.\s]*$/m.test(text("dsm") + "\n" + text("communication"))) out.push({ section: "dsm", text: "כתוב שיש תחומי עניין מוגבלים, ולא כתוב איזה תחום." });
  if (text("summary") && text("dsm") && !/ראשוני|משני|מיסוך|מסוו|ציר ראשון/.test(text("summary"))) out.push({ section: "summary", text: "בסיכום אין משפט שאומר מה ראשוני ומה משני. זה הלב של הסיכום." });
  if (meta.primary_axis && meta.primary_axis !== "communication" && meta.dsm_outcome === "met") out.push({ section: "summary", text: "קבעת שהקושי הראשוני אינו בתקשורת, וההכרעה לפי DSM-5 היא שהקריטריונים מתקיימים. כדאי לבדוק ששתי ההכרעות מתיישבות." });
  if (meta.dsm_outcome === "not_met" && /אוטיס|ASD/.test(text("diagnoses")) && !/חשד/.test(text("diagnoses"))) out.push({ section: "diagnoses", text: "ההכרעה היא שהקריטריונים אינם מתקיימים, וברשימת האבחנות כתובה אבחנה של הספקטרום האוטיסטי." });
  if (text("recommendations").includes("ביטוח לאומי") && meta.dsm_outcome !== "met" && !text("diagnoses")) out.push({ section: "recommendations", text: "בהמלצות יש פנייה לביטוח לאומי, ובדוח לא נקבעה אבחנה שמזכה בה." });
  return out;
}
/** The institute's guide of each section (round 29), by key: the fake's report keeps the old
 *  template's sections, whose keys the institute's has too. */
const INSTITUTE_GUIDES = new Map<string, string>(
  institute.parts.flatMap((p) => p.sections.map((s) => [s.key, "guide" in s ? s.guide : ""] as const)),
);
/** Who writes each section of the institute's report, as its template says (round 30). */
const INSTITUTE_MODES = institute.parts.flatMap((p) => p.sections
  .filter((s) => s.inputs.length > 0 && !["dsm", "summary", "diagnoses", "recommendations"].includes(s.key))
  .map((s) => ({ key: s.key, title: s.title, template_mode: ("mode" in s && s.mode === "self" ? "self" : "ai") as SectionMode })));
/** Sections written from materials (the rest are written from other sections). */
const SORTABLE = SECTIONS.filter((s) => s.inputs.length > 0 && !["dsm", "summary", "diagnoses", "recommendations"].includes(s.key));
const DERIVED = ["dsm", "summary", "diagnoses", "recommendations"];
const SINGLETON: Role[] = ["child", "mother", "father", "teacher", "kindergarten", "town"];
const TAG_BASE: Record<Role, string> = {
  child: "ילד", mother: "אם", father: "אב", brother: "אח", sister: "אחות", teacher: "גננת", assistant: "סייעת", doctor: "רופא",
  slp: "קלינאית", psychologist: "פסיכולוגית", therapist: "מטפלת", other_child: "ילד_גן", kindergarten: "גן", school: "בית_ספר",
  town: "יישוב", institution: "מוסד", other: "אדם", relative: "קרוב_משפחה", school_teacher: "מורה",
  professional: "איש_מקצוע", family: "משפחה",
};

const now = () => Math.floor(Date.now() / 1000);
let counter = 0;
const newId = (p: string) => `${p}-${++counter}`;

/** The next step the real core gives each kind of failure (F6). */
function actionFor(code: string, message: string): UiError["action"] {
  if (code === "locked") return { kind: "unlock" };
  if (code === "consent_missing") return { kind: "consent" };
  if (message.includes("בהגדרות")) return { kind: "settings", pane: "ai" };
  return { kind: "dismiss" };
}

function fail(code: string, message: string, action: UiError["action"] = actionFor(code, message)): never {
  const e: UiError = { code, message, details: [], action };
  throw e;
}

/** The institute first, then the community, newest first; undated last (round 31). */
function priorOrder(inputs: CaseInput[], routing: MaterialRouting[]): string[] {
  const rank = { institute: 0, community: 1, unknown: 2 } as const;
  const rows = inputs.flatMap((i) => {
    const rec = routing.find((r) => r.input_id === i.id)?.record;
    return rec ? [{ id: i.id, rank: rank[rec.setting], date: R.documentDate(i.content) }] : [];
  });
  const at = (d: [number, number] | null) => (d ? d[0] * 12 + d[1] : -1);
  return rows.sort((a, b) => a.rank - b.rank || at(b.date) - at(a.date)).map((r) => r.id);
}

function sentences(text: string, n: number): string {
  return (text.match(/[^.!?]+[.!?]?/g) ?? []).slice(0, n).join("").trim();
}

/** The demo's protection layers (the program's own come from the core, checked now). */
const FAKE_LAYERS: [string, string, string][] = [
  ["encryption", "הצפנת הכספת", "הכספת מוצפנת."],
  ["computer_bound", "קשירה למחשב", "הכספת קשורה למחשב הזה."],
  ["privacy_gate", "הסתרת פרטים לפני שליחה", "נבדק עכשיו: השער חסם שם גלוי של ילד בדוי."],
  ["send_rules", "שליחה רק לפי הכללים", "נבדק עכשיו: מודל אחר, שדה מיותר ואזור אחר נחסמו."],
  ["pinned", "חיבור מאומת לשירות ה-AI", "נבדק עכשיו: כל 9 התעודות המוכרות נמצאות בתוכנה."],
  ["isolation", "קריאת מסמכים מבודדת", "פעיל במחשב הזה."],
  ["lock", "נעילה והגנת מסך", "נעילה אחרי 10 דקות, והגנת המסך פעילה."],
  ["memory", "זיכרון", "פעיל בהפעלה הזו."],
  ["log", "יומן שלא ניתן לשנות", "נבדק עכשיו: היומן שלם."],
  ["updates", "עדכונים חתומים", "מפתח החתימה נמצא בתוכנה."],
];

/** "בדיקת מערכת" in the preview (D-148): the shape of the app's answer. Nothing is read,
 *  written or opened here; the connection line says so. */
export function fakeSystemCheck(check: SystemCheck, sendStopped: boolean): SystemCheckResult {
  const ok = (key: string, label: string, reason: string, detail = `${key}: ok`): CheckLine =>
    ({ key, label, state: "ok", reason, next_step: null, detail });
  const lines: Record<SystemCheck, CheckLine[]> = {
    reading: [
      ok("docx", "קריאת קובץ Word", "קובץ הבדיקה נקרא כמו שצריך ברכיב הקריאה המבודד.", "docx: ok (docx)"),
      ok("pdf", "קריאת קובץ PDF", "קובץ הבדיקה נקרא כמו שצריך ברכיב הקריאה המבודד.", "pdf: ok (pdf)"),
      ok("image", "קבלת תמונה של דף", "התמונה התקבלה ועברה לזיהוי הטקסט.", "image: ok (1 page image)"),
    ],
    ocr: [ok("ocr", "זיהוי טקסט בסריקות ובתמונות (OCR)", "רכיב זיהוי הטקסט קרא את דף הבדיקה.", "ocr: ok (100% of the sample)")],
    folders: [
      ok("export_folder", "שמירת דוחות", "נכתב ונמחק קובץ בדיקה קטן בתיקיית ההורדות.", "export_folder: ok (in downloads)"),
      { key: "backup_folder", label: "שמירת גיבוי", state: "skipped", reason: "עוד לא נשמר גיבוי, ולכן אין תיקיית גיבוי לבדוק.",
        next_step: "שומרים גיבוי ראשון בהגדרות ← גיבוי, עדיף לדיסק נייד.", detail: "backup_folder: no backup yet" },
    ],
    connection: [sendStopped
      ? { key: "connection", label: "חיבור ל-Claude", state: "skipped", reason: "עצירת השליחה מופעלת, ולכן לא נפתח שום חיבור.",
        next_step: "אחרי שמכבים את העצירה (הגדרות ← סיסמה ואבטחה) אפשר לבדוק שוב.", detail: "connection: emergency stop on, nothing opened" }
      : { key: "connection", label: "חיבור ל-Claude", state: "skipped", reason: "בתצוגה המקדימה לא נפתח שום חיבור. בתוכנה עצמה נבדקת לחיצת יד מאובטחת בלבד, בלי שום מידע.",
        next_step: null, detail: "connection: preview, nothing opened" }],
    basics: [
      { key: "api_key", label: "מפתח API", state: "warn", reason: "לא שמור מפתח, ולכן כל מה שנכתב כרגע הוא הדגמה בלבד.",
        next_step: "מדביקים מפתח בהגדרות ← חיבור ל-AI.", detail: "api_key: absent (demo mode)" },
      ok("model", "הדגם שנבחר", "ברשימה המותרת (אפס שמירת מידע).", "model: default, allowed"),
      { key: "version", label: "גרסת התוכנה", state: "info", reason: "0.1.0 (browser-preview)", next_step: null, detail: "version: 0.1.0 build browser-preview" },
      { key: "os", label: "מערכת ההפעלה", state: "skipped", reason: "לא הצלחתי לברר את הגרסה.", next_step: null, detail: "os: unknown" },
      { key: "fips", label: "מודול ההצפנה המאושר (FIPS)", state: "info", reason: "לא פעיל בגרסה הזו: ההצפנה (AES-256) רגילה, בלי המודול המאושר.", next_step: null, detail: "fips: inactive" },
      ok("disk", "מקום פנוי בדיסק של הכספת", "40.0 GB פנויים.", "disk: 40960 MiB free"),
    ],
  };
  if (!(check in lines)) fail("internal", "בדיקה לא מוכרת.");
  return { check, lines: lines[check] };
}

/** The sub-headings a guide names (D-214): "כותרת משנה: <heading>. <what to write>". */
export function subheadingsOf(guide: string): string[] {
  return guide
    .split("\n")
    .map((l) => /^כותרת משנה:\s*([^.]+)/.exec(l.trim())?.[1]?.trim() ?? "")
    .filter((h) => h !== "");
}

export class FakeCore {
  private unlocked = false;
  /** `?setup` in the address opens the first-run screens (for the demo page's pictures). */
  private vaultExists = typeof location === "undefined" || !location.search.includes("setup");
  /** `?newer=0.9.2` in the address: the vault was opened by a newer version (D-104). */
  private newerVersion = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("newer");
  // Nine days ago, so the preview shows the weekly reminder (D-024).
  // Two days ago: recent by the core's week (D-107), so the demo opens without a backup reminder.
  private lastBackupAt: number | null = Math.floor(Date.now() / 1000) - 2 * 86_400;
  private lastCheckAt: number | null = null;
  private secretChanged = false;
  private googleOn = false;
  /** The encrypted copy in Drive (D-099): off by default, needs Google connected. */
  private driveOn = false;
  private driveLastAt: number | null = null;
  /** The copy of the clinic's calendar to Google Calendar (D-202): off by default. */
  private calendarOn = false;
  private calendarLastAt: number | null = null;
  private autoBackup = true;
  private reviewedAt: number | null = null;
  private convs: { id: string; caseId: string | null; updated: number; turns: { role: string; text: string; hidden: string[]; demo: boolean; at: number }[] }[] = [];
  private activityLog: ActivityEntry[] = [];
  /** "מה יצא מהמחשב": what each request with a case's text carried (tagged), newest last. */
  private sentLog: { id: string; caseId: string; place: string; at: number; text: string }[] = [];
  private practitioner = ["ד\"ר רותם בדויה"];
  /** Her own general guides (round 29), by section key. */
  private guides = new Map<string, string>();
  /** Drafting wishes (D-140): the last five, and one kept per section. */
  private briefs: string[] = [];
  private sectionBriefs = new Map<string, string>();
  /** Who writes a section, as she set it in settings (round 30). */
  private modes = new Map<string, SectionMode>();
  private lockMinutes = 15;
  private capUsd: number | null = null;
  private verifyOn = true;
  /** The check of the whole report (D-097): off until she turns it on. */
  private reportCheckOn = false;
  private nameModel = { enabled: false, downloaded: false, size_mb: 705, problem: null as string | null };
  private ready: Record<string, number | null> = {};
  /** Her answer for each instrument's tables (D-098); none is "awaiting". */
  private instrumentAnswers: Record<string, "approved" | "not_used"> = {};
  private criticalValues: CriticalValue[] = [];
  private sendStopped = false;
  /** The material deleted last, for "ביטול" (forgotten on lock, as in the core). */
  private removedInput: { caseId: string; input: CaseInput; at: number } | null = null;
  private model = "claude-opus-5-5";
  private get ai() {
    return providerOf(this.model).name;
  }
  private speed = "balanced";
  private reviewAlways = false;
  private screenProtection = true;
  /** What the opening says about the time since the last one (L4), for tests. */
  sinceLast: string | null = null;
  private template: TemplateView | null = null;
  private logo: LogoView | null = null;
  private report: ReportSettings = {
    title: "דוח אבחון פסיכולוגי-התפתחותי",
    font: "David",
    confidentiality: "חסוי – מידע רפואי-פסיכולוגי. לשימוש הגורם המטפל בלבד.",
    signature: ["ד\"ר רותם בדויה", "פסיכולוגית התפתחותית מומחית"],
    supervisor: [],
    parents_opening: "להורים שלום, זהו סיכום האבחון בשפה פשוטה. הדוח המלא נשמר אצלי, ואפשר לקבל אותו בכל עת.",
  };
  private cases: Case[] = [];
  private sampleId: string | null = null;
  private folderList: Folder[] = [];
  private pending = new Map<string, Pending>();
  /** An answer "being written" in the preview (D-203): its whole text and when it started, so
   *  `send_progress` gives more of it each time, as the real stream does. */
  private live = new Map<string, { text: string; started: number; ms: number }>();
  /** Approvals dropped because their material changed, with the line said at the send. */
  private withdrawn = new Set<string>();
  /** D-193: the finish page's notes she left as they are, by case (kept like the vault keeps them). */
  private leftNotes = new Map<string, Set<string>>();
  private style = new FakeStyle();
  /** The clinic (beta, D-170) has its own stand-in; these are its few doors to the cases. */
  private clinic = new FakeClinic({
    cases: () => this.cases.map((c) => {
      const s = this.summary(c);
      // Approved sections as the report counts them (the signature aside), like the core and caseStatus.ts.
      return { id: c.id, code: c.meta.code, childName: s.child_name, approved: s.approved_sections.filter((k) => k !== "signature").length, total: s.total_sections, inTrash: c.deletedAt !== null };
    }),
    createCase: (meta, identities) => this.newCase(meta, identities).id,
    addInput: (caseId, kind, title, content) => this.addInput(this.find(caseId), kind, title, content).id,
    updateInput: (caseId, inputId, title, content) => {
      const c = this.find(caseId);
      const i = c.inputs.find((x) => x.id === inputId);
      if (!i) return false;
      // As `update_input`: what was prepared with the old text does not go.
      this.withdrawFor(c.id);
      if (i.content !== content) {
        const r = this.routingOf(c, i.id);
        c.routing.set(i.id, { added: r.added, removed: r.removed });
      }
      i.title = title;
      i.content = content;
      c.updated = now();
      return true;
    },
    // The names of a patient card are names its case knows (D-177): the clinic reads the
    // people of a case and adds the ones that are missing, through the same door as her form.
    identities: (caseId) => this.find(caseId).people.map((p) => ({ id: p.id, role: p.role, value: p.value, aliases: [...p.aliases] })),
    setIdentities: (caseId, list) => {
      const c = this.find(caseId);
      this.setPeople(c, list);
      c.updated = now();
    },
    myName: () => this.practitioner[0] ?? "",
  });

  /** An approval that is gone: why, in one line (like the core). */
  private expired(id: string): never {
    if (this.withdrawn.has(id)) fail("refused", "החומר השתנה אחרי שהבקשה הוכנה, ולכן היא לא נשלחה. צריך להכין אותה מחדש.");
    return fail("refused", "האישור לא תקף. יש להכין את השליחה מחדש.");
  }

  /** A material of the case changed or was deleted: nothing prepared with it goes. */
  private withdrawFor(caseId: string) {
    for (const [id, p] of this.pending) {
      if (p.caseId === caseId) {
        this.pending.delete(id);
        this.withdrawn.add(id);
      }
    }
  }

  constructor() {
    // `?cases=empty` and `?cases=many` (V2): the edges of the cases screen, for the tests.
    const cases = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("cases");
    if (cases !== "empty") this.seed();
    if (cases === "many") this.seedMany(48);
    this.seedActivity();
  }

  /** Many cases with long, mixed Hebrew and English names (all invented), for V2. */
  private seedMany(n: number) {
    const first = ["אלכסנדרה-מרגריטה", "יהונתן", "Daniel-Alexander", "שירה אביגיל", "נתנאל"];
    const last = ["בן-שושן-רוזנבלום", "Weissberg-Abramovich", "כהן", "אבוטבול-גרינשטיין"];
    for (let i = 0; i < n; i++) {
      const name = `${first[i % first.length]} ${last[i % last.length]}`;
      const c = this.newCase(
        { code: `תיק-${2000 + i} ${i % 3 === 0 ? "Follow-up assessment with a very long English code" : ""}`.trim(), age: { years: 3 + (i % 9), months: i % 12 },
          child_gender: i % 2 ? "female" : "male", current_section: null, retention_until: null,
          consent: { given_on: "2026-09-01", form_version: "v1", given_by: "שני ההורים" } },
        [{ id: null, role: "child", value: name, aliases: [] }],
      );
      c.created = now() - 86_400 * (i + 1);
      c.updated = c.created;
    }
  }

  /** A believable log for the preview; real entries are added as things happen. */
  private seedActivity() {
    const t = now();
    const noam = "נועם · תיק-1024";
    const rows: [number, string, string, string, boolean, string | null][] = [
      [t - 12 * 86_400, "case_created", "case", "תיק נפתח", false, noam],
      [t - 12 * 86_400 + 60, "identities_changed", "case", "רשימת האנשים בתיק עודכנה", false, noam],
      [t - 9 * 86_400, "backup_written", "security", "גיבוי מוצפן נשמר", false, null],
      [t - 3 * 86_400, "unlock_failed", "access", "ניסיון כניסה שנכשל לפני הכניסה הזו", true, null],
      [t - 3 * 86_400 + 5, "unlock", "access", "כניסה", false, null],
      [t - 3 * 86_400 + 600, "send", "send", "החומרים נשלחו ל-Claude למיון לסעיפים (הדגמה: לא יצא מהמחשב)", false, noam],
      [t - 3 * 86_400 + 900, "send", "send", "הסעיף \"רקע התפתחותי\" נשלח ל-Claude (הדגמה: לא יצא מהמחשב)", false, noam],
      [t - 2 * 86_400, "lock", "access", "נעילה (המחשב נכנס לשינה)", false, null],
      [t - 86_400, "export", "case", "דוח הופק, נפתח בלי סיסמה", false, noam],
      [t - 86_400 + 60, "lock", "access", "נעילה", false, null],
    ];
    this.activityLog = rows.map(([ts, event, kind, text, warn, c], i) => ({ seq: i + 1, ts, event, kind, text, warn, case: c }));
  }

  private logActivity(event: string, kind: string, text: string, warn = false) {
    const seq = (this.activityLog.at(-1)?.seq ?? 0) + 1;
    this.activityLog.push({ seq, ts: now(), event, kind, text, warn, case: null });
  }

  // ------------------------------------------------------------------ fabricated cases
  private seed() {
    const a = this.newCase(
      { code: "תיק-1024", age: { years: 5, months: 4 }, child_gender: "male", current_section: null, retention_until: null,
        consent: { given_on: "2026-09-01", form_version: "v1", given_by: "שני ההורים" } },
      [
        { id: null, role: "child", value: "נועם", aliases: ["נועמי"] },
        { id: null, role: "mother", value: "דנה", aliases: [] },
        { id: null, role: "father", value: "יוסי", aliases: [] },
        { id: null, role: "teacher", value: "מיכל", aliases: [] },
      ],
    );
    a.created = now() - 86_400 * 12;
    this.addInput(a, "intake", "אינטייק עם ההורים",
      "דנה ויוסי פנו בעקבות המלצת הגננת מיכל, בשל קושי של נועם במעברים ובמשחק עם ילדים. ההריון והלידה היו תקינים. " +
      "נועם הלך בגיל שנה ושלושה חודשים ואמר מילים ראשונות בגיל שנה וחצי. לדברי ההורים הוא ילד סקרן ואוהב פאזלים, " +
      "אך מתקשה להירדם ומתעורר פעמיים בלילה. בבית הוא נוטה להתפרצויות כשמשנים לו תוכנית.");
    this.addInput(a, "kindergarten", "שיחה עם הגננת",
      "מיכל סיפרה שנועם מגיע בבוקר בשמחה ונפרד מדנה בקלות. במפגש הבוקר מתקשה לשבת לאורך זמן ומשתתף יותר בקבוצה קטנה. " +
      "בחצר משחק בעיקר לבד או ליד ילדים, ופחות איתם. כשיש שינוי בסדר היום הוא מבקש הסבר חוזר ונרגע כשמכינים אותו מראש.");
    this.addInput(a, "session_note", "מפגש שני",
      "במפגש השני נועם הגיע בשמחה ונפרד מדנה בקלות. בפינת הבנייה סיפר שהוא משחק בגן בעיקר עם יובל. " +
      "התקשה לספר רצף אירועים ונעזר בתמונות. כשביקשתי לעבור למשחק אחר, התנגד ונרגע אחרי כשתי דקות.");
    const sheet: ScoreSheet = {
      instrument: "wppsi_iv", module: "", cutoff: null, notes: "שיתף פעולה לאורך ההעברה, נעזר בעידוד בפריטים הקשים.",
      entries: [
        { measure: "fsiq", value: 102, note: "" }, { measure: "vci", value: 112, note: "" }, { measure: "vsi", value: 104, note: "" },
        { measure: "fri", value: 106, note: "" }, { measure: "wmi", value: 95, note: "" }, { measure: "psi", value: 86, note: "עבד לאט ובדייקנות" },
        { measure: "similarities", value: 13, note: "" }, { measure: "block_design", value: 11, note: "" }, { measure: "matrix", value: 12, note: "" },
      ],
    };
    const scores = this.addInput(a, "test_scores", "ציוני WPPSI-IV", formatSheet(sheet));
    a.sheets.set(scores.id, sheet);
    for (const [section, text] of [
      ["referral", "[ילד] הופנה לאבחון פסיכולוגי-התפתחותי על ידי הוריו, בעקבות המלצת [גננת], בשל קושי במעברים ובמשחק משותף עם ילדים."],
      ["background", "ההריון והלידה היו תקינים. אבני הדרך המוטוריות והשפתיות הושגו בטווח התקין: [ילד] הלך בגיל שנה ושלושה חודשים ואמר מילים ראשונות בגיל שנה וחצי."],
    ] as const) {
      a.drafts.push({ id: newId("d"), section, text, status: "approved", byAi: true, sources: ["S1 · אינטייק הורים · אינטייק עם ההורים"] });
    }
    // D-161: a few notes on approved paragraphs, as the core words them, so the finish page
    // has something to show. Each goes away once the words it is about are changed.
    const background = a.drafts[a.drafts.length - 1];
    if (background) {
      background.notes = [
        { kind: "verify_unsupported", text: "בחומרים לא כתוב שאבני הדרך הושגו \"בטווח התקין\", רק מתי הלך ומתי אמר מילים ראשונות.", about: "בטווח התקין" },
        { kind: "past_report_overlap", text: "חוזר מילה במילה על קטע מדוח ישן («ההריון והלידה היו תקינים»). כדאי לנסח מחדש.", about: "ההריון והלידה היו תקינים" },
      ];
    }
    a.drafts.push({
      id: newId("d"), section: "cognitive", status: "approved", byAi: true, sources: ["S4 · ציוני מבחנים · ציוני WPPSI-IV"],
      text: "במבחן WPPSI-IV התקבל ציון כולל של של 102, בטווח הממוצע. מדד ההבנה המילולית היה 115, ומדד מהירות העיבוד היה 86: [ילד] תמיד עבד לאט ובדייקנות.",
      notes: [
        { kind: "score_mismatch", text: "המספר 115 לא תואם את טבלת הציונים: הבנה מילולית 112 – לבדוק", about: "115" },
        { kind: "polish", text: "מילה כפולה: \"של של\"", about: "של של" },
        { kind: "polish", text: "ניסוח מוחלט: \"תמיד\" – כדאי לשקול אם זה מדויק", about: "תמיד" },
      ],
    });

    const b = this.newCase(
      { code: "תיק-1025", age: { years: 4, months: 2 }, child_gender: "female", current_section: null, retention_until: null,
        consent: { given_on: "2026-09-20", form_version: "v1", given_by: "האם" } },
      [
        { id: null, role: "child", value: "מאיה", aliases: [] },
        { id: null, role: "mother", value: "ענבל", aliases: [] },
      ],
    );
    b.created = now() - 86_400 * 3;
    this.addInput(b, "intake", "שיחת טלפון ראשונה",
      "ענבל פנתה בשל עיכוב בדיבור של מאיה. מאיה מבינה הוראות פשוטות ומשתמשת במשפטים של שתיים-שלוש מילים.");
    b.updated = now() - 86_400 * 2;

    // Folders, like in a file explorer (D-023).
    const priv = this.addFolder(null, "אבחונים פרטיים");
    this.addFolder(priv.id, "2026");
    this.addFolder(null, "הפניות מהמכון");
    b.folderId = priv.id;
  }

  private addFolder(parent: string | null, name: string): Folder {
    const f: Folder = { id: newId("folder"), parent_id: parent, name, created_at: now() };
    this.folderList.push(f);
    return f;
  }

  /** As the core: two folders side by side never share a name. */
  private noSiblingNamed(parent: string | null, name: string, except: string | null) {
    const key = name.trim().toLowerCase();
    if (this.folderList.some((f) => f.parent_id === parent && f.id !== except && f.name.trim().toLowerCase() === key)) {
      fail("refused", `כבר יש כאן תיקייה בשם "${name}".`);
    }
  }

  private folderOf(id: unknown): Folder {
    return this.folderList.find((f) => f.id === id) ?? fail("not_found", "התיקייה לא נמצאה");
  }

  private nameMatches(caseId: string | null, names: string[]): NameMatch[] {
    const words = (v: string) => v.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter((w) => w.length >= 3);
    const out: NameMatch[] = [];
    for (const c of this.cases) {
      if (c.id === caseId) continue;
      for (const p of c.people) {
        const known = [p.value, ...p.aliases].flatMap(words);
        for (const typed of names) {
          if (words(typed).some((w) => known.includes(w)) && !out.some((m) => m.case_id === c.id && m.typed === typed && m.value === p.value)) {
            out.push({ typed, case_id: c.id, case_code: c.meta.code, child_name: c.people.find((x) => x.role === "child")?.value ?? null, role: p.role, value: p.value, trashed: c.deletedAt !== null });
          }
        }
      }
    }
    return out;
  }

  private newCase(meta: CaseMeta, people: IdentityInput[]): Case {
    const c: Case = { id: newId("case"), meta, people: [], inputs: [], drafts: [], chat: {}, sheets: new Map(), allowed: new Set(), routing: new Map(), folderId: null, deletedAt: null, created: now(), updated: now() };
    this.cases.push(c);
    this.setPeople(c, people);
    return c;
  }

  private setPeople(c: Case, list: IdentityInput[]) {
    const kept: Case["people"] = [];
    for (const i of list.filter((x) => x.value.trim())) {
      const old = i.id ? c.people.find((p) => p.id === i.id) : undefined;
      const used = kept.map((p) => p.tag);
      let tag = old?.role === i.role ? old.tag : "";
      if (!tag) {
        const base = TAG_BASE[i.role];
        tag = SINGLETON.includes(i.role) && !used.includes(`[${base}]`) ? `[${base}]` : "";
        for (let n = SINGLETON.includes(i.role) ? 2 : 1; !tag; n++) if (!used.includes(`[${base}_${n}]`)) tag = `[${base}_${n}]`;
      }
      const same = old?.role === i.role;
      kept.push({ id: same ? old.id : newId("p"), caseId: c.id, role: i.role, tag, value: i.value.trim(), aliases: i.aliases,
        source: same ? old.source : "manual", reason: same ? old.reason : "" });
    }
    c.people = kept;
  }

  private addInput(c: Case, kind: InputKind, title: string, content: string): CaseInput {
    const input: CaseInput = { id: newId("in"), case_id: c.id, kind, title, content, created_at: now() - 60 * (10 - c.inputs.length) };
    c.inputs.push(input);
    c.updated = now();
    return input;
  }

  /** Every instrument with her answer and the open cases that hold a table of it. */
  private instrumentApprovals() {
    return instruments.map((instrument) => ({
      instrument,
      status: this.instrumentAnswers[instrument.key] ?? ("awaiting" as const),
      open_cases: this.cases.filter((c) => c.deletedAt === null && [...c.sheets.values()].some((sh) => sh.instrument === instrument.key)).length,
    }));
  }

  private find(id: unknown): Case {
    return this.cases.find((c) => c.id === id) ?? fail("not_found", "התיק לא נמצא");
  }

  private allPeople(): Person[] {
    return this.cases.flatMap((c) => c.people);
  }

  /** Filter for the case; new names it finds are kept with the case (as the core does), and
   *  the text is filtered again so they carry their kept tags. */
  /** A material's title goes through the filter like its text, as in the core (send.rs): with
   *  something to hide it is its own part of the review; otherwise it is the part's label. */
  private titledLabel(c: Case, parts: ReviewPart[], label: string, title: string): string {
    if (!title.trim()) return label;
    const t = this.filterFor(c, title);
    if (!t.original_segments.some((x) => x.mark)) return `${label} · ${title}`;
    parts.push({ label: `${label} · כותרת`, original: t.original_segments, outgoing: t.tagged_segments });
    return label;
  }

  private filterFor(c: Case, text: string) {
    const run = () => filter(text, { caseId: c.id, people: this.allPeople(), practitioner: this.practitioner, allowed: c.allowed });
    const first = run();
    const found = first.auto_hidden.filter((a) => (a.kind === "name" || a.kind === "other_case") && !c.people.some((p) => p.tag === a.tag));
    if (!found.length) return first;
    this.keepFound(c, found.map((a) => ({ value: a.token, role: a.role, source: "auto", reason: a.reason })));
    return run();
  }

  /** The card also lists names kept with the case earlier, wherever their tags go out (as the core does). */
  private withKept(c: Case | null, p: Prepared): Prepared {
    if (!c) return p;
    const out = p.parts.flatMap((x) => x.outgoing.map((s) => s.text)).join("");
    const auto_hidden = [...p.auto_hidden];
    for (const person of c.people) {
      if (person.source === "manual" || !out.includes(person.tag) || auto_hidden.some((a) => a.tag === person.tag)) continue;
      auto_hidden.push({ token: person.value, tag: person.tag, role: person.role, reason: person.reason, uncertain: false, kind: "name" });
    }
    return { ...p, auto_hidden };
  }

  private keepFound(c: Case, found: { value: string; role: Role; source: IdentitySource; reason: string }[]) {
    for (const f of found) {
      if (c.people.some((p) => p.value === f.value || p.aliases.includes(f.value))) continue;
      const used = c.people.map((p) => p.tag);
      const base = TAG_BASE[f.role];
      let tag = "";
      for (let n = 1; !tag; n++) if (!used.includes(`[${base}_${n}]`)) tag = `[${base}_${n}]`;
      c.people.push({ id: newId("p"), caseId: c.id, role: f.role, tag, value: f.value, aliases: [], source: f.source, reason: f.reason });
    }
  }

  status(): AppStatus {
    return {
      vault_exists: this.vaultExists, unlocked: this.unlocked, disk_encryption: "on", cloud_synced_folder: null, fips_active: true,
      demo_mode: true, model: this.model, provider: providerOf(this.model).id, ai_name: this.ai, keys: [], speed: this.speed, integrity_warning: null, lock_minutes: this.lockMinutes, idle_lock_in: this.unlocked ? this.lockMinutes * 60 : null,
      practitioner: this.practitioner, review_always: this.reviewAlways, screen_protection: !this.unlocked || this.screenProtection, since_last: this.unlocked ? this.sinceLast : null,
      ...(this.newerVersion !== null && !this.unlocked ? { newer_version: this.newerVersion } : {}),
    };
  }

  private summary(c: Case): CaseSummary {
    // As the core does: a section with a draft still waiting is not counted as approved yet.
    const waiting = new Set(c.drafts.filter((d) => d.status === "proposed").map((d) => d.section));
    const approved = Array.from(new Set(c.drafts.filter((d) => d.status === "approved" && !waiting.has(d.section)).map((d) => d.section)));
    // As the core does: the first section in report order, the signature aside, with nothing approved.
    const next = SECTIONS.find((s) => s.key !== "signature" && !approved.includes(s.key));
    return {
      id: c.id, meta: c.meta, child_name: c.people.find((p) => p.role === "child")?.value ?? null, created_at: c.created, updated_at: c.updated, approved_sections: approved, total_sections: SECTIONS.filter((s) => s.key !== "signature").length,
      ...(next ? { next_section: { key: next.key, title: next.title } } : {}),
      folder_id: c.folderId, deleted_at: c.deletedAt, failed_at: null,
    };
  }

  private tableFor(kind: InputKind): string[] {
    return SORTABLE.filter((s) => s.inputs.includes(kind) && R.mayFeed(kind, s.key)).map((s) => s.key);
  }

  private routingOf(c: Case, id: string): R.Routing {
    return c.routing.get(id) ?? { added: [], removed: [] };
  }

  /** What goes from one material to one section (D-022). */
  private feedOf(c: Case, i: CaseInput, section: string): R.Feed | null {
    return R.feedFor(this.routingOf(c, i.id), i.kind, section, this.tableFor(i.kind), R.passages(i.content).length);
  }

  /** Where each material goes (D-022), like the core computes it. */
  private routing(c: Case): MaterialRouting[] {
    return c.inputs.map((i) => {
      const r = this.routingOf(c, i.id);
      const table = this.tableFor(i.kind);
      const count = R.passages(i.content).length;
      const feeds = SORTABLE.map((s) => s.key).filter((k) => R.feedFor(r, i.kind, k, table, count) !== null);
      const sorted = R.isSorted(r, count);
      const used = sorted ? new Set(r.suggestion?.sections.filter((x) => feeds.includes(x.section)).flatMap((x) => x.passages)).size : count;
      const read = R.readingOf(r, count);
      const date = R.documentDate(i.content);
      return {
        input_id: i.id, feeds, suggested: sorted ? R.base(r, table, count).filter((k) => R.mayFeed(i.kind, k)) : [], table, sorted, needs_sorting: R.needsSorting(r, count),
        by_ai: false, added: r.added, removed: r.removed, passages: count, used_passages: used,
        summary: read ? restore(read.text, c.people, this.practitioner) : "",
        record: read?.record ? { ...read.record, date: date ? `${date[1]}/${date[0]}` : "" } : null,
        summary_notes: [],
        left_out: null,
      };
    }).map((route) => {
      // A score table of an instrument she does not give feeds nothing (D-098).
      const sheet = c.sheets.get(route.input_id);
      if (!sheet || this.instrumentAnswers[sheet.instrument] !== "not_used") return route;
      const name = instruments.find((x) => x.key === sheet.instrument)?.name ?? sheet.instrument;
      return { ...route, feeds: [], needs_sorting: false, left_out: `סימנת בהגדרות שאת לא מעבירה את ${name}. הציונים נשארים בתיק כמו שנשמרו, אבל לא נשלחים ולא נכנסים לדוח.` };
    });
  }

  private detail(c: Case): CaseDetail {
    const identities: Identity[] = c.people.map((p) => ({ id: p.id, case_id: c.id, role: p.role, tag: p.tag, value: p.value, aliases: p.aliases, source: p.source, reason: p.reason }));
    const routing = this.routing(c);
    return {
      id: c.id, meta: c.meta, identities, inputs: c.inputs, routing, sample: c.id === this.sampleId,
      // Round 31: what no material feeds yet, and the previous assessments in the report's order.
      missing: SORTABLE.filter((s) => !routing.some((r) => r.feeds.includes(s.key))).map((s) => s.title),
      prior_order: priorOrder(c.inputs, routing),
      retention_default: `${new Date(c.created * 1000).getFullYear() + Math.max(7, 25 - (c.meta.age?.years ?? 25))}-${new Date(c.created * 1000).toISOString().slice(5, 10)}`,
      sections: sectionsOf(c.meta).map((s) => {
        const drafts = c.drafts.filter((d) => d.section === s.key && d.status !== "rejected" && d.status !== "superseded");
        return {
          key: s.key, title: s.title, part: s.part,
          source_count: routing.filter((r) => r.feeds.includes(s.key)).length,
          sortable: SORTABLE.some((x) => x.key === s.key),
          paragraphs: drafts.map((d) => {
            const text = restore(d.text, c.people, this.practitioner);
            const notes = notesOf(d, text);
            return { id: d.id, text, status: d.status, by_ai: d.byAi, sources: d.sources, warnings: [], polish: notes.filter((n) => n.kind === "polish").map((n) => n.text), notes, replaces: d.replaces ?? null, has_versions: versionsOf(c.drafts, d).length > 0, style_note: null, style: fakeStyleHint(d) };
          }),
          approved: drafts.some((d) => d.status === "approved"),
          // The fake's cases are in the old template, where every section is drafted unless she
          // changed it in settings (round 30).
          mode: this.modes.get(s.key) ?? "ai",
          guide: this.guides.get(s.key) ?? (c.meta.template === EMOTIONAL_TEMPLATE ? EMOTIONAL_GUIDES.get(s.key) : undefined) ?? INSTITUTE_GUIDES.get(s.key) ?? "",
          guide_is_default: !this.guides.has(s.key),
          guide_learned_from: 0,
          case_guide: c.meta.guides?.[s.key] ?? "",
          // D-214: the sub-headings the guide names, as the core reads them.
          subheadings: subheadingsOf(`${this.guides.get(s.key) ?? INSTITUTE_GUIDES.get(s.key) ?? ""}\n${c.meta.guides?.[s.key] ?? ""}`),
          // D-161: the preview drafts from the materials word for word and asks nothing, so
          // there is nothing to say beside a section (the core keeps these for the session).
          notes: { questions: [], missing: [], contradictions: [], unanswered: [] },
        };
      }),
    };
  }

  private prepareSection(c: Case, key: string, instruction: string, replaces: string | null = null, points = false): Prepared {
    if (!c.meta.consent) fail("consent_missing", `לפני שליחה ל-${this.ai} צריך לרשום בתיק את הסכמת ההורים.`);
    const section = SECTIONS.find((s) => s.key === key) ?? fail("not_found", "הסעיף לא נמצא");
    if (this.modes.get(key) === "self" && !points) fail("refused", "את כותבת את הסעיף הזה בעצמך, ולכן שום חומר לא נשלח בשבילו. אפשר לכתוב פסקה, או לנסח מהנקודות שלך.");
    const parts: ReviewPart[] = [];
    const autoHidden: AutoHidden[] = [];
    const hidden = new Set<string>();
    const checks = { declared_names: 0, patterns: 0, name_suspects: 0, indirect_suspects: 0 };
    const refs: { sid: string; label: string; tagged: string }[] = [];
    const take = (label: string, text: string) => {
      const f = this.filterFor(c, text);
      parts.push({ label, original: f.original_segments, outgoing: f.tagged_segments });
      for (const a of f.auto_hidden) if (!autoHidden.some((x) => x.token === a.token)) autoHidden.push(a);
      f.hidden.forEach((h) => hidden.add(h));
      checks.declared_names += f.checks.declared_names;
      checks.patterns += f.checks.patterns;
      checks.name_suspects += f.checks.name_suspects;
      return f.tagged;
    };
    const sources: { label: string; title?: string; text: string }[] = points ? [] : DERIVED.includes(key)
      ? c.drafts.filter((d) => d.status === "approved" && !DERIVED.includes(d.section) && d.section !== R.PRIOR_SECTION).map((d) => ({ label: `סעיף מאושר · ${SECTIONS.find((s) => s.key === d.section)?.title ?? ""}`, text: restore(d.text, c.people, this.practitioner) }))
      : c.inputs.flatMap((i) => {
          const f = this.feedOf(c, i, section.key);
          if (f === null) return [];
          if (f === "whole") return [{ label: kindLabel[i.kind], title: i.title, text: i.content }];
          return [{ label: `${kindLabel[i.kind]} · קטעים שנבחרו לסעיף`, title: i.title, text: R.excerpt(R.passages(i.content), f) }];
        });
    if (!points && DERIVED.includes(key) && sources.length === 0) {
      fail("refused", "הסעיף הזה נכתב מתוך הסעיפים שכבר אישרת, ועוד לא אישרת אף סעיף. מאשרים קודם את הטיוטות בסעיפים האחרים, ואז חוזרים לכאן.");
    }
    sources.forEach((s, n) => {
      const sid = `S${n + 1}`;
      const label = s.title !== undefined ? this.titledLabel(c, parts, `${sid} · ${s.label}`, s.title) : `${sid} · ${s.label}`;
      refs.push({ sid, label, tagged: take(label, s.text) });
    });
    const guide = [this.guides.get(key) ?? INSTITUTE_GUIDES.get(key) ?? "", c.meta.guides?.[key] ?? ""].map((t) => t.trim()).filter(Boolean).join("\n");
    if (instruction.trim() && guide) take("איך לכתוב את הסעיף", guide);
    const tagged = instruction.trim() ? take(points ? "הנקודות שלך" : "הבקשה שלך", instruction) : "";
    const approval = newId("approval");
    this.pending.set(approval, { type: "section", caseId: c.id, section: key, refs, instruction, replaces, ...(points ? { points: tagged } : {}) });
    return this.withKept(c, { approval_id: approval, parts, suspects: [], auto_hidden: autoHidden, hidden: Array.from(hidden), checks, blocked: [], demo_mode: true });
  }

  /** The check of the proposed paragraphs against the sources: its own review. */
  private prepareVerify(c: Case, key: string): Prepared {
    if (!this.verifyOn) fail("refused", "הבדיקה מול המקורות כבויה. אפשר להפעיל אותה בהגדרות.");
    if (DERIVED.includes(key)) fail("refused", "הבדיקה מול המקורות מיועדת לסעיפים שנכתבים מחומרי התיק.");
    const drafts = c.drafts.filter((d) => d.section === key && d.status === "proposed");
    if (!drafts.length) fail("refused", "אין טיוטות מוצעות לבדיקה בסעיף הזה.");
    const base = this.prepareSection(c, key, "");
    this.pending.delete(base.approval_id ?? "");
    const parts = [...base.parts];
    for (const d of drafts) {
      const f = this.filterFor(c, d.text);
      parts.push({ label: "פסקה לבדיקה", original: f.original_segments, outgoing: f.tagged_segments });
    }
    const approval = newId("approval");
    this.pending.set(approval, { type: "verify", caseId: c.id, section: key, draftIds: drafts.map((d) => d.id) });
    return { ...base, approval_id: approval, parts };
  }

  /** The check of the whole report (D-097): the approved sections only, once nothing waits. */
  private prepareReportCheck(c: Case): Prepared {
    if (!this.reportCheckOn) fail("refused", "בדיקת הדוח כולו כבויה. אפשר להפעיל אותה בהגדרות.");
    if (!c.meta.consent) fail("consent_missing", `לפני שליחה ל-${this.ai} צריך לרשום בתיק את הסכמת ההורים.`);
    const content = SECTIONS.filter((s) => s.key !== "signature");
    const waiting = content.filter((s) => c.drafts.some((d) => d.section === s.key && d.status === "proposed" && !d.replaces));
    if (waiting.length) fail("refused", `הדוח נבדק כולו אחרי שכל הטיוטות אושרו. עוד מחכות לאישור: ${waiting.map((s) => s.title).join(", ")}.`);
    const parts: ReviewPart[] = [];
    const sections: string[] = [];
    const texts: string[] = [];
    for (const s of content) {
      const text = c.drafts.filter((d) => d.section === s.key && d.status === "approved").map((d) => d.text).join("\n");
      if (!text) continue;
      const f = this.filterFor(c, text);
      parts.push({ label: `סעיף מאושר · ${s.title}`, original: f.original_segments, outgoing: f.tagged_segments });
      sections.push(s.key);
      texts.push(f.tagged);
    }
    if (sections.length < 2) fail("refused", "בדיקת הדוח כולו משווה בין סעיפים, וצריך לפחות שני סעיפים מאושרים.");
    const approval = newId("approval");
    this.pending.set(approval, { type: "report_check", caseId: c.id, sections, texts });
    return this.withKept(c, { approval_id: approval, parts, suspects: [], auto_hidden: [], hidden: [], checks: { declared_names: 0, patterns: 0, name_suspects: 0, indirect_suspects: 0 }, blocked: [], demo_mode: true });
  }

  /** Sorting into sections (D-022): every material not sorted yet, one review. */
  private unsorted(c: Case): CaseInput[] {
    if (!c.meta.consent) fail("consent_missing", `לפני שליחה ל-${this.ai} צריך לרשום בתיק את הסכמת ההורים.`);
    return c.inputs.filter((i) => R.needsSorting(this.routingOf(c, i.id), R.passages(i.content).length));
  }

  /** D-134: one request per material, keyed by it. */
  private prepareSortParts(c: Case): [string, Prepared][] {
    const todo = this.unsorted(c);
    if (!todo.length) fail("refused", "כל החומרים כבר ממוינים לסעיפים.");
    return todo.map((i) => [i.id, this.prepareSort(c, i.id)]);
  }

  /** `only`: that one material. */
  private prepareSort(c: Case, only?: string): Prepared {
    const todo = this.unsorted(c).filter((i) => !only || i.id === only);
    if (!todo.length) fail("refused", "כל החומרים כבר ממוינים לסעיפים.");
    const parts: ReviewPart[] = [];
    const autoHidden: AutoHidden[] = [];
    const hidden = new Set<string>();
    const checks = { declared_names: 0, patterns: 0, name_suspects: 0, indirect_suspects: 0 };
    todo.forEach((i, n) => {
      const label = this.titledLabel(c, parts, `S${n + 1} · ${kindLabel[i.kind]}`, i.title);
      const f = this.filterFor(c, i.content);
      parts.push({ label, original: f.original_segments, outgoing: f.tagged_segments });
      for (const a of f.auto_hidden) if (!autoHidden.some((x) => x.token === a.token)) autoHidden.push(a);
      f.hidden.forEach((h) => hidden.add(h));
      checks.declared_names += f.checks.declared_names;
      checks.patterns += f.checks.patterns;
      checks.name_suspects += f.checks.name_suspects;
    });
    const approval = newId("approval");
    this.pending.set(approval, { type: "sort", caseId: c.id, materials: todo.map((i) => ({ id: i.id, count: R.passages(i.content).length, content: i.content })) });
    return this.withKept(c, { approval_id: approval, parts, suspects: [], auto_hidden: autoHidden, hidden: Array.from(hidden), checks, blocked: [], demo_mode: true });
  }

  private keepSent(caseId: string, place: string, text: string) {
    this.sentLog.push({ id: newId("sent"), caseId, place, at: now(), text });
  }

  private sentItem(s: { id: string; caseId: string; place: string; at: number; text: string }): SentItem {
    const c = this.find(s.caseId);
    const hidden = c.people.filter((x) => s.text.includes(x.tag)).map((x) => ({ tag: x.tag, word: x.value }));
    return { id: s.id, case_id: s.caseId, case_code: c.meta.code, place: s.place, at: s.at, ai: "", demo: true, sha256: "0".repeat(64), bytes: new TextEncoder().encode(s.text).length, hidden, hidden_match: false };
  }

  private sentHistory(caseId: string | null, place: string | null, query: string, before: SentCursor | null): SentPage {
    const q = query.trim();
    const all = [...this.sentLog].reverse().flatMap((s) => {
      if ((caseId && s.caseId !== caseId) || (place && s.place !== place)) return [];
      const item = this.sentItem(s);
      if (!q || s.text.includes(q)) return [item];
      return item.hidden.some((h) => h.word.includes(q)) ? [{ ...item, hidden_match: true }] : [];
    });
    // Pages of 50, like the core (D-123); the demo has no search budget to keep.
    const from = before ? all.findIndex((i) => i.id === before.id) + 1 : 0;
    const items = all.slice(from, from + 50);
    const last = items[items.length - 1];
    return { items, next: last && from + 50 < all.length ? { at: last.at, id: last.id } : null };
  }

  private sentText(caseId: string, id: string): SentText {
    const s = this.sentLog.find((x) => x.id === id && x.caseId === caseId) ?? fail("not_found", "הבקשה הזו לא נמצאה");
    const rules = "מצב הדגמה: כאן ההוראות הקבועות שנשלחות עם כל בקשה.";
    return {
      item: this.sentItem(s),
      parts: [{ label: "הוראות קבועות", text: rules }, { label: "בקשה", text: s.text }],
      exact: JSON.stringify({ system: [{ type: "text", text: rules }], messages: [{ role: "user", content: s.text }] }),
      hash_ok: true,
    };
  }

  private sendSort(p: Extract<Pending, { type: "sort" }>): SortResult {
    const c0 = this.find(p.caseId);
    this.keepSent(p.caseId, "sorting", p.materials.map((m) => this.filterFor(c0, m.content).tagged).join("\n\n"));
    const c = this.find(p.caseId);
    const keys = SORTABLE.map((s) => s.key);
    const result: SortResult = { sorted: 0, unchanged: 0, links: 0, ignored: 0, too_long: 0, demo: true, left_out: false };
    for (const m of p.materials) {
      const i = c.inputs.find((x) => x.id === m.id);
      if (!i || i.content !== m.content) {
        result.unchanged += 1;
        continue;
      }
      const parts = R.passages(i.content);
      // Round 31: the same reading sums each material up, with a record for a report.
      const report = i.kind === "prior_report" || i.kind === "professional";
      const advice = parts.find((x) => x.includes("מומלץ") || x.includes("המלצ"));
      const reading: R.Reading = {
        passageCount: m.count,
        text: sentences(parts.join(" "), 2),
        ...(report ? { record: { kind: kindLabel[i.kind], by: "", setting: "unknown" as const, referral: "", findings: sentences(parts[1] ?? parts[0] ?? "", 1), strengths: "", summary: "", recommendations: advice ? sentences(advice, 1) : "" } } : {}),
      };
      // D-209: the record is already the section's draft about this document, for her to edit.
      const label = `${kindLabel[i.kind]} · ${i.title}`;
      if (reading.record && !c.drafts.some((d) => d.section === "prior_assessments" && d.status !== "superseded" && d.status !== "rejected" && d.sources.some((x) => x.endsWith(label)))) {
        const rec = reading.record;
        const lines: [string, string][] = [["סוג האבחון", rec.kind], ["מי אבחן", rec.by], ["סיבת ההפניה", rec.referral], ["ממצאי הבדיקה", rec.findings], ["חוזקות וחולשות", rec.strengths], ["סיכום", rec.summary], ["המלצות", rec.recommendations]];
        c.drafts.push({ id: newId("d"), section: "prior_assessments", text: lines.filter(([, t]) => t.trim()).map(([l, t]) => `${l}: ${t.trim()}`).join("\n"), status: "proposed", byAi: true, sources: [label] });
      }
      const r = { ...this.routingOf(c, m.id), reading };
      const placed = R.sortLocally(parts, keys);
      if (!placed.length) {
        c.routing.set(m.id, { ...r, unplaced: m.count });
        result.unchanged += 1;
        continue;
      }
      c.routing.set(m.id, { ...r, suggestion: { byAi: false, passageCount: m.count, sections: placed } });
      result.sorted += 1;
      result.links += placed.length;
    }
    return result;
  }

  /** Wait as if the answer were written word by word, shown meanwhile by `send_progress`: over
   *  `browserMs` in the browser preview, so it can be watched; over the usual `ms` in tests. */
  private async writeSlowly(approval: string, text: string, ms: number, browserMs: number): Promise<void> {
    const wait = import.meta.env.MODE === "test" ? ms : browserMs;
    this.live.set(approval, { text, started: Date.now(), ms: wait });
    await new Promise((r) => setTimeout(r, wait));
    this.live.delete(approval);
  }

  /** The paragraphs a section's demo answer holds (nothing stored yet). */
  private sectionParagraphs(p: Extract<Pending, { type: "section" }>) {
    return p.points !== undefined
      ? [{ text: p.points.split("\n").map((l) => l.trim()).filter(Boolean).join(" "), source_refs: [] as string[], warnings: [] as string[], guide: 0 }].filter((x) => x.text)
      : p.refs.slice(0, 3).map((r) => ({ text: sentences(r.tagged, 2), source_refs: [r.sid], warnings: [] as string[], guide: 0 })).filter((x) => x.text);
  }

  /** What the demo answer "writes" while it is on its way, with the names back (D-203). */
  private sectionWriting(p: Extract<Pending, { type: "section" }>): string {
    const c = this.find(p.caseId);
    return this.sectionParagraphs(p).map((x) => restore(x.text, c.people, this.practitioner)).join("\n\n");
  }

  private sendSection(p: Extract<Pending, { type: "section" }>): SectionResult {
    const c = this.find(p.caseId);
    const paragraphs = this.sectionParagraphs(p);
    const approvedTarget = p.replaces ? c.drafts.find((d) => d.id === p.replaces && d.status === "approved") : undefined;
    const target = p.replaces ? c.drafts.find((d) => d.id === p.replaces && d.status === "proposed") : undefined;
    if (approvedTarget && paragraphs.length) {
      for (const d of c.drafts) if (d.replaces === approvedTarget.id && d.status === "proposed") d.status = "superseded";
      c.drafts.push({ id: newId("d"), section: p.section, text: `${paragraphs[0]?.text ?? approvedTarget.text} (ניסוח חדש)`, status: "proposed", byAi: true, sources: approvedTarget.sources, replaces: approvedTarget.id });
      paragraphs.splice(1);
    } else if (target && paragraphs.length) {
      // A rewrite of one paragraph stays where it is.
      const next = `${paragraphs[0]?.text ?? target.text} (ניסוח אחר)`;
      keepVersion(target, next);
      target.text = next;
      paragraphs.splice(1);
    } else {
      for (const d of c.drafts) if (d.section === p.section && d.status === "proposed" && d.byAi) d.status = "superseded";
      for (const x of paragraphs) {
        c.drafts.push({ id: newId("d"), section: p.section, text: x.text, status: "proposed", byAi: true, sources: p.refs.filter((r) => x.source_refs.includes(r.sid)).map((r) => r.label) });
      }
    }
    const reply = paragraphs.length
      ? `מצב הדגמה: ניסחתי ${paragraphs.length} פסקאות לדוגמה מתוך החומרים. בתוכנה, עם חיבור ל-${this.ai}, הניסוח נעשה בסגנון שלך ומצליב בין החומרים.`
      : "מצב הדגמה: אין עדיין חומרים לסעיף הזה. אפשר להוסיף אינטייק, מפגש או מסמך.";
    const chat = (c.chat[p.section] ??= []);
    if (p.instruction.trim()) chat.push({ role: "user", text: p.instruction, hidden: [], demo: true });
    chat.push({ role: "assistant", text: reply, hidden: [], demo: true });
    c.updated = now();
    return {
      reply, paragraphs: paragraphs.map((x) => ({ ...x, text: restore(x.text, c.people, this.practitioner) })),
      questions: ["האם יש מידע נוסף מהגן על ההשתתפות במפגשי הבוקר?"], missing: [], contradictions: [], demo: true,
    };
  }

  private async importDocument(bytes: Uint8Array, headers: Record<string, string>): Promise<ImportPreview> {
    const c = this.find(decodeURIComponent(headers["x-case-id"] ?? ""));
    const name = decodeURIComponent(headers["x-file-name"] ?? "מסמך");
    const ext = name.toLowerCase().split(".").pop();
    let body = "";
    let margins: string[] = [];
    let author: string | null = null;
    if (ext === "docx") {
      try {
        ({ body, margins, author } = await readDocx(bytes));
      } catch {
        fail("corrupt", "הקובץ לא נפתח כמסמך Word תקין.");
      }
    } else if (ext === "txt") {
      body = new TextDecoder().decode(bytes);
    } else if (ext === "pdf" || ext === "odt") {
      fail("preview", "בהדמיה בדפדפן אפשר לייבא Word או טקסט. קובצי PDF ו-ODT נקראים בתוכנה המותקנת, בתהליך מבודד.");
    } else {
      fail("unsupported", "בתצוגה בדפדפן אפשר לייבא רק Word (docx) או טקסט. בתוכנה עצמה: גם DOC, ODT, RTF, PDF ותמונה של דף.");
    }
    if (!body.trim()) fail("empty", "לא נמצא טקסט במסמך.");
    // Names in the file's properties and margins are kept with the case without asking.
    const known = new Set(this.allPeople().flatMap((p) => [p.value, ...p.aliases]));
    const fromFile = [
      ...(author && !known.has(author) ? [{ value: author, reason: "מאפייני הקובץ · יוצר המסמך" }] : []),
      ...margins.flatMap((l) => (l.match(/[א-ת]+ בדוי[הא]?/g) ?? []).map((v) => ({ value: v, reason: "כותרת עליונה/תחתונה" }))),
    ].filter((s, i, all) => !known.has(s.value) && all.findIndex((x) => x.value === s.value) === i);
    this.keepFound(c, fromFile.map((s) => ({ ...s, role: "other" as Role, source: "metadata" as IdentitySource })));
    const f = this.filterFor(c, body);
    const first = body.split("\n")[0]?.trim() ?? "";
    const autoHidden: AutoHidden[] = [
      ...c.people.filter((p) => fromFile.some((s) => s.value === p.value)).map((p) => ({ token: p.value, tag: p.tag, role: p.role, reason: p.reason, uncertain: false, kind: "name" as const })),
      ...f.auto_hidden,
    ];
    const words = body.slice(0, 400);
    const kind: InputKind = /ציון|אחוזון|WPPSI|WISC/.test(words) && (words.match(/\d+/g)?.length ?? 0) > 6 ? "test_scores"
      : /אינטייק|ההורים סיפרו/.test(words) ? "intake" : /גננת|בגן/.test(words.slice(0, 80)) ? "kindergarten" : "prior_report";
    return {
      file_name: name, format: ext === "docx" ? "docx" : "text", pages: 1,
      title: first.length >= 3 && first.length <= 80 ? first : name.replace(/\.[^.]+$/, ""),
      suggested_kind: kind, body, preview: f.original_segments, suspects: [], auto_hidden: autoHidden, hidden: f.hidden,
      left_out: margins.length ? [...margins, "הכותרת העליונה/התחתונה לא יובאה (יש בה לרוב שם, ת\"ז ופרטי קשר)."] : [],
      name_suggestions: [], warnings: [],
    };
  }

  // ------------------------------------------------------------------ the IPC surface
  async handle(cmd: string, args: unknown, options?: { headers?: Record<string, string> }): Promise<unknown> {
    const a = (args ?? {}) as Args;
    if (!["plugin:event|listen", "plugin:event|unlisten", "ping", "recent_crashes", "app_status", "unlock", "unlock_with_recovery", "create_vault", "confirm_recovery_key", "google_status", "google_recover", "google_cancel", "choose_backup", "restore_backup", "forget_backup", "check_update", "prepare_update", "install_update", "open_releases_page"].includes(cmd) && !this.unlocked) {
      fail("locked", "הכספת נעולה. יש לפתוח אותה מחדש.");
    }
    if (FakeStyle.handles(cmd)) return this.style.handle(cmd, a, args, options?.headers ?? {}, this.allPeople(), this.practitioner);
    switch (cmd) {
      // The window listens to the core's events; the preview has none to send.
      case "plugin:event|listen":
        return 0;
      case "plugin:event|unlisten":
        return undefined;
      case "recent_crashes":
        return [];
      case "ping":
        return { ipc_version: 1, core_version: "0.1.0", build_commit: "browser-preview", fips_active: false, platform: "browser", slowest_key_check_ms: 0, key_check_wait_ms: 45000 };
      case "app_status":
        return this.status();
      case "unlock":
      case "unlock_with_recovery":
        if (this.newerVersion !== null) fail("newer_version", `הכספת נפתחה בגרסה חדשה יותר (${this.newerVersion}). צריך להתקין את הגרסה החדשה. הכספת והתיקים לא נפגעו, ולא צריך את ערכת השחזור.`);
        this.unlocked = true;
        this.logActivity("unlock", "access", cmd === "unlock" ? "כניסה" : "כניסה עם ערכת השחזור", cmd !== "unlock");
        return this.status();
      case "create_vault":
        this.vaultExists = true;
        this.unlocked = true;
        return null;
      case "confirm_recovery_key":
        return true;
      case "touch":
        return null;
      case "hold_unsaved":
        return null;
      case "take_unsaved":
        return [];
      case "security_status":
      case "set_send_stopped": {
        if (cmd === "set_send_stopped") this.sendStopped = Boolean(a.stopped);
        const ok = (key: string, state = "ok", detail: string | null = null) => ({ key, state, detail });
        return {
          items: [ok("encrypted"), ok("computer_bound"), ok("forgot_password", this.googleOn ? "ok" : "warn"), ok("fips", "info"), ok("disk"), ok("cloud_folder"), ok("log_integrity"),
            ok("auto_lock", "ok", "10"), ok("screen"), ok("send", this.sendStopped ? "warn" : "ok"), ok("isolation"), ok("memory")],
          send_stopped: this.sendStopped, daily_limit: 400, max_request_kb: 2048,
          layers: FAKE_LAYERS.map(([key, title, now]) => ({
            key, title, now, what: `${title}: כך זה עובד בתוכנה.`, against: "גישה של מי שלא אמור לראות.",
            state: key === "send_rules" && this.sendStopped ? "info" : "ok",
          })),
          yours: [
            { key: "disk", title: "הצפנת הדיסק (BitLocker)", what: "מצפינה את כל המחשב.", against: "גניבה של המחשב.", state: "ok", now: "פעילה." },
            { key: "forgot_password", title: "כניסה עם גוגל כששוכחים סיסמה", what: "פותחת את הכספת במחשב הזה עם חשבון הגוגל שלך.", against: "סיסמה שנשכחה, ואיתה כל התיקים.", state: this.googleOn ? "ok" : "warn", now: this.googleOn ? "מופעלת." : "כבויה." },
          ],
        };
      }
      case "export_security_pdf":
        return "C:\\Users\\demo\\Downloads\\שכבות ההגנה.pdf";
      case "export_income": {
        // As the shell answers (D-194): where the file was saved. The preview writes nothing
        // and downloads nothing; the period is checked and the file named as the core does.
        const file = this.clinic.exportIncome(String(a.period ?? ""));
        this.logActivity("clinic_income_exported", "security", `יומן ההכנסות של ${file.title} יוצא לקובץ לרואה החשבון, בלי שמות`);
        return `C:\\Users\\demo\\Downloads\\${file.fileName}`;
      }
      case "readiness":
      case "confirm_readiness": {
        if (cmd === "confirm_readiness") this.ready[a.key as string] = a.done ? 1_790_000_000 : null;
        const manual = ["zdr", "consent_form", "legal"].map((key) => ({
          key, done: this.ready[key] != null, checked_by_program: false, confirmed_at: this.ready[key] ?? null,
        }));
        // As the core (D-098): every instrument answered, not only those in open cases.
        const tables = this.instrumentApprovals().every((x) => x.status !== "awaiting");
        const items = [...manual,
          { key: "score_tables", done: tables, checked_by_program: true, confirmed_at: null },
          { key: "api_key", done: false, checked_by_program: true, confirmed_at: null },
          { key: "backup", done: !((await this.handle("backup_status", {})) as BackupStatus).due, checked_by_program: true, confirmed_at: null },
          { key: "disk", done: true, checked_by_program: true, confirmed_at: null }];
        return { items, all_done: false };
      }
      case "name_model_status":
        return { ...this.nameModel };
      case "download_name_model":
        this.nameModel = { ...this.nameModel, enabled: true, downloaded: true };
        return { ...this.nameModel };
      case "name_model_progress":
        return null;
      case "set_name_model":
        this.nameModel = { ...this.nameModel, enabled: Boolean(a.on), downloaded: Boolean(a.on) && this.nameModel.downloaded };
        return { ...this.nameModel };
      case "verify_stage_on":
        return this.verifyOn;
      case "set_verify_stage":
        this.verifyOn = Boolean(a.on);
        return null;
      case "prepare_verify":
        return this.prepareVerify(this.find(a.caseId), String(a.sectionKey));
      case "send_verify": {
        const p = this.pending.get(String(a.approvalId));
        if (p?.type !== "verify") return this.expired(String(a.approvalId));
        this.pending.delete(String(a.approvalId));
        await new Promise((r) => setTimeout(r, 900));
        // Like the demo check: only numbers that no source has are found; nothing is "supported".
        return {
          draft_ids: p.draftIds,
          checks: p.draftIds.map((_, i) => ({ paragraph: `P${i + 1}`, verdict: "partial", notes: [] })),
          demo: true,
        };
      }
      case "report_check_setting":
        return { on: this.reportCheckOn, cents_per_check: 15 };
      case "set_report_check":
        this.reportCheckOn = Boolean(a.on);
        if (!this.reportCheckOn) for (const [id, p] of this.pending) if (p.type === "report_check") this.pending.delete(id);
        return null;
      case "prepare_report_check":
        return this.prepareReportCheck(this.find(a.caseId));
      case "send_report_check": {
        const p = this.pending.get(String(a.approvalId));
        if (p?.type !== "report_check") return this.expired(String(a.approvalId));
        this.pending.delete(String(a.approvalId));
        this.keepSent(p.caseId, "report_check", p.texts.join("\n\n"));
        await new Promise((r) => setTimeout(r, 900));
        // Like the demo check: a sentence said word for word in two sections is a repetition.
        const sentences = (t: string) => t.split(/(?<=[.!?])/).map((x) => x.trim()).filter((x) => x.length >= 20);
        const notes = [];
        for (let i = 0; i < p.texts.length; i++) {
          for (let j = i + 1; j < p.texts.length; j++) {
            const theirs = sentences(p.texts[j] ?? "");
            if (sentences(p.texts[i] ?? "").some((x) => theirs.includes(x))) {
              notes.push({ kind: "repetition", sections: [p.sections[i], p.sections[j]], note: "מצב הדגמה: אותו משפט מופיע בשני הסעיפים." });
            }
          }
        }
        return { notes, checked: p.sections, demo: true };
      }
      case "usage_summary":
        return { month: "2026-10", requests: 0, input_tokens: 0, output_tokens: 0, estimated_cents: 0, cap_usd: this.capUsd, unpriced_models: [] };
      case "set_monthly_cap":
        this.capUsd = (a.capUsd as number | null) ?? null;
        return null;
      case "lock":
        this.unlocked = false;
        this.removedInput = null;
        return null;
      case "set_api_key":
        return fail("preview", `בהדמיה בדפדפן אין חיבור ל-${this.ai}. מפתח API מוזן רק בתוכנה המותקנת, ונשמר בה מוצפן.`);
      case "set_model":
        if (!PROVIDERS.some((p) => p.models.some(([m]) => m === a.model))) return fail("refused", "הדגם הזה לא ברשימה המותרת.");
        this.model = String(a.model);
        return null;
      case "set_speed":
        this.speed = String(a.speed);
        return null;
      case "set_lock_minutes":
        this.lockMinutes = Number(a.minutes);
        return null;
      case "section_modes":
        return INSTITUTE_MODES.map((m) => ({ ...m, mode: this.modes.get(m.key) ?? m.template_mode }));
      case "set_section_mode": {
        if (!INSTITUTE_MODES.some((m) => m.key === a.sectionKey)) fail("not_found", "הסעיף לא נמצא");
        this.modes.set(String(a.sectionKey), a.mode as SectionMode);
        return null;
      }
      case "own_section_help":
        return { examples: [], openings: [], closings: [], phrases: [] };
      case "prepare_from_points": {
        const c = this.find(a.caseId);
        // D-210: her own section, or one the AI writes that no material feeds.
        const unfed = SORTABLE.some((s) => s.key === a.sectionKey) && !this.routing(c).some((r) => r.feeds.includes(String(a.sectionKey)));
        if (this.modes.get(String(a.sectionKey)) !== "self" && !unfed) fail("refused", "ניסוח מהנקודות שלך הוא לסעיפים שאת כותבת בעצמך, ולסעיף שאין לו חומרים מקושרים. לסעיף הזה יש חומרים, ולכן הוא מנוסח מהם.");
        if (!String(a.points).trim()) fail("refused", "כותבים קודם את הנקודות, ואז מנסחים מהן.");
        return this.prepareSection(c, String(a.sectionKey), String(a.points), null, true);
      }
      case "draft_briefs":
        return { recent: [...this.briefs], sections: Object.fromEntries(this.sectionBriefs) };
      case "keep_draft_brief": {
        if (!SECTIONS.some((s) => s.key === a.sectionKey)) fail("not_found", "הסעיף לא נמצא");
        const text = String(a.text).replace(/\r\n?/g, "\n").trim();
        if (text.length > 1000) fail("refused", "ההנחיה ארוכה מדי: עד 1000 תווים.");
        if (text) this.briefs = [text, ...this.briefs.filter((b) => b !== text)].slice(0, 5);
        const kept = this.sectionBriefs.get(String(a.sectionKey));
        if (a.keep && text) this.sectionBriefs.set(String(a.sectionKey), text);
        // Like the core: only the wish her untick was about is forgotten.
        else if (a.seen == null || kept === undefined || kept === String(a.seen).replace(/\r\n?/g, "\n").trim()) this.sectionBriefs.delete(String(a.sectionKey));
        return { recent: [...this.briefs], sections: Object.fromEntries(this.sectionBriefs) };
      }
      case "set_section_guide": {
        if (!SECTIONS.some((s) => s.key === a.sectionKey)) fail("not_found", "הסעיף לא נמצא");
        const text = String(a.text).replace(/\r\n?/g, "\n").trim();
        if (text.length > 4000) fail("refused", "ההנחיה ארוכה מדי: עד 4000 תווים.");
        if (text) this.guides.set(String(a.sectionKey), text);
        else this.guides.delete(String(a.sectionKey));
        return null;
      }
      case "set_case_guide": {
        const c = this.find(a.caseId);
        if (!SECTIONS.some((s) => s.key === a.sectionKey)) fail("not_found", "הסעיף לא נמצא");
        const text = String(a.text).replace(/\r\n?/g, "\n").trim();
        if (text.length > 4000) fail("refused", "ההנחיה ארוכה מדי: עד 4000 תווים.");
        const key = String(a.sectionKey);
        const guides: Record<string, string> = Object.fromEntries(Object.entries(c.meta.guides ?? {}).filter(([k]) => k !== key));
        if (text) guides[key] = text;
        c.meta = { ...c.meta, guides };
        if (!Object.keys(guides).length) delete c.meta.guides;
        return null;
      }
      case "set_letter_left_out": {
        const c = this.find(a.caseId);
        const ids = a.ids as string[] | null;
        c.meta = { ...c.meta, letter_left_out: ids ?? [] };
        if (ids === null) delete c.meta.letter_left_out;
        return null;
      }
      case "set_dsm_severity": {
        const c = this.find(a.caseId);
        const level = (v: unknown) => (v === null || v === undefined ? null : Number(v));
        const social = level(a.social);
        const restricted = level(a.restricted);
        if ([social, restricted].some((n) => n !== null && ![1, 2, 3].includes(n))) fail("refused", "רמת חומרה היא 1, 2 או 3.");
        c.meta = { ...c.meta, dsm_severity: { social, restricted } };
        if (social === null && restricted === null) delete c.meta.dsm_severity;
        return null;
      }
      case "set_dsm_outcome": {
        const c = this.find(a.caseId);
        const outcome = (a.outcome ?? null) as DsmOutcome | null;
        if (outcome !== null && !["met", "not_met", "suspected"].includes(outcome)) fail("refused", "ההכרעה לא מוכרת.");
        c.meta = { ...c.meta };
        if (outcome === null) delete c.meta.dsm_outcome;
        else c.meta.dsm_outcome = outcome;
        return null;
      }
      case "ados_items":
        this.find(a.caseId);
        return ADOS_ITEMS;
      case "add_ados_paragraphs": {
        // Joined as the core joins them (the preview words every child in the masculine).
        const c = this.find(a.caseId);
        const choices = a.choices as AdosChoice[];
        if (choices.length === 0) fail("refused", "לא נבחר אף פריט.");
        let added = 0;
        for (const title of [...new Set(ADOS_ITEMS.map((i) => i.area_title))]) {
          const sentences = ADOS_ITEMS.filter((i) => i.area_title === title).flatMap((i) => {
            const picked = choices.find((x) => x.item === i.key);
            const option = i.options.find((o) => o.key === picked?.option);
            return option ? [option.text] : [];
          });
          if (sentences.length === 0) continue;
          const text = `${title}\n${sentences.join(" ")} כך לדוגמא, [חסר: דוגמה מהחדר].`;
          // As the core does: a paragraph already in the section is not added again.
          if (c.drafts.some((d) => d.section === "communication" && (d.status === "approved" || d.status === "proposed") && d.text.trim() === text.trim())) continue;
          c.drafts.push({ id: newId("d"), section: "communication", text, status: "approved" as const, byAi: false, sources: [] });
          added += 1;
        }
        if (added === 0) fail("refused", "המשפטים שבחרת כבר נמצאים בסעיף.");
        return added;
      }
      case "phrase_bank": {
        const c = this.find(a.caseId);
        const keys = sectionsOf(c.meta).map((x) => x.key);
        return PHRASE_BANK.filter((g) => keys.includes(g.section));
      }
      case "add_bank_paragraphs": {
        // Joined as the core joins them (the preview words every child in the masculine).
        const c = this.find(a.caseId);
        const section = String(a.sectionKey);
        const choices = a.choices as BankChoice[];
        const groups = PHRASE_BANK.filter((g) => g.section === section && sectionsOf(c.meta).some((x) => x.key === section));
        if (groups.length === 0) fail("not_found", "הסעיף לא נמצא");
        if (choices.length === 0) fail("refused", "לא נבחר אף ניסוח.");
        const texts: string[] = [];
        for (const g of groups) {
          const chosen = g.items.flatMap((i) => {
            const picked = choices.find((x) => x.group === g.key && x.item === i.key);
            const option = i.options.find((o) => o.key === picked?.option);
            return option ? [option.text] : [];
          });
          if (chosen.length === 0) continue;
          if (g.join === "each") texts.push(...chosen);
          else if (g.join === "lines") texts.push([g.lead, ...chosen, g.tail].filter(Boolean).join("\n"));
          else texts.push([g.lead, chosen.join(" "), g.tail].filter(Boolean).join(" "));
        }
        let added = 0;
        for (const text of texts) {
          if (c.drafts.some((d) => d.section === section && (d.status === "approved" || d.status === "proposed") && d.text.trim() === text.trim())) continue;
          c.drafts.push({ id: newId("d"), section, text, status: "approved" as const, byAi: false, sources: [] });
          added += 1;
        }
        if (added === 0) fail("refused", "הניסוחים שבחרת כבר נמצאים בסעיף.");
        return added;
      }
      case "set_primary_axis": {
        const c = this.find(a.caseId);
        const axis = a.axis as PrimaryAxis | null;
        if (axis === null) delete c.meta.primary_axis;
        else c.meta.primary_axis = axis;
        return null;
      }
      case "set_practitioner":
        this.practitioner = a.names as string[];
        return null;
      case "set_screen_protection":
        this.screenProtection = Boolean(a.on);
        return null;
      case "set_review_always":
        this.reviewAlways = Boolean(a.on);
        return null;
      case "report_settings":
        return this.report;
      case "set_report_settings":
        this.report = a.settings as ReportSettings;
        return null;
      case "report_template":
        return this.template;
      case "set_report_template":
        this.template = {
          has_marker: false, headers: 1, footers: 0, images: 1, styles_matched: 2, styles_total: 9, size_kb: 24,
          font: "David", size_half_points: 24, heading_font: null, page_twips: [11906, 16838], margins_twips: [1440, 1300, 1440, 1300],
        };
        return this.template;
      case "clear_report_template":
        this.template = null;
        return null;
      case "report_logo":
        return this.logo;
      case "set_report_logo": {
        // As the core: by the bytes, never the name; PNG or JPEG only, at most 1 MB.
        const b = args instanceof Uint8Array ? args : new Uint8Array();
        const png = b.length > 8 && b[0] === 0x89 && b[1] === 0x50 && b[2] === 0x4e && b[3] === 0x47;
        const jpeg = b.length > 3 && b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff;
        if (b.length === 0) return fail("refused", "הקובץ ריק.");
        if (b.length > 1024 * 1024) return fail("refused", "התמונה גדולה מ-1MB. שומרים אותה בגודל קטן יותר ובוחרים שוב.");
        if (!png && !jpeg) return fail("refused", "רק תמונת PNG או JPEG. הקובץ הזה אינו אחד מהם.");
        this.logo = { format: png ? "PNG" : "JPEG", width: 240, height: 80, size_kb: Math.ceil(b.length / 1024) };
        return this.logo;
      }
      case "clear_report_logo":
        this.logo = null;
        return null;
      case "clinic":
        return this.clinic.answer(a.request as ClinicRequest);
      case "send_message": {
        // The page cannot open WhatsApp: the text goes to the clipboard, as "רק להעתיק".
        const reply = this.clinic.answer({ op: "compose", kind: a.kind as MessageKind, patient_id: String(a.patientId), visit_id: (a.visitId as string | null) ?? null, channel: a.channel as Channel, contact: (a.contact as number | null) ?? null });
        if (reply.kind !== "composed") fail("internal", "משהו השתבש בקליניקה.");
        const composed = (reply as Extract<ClinicReply, { kind: "composed" }>).data;
        await navigator.clipboard.writeText(composed.text).catch(() => undefined);
        return { to: composed.to, clears_in: 60 } satisfies Handed;
      }
      case "calendar_status":
        return { available: true, on: this.calendarOn, last_at: this.calendarOn ? this.calendarLastAt : null, problem: null, cleanup_pending: false, last_off: null, detail: "times_only" } satisfies CalendarStatus;
      case "calendar_turn_on":
        this.calendarOn = true;
        this.calendarLastAt = now();
        this.logActivity("calendar_sync_on", "security", "הופעל סנכרון של יומן הקליניקה ליומן גוגל (שעות בלבד, בלי שמות)", true);
        return this.handle("calendar_status", {});
      case "calendar_sync_now":
        if (!this.calendarOn) fail("refused", "הסנכרון עם יומן גוגל כבוי.");
        this.calendarLastAt = now();
        return this.handle("calendar_status", {});
      case "calendar_turn_off": {
        const was = this.calendarOn;
        if (was) this.logActivity("calendar_sync_off", "security", "כובה הסנכרון של יומן הקליניקה ליומן גוגל", true);
        this.calendarOn = false;
        this.calendarLastAt = null;
        return (was ? "cleaned" : "off") satisfies CalendarOff;
      }
      case "list_cases":
        return this.cases.filter((c) => c.deletedAt === null).map((c) => this.summary(c));
      case "list_trash":
        return this.cases.filter((c) => c.deletedAt !== null).map((c) => this.summary(c));
      case "restore_case": {
        const c = this.find(a.caseId);
        c.deletedAt = null;
        if (c.folderId && !this.folderList.some((f) => f.id === c.folderId)) c.folderId = null;
        return null;
      }
      case "purge_case": {
        const c = this.find(a.caseId);
        if (c.deletedAt === null) fail("refused", "אפשר למחוק לצמיתות רק תיק שנמצא בסל המחזור.");
        if (!String(a.password ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.cases = this.cases.filter((x) => x.id !== c.id);
        this.leftNotes.delete(c.id);
        return null;
      }
      case "folders":
        return this.folderList;
      case "create_folder": {
        const name = String(a.name ?? "").trim();
        if (!name) fail("refused", "צריך לתת שם לתיקייה.");
        if (a.parentId) this.folderOf(a.parentId);
        this.noSiblingNamed((a.parentId as string | null) ?? null, name, null);
        return this.addFolder((a.parentId as string | null) ?? null, name);
      }
      case "rename_folder": {
        const f = this.folderOf(a.id);
        const name = String(a.name ?? "").trim() || fail("refused", "צריך לתת שם לתיקייה.");
        this.noSiblingNamed(f.parent_id, name, f.id);
        f.name = name;
        return null;
      }
      case "move_folder": {
        const f = this.folderOf(a.id);
        this.noSiblingNamed((a.parentId as string | null) ?? null, f.name, f.id);
        for (let p = (a.parentId as string | null) ?? null; p; p = this.folderOf(p).parent_id) {
          if (p === f.id) fail("refused", "אי אפשר להעביר תיקייה לתוך עצמה או לתוך תיקייה שבתוכה.");
        }
        f.parent_id = (a.parentId as string | null) ?? null;
        return null;
      }
      case "delete_folder": {
        const f = this.folderOf(a.id);
        for (const x of this.folderList) if (x.parent_id === f.id) x.parent_id = f.parent_id;
        for (const c of this.cases) if (c.folderId === f.id) c.folderId = f.parent_id;
        this.folderList = this.folderList.filter((x) => x.id !== f.id);
        return null;
      }
      case "move_case": {
        const c = this.find(a.caseId);
        if (a.folderId) this.folderOf(a.folderId);
        c.folderId = (a.folderId as string | null) ?? null;
        return null;
      }
      case "copy_secret":
        // The app does this natively (out of clipboard history, cleared after 60 s, 20 s on a Mac).
        await navigator.clipboard.writeText(String(a.text ?? "")).catch(() => undefined);
        return 60;
      case "find_name_matches":
        return this.nameMatches((a.caseId as string | null) ?? null, (a.names as string[]) ?? []);
      case "create_case":
        return this.newCase(a.meta as CaseMeta, a.identities as IdentityInput[]).id;
      case "create_sample_case": {
        const live = this.cases.find((c) => c.id === this.sampleId && c.deletedAt === null);
        if (live) return live.id;
        const c = this.newCase({ code: "דוגמה", age: { years: 5, months: 6 }, child_gender: "female", current_section: null, retention_until: null,
          consent: { given_on: new Date().toISOString().slice(0, 10), form_version: "תיק לדוגמה", given_by: "תיק בדוי" } },
          [{ id: null, role: "child", value: "תמר", aliases: [] }]);
        this.addInput(c, "intake", "שיחה עם ההורים", "ההורים פנו בשל קושי של תמר להישאר בפעילות אחת לאורך זמן בגן. לדבריהם היא ילדה חברותית ושמחה, אוהבת לצייר ולשמוע סיפורים.");
        this.addInput(c, "kindergarten", "שיחה עם הגננת", "הגננת מתארת ילדה נעימה ומעורבת חברתית. במפגש הבוקר היא מתקשה לשבת עד הסוף וקמה כמה פעמים.");
        this.addInput(c, "observation", "התרשמות מהמפגש", "תמר נכנסה לחדר בחיוך ונענתה בשמחה למשימות. במשימות ארוכות יותר נזקקה להכוונה כדי לחזור למשימה.");
        this.sampleId = c.id;
        return c.id;
      }
      case "create_follow_up": {
        const prev = this.find(a.caseId);
        const c = this.newCase({ code: `${prev.meta.code} · מעקב`, age: null, child_gender: prev.meta.child_gender, current_section: null, retention_until: null, consent: null, follows: prev.id },
          prev.people.map((p) => ({ id: null, role: p.role, value: p.value, aliases: p.aliases })));
        c.folderId = prev.folderId;
        return c.id;
      }
      case "follow_up": {
        const c = this.find(a.caseId);
        if (!c.meta.follows) return null;
        const prev = this.cases.find((x) => x.id === c.meta.follows && x.deletedAt === null);
        const inMaterials = c.inputs.some((i) => i.title === "השוואה לאבחון הקודם");
        if (!prev) return { previous_id: c.meta.follows, previous_code: "", previous_gone: true, rows: [], in_materials: inMaterials };
        return { previous_id: prev.id, previous_code: prev.meta.code, previous_gone: false, rows: compareSheets([...prev.sheets.values()], [...c.sheets.values()]), in_materials: inMaterials };
      }
      case "add_comparison_material": {
        const c = this.find(a.caseId);
        const prev = this.cases.find((x) => x.id === c.meta.follows);
        const rows = prev ? compareSheets([...prev.sheets.values()], [...c.sheets.values()]) : [];
        if (!rows.length) return fail("refused", "אין ציונים משותפים לשני האבחונים להשוואה.");
        const text = comparisonText(rows);
        const existing = c.inputs.find((i) => i.title === "השוואה לאבחון הקודם");
        return existing ? Object.assign(existing, { content: text }) : this.addInput(c, "test_scores", "השוואה לאבחון הקודם", text);
      }
      case "update_case": {
        const c = this.find(a.caseId);
        // The case's guide lines have their own command (round 29).
        const kept = c.meta.guides;
        c.meta = { ...(a.meta as CaseMeta) };
        if (kept) c.meta.guides = kept;
        else delete c.meta.guides;
        c.updated = now();
        return null;
      }
      case "delete_case":
        this.find(a.caseId).deletedAt = now();
        return null;
      case "set_identities": {
        const c = this.find(a.caseId);
        this.setPeople(c, a.identities as IdentityInput[]);
        return this.detail(c).identities;
      }
      case "case_detail":
        return this.detail(this.find(a.caseId));
      case "add_input":
        return this.addInput(this.find(a.caseId), a.kind as InputKind, String(a.title), String(a.content));
      case "update_input": {
        const c = this.find(a.caseId);
        const i = c.inputs.find((x) => x.id === a.inputId) ?? fail("not_found", "החומר לא נמצא");
        if (i.title !== String(a.title) || i.content !== String(a.content)) this.withdrawFor(c.id);
        i.title = String(a.title);
        if (i.content !== String(a.content)) {
          const r = this.routingOf(c, i.id);
          c.routing.set(i.id, { added: r.added, removed: r.removed });
        }
        i.content = String(a.content);
        return null;
      }
      case "delete_input": {
        const c = this.find(a.caseId);
        const gone = c.inputs.find((i) => i.id === a.inputId);
        if (gone) {
          this.removedInput = { caseId: String(a.caseId), input: gone, at: c.inputs.indexOf(gone) };
          this.withdrawFor(c.id);
        }
        c.inputs = c.inputs.filter((i) => i.id !== a.inputId);
        return null;
      }
      case "restore_input": {
        const held = this.removedInput;
        if (!held || held.caseId !== a.caseId || held.input.id !== a.inputId) fail("refused", "אי אפשר להחזיר את החומר הזה עוד. אפשר להוסיף אותו מחדש.");
        this.removedInput = null;
        this.find(held.caseId).inputs.splice(held.at, 0, held.input);
        return null;
      }
      case "score_instruments":
        return this.instrumentApprovals().filter((x) => x.status !== "not_used");
      case "instrument_approvals":
        return this.instrumentApprovals();
      case "set_instrument_status": {
        const key = String(a.key);
        if (!instruments.some((i) => i.key === key)) return fail("not_found", "המבחן לא נמצא");
        if (a.status !== "approved" && a.status !== "not_used") return fail("refused", "אפשר לבחור \"מאושר\" או \"לא מעבירה את זה\".");
        this.instrumentAnswers[key] = a.status;
        return this.instrumentApprovals();
      }
      case "critical_values":
        return { sets: RELATIVE_SETS, values: this.criticalValues };
      case "set_critical_values": {
        // The same checks as the core (dv_domain::check_critical_values).
        const values = a.values as CriticalValue[];
        for (const [i, v] of values.entries()) {
          const set = RELATIVE_SETS.find((s) => s.key === v.set);
          if (!set) return fail("refused", "קבוצת השוואה לא מוכרת");
          if (!set.measures.includes(v.measure)) return fail("refused", `${set.title_he}: תת-מבחן לא מוכר`);
          if (values.slice(0, i).some((w) => w.set === v.set && w.measure === v.measure)) return fail("refused", `${set.title_he}: תת-מבחן שהוזן פעמיים`);
          if (!(v.value > 0 && v.value <= 9) || Math.abs(Math.round(v.value * 100) - v.value * 100) > 1e-6) {
            return fail("refused", `${set.title_he}: ערך קריטי צריך להיות מספר בין 0 ל-9 עם עד שתי ספרות אחרי הנקודה`);
          }
        }
        this.criticalValues = values;
        return { sets: RELATIVE_SETS, values };
      }
      case "preview_scores":
        if (this.instrumentAnswers[(a.sheet as ScoreSheet).instrument] === "not_used") return fail("refused", "סימנת בהגדרות שאת לא מעבירה את המבחן הזה.");
        try {
          return formatSheet(a.sheet as ScoreSheet);
        } catch (e) {
          return fail("refused", (e as Error).message);
        }
      case "save_scores": {
        const c = this.find(a.caseId);
        const sheet = a.sheet as ScoreSheet;
        if (this.instrumentAnswers[sheet.instrument] === "not_used") return fail("refused", "סימנת בהגדרות שאת לא מעבירה את המבחן הזה.");
        let text = "";
        try {
          text = formatSheet(sheet);
        } catch (e) {
          fail("refused", (e as Error).message);
        }
        const title = `ציוני ${instruments.find((i) => i.key === sheet.instrument)?.name ?? ""}`;
        const existing = c.inputs.find((i) => i.id === a.inputId);
        const input = existing ? Object.assign(existing, { title, content: text }) : this.addInput(c, "test_scores", title, text);
        c.sheets.set(input.id, sheet);
        // D-215: the list of tools in "כלי האבחון", from the sheets of the case, while the
        // section holds nothing of hers.
        const opening = "במסגרת האבחון נעשה שימוש בכלים אלו:";
        const inTools = c.drafts.filter((d) => d.section === "tools" && (d.status === "proposed" || d.status === "approved"));
        if (inTools.every((d) => d.status === "proposed" && d.byAi && d.text.startsWith(opening))) {
          const names = [...c.sheets.values()].map((sh) => {
            const name = instruments.find((i) => i.key === sh.instrument)?.name ?? "";
            return sh.module.trim() ? `${name} (מודול ${sh.module.trim()})` : name;
          }).filter((n, i, all) => n && all.indexOf(n) === i);
          const listText = `${opening} ${names.join(", ")}.`;
          const mine = inTools[0];
          if (mine) mine.text = listText;
          else c.drafts.push({ id: newId("d"), section: "tools", text: listText, status: "proposed", byAi: true, sources: [title] });
        }
        return input;
      }
      case "paragraph_sources": {
        // The preview's "why": passages of the case's materials that share words with it.
        const c = this.find(a.caseId);
        const d = c.drafts.find((x) => x.id === String(a.draftId));
        if (!d?.byAi) return [];
        const words = (t: string) => new Set(t.split(/[^\p{L}\p{N}]+/u).filter((w) => w.length >= 3));
        const mine = words(restore(d.text, c.people, this.practitioner));
        return c.inputs
          .flatMap((i) => R.passages(i.content).map((text) => ({ label: `${kindLabel[i.kind]} · ${i.title}`, text })))
          .map((x) => ({ ...x, score: [...words(x.text)].filter((w) => mine.has(w)).length }))
          .filter((x) => x.score > 0)
          .sort((p, q) => q.score - p.score)
          .slice(0, 4)
          .map(({ label, text }) => ({ label, text }));
      }
      case "score_sheet":
        return this.find(a.caseId).sheets.get(String(a.inputId)) ?? null;
      case "import_document":
        return this.importDocument(args as Uint8Array, options?.headers ?? {});
      case "preview_filter":
        return this.filterFor(this.find(a.caseId), String(a.text));
      case "decide_suspect": {
        const c = this.find(a.caseId);
        const token = String(a.token);
        const d = a.decision as SuspectDecision;
        if (d.decision === "not_a_name") c.allowed.add(token);
        else this.setPeople(c, [...c.people.map((p) => ({ id: p.id, role: p.role, value: p.value, aliases: p.aliases })), { id: null, role: d.decision === "hide" ? d.role : "other", value: token, aliases: [] }]);
        return null;
      }
      case "settle_foreign_tags":
        this.find(a.caseId);
        return 0;
      case "restore_auto_hidden": {
        const c = this.find(a.caseId);
        const kept = c.people.find((p) => p.tag === String(a.tag) && p.source !== "manual");
        this.setPeople(c, c.people.filter((p) => p !== kept).map((p) => ({ id: p.id, role: p.role, value: p.value, aliases: p.aliases })));
        c.allowed.add(String(a.token));
        return null;
      }
      case "confirm_auto_hidden": {
        const c = this.find(a.caseId);
        const person = c.people.find((p) => p.tag === String(a.tag)) ?? fail("refused", "אפשר לאשר כאן רק שם של אדם מהתיק");
        const token = String(a.token).trim();
        if (token && person.value !== token && !person.aliases.includes(token)) person.aliases.push(token);
        person.source = "manual";
        return null;
      }
      case "change_role": {
        const c = this.find(a.caseId);
        return this.setPeople(c, c.people.map((p) => ({ id: p.id, role: p.tag === String(a.tag) ? (a.role as Role) : p.role, value: p.value, aliases: p.aliases })));
      }
      case "prepare_section":
        return this.prepareSection(this.find(a.caseId), String(a.sectionKey), String(a.instruction ?? ""), a.replaces ? String(a.replaces) : null);
      case "prepare_full_draft": {
        const c = this.find(a.caseId);
        return SECTIONS.filter((s) => !DERIVED.includes(s.key) && c.inputs.some((i) => this.feedOf(c, i, s.key) !== null) && !c.drafts.some((d) => d.section === s.key && (d.status === "approved" || d.status === "proposed")))
          .map((s) => [s.key, this.prepareSection(c, s.key, "")]);
      }
      case "send_section": {
        const p = this.pending.get(String(a.approvalId));
        if (p?.type !== "section") return this.expired(String(a.approvalId));
        this.pending.delete(String(a.approvalId));
        const c = this.find(p.caseId);
        const asked = p.instruction.trim() ? [`הבקשה שלך\n${this.filterFor(c, p.instruction).tagged}`] : [];
        this.keepSent(p.caseId, p.section, [...p.refs.map((r) => `${r.label}\n${r.tagged}`), ...asked].join("\n\n"));
        await this.writeSlowly(String(a.approvalId), this.sectionWriting(p), 2500, 7000);
        return this.sendSection(p);
      }
      case "prepare_sort":
        return this.prepareSort(this.find(a.caseId));
      case "prepare_sort_parts":
        return this.prepareSortParts(this.find(a.caseId));
      case "prepare_sort_one":
        return this.prepareSort(this.find(a.caseId), String(a.inputId));
      case "send_sort": {
        const p = this.pending.get(String(a.approvalId));
        if (p?.type !== "sort") return this.expired(String(a.approvalId));
        this.pending.delete(String(a.approvalId));
        await new Promise((r) => setTimeout(r, 700));
        return this.sendSort(p);
      }
      case "set_input_sections": {
        const c = this.find(a.caseId);
        const i = c.inputs.find((x) => x.id === a.inputId) ?? fail("not_found", "החומר לא נמצא");
        const chosen = (a.sections as string[]).filter((k) => SORTABLE.some((s) => s.key === k));
        if (chosen.some((k) => !R.mayFeed(i.kind, k))) fail("refused", `${kindLabel[i.kind]} נכנס רק לסעיף האבחונים והטיפולים הקודמים, כדי שהאבחון הנוכחי ייכתב נקי.`);
        c.routing.set(i.id, R.choose(this.routingOf(c, i.id), chosen, this.tableFor(i.kind), R.passages(i.content).length));
        return null;
      }
      case "chat":
        return this.find(a.caseId).chat[String(a.sectionKey)] ?? [];
      case "approve_section": {
        const waiting = this.find(a.caseId).drafts.filter((d) => d.section === a.sectionKey && d.status === "proposed");
        waiting.forEach((d) => (d.status = "approved"));
        return waiting.length;
      }
      case "approve_clean_paragraphs": {
        // The preview has no notes on drafts; a new wording of an approved one is held.
        const ids = new Set(a.draftIds as string[]);
        const waiting = this.find(a.caseId).drafts.filter((d) => ids.has(d.id) && d.status === "proposed" && !d.replaces);
        waiting.forEach((d) => (d.status = "approved"));
        return waiting.length;
      }
      case "approve_paragraphs": {
        const ids = new Set(a.draftIds as string[]);
        const waiting = this.find(a.caseId).drafts.filter((d) => ids.has(d.id) && d.status === "proposed");
        waiting.forEach((d) => (d.status = "approved"));
        return waiting.length;
      }
      case "approve_paragraph":
      case "reject_paragraph": {
        const d = this.find(a.caseId).drafts.find((x) => x.id === a.draftId) ?? fail("not_found", "הפסקה לא נמצאה");
        d.status = cmd === "approve_paragraph" ? "approved" : "rejected";
        if (cmd === "approve_paragraph" && d.replaces) {
          const old = this.find(a.caseId).drafts.find((x) => x.id === d.replaces);
          if (old) old.status = "superseded";
        }
        return null;
      }
      case "edit_paragraph": {
        const c = this.find(a.caseId);
        const d = c.drafts.find((x) => x.id === a.draftId) ?? fail("not_found", "הפסקה לא נמצאה");
        if (!String(a.text).trim()) {
          c.drafts = c.drafts.filter((x) => x.id !== d.id);
          return null;
        }
        const seen = a.openedWith == null ? null : String(a.openedWith).trim();
        const changedMeanwhile = seen !== null && restore(d.text, c.people, this.practitioner).trim() !== seen;
        const tagged = this.filterFor(c, String(a.text)).tagged;
        keepVersion(d, tagged);
        d.text = tagged;
        d.byAi = false;
        d.status = "approved";
        return changedMeanwhile;
      }
      case "paragraph_versions": {
        const c = this.find(a.caseId);
        const d = c.drafts.find((x) => x.id === a.draftId) ?? fail("not_found", "הפסקה לא נמצאה");
        return versionsOf(c.drafts, d).map((v) => ({ id: v.id, saved_at: v.at, by_ai: v.byAi, text: restore(v.text, c.people, this.practitioner) }));
      }
      case "section_library":
        // The fake keeps no past reports for the cases: nothing to offer.
        return { lines: [], similar: [] };
      case "similar_paragraph": {
        const c = this.find(a.caseId);
        if (!c.drafts.some((x) => x.id === a.draftId)) fail("not_found", "הפסקה לא נמצאה");
        return { text: "[ילד] הגיע למפגש בשמחה, נפרד מאמו בקלות ושיתף פעולה לאורך כל המפגש.", report: "דוח לדוגמה", same_section: true };
      }
      case "restore_paragraph_version": {
        const c = this.find(a.caseId);
        const d = c.drafts.find((x) => x.id === a.draftId) ?? fail("not_found", "הפסקה לא נמצאה");
        const v = versionsOf(c.drafts, d).find((x) => x.id === a.versionId) ?? fail("not_found", "הגרסה לא נמצאה");
        keepVersion(d, v.text);
        d.text = v.text;
        d.byAi = v.byAi;
        d.status = "approved";
        for (const x of c.drafts) if (x.replaces === d.id && x.status === "proposed") x.status = "superseded";
        return null;
      }
      case "add_own_paragraph": {
        const c = this.find(a.caseId);
        const d = { id: newId("d"), section: String(a.sectionKey), text: this.filterFor(c, String(a.text)).tagged, status: "approved" as const, byAi: false, sources: [] };
        const after = a.after ? c.drafts.findIndex((x) => x.id === a.after) : -1;
        if (after >= 0) c.drafts.splice(after + 1, 0, d);
        else if (a.first) c.drafts.splice(Math.max(0, c.drafts.findIndex((x) => x.section === d.section)), 0, d);
        else c.drafts.push(d);
        return null;
      }
      case "prepare_consult": {
        const c = a.caseId ? this.find(a.caseId) : null;
        const text = String(a.message);
        const f = c ? this.filterFor(c, text) : filter(text, { caseId: "", people: this.allPeople(), practitioner: this.practitioner, allowed: new Set() });
        const approval = newId("approval");
        this.pending.set(approval, { type: "consult", question: f.tagged, shown: text, hidden: f.hidden, caseId: c?.id ?? null, conversationId: a.conversationId ? String(a.conversationId) : null });
        return this.withKept(c, { approval_id: approval, parts: [{ label: "השאלה", original: f.original_segments, outgoing: f.tagged_segments }], suspects: [], auto_hidden: f.auto_hidden, hidden: f.hidden, checks: f.checks, blocked: [], demo_mode: true });
      }
      case "send_consult": {
        const p = this.pending.get(String(a.approvalId));
        if (p?.type !== "consult") return this.expired(String(a.approvalId));
        this.pending.delete(String(a.approvalId));
        // Shaped like a real answer (headings, bold, a list), so the layout of answers is seen in the demo.
        const answer = `מצב הדגמה: כאן תופיע תשובה מקצועית של ${this.ai}, שמבחינה בין **ידע מבוסס** לדעה ומציינת אי-ודאות.\n\n## מה כדאי לבדוק\n1. מה הילד כן עושה, עם דוגמה מהמפגש.\n2. מה הממצא אומר **ביום-יום**, לא רק המספר.\n- חולשה יחסית, או קושי שדורש התערבות?\n\nההחלטה המקצועית נשארת שלך.`;
        await this.writeSlowly(String(a.approvalId), answer, 1400, 6000);
        const at = now();
        let conv = p.conversationId ? this.convs.find((x) => x.id === p.conversationId) : undefined;
        if (!conv) {
          conv = { id: newId("conv"), caseId: p.caseId, updated: at, turns: [] };
          this.convs.unshift(conv);
        }
        conv.turns.push({ role: "user", text: p.shown, hidden: p.hidden, demo: true, at }, { role: "assistant", text: answer, hidden: [], demo: true, at });
        if (p.caseId) this.keepSent(p.caseId, "consult", p.question);
        conv.updated = at;
        return { answer, demo: true, left_out: false, conversation_id: conv.id };
      }
      case "consultations":
        return [...this.convs].sort((x, y) => y.updated - x.updated).map((c) => {
          const k = c.caseId ? this.cases.find((x) => x.id === c.caseId) : undefined;
          const first = c.turns.find((t) => t.role === "user")?.text ?? "שיחה";
          return {
            id: c.id, case_id: c.caseId, title: first.length > 60 ? `${first.slice(0, 60)}…` : first, updated_at: c.updated, turns: c.turns.length,
            case_label: k ? `${k.people.find((x) => x.role === "child")?.value ?? ""} · ${k.meta.code}` : null,
          };
        });
      case "consultation": {
        const c = this.convs.find((x) => x.id === String(a.id));
        if (!c) return fail("not_found", "לא נמצא: השיחה");
        return { id: c.id, case_id: c.caseId, turns: c.turns };
      }
      case "delete_consultation":
        this.convs = this.convs.filter((x) => x.id !== String(a.id));
        return null;
      case "check_export": {
        const c = this.find(a.caseId);
        const d = this.detail(c);
        const missing = d.sections.flatMap((s) => s.paragraphs.filter((p) => p.status === "approved").flatMap((p) => (p.text.match(/\[חסר[^\]]*\]/g) ?? []).map((m) => `${s.title}: ${m}`)));
        return {
          blocking: [], to_complete: missing, empty_sections: d.sections.filter((s) => !s.approved).map((s) => s.title),
          included_sections: d.sections.filter((s) => s.approved).length, score_tables: c.sheets.size, file_name: `דוח אבחון – ${c.meta.code}.docx`,
          parents_left_out: 0, parents_chart_rows: c.sheets.size > 0 ? 3 : 0,
          polish_notes: d.sections.reduce((n, s) => n + s.paragraphs.filter((p) => p.status === "approved").reduce((m, p) => m + p.polish.length, 0), 0),
          completeness: completenessOf(c.meta, (key) => d.sections.find((x) => x.key === key)?.paragraphs.filter((p) => p.status === "approved").map((p) => p.text).join("\n") ?? ""),
        } satisfies ExportCheck;
      }
      case "left_notes": {
        const left = this.leftNotes.get(this.find(a.caseId).id);
        return (a.keys as string[]).filter((k) => left?.has(k) ?? false);
      }
      case "set_note_left": {
        const c = this.find(a.caseId);
        const left = this.leftNotes.get(c.id) ?? new Set<string>();
        if (a.left) left.add(String(a.key));
        else left.delete(String(a.key));
        this.leftNotes.set(c.id, left);
        return null;
      }
      case "letter":
        return [];
      case "export_pdf":
        return "בהדמיה בדפדפן לא נוצר קובץ. בתוכנה המותקנת נשמר PDF להדפסה בלבד בתיקיית ההורדות.";
      case "check_original":
        return null;
      case "prepare_letter":
        return fail("refused", "בהדמיה בדפדפן אין ניסוח מכתבים. בתוכנה המותקנת המכתב נכתב מתוך ההמלצות המאושרות.");
      case "export_letter":
      case "export_report":
        return "בהדמיה בדפדפן לא נוצר קובץ. בתוכנה המותקנת הדוח נשמר בתיקיית ההורדות.";
      case "set_auto_backup":
        this.autoBackup = Boolean(a.on);
        this.logActivity("settings_changed", "security", "הגיבוי האוטומטי הודלק או כובה");
        return this.handle("backup_status", {});
      case "backup_status": {
        const days = this.lastBackupAt === null ? null : Math.floor((now() - this.lastBackupAt) / 86_400);
        return {
          last_at: this.lastBackupAt, days_since: days, due: this.secretChanged || days === null || days >= 7,
          secret_changed: this.secretChanged, last_check_at: this.lastCheckAt, has_cases: this.cases.length > 0,
          auto: this.autoBackup,
        } satisfies BackupStatus;
      }
      case "write_backup": {
        this.lastBackupAt = now();
        this.secretChanged = false;
        this.logActivity("backup_written", "security", "גיבוי מוצפן נשמר");
        if (this.driveOn) {
          this.driveLastAt = now();
          this.logActivity("drive_backup_uploaded", "security", "עותק מוצפן של הגיבוי עלה לגוגל דרייב");
        }
        const day = new Date().toISOString().slice(0, 10);
        return { path: `E:\\גיבויים\\גיבוי כספת האבחון ${day}.vaultbak (בהדמיה לא נשמר קובץ)`, bytes: 1_843_200, created_at: this.lastBackupAt };
      }
      case "choose_backup": {
        const at = this.lastBackupAt ?? now() - 86_400;
        const day = new Date(at * 1000).toISOString().slice(0, 10);
        return { file_name: `גיבוי כספת האבחון ${day}.vaultbak`, created_at: at, same_vault: this.unlocked ? true : null } satisfies StagedBackup;
      }
      case "check_backup":
        if (!String(a.password ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.lastCheckAt = now();
        this.logActivity("backup_checked", "security", `תרגול שחזור: הגיבוי נפתח ותקין (${this.cases.length === 1 ? "תיק אחד" : `${this.cases.length} תיקים`})`);
        return { created_at: this.lastBackupAt ?? now(), cases: this.cases.length, integrity_ok: true };
      case "restore_backup":
        if (!String(a.password ?? a.recoveryKey ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.vaultExists = true;
        this.unlocked = true;
        return this.status();
      case "forget_backup":
        return null;
      case "send_progress": {
        const w = this.live.get(String(a.approvalId));
        if (!w) return { words: 0, text: "", busy: false };
        const words = w.text.split(/(\s+)/);
        const share = Math.min(1, (Date.now() - w.started) / w.ms);
        const text = words.slice(0, Math.ceil(words.length * share)).join("");
        return { words: text.split(/\s+/).filter(Boolean).length, text, busy: false };
      }
      case "check_update":
        return {
          ...(this.newerVersion ? { version: this.newerVersion, current: "0.8.1" } : { version: "0.2.0", current: "0.1.0" }),
          published: "2026-10-01", size_mb: 14, can_install: true,
          notes: ["כפתור ה-+ בחומרים מעלה גם קבצי Word ו-PDF", "זיהוי שמות חזק יותר לפני שליחה", "הדוח נכתב מול העיניים"],
        };
      case "prepare_update":
        return true;
      case "open_releases_page":
        return null;
      case "system_check":
        return fakeSystemCheck(String(a.check ?? "") as SystemCheck, this.sendStopped);
      case "install_update":
        return fail("update", "בתצוגה המקדימה לא מתקינים. בתוכנה עצמה העדכון יורד, נבדק מול החתימה ומותקן.");
      case "change_password":
        if (!String(a.current ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        if (String(a.newPassword ?? "").length < 12) fail("weak_password", "הסיסמה קצרה או נפוצה מדי. מומלץ משפט של כמה מילים (12 תווים לפחות).");
        this.secretChanged = true;
        this.logActivity("password_changed", "security", "הסיסמה הוחלפה");
        return null;
      // Forgot the password → Google (D-041). The preview has no browser sign-in.
      case "google_status":
        return { available: true, on: this.googleOn, needs_setup_here: false };
      case "google_turn_on":
        if (!String(a.password ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.googleOn = true;
        this.logActivity("google_recovery_on", "security", "הופעלה כניסה עם גוגל למקרה ששוכחים את הסיסמה", true);
        return null;
      case "google_turn_off":
        if (!String(a.password ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.googleOn = false;
        this.logActivity("google_recovery_off", "security", "בוטלה הכניסה עם גוגל למקרה ששוכחים את הסיסמה", true);
        // The copy in Drive rests on this connection, and turns off with it (D-099).
        this.handle("drive_backup_turn_off", {});
        return null;
      case "google_cancel":
        return null;
      // As the core (D-107): made from the two statuses, the same words.
      case "safety_net": {
        const g = (await this.handle("google_status", {})) as GoogleStatus;
        const b = (await this.handle("backup_status", {})) as BackupStatus;
        const google: NetPart = !g.available
          ? { state: "unavailable", text: "כניסה עם גוגל לא זמינה במחשב הזה", hint: "אם הסיסמה תישכח, אין כאן כניסה עם גוגל. כדאי לשמור את הסיסמה במקום בטוח." }
          : g.on ? { state: "ok", text: "כניסה עם גוגל", hint: null }
            : g.needs_setup_here
              ? { state: "missing", text: "כניסה עם גוגל לא מחוברת במחשב הזה", hint: "היא הופעלה במחשב אחר. מחברים אותה שוב כאן, וכך אפשר להיכנס גם אם הסיסמה תישכח." }
              : { state: "missing", text: "כניסה עם גוגל כבויה", hint: "מפעילים אותה פעם אחת, וכך אפשר להיכנס ולבחור סיסמה חדשה גם אם הסיסמה תישכח." };
        const backup: NetPart = b.days_since === null
          ? { state: "missing", text: "אין עדיין גיבוי", hint: "גיבוי מוצפן על דיסק נפרד שומר את התיקים אם המחשב יתקלקל או ילך לאיבוד." }
          : b.secret_changed
            ? { state: "missing", text: "הסיסמה הוחלפה אחרי הגיבוי האחרון", hint: "הגיבוי הקודם נפתח רק בסיסמה הישנה. כדאי לגבות עכשיו." }
            : b.due
              ? { state: "missing", text: `הגיבוי האחרון ${daysAgo(b.days_since)}`, hint: "גיבוי נחשב עדכני עד 7 ימים. כדאי לגבות עכשיו." }
              : { state: "ok", text: `גיבוי מ${daysAgo(b.days_since)}`, hint: null };
        return { google, backup, ok: google.state === "ok" && backup.state === "ok" } satisfies SafetyNet;
      }
      case "drive_backup_status":
        return { available: true, connected: this.googleOn, on: this.driveOn, last_at: this.driveOn ? this.driveLastAt : null, problem: null, cleanup_pending: false, copies_left: false } satisfies DriveBackupStatus;
      case "drive_backup_turn_on":
        if (!this.googleOn) fail("refused", "קודם מחברים את חשבון הגוגל: הגדרות ← סיסמה ואבטחה ← כניסה עם גוגל כששוכחים סיסמה.");
        this.driveOn = true;
        this.logActivity("drive_backup_on", "security", "הופעל עותק מוצפן של הגיבוי בגוגל דרייב", true);
        return this.handle("drive_backup_status", {});
      case "drive_backup_turn_off": {
        const was = this.driveOn;
        if (was) this.logActivity("drive_backup_off", "security", "כובה העותק המוצפן של הגיבוי בגוגל דרייב", true);
        this.driveOn = false;
        this.driveLastAt = null;
        return (was ? "cleaned" : "off") satisfies DriveCleanupResult;
      }
      case "google_recover":
        if (!this.googleOn) fail("refused", "הכניסה עם גוגל לא מופעלת במחשב הזה.");
        this.unlocked = true;
        this.secretChanged = true;
        this.logActivity("unlock", "access", "כניסה עם חשבון הגוגל (הסיסמה נשכחה) ובחירת סיסמה חדשה", true);
        return this.status();
      case "new_recovery_kit":
        if (!String(a.current ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.secretChanged = true;
        this.logActivity("recovery_key_rotated", "security", "ערכת השחזור הוחלפה");
        return { recovery_key: "DEMO-NEWK-ITXX-ONLY-PREV-IEW7" };
      case "retire_recovery_kit":
        if (!String(a.current ?? "")) fail("wrong_secret", "הסיסמה לא נכונה.");
        this.secretChanged = true;
        this.logActivity("recovery_key_rotated", "security", "ערכת השחזור הוחלפה");
        return null;
      case "activity": {
        const before = typeof a.before === "number" ? a.before : Infinity;
        const page = [...this.activityLog].reverse().filter((e) => e.seq < before).slice(0, 50);
        return { entries: page, more: false, last_seq: page.at(-1)?.seq ?? null, intact: true, reviewed_at: this.reviewedAt };
      }
      case "sent_history":
        return this.sentHistory(a.caseId ? String(a.caseId) : null, a.place ? String(a.place) : null, String(a.query ?? ""), (a.before as SentCursor | null) ?? null);
      case "sent_count":
        // Every request here is a demo answer, which never left.
        return 0;
      case "sent_text":
        return this.sentText(String(a.caseId), String(a.id));
      case "mark_activity_reviewed":
        this.logActivity("audit_reviewed", "security", "היומן נבדק");
        this.reviewedAt = now();
        return null;
      case "retention_due":
        return [];
      case "old_exports":
        return 0;
      case "open_old_exports":
        return null;
      case "keep_case_longer": {
        const c = this.find(a.caseId);
        c.meta = { ...c.meta, retention_until: `${new Date().getFullYear() + Number(a.years ?? 1)}-${new Date().toISOString().slice(5, 10)}` };
        return null;
      }
      default:
        return fail("preview", `הפעולה ${cmd} לא זמינה בהדמיה בדפדפן.`);
    }
  }
}

/** The preview's stand-in for the style figures the core works out (ST7–ST9). */
function fakeStyleHint(d: { byAi: boolean; status: string; text: string }) {
  if (!d.byAi || d.status !== "proposed") return null;
  const long = d.text.split(/[.!?]/).some((x) => x.trim().split(/\s+/).length > 18);
  return {
    fit: long ? 62 : 84,
    details: long ? ["משפטים ארוכים מהרגיל אצלך (בממוצע 22 מילים במשפט; אצלך בדרך כלל כ-14)"] : [],
    ask: long ? "משפטים קצרים יותר, כ-14 מילים במשפט" : null,
    marks: d.text.includes("מפגין") ? [{ from: "מפגין", to: "מראה" }] : [],
  };
}

/** The comparison sets of relative strengths and weaknesses, as in dv_domain::relative_sets (D-190). */
const RELATIVE_SETS: RelativeSet[] = [
  { key: "wisc_v", instrument: "wisc_v", title_he: "WISC-V", measures: ["similarities", "vocabulary", "block_design", "visual_puzzles", "matrix", "figure_weights", "digit_span", "picture_span", "coding", "symbol_search"], min_age_months: 72, max_age_months: 203 },
  { key: "wppsi_iv_4_7", instrument: "wppsi_iv", title_he: "WPPSI-IV, גילאי 4:0–7:7", measures: ["information", "similarities", "block_design", "object_assembly", "matrix", "picture_concepts", "picture_memory", "zoo_locations", "bug_search", "cancellation"], min_age_months: 48, max_age_months: 91 },
  { key: "wppsi_iv_2_3", instrument: "wppsi_iv", title_he: "WPPSI-IV, גילאי 2:6–3:11", measures: ["receptive_vocabulary", "information", "block_design", "object_assembly", "picture_memory", "zoo_locations"], min_age_months: 30, max_age_months: 47 },
  { key: "wppsi_iii_4_7", instrument: "wppsi_iii", title_he: "WPPSI-III, גילאי 4:0–7:3", measures: ["information", "vocabulary", "word_reasoning", "block_design", "matrix", "picture_concepts", "coding"], min_age_months: 48, max_age_months: 87 },
  { key: "wppsi_iii_2_3", instrument: "wppsi_iii", title_he: "WPPSI-III, גילאי 2:6–3:11", measures: ["receptive_vocabulary", "information", "block_design", "object_assembly"], min_age_months: 30, max_age_months: 47 },
];
