import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { AppContext, type AppApi } from "../App";
import { status } from "../test/fixtures";
import { BackupReminder, RestoreFromBackup } from "./Backup";
import { daysAgo } from "../i18n/he";

describe("backup", () => {
  it("says how long ago in plain words, as the core says it (D-107)", () => {
    // The same table as `days_ago_reads_as_she_would_say_it` in dv-core `safety_net.rs`.
    const table: [number, string][] = [
      [0, "היום"], [-3, "היום"], [1, "אתמול"], [2, "לפני יומיים"], [3, "לפני 3 ימים"], [9, "לפני 9 ימים"], [120, "לפני 120 ימים"],
    ];
    for (const [days, words] of table) expect(daysAgo(days)).toBe(words);
  });

  it("restores on a new computer: file first (with its date), then the recovery kit", async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "choose_backup") return { file_name: "גיבוי.vaultbak", created_at: 1_790_683_200, same_vault: null };
      if (cmd === "restore_backup") return { unlocked: true };
      return null;
    });
    const restored = vi.fn();
    render(<RestoreFromBackup onRestored={restored} onBack={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: "בחירת קובץ הגיבוי…" }));
    expect(await screen.findByText("גיבוי.vaultbak")).toBeInTheDocument();
    expect(screen.getByText(/גיבוי מ-/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "יש לי ערכת שחזור מודפסת" }));
    fireEvent.change(screen.getByLabelText(/ערכת השחזור/), { target: { value: "AAAA-BBBB" } });
    fireEvent.click(screen.getByRole("button", { name: "שחזור ופתיחה" }));
    await vi.waitFor(() => expect(restored).toHaveBeenCalled());
    expect(calls.find(([c]) => c === "restore_backup")?.[1]).toMatchObject({ password: null, recoveryKey: "AAAA-BBBB" });
  });

  it("“×” on the reminder after a password change puts the line away for now, without the week's snooze", async () => {
    localStorage.clear();
    mockIPC((cmd) => {
      if (cmd === "backup_status")
        return { last_at: 1_790_683_200, days_since: 1, due: true, secret_changed: true, last_check_at: null, has_cases: true, auto: false };
      return null;
    });
    const app: AppApi = { status: status(), go: vi.fn(), refresh: vi.fn(async () => undefined), notify: vi.fn(), fail: (e) => e.message, lockNow: vi.fn(async () => undefined) };
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const user = userEvent.setup();
    render(
      <QueryClientProvider client={qc}>
        <AppContext.Provider value={app}><BackupReminder /></AppContext.Provider>
      </QueryClientProvider>,
    );
    expect(await screen.findByText(/הסיסמה הוחלפה אחרי הגיבוי האחרון/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^לא עכשיו/ }));
    await waitFor(() => expect(screen.queryByText(/הסיסמה הוחלפה אחרי הגיבוי האחרון/)).toBeNull());
    // Not the week's snooze: the old backup no longer opens, so the line is back next time.
    expect(localStorage.getItem("dv.backupSnoozedAt")).toBeNull();
  });
});
