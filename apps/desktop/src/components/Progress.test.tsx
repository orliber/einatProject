import { act, render, screen, waitFor } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { byPace, closeBold, estimateMs, learned, leftText, LiveText, ProgressLine, recordDuration, sizeBucket, timed, WaitLine, wordEnd } from "./Progress";

describe("wait estimates", () => {
  beforeEach(() => localStorage.clear());

  it("starts from a first guess, said as one, and learns from this computer", async () => {
    expect(learned("export", "word")).toBe(false);
    expect(estimateMs("export", "word")).toBe(6000);
    expect(leftText(1000, 6000, false)).toBe("בדרך כלל כ-5 שניות");
    recordDuration("export", "word", 20_000);
    // The clock stands still around this wait: 0 ms is not kept, so a slow runner that
    // measures 1 ms cannot add a third value and move the median.
    const now = vi.spyOn(Date, "now").mockReturnValue(1_790_000_000_000);
    await timed("export", Promise.resolve("ok"), "word");
    now.mockRestore();
    recordDuration("export", "word", 22_000);
    expect(learned("export", "word")).toBe(true);
    expect(estimateMs("export", "word")).toBe(22_000);
    expect(leftText(5000, 20_000, true)).toBe("נותרו כ-15 שניות");
  });

  it("keeps nothing from a wait that failed", async () => {
    await expect(timed("backup-check", Promise.reject(new Error("x")))).rejects.toThrow();
    expect(learned("backup-check")).toBe(false);
  });

  it("never claims to know once past the usual time", () => {
    expect(leftText(9000, 6000, true)).toBe("לוקח קצת יותר מהרגיל, עוד מעט");
    expect(leftText(9000, 6000, false)).toBe("עדיין עובדת, בפעם הראשונה זה לוקח יותר");
  });

  it("says a download's time by its own pace", () => {
    expect(byPace(0, 1000, 10, 100)).toBe("10%");
    expect(byPace(0, 10_000, 50, 100)).toBe("50% · נותרו כ-10 שניות");
    expect(sizeBucket(100_000)).toBe("small");
    expect(sizeBucket(10_000_000)).toBe("large");
  });
});

describe("WaitLine", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("shows the bar only after a moment, with the time so far and what is left", () => {
    render(<WaitLine task="check" label="בודקת את הדוח" />);
    expect(screen.queryByText(/0:0/)).toBeNull();
    act(() => vi.advanceTimersByTime(1000));
    expect(screen.getByText("בודקת את הדוח")).toBeInTheDocument();
    expect(screen.getByText(/0:01 · בדרך כלל כ-5 שניות/)).toBeInTheDocument();
  });
});

describe("a timing store that was damaged", () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => localStorage.clear());

  it("never throws, and falls back to the first guess", () => {
    // Only durations are kept here; what is read back is still checked, so a damaged value
    // on this computer cannot take a whole screen down with it on the first wait.
    for (const raw of ["null", "5", '"text"', "[1,2]", JSON.stringify({ "draft:balanced": 5 }), JSON.stringify({ "draft:balanced": ["a", "b"] }), JSON.stringify({ "draft:balanced": [1, null, "x"] })]) {
      localStorage.setItem("dv.timing.v1", raw);
      expect(() => estimateMs("draft", "balanced")).not.toThrow();
      expect(estimateMs("draft", "balanced")).toBe(30_000);
      expect(learned("draft", "balanced")).toBe(false);
    }
  });

  it("keeps only the numbers of a half-damaged entry, and records over it", () => {
    localStorage.setItem("dv.timing.v1", JSON.stringify({ "draft:balanced": [4000, "x", 6000] }));
    expect(estimateMs("draft", "balanced")).toBe(6000);
    recordDuration("draft", "balanced", 8000);
    expect(estimateMs("draft", "balanced")).toBe(6000);
    expect(JSON.parse(localStorage.getItem("dv.timing.v1") ?? "{}")).toEqual({ "draft:balanced": [4000, 6000, 8000] });
  });
});

