import { expect, test, type Page } from "@playwright/test";

/** Öffnet eine Seite mit einem `set_settings`, das langsam ist wie eine träge Festplatte. */
async function open(page: Page, file: string, settings: object) {
  await page.route("**/src/App.tsx", (route) => route.fulfill({
    contentType: "application/javascript",
    body: `export { default } from "/src/pages/${file}.tsx";`,
  }));
  await page.addInitScript((initial) => {
    const w = window as any;
    let nextId = 0;
    w.saved = { ui_language: "de", ...initial };
    w.patches = [];
    w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
    w.__TAURI_INTERNALS__ = {
      transformCallback: () => ++nextId,
      invoke: async (command: string, args: any) => {
        if (command === "plugin:event|listen") return ++nextId;
        if (command === "get_settings") return w.saved;
        if (command === "list_microphones") return [];
        if (command === "set_settings") {
          w.patches.push(args.patch);
          await new Promise((r) => setTimeout(r, 400));
          if (w.fail) throw "Datenträger voll";
          w.saved = { ...w.saved, ...args.patch };
          return { settings: w.saved, shortcut_errors: [] };
        }
      },
    };
  }, settings);
  await page.goto("/");
}

const saved = (page: Page, key: string) => page.evaluate((k) => (window as any).saved[k], key);

test("Schnell nacheinander hinzugefügte Wörter bleiben alle erhalten", async ({ page }) => {
  await open(page, "Words", { custom_words: [], snippets: [] });
  const input = page.locator("input.input.wide");
  for (const word of ["Anna", "Bert", "Cora"]) {
    await input.fill(word);
    await input.press("Enter");
  }
  await expect(page.locator(".chip")).toHaveCount(3);
  await expect.poll(() => saved(page, "custom_words")).toEqual(["Anna", "Bert", "Cora"]);
});

test("Feld bearbeiten und sofort hinzufügen verliert die Bearbeitung nicht", async ({ page }) => {
  await open(page, "Words", { custom_words: [], snippets: [{ trigger: "alt", text: "x" }] });
  await page.locator("input.input:not(.wide)").fill("neu");
  await page.locator(".btn.small").click();
  await expect.poll(() => saved(page, "snippets")).toEqual([{ trigger: "neu", text: "x" }, { trigger: "", text: "" }]);
});

test("Schieberegler folgt sofort und speichert nicht jeden Zwischenwert", async ({ page }) => {
  await open(page, "Dictation", { sounds: true, sound_volume: 0.1, audio_ducking: false, activation: "toggle" });
  const slider = page.locator("input.slider").first();
  await slider.focus();
  for (let i = 0; i < 8; i++) await slider.press("ArrowRight");
  await expect(slider).toHaveValue("0.5", { timeout: 200 });
  await expect.poll(() => saved(page, "sound_volume")).toBe(0.5);
  await expect(slider).toHaveValue("0.5");
  expect(await page.evaluate(() => (window as any).patches.length)).toBeLessThan(8);
});

test("Schlägt das Speichern fehl, gilt wieder der gespeicherte Stand", async ({ page }) => {
  await open(page, "Words", { custom_words: ["Anna"], snippets: [] });
  await page.evaluate(() => { (window as any).fail = true; });
  const input = page.locator("input.input.wide");
  await input.fill("Bert");
  await input.press("Enter");
  await expect(page.locator(".chip")).toHaveCount(2);
  await expect(page.getByRole("alert")).toContainText("Datenträger voll");
  await expect(page.locator(".chip")).toHaveCount(1);
});
