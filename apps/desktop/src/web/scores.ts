// Browser preview only: the score text, ported from crates/dv-domain/src/scores.rs.
// The tables themselves come from the core (instruments.json, checked by a Rust test).
import type { Instrument } from "../ipc/generated/Instrument";
import type { Measure } from "../ipc/generated/Measure";
import type { ScoreSheet } from "../ipc/generated/ScoreSheet";
import type { ComparisonRow } from "../ipc/generated/ComparisonRow";
import tables from "./instruments.json";

export const instruments = tables as Instrument[];

/** Totals and composites, never one of the domains they sum up (as dv_domain's `is_total`). */
const TOTALS = ["fsiq", "gac", "abc", "elc", "total", "gec"];

function fmt(v: number): string {
  return Number.isInteger(v) ? String(v) : v.toFixed(1);
}

function normalCdf(z: number): number {
  const x = Math.abs(z) / Math.SQRT2;
  const t = 1 / (1 + 0.327_591_1 * x);
  const poly = t * (0.254_829_592 + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
  const erf = 1 - poly * Math.exp(-x * x);
  return z >= 0 ? 0.5 * (1 + erf) : 0.5 * (1 - erf);
}

function percentile(m: Measure, v: number): string | null {
  const z = m.scale === "standard" ? (v - 100) / 15 : m.scale === "scaled" ? (v - 10) / 3 : m.scale === "v_scale" ? (v - 15) / 3 : m.scale === "t_ability" ? (v - 50) / 10 : null;
  if (z === null) return null;
  const p = normalCdf(z) * 100;
  if (p < 0.1) return "<0.1";
  if (p > 99.9) return ">99.9";
  if (p < 1 || p > 99) return fmt(Math.round(p * 10) / 10);
  return String(Math.round(p));
}

export function formatSheet(sheet: ScoreSheet): string {
  const inst = instruments.find((i) => i.key === sheet.instrument);
  if (!inst) throw new Error("כלי לא מוכר");
  let out = `${inst.name} – ${inst.description_he}\n`;
  if (sheet.module.trim()) out += `מודול: ${sheet.module.trim()}\n`;
  if (inst.raters && sheet.rater) out += `הדיווח מולא על ידי ${sheet.rater === "parent" ? "ההורים" : "הצוות החינוכי"}.\n`;
  let group = "";
  const indexes: [string, number][] = [];
  const groups = new Map<string, { group: string; rows: [string, number][] }>();
  const checked: { m: Measure; v: number; name: string }[] = [];
  let anyPercentile = false;
  for (const e of sheet.entries) {
    const m = inst.measures.find((x) => x.key === e.measure);
    if (!m) throw new Error(`מדד לא מוכר: ${e.measure}`);
    if (!(e.value >= m.min && e.value <= m.max)) {
      // The value as she typed it (not rounded to one she never entered, as in the core).
      throw new Error(`${m.name_he}: הציון ${e.value} מחוץ לטווח האפשרי (${fmt(m.min)}–${fmt(m.max)})`);
    }
    // As dv_domain `score_step`: a score off the scale's grid (109.5 on a composite) cannot exist.
    const step = m.scale === "cars" ? 0.5 : 1;
    if (Math.abs(Math.round(e.value / step) * step - e.value) > 1e-9) {
      throw new Error(`${m.name_he}: הציון ${e.value} לא אפשרי בסולם הזה (${m.scale === "cars" ? "ציונים בקפיצות של חצי נקודה" : "ציונים שלמים בלבד"})`);
    }
    if (m.group !== group) {
      group = m.group;
      out += `${group}:\n`;
    }
    const name = m.abbr ? `${m.name_he} (${m.abbr})` : m.name_he;
    let range = "";
    if (m.scale === "raw_cutoff") {
      if (m.key === "total" && sheet.cutoff !== null) {
        range = e.value >= sheet.cutoff ? `בנקודת החתך או מעליה (${fmt(sheet.cutoff)})` : `מתחת לנקודת החתך (${fmt(sheet.cutoff)})`;
      }
    } else {
      range = m.bands.find((b) => e.value >= b.min && e.value <= b.max)?.label ?? "";
    }
    const p = percentile(m, e.value);
    if (p) anyPercentile = true;
    const value = p ? `ציון ${fmt(e.value)}, אחוזון ${p}` : `ציון ${fmt(e.value)}`;
    const note = e.note.trim() ? `. ${e.note.trim()}` : "";
    out += range ? `- ${name}: ${value} – ${range}${note}\n` : `- ${name}: ${value}${note}\n`;
    checked.push({ m, v: e.value, name });
    if (m.scale === "standard" && m.group === "מדדים" && !TOTALS.includes(m.key)) indexes.push([m.name_he, e.value]);
    // D-165: no total or composite, no raw scores, and one scale to a list.
    if (!TOTALS.includes(m.key) && m.scale !== "raw_cutoff") {
      const key = `${m.group}|${m.scale}`;
      groups.set(key, { group: m.group, rows: [...(groups.get(key)?.rows ?? []), [name, e.value]] });
    }
  }
  if (indexes.length > 1) {
    const hi = indexes.reduce((a, b) => (b[1] > a[1] ? b : a));
    const lo = indexes.reduce((a, b) => (b[1] < a[1] ? b : a));
    if (hi[1] - lo[1] >= 15) {
      out += `פער של ${fmt(hi[1] - lo[1])} נקודות בין ${hi[0]} (${fmt(hi[1])}) לבין ${lo[0]} (${fmt(lo[1])}), סטיית תקן אחת או יותר. מובהקות הפער נבדקת לפי טבלאות המבחן.\n`;
    }
  }
  // As in dv_domain::format_sheet: the order from the highest to the lowest, worked out here.
  for (const { group: g, rows } of groups.values()) {
    if (rows.length < 2) continue;
    const order = [...rows].sort((a, b) => b[1] - a[1]).map(([n, v]) => `${n} – ציון ${fmt(v)}`);
    out += `${g} מהגבוה לנמוך: ${order.join("; ")}\n`;
  }
  // As in dv_domain: relative strengths and weaknesses (three subtests or more, 3 points from
  // their mean), and questionnaire scales outside the typical band of their table.
  const sub = checked.filter((c) => c.m.scale === "scaled" || c.m.scale === "v_scale");
  if (sub.length >= 3) {
    const mean = sub.reduce((a, c) => a + c.v, 0) / sub.length;
    const item = (c: (typeof sub)[number]) => `${c.name} – ציון ${fmt(c.v)}`;
    const strong = sub.filter((c) => c.v - mean >= 3).map(item);
    const weak = sub.filter((c) => mean - c.v >= 3).map(item);
    if (strong.length || weak.length) {
      const parts = [...(strong.length ? [`חוזקה יחסית: ${strong.join("; ")}`] : []), ...(weak.length ? [`חולשה יחסית: ${weak.join("; ")}`] : [])];
      const subGroups = Array.from(new Set(sub.map((c) => c.m.group)));
      out += `חוזקות וחולשות יחסיות לפי כלל אצבע, שחושב בתוכנה: הפרש של 3 נקודות ומעלה מהממוצע של הציונים ב${subGroups.join(" וב")} שהוזנו בטבלה. מובהקות ההפרש נבדקת לפי טבלאות מדריך המבחן. ${parts.join(". ")}\n`;
    }
  }
  // A high-average band (Conners EC 60–64) is above the typical one but not atypical: its own line.
  const concern = checked
    .filter((c) => c.m.scale === "t_concern")
    .flatMap((c) => {
      const b = c.m.bands.find((x) => c.v >= x.min && c.v <= x.max);
      return b && b.level >= 1 ? [{ high: b.label === "ממוצע גבוה", line: `${c.name} – ציון ${fmt(c.v)}, ${b.label}` }] : [];
    });
  const elevated = concern.filter((c) => !c.high).map((c) => c.line);
  const highAverage = concern.filter((c) => c.high).map((c) => c.line);
  if (elevated.length) out += `סולמות בטווח חריג לפי הטבלה: ${elevated.join("; ")}\n`;
  if (highAverage.length) out += `סולמות בטווח ממוצע גבוה לפי הטבלה (מעל הטווח התקין, לא בטווח חריג): ${highAverage.join("; ")}\n`;
  out += `${inst.scale_note_he}\n`;
  if (anyPercentile) out += "האחוזונים חושבו לפי העקומה הנורמלית.\n";
  out += "הטווחים חושבו בתוכנה לפי טבלה קבועה, לא על ידי מודל השפה.\n";
  if (inst.validity_scales && sheet.validity) {
    out += sheet.validity === "valid"
      ? "מדדי התקפות של הדיווח נמצאים בטווח המקובל.\n"
      : "מדדי התקפות של הדיווח חורגים מהטווח המקובל. את הממצאים מהדיווח יש לתאר בזהירות, לציין זאת בדוח, ולא לבסס עליהם לבדם מסקנה.\n";
  }
  if (sheet.notes.trim()) out += `הערות המאבחנת: ${sheet.notes.trim()}\n`;
  return out;
}

/** The same comparison as dv_domain::compare (D-029), for the browser preview. */
export function compareSheets(before: ScoreSheet[], after: ScoreSheet[]): ComparisonRow[] {
  const find = (s: ScoreSheet, key: string) => {
    const inst = instruments.find((i) => i.key === s.instrument);
    const m = inst?.measures.find((x) => x.key === key);
    return inst && m ? { inst, m } : null;
  };
  const band = (m: Measure, v: number) => m.bands.find((b) => v >= b.min && v <= b.max)?.label ?? "";
  const rows: ComparisonRow[] = [];
  const seen = new Set<string>();
  for (const a of after) {
    for (const e of a.entries) {
      const now = find(a, e.measure);
      if (!now) continue;
      let prev: { inst: Instrument; m: Measure; v: number } | null = null;
      for (const sameTest of [true, false]) {
        for (const b of before) {
          const fits = sameTest ? b.instrument === a.instrument : b.instrument !== a.instrument && WECHSLER.includes(a.instrument) && WECHSLER.includes(b.instrument);
          if (!fits) continue;
          const f = find(b, e.measure);
          const be = b.entries.find((x) => x.measure === e.measure);
          if (f && be && f.m.scale === now.m.scale) { prev = { ...f, v: be.value }; break; }
        }
        if (prev) break;
      }
      const id = `${a.instrument}/${e.measure}`;
      if (!prev || seen.has(id)) continue;
      seen.add(id);
      const change = e.value - prev.v;
      const at = ["standard", "t_concern", "t_ability"].includes(now.m.scale) ? 10 : now.m.scale === "scaled" || now.m.scale === "v_scale" ? 3 : Infinity;
      rows.push({
        measure: now.m.name_he, abbr: now.m.abbr, before_instrument: prev.inst.name, after_instrument: now.inst.name,
        before: prev.v, after: e.value, change, before_band: band(prev.m, prev.v), after_band: band(now.m, e.value), notable: Math.abs(change) >= at,
      });
    }
  }
  return rows;
}

const WECHSLER = ["wppsi_iii", "wppsi_iv", "wisc_v"];

export function comparisonText(rows: ComparisonRow[]): string {
  const several = rows.some((r) => r.after_instrument !== rows[0]?.after_instrument);
  const lines = rows.map((r) => {
    const abbr = r.abbr ? ` (${r.abbr})` : "";
    const bands = r.before_band && r.after_band ? `; טווח: ${r.before_band} ← ${r.after_band}` : r.before_band ? `; טווח קודם: ${r.before_band}` : r.after_band ? `; טווח עכשיו: ${r.after_band}` : "";
    const tests = r.before_instrument !== r.after_instrument ? ` (${r.before_instrument} ← ${r.after_instrument})` : several ? ` (${r.after_instrument})` : "";
    return `${r.measure}${abbr}: ${fmt(r.before)} ← ${fmt(r.after)} (שינוי ${r.change > 0 ? "+" : ""}${fmt(r.change)}${r.notable ? ", שינוי ששווה לבדוק" : ""})${bands}${tests}`;
  });
  const careful = rows.some((r) => r.before_instrument !== r.after_instrument) ? "המבחנים שונים בין שני האבחונים, ולכן ההשוואה זהירה." : "";
  return ["השוואה לאבחון הקודם (מדדים שנמדדו בשני האבחונים):", ...lines, `הפרש קטן מ-10 נקודות בציון תקן (3 בציון מותאם) הוא לרוב בגבולות טעות המדידה. ${careful}`.trim()].join("\n");
}
