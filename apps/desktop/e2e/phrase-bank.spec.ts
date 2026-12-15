// Her fixed wording by clinical decision (D-227), what is primary (D-229) and the emotional
// evaluation as a report of its own (D-228), in the browser preview. All people are invented.
import { expect, test } from "@playwright/test";
import { expectAccessible, stage, unlock } from "./helpers";

test("a decision picked beside the DSM section goes into it as her own paragraph", async ({ page }) => {
  await unlock(page);
  await page.getByRole("button", { name: /בתיק של נועם$/ }).click();
  const report = page.getByRole("article", { name: "הדוח, כמו בקובץ" });
  await expect(report).toBeVisible();
  await page.getByRole("button", { name: /^אבחנה על-פי DSM-5/ }).click();
  const bank = page.locator("details.phrase-bank");
  await bank.locator("summary").click();
  await bank.getByLabel("ההכרעה").selectOption({ index: 1 });
  // The wording is shown before it goes in.
  await expect(bank.locator(".bank-sentence")).toHaveCount(1);
  await expectAccessible(page, "details.phrase-bank");
  const sentence = (await bank.locator(".bank-sentence").innerText()).trim();
  await bank.getByRole("button", { name: "להוסיף לסעיף (1)" }).click();
  await expect(page.getByText("פסקה אחת נוספה לסעיף.")).toBeVisible();
  await expect(report).toContainText(sentence);
  // What is primary is hers, beside the summary.
  await page.getByRole("button", { name: /^סיכום/ }).click();
  const axis = page.getByLabel("מה ראשוני ומה משני, כפי שקבעת");
  await axis.selectOption("communication");
  await expect(axis).toHaveValue("communication");
  await expectAccessible(page);
});

test("an emotional evaluation is opened as a report of its own", async ({ page }) => {
  await unlock(page);
  await page.getByRole("button", { name: "+ תיק חדש" }).click();
  const dialog = page.getByRole("dialog", { name: "תיק חדש" });
  await dialog.locator("#name-0").fill("תמר בדויה");
  await dialog.getByRole("radio", { name: "הערכה רגשית" }).check();
  await expectAccessible(page, "[role=dialog]");
  await dialog.getByRole("checkbox", { name: /ההורים חתמו על הסכמה/ }).check();
  await dialog.getByRole("button", { name: "פתיחת התיק" }).click();
  await expect(dialog).toBeHidden();
  await stage(page, /כתיבה/).click();
  const report = page.getByRole("article", { name: "הדוח, כמו בקובץ" });
  await expect(report.getByRole("heading", { name: "דוח הערכה רגשית" })).toBeVisible();
  await expect(report.getByRole("heading", { name: "תצפית משפחתית" })).toBeVisible();
  await expect(report.getByRole("heading", { name: /DSM/ })).toHaveCount(0);
  await expect(report.getByRole("heading", { name: "כלי האבחון" })).toHaveCount(0);
});