// What the AI is writing, shown as it writes (D-203): the text grows from the core's answer,
// is shown as text only, and another request never shows the last one's words. Invented text.
describe("ProgressLine while the AI writes", () => {
  it("shows the words written so far as plain text", async () => {
    let n = 0;
    mockIPC((cmd, args) => {
      if (cmd !== "send_progress") return null;
      n += 1;
      const id = (args as { approvalId: string }).approvalId;
      return id === "a1" ? { words: 7, text: n > 1 ? "שירה הגיעה <b>בשמחה</b> לפגישה" : "שירה", busy: false } : { words: 0, text: "", busy: false };
    });
    const { rerender } = render(<ProgressLine started={Date.now()} estimate={30_000} label="כותבת" approval="a1" />);
    expect(await screen.findByText(/שירה הגיעה <b>בשמחה<\/b> לפגישה/, {}, { timeout: 3000 })).toBeInTheDocument();
    expect(document.querySelector("b")).toBeNull();
    rerender(<ProgressLine started={Date.now()} estimate={30_000} label="כותבת" approval="a2" />);
    expect(screen.queryByText(/שירה/)).toBeNull();
  });

  it("shows nothing but the count when no text comes", async () => {
    mockIPC((cmd) => (cmd === "send_progress" ? { words: 40, text: "", busy: false } : null));
    render(<ProgressLine started={Date.now()} estimate={30_000} label="ממיינת" approval="s1" />);
    expect(await screen.findByText(/נכתבו כ-40 מילים/, {}, { timeout: 3000 })).toBeInTheDocument();
    expect(document.querySelector(".live-text")).toBeNull();
  });

  it("keeps the text through a busy moment and drops it after a lock", async () => {
    let state: "writing" | "busy" | "locked" = "writing";
    mockIPC((cmd) => {
      if (cmd !== "send_progress") return null;
      if (state === "busy") return { words: 9, text: "", busy: true };
      if (state === "locked") return { words: 9, text: "", busy: false };
      return { words: 8, text: "יואב צייר בית", busy: false };
    });
    render(<ProgressLine started={Date.now()} estimate={30_000} label="כותבת" approval="b1" />);
    expect(await screen.findByText(/יואב צייר בית/, {}, { timeout: 3000 })).toBeInTheDocument();
    state = "busy";
    await new Promise((r) => setTimeout(r, 900));
    expect(screen.getByText(/יואב צייר בית/)).toBeInTheDocument();
    state = "locked";
    await waitFor(() => expect(screen.queryByText(/יואב צייר בית/)).toBeNull(), { timeout: 3000 });
  });
});

// D-228: the words flow in one after the other and read like the finished text. What is on the
// page is only ever a beginning of what came. Invented text.
describe("the text as it flows in", () => {
  it("ends at the end of a word, and shows everything once the pace reaches the end", () => {
    const text = "שירה הגיעה בשמחה";
    expect(wordEnd(text, 0, 7)).toBe(4);
    expect(wordEnd(text, 4, 7)).toBe(4);
    expect(wordEnd(text, 4, 12)).toBe(10);
    expect(wordEnd(text, 0, 2)).toBe(0);
    expect(wordEnd(text, 4, text.length)).toBe(text.length);
  });

  it("closes a bold that is still being written, and only in the last line", () => {
    expect(closeBold("ראשון **מודגש")).toBe("ראשון **מודגש**");
    expect(closeBold("ראשון **")).toBe("ראשון ");
    expect(closeBold("**גמור** ועוד")).toBe("**גמור** ועוד");
    expect(closeBold("**שורה\nשנייה")).toBe("**שורה\nשנייה");
  });

  it("shows only beginnings of the text, a paragraph for a paragraph, and all of it in the end", async () => {
    const text = "יואב צייר בית גדול עם גג אדום.\n\nאחר כך סיפר עליו <i>בהתלהבות</i>.";
    const seen: string[] = [];
    const { container } = render(<LiveText text={text} />);
    const read = () => [...container.querySelectorAll(".live-text > p")].map((p) => p.textContent).join("\n\n");
    await waitFor(() => {
      seen.push(read());
      expect(read()).toBe(text);
    }, { timeout: 3000, interval: 10 });
    for (const s of seen) expect(text.startsWith(s)).toBe(true);
    // It did not all land at once, and never as markup.
    expect(seen.some((s) => s.length < text.length)).toBe(true);
    expect(container.querySelectorAll(".live-text > p")).toHaveLength(2);
    expect(container.querySelector("i")).toBeNull();
  });

  it("takes an answer that started over off the page at once", async () => {
    const { container, rerender } = render(<LiveText text="נועה בנתה מגדל גבוה" />);
    await waitFor(() => expect(container.textContent).toBe("נועה בנתה מגדל גבוה"), { timeout: 3000 });
    rerender(<LiveText text="אחרת לגמרי, מההתחלה" />);
    expect(container.textContent).not.toContain("נועה");
    rerender(<LiveText text="" />);
    expect(container.querySelector(".live-text")).toBeNull();
  });

  it("shows the text as it comes when the system asks for less motion", () => {
    const was = window.matchMedia;
    window.matchMedia = ((q: string) => ({ matches: q.includes("reduce"), media: q, addEventListener: () => undefined, removeEventListener: () => undefined })) as unknown as typeof window.matchMedia;
    try {
      const { container } = render(<LiveText text="תמר שיחקה בבובות" />);
      expect(container.textContent).toBe("תמר שיחקה בבובות");
    } finally {
      window.matchMedia = was;
    }
  });
});

