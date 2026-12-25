import { expect, test } from "@playwright/test";
import { shortcutsOverlap } from "../src/lib/shortcut-capture";
import { calls, emit, installBackend, openApp, waitForListener } from "./support/backend";

test.describe("Fenster und Navigation", () => {
  test("Jede Seite beginnt oben, auch nach weitem Scrollen", async ({ page }) => {
    await openApp(page, {}, "Enhance");
    const content = page.locator("main.content");
    await content.evaluate((el) => el.scrollTo(0, 9999));
    expect(await content.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    await page.getByRole("navigation").getByRole("button", { name: "Modelle" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "Modelle" })).toBeVisible();
    expect(await content.evaluate((el) => el.scrollTop)).toBe(0);
  });

  test("Ein neues Fenster öffnet die Seite, die das Backend mitgibt", async ({ page }) => {
    await page.addInitScript(() => { (window as any).__WB_PAGE__ = "models"; });
    await openApp(page);
    await expect(page.getByRole("heading", { level: 1, name: "Modelle" })).toBeVisible();
  });

  test("Die Plakette bleibt, wenn sich ein anderes Meeting meldet", async ({ page }) => {
    await openApp(page);
    await waitForListener(page, "meeting-update");
    const badge = page.getByRole("navigation").getByText("läuft", { exact: true });
    await emit(page, "meeting-update", { id: "neu", status: "recording" });
    await expect(badge).toBeVisible();
    await emit(page, "meeting-update", { id: "alt", status: "done" });
    await expect(badge).toBeVisible();
    await emit(page, "meeting-update", { id: "neu", status: "processing" });
    await expect(badge).toHaveCount(0);
  });

  test("Der Vogel zeigt, dass Whisper Bird zuhört und arbeitet", async ({ page }) => {
    await openApp(page);
    await waitForListener(page, "dictation-status");
    await emit(page, "dictation-status", { status: "recording", mode: "plain" });
    await expect(page.getByRole("status").getByText("Ich höre zu …")).toBeVisible();
    await emit(page, "dictation-status", { status: "transcribing", mode: "plain" });
    await expect(page.locator(".dictate .bird")).toHaveClass(/peck/);
    await emit(page, "dictation-status", { status: "idle", mode: null });
    await expect(page.locator(".dictate .bird")).not.toHaveClass(/peck/);
  });

  test("Auf Englisch bleibt nichts deutsch", async ({ page }) => {
    await openApp(page, { settings: { ui_language: "en" } });
    await expect(page.getByText("local on Windows")).toBeVisible();
  });
});

test.describe("Einstellungen", () => {
  test("Standardaktionen fragen nach und erneuern auch die Felder", async ({ page }) => {
    await openApp(page, {}, "Text bearbeiten");
    const label = page.getByRole("textbox", { name: "Bezeichnung" }).first();
    await label.fill("Mein Stil");
    await label.blur();
    await page.getByRole("button", { name: "Standardaktionen" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Zurücksetzen" }).click();
    await expect(label).toHaveValue("Schreibstil verbessern");
    await label.focus();
    await label.blur();
    const patches = await calls(page, "set_settings");
    expect(patches.at(-1).patch.edit_actions[0].label).toBe("Schreibstil verbessern");
  });

  test("Eine geleerte Zielsprache zeigt wieder die gültige", async ({ page }) => {
    await openApp(page, {}, "Text bearbeiten");
    const target = page.getByRole("textbox", { name: "Zielsprache" });
    await target.fill("");
    await target.blur();
    await expect(target).toHaveValue("Englisch");
    expect(await calls(page, "set_settings")).toEqual([]);
  });

  test("Den CLI-Befehl nur anzusehen ändert die Vorlage nicht", async ({ page }) => {
    await openApp(page, { settings: { enhance_provider: "cli" } }, "Enhance");
    const command = page.getByRole("textbox", { name: "Befehl" });
    await command.focus();
    await command.blur();
    await expect(page.getByRole("combobox", { name: "Vorlage" })).toHaveValue("claude");
    await command.fill("claude -p --model sonnet");
    await command.blur();
    await expect(page.getByRole("combobox", { name: "Vorlage" })).toHaveValue("custom");
  });

  test("Ein Befehl mit Werkzeugen warnt und lässt sich absichern, das Modell bleibt", async ({ page }) => {
    await openApp(page, { settings: { enhance_provider: "cli", enhance_cli_preset: "custom", enhance_cli_command: "claude -p --model opus" } }, "Enhance");
    const command = page.getByRole("textbox", { name: "Befehl" });
    const secure = page.getByRole("button", { name: "Absichern" });
    for (const [open, safe] of [
      [null, 'claude -p --model opus --tools "" --strict-mcp-config'],
      ["codex.cmd exec -m gpt-5 -", /^codex exec .*--disable shell_tool.* -m gpt-5 -$/],
      ["gemini -m gemini-3-pro -p \" \"", /-m gemini-3-pro .*--policy no-tools\.toml/],
      ["copilot -s --model x", /--deny-tool=shell.* --model x$/],
    ] as const) {
      if (open) {
        await command.fill(open);
        await command.blur();
      }
      await secure.click();
      await expect(command).toHaveValue(safe);
      await expect(secure).toHaveCount(0);
    }
    // Eigene Programme kennt die App nicht: keine Warnung.
    await command.fill("mein-skript --schnell");
    await command.blur();
    await expect(secure).toHaveCount(0);
  });

  test("Der System-Prompt lässt sich leeren und neu schreiben", async ({ page }) => {
    await openApp(page, {}, "Enhance");
    const prompt = page.getByRole("textbox", { name: "System-Prompt" });
    await expect(prompt).toHaveValue("You are a dictation post-processor.");
    await prompt.fill("");
    await expect(prompt).toHaveValue("");
    await prompt.fill("Kurz fassen.");
    await prompt.blur();
    await page.getByRole("button", { name: "Standard wiederherstellen" }).click();
    await expect(prompt).toHaveValue("You are a dictation post-processor.");
  });

  test("Ein Fehler beim Entpacken der Laufzeit bleibt nicht unbemerkt", async ({ page }) => {
    await openApp(page, { db: { llama: { installed: false, running: false, downloading: false, size: 1 } } }, "Enhance");
    await waitForListener(page, "llama-installed");
    await emit(page, "llama-installed", { Err: "llama-server.exe fehlt im Archiv" });
    await expect(page.getByRole("alert")).toHaveText("llama-server.exe fehlt im Archiv");
  });

  test("Überschneidende Shortcuts gelten als vergeben", () => {
    expect(shortcutsOverlap("Ctrl+Shift+Space", "CtrlLeft+ShiftLeft+Space")).toBe(true);
    expect(shortcutsOverlap("CtrlLeft+Space", "CtrlLeft+Space")).toBe(true);
    expect(shortcutsOverlap("CtrlLeft+Space", "CtrlRight+Space")).toBe(false);
    expect(shortcutsOverlap("Ctrl+Space", "Ctrl+Shift+Space")).toBe(false);
    expect(shortcutsOverlap("Ctrl+Space", "Ctrl+E")).toBe(false);
    expect(shortcutsOverlap("CtrlRight", "Ctrl")).toBe(true);
    expect(shortcutsOverlap("", "")).toBe(false);
  });
});

test.describe("Modelle", () => {
  test("Fehlt das Diktatmodell, zeigt die Auswahl nicht still ein anderes", async ({ page }) => {
    await openApp(page, { settings: { asr_model: "geloescht" } }, "Modelle");
    const select = page.getByRole("combobox", { name: "Diktat" });
    await expect(select).toHaveValue("geloescht");
    await expect(select.locator("option:checked")).toHaveText("Modell nicht verfügbar");
  });

  test("Scheitert das Löschen, steht der Grund im Fenster", async ({ page }) => {
    await openApp(page, {}, "Modelle");
    await page.evaluate(() => { (window as any).fail.delete_model = "Datei wird verwendet"; });
    await page.getByRole("button", { name: "Löschen" }).first().click();
    await page.getByRole("dialog").getByRole("button", { name: "Löschen" }).click();
    await expect(page.getByRole("alert")).toContainText("Datei wird verwendet");
  });

  test("Die Einrichtung lässt sich während des Downloads abbrechen", async ({ page }) => {
    await openApp(page, { settings: { onboarding_done: false, asr_model: "remote" } });
    await waitForListener(page, "download-progress");
    await page.getByRole("button", { name: /Qwen3/ }).click();
    await page.getByRole("button", { name: "Herunterladen & loslegen" }).click();
    await page.getByRole("button", { name: "Abbrechen" }).click();
    expect(await calls(page, "cancel_download")).toEqual([{ id: "Qwen3-ASR-1.7B" }]);
    await emit(page, "download-progress", { id: "Qwen3-ASR-1.7B", downloaded: 0, total: 1, state: "cancelled", error: null });
    await expect(page.getByRole("heading", { name: "Modell wählen" })).toBeVisible();
  });
});

test.describe("Aufnahmen", () => {
  test("Kopieren nimmt den ganzen Text der Datei, nicht die Vorschau", async ({ page }) => {
    await openApp(page, {}, "Dateien");
    await page.getByRole("button", { name: "Kopieren" }).click();
    await expect.poll(() => calls(page, "copy_text")).toEqual([{ text: "Der vollständige Text der Aufnahme." }]);
  });

  test("Ein verschwundenes Meeting lässt sich verlassen", async ({ page }) => {
    await openApp(page, { db: { meetings: {} } }, "Meetings");
    await page.getByText("Produktrunde Januar").click();
    await expect(page.getByRole("alert")).toContainText("Meeting nicht gefunden");
    await page.getByRole("button", { name: "Alle Meetings" }).click();
    await expect(page.getByRole("button", { name: "Meeting starten" })).toBeVisible();
  });

  test("Esc verwirft einen neuen Sprechernamen, Enter speichert ihn einmal", async ({ page }) => {
    await openApp(page, {}, "Meetings");
    await page.getByText("Produktrunde Januar").click();
    const field = page.getByRole("textbox", { name: "Klicke auf einen Namen" });
    await page.getByRole("button", { name: "Tom", exact: true }).click();
    await field.fill("Unsinn");
    await field.press("Escape");
    await expect(page.getByRole("button", { name: "Tom", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Tom", exact: true }).click();
    await field.fill("Thomas");
    await field.press("Enter");
    await expect(page.getByRole("button", { name: "Thomas", exact: true })).toBeVisible();
    expect(await calls(page, "meeting_update")).toHaveLength(1);
  });

  test("Ein Meeting in der Auswertung zeigt keine laufende Aufnahme", async ({ page }) => {
    await openApp(page);
    await page.evaluate(() => {
      const { db } = window as any;
      const first = Object.values(db.meetings)[0] as any;
      first.status = "processing";
      db.meetingActive = first.id;
    });
    await page.getByRole("navigation").getByRole("button", { name: "Meetings" }).click();
    await expect(page.getByRole("button", { name: "Meeting starten" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Meeting beenden" })).toHaveCount(0);
  });

  test("Der Verlauf ist nach Tagen gruppiert und lädt nach", async ({ page }) => {
    const now = new Date().setHours(12, 0, 0, 0);
    const history = Array.from({ length: 150 }, (_, i) => ({
      id: i, created_at: now - (i < 3 ? 0 : 86_400_000), text: `Eintrag ${i}`, raw_text: "", source: "dictation", app: "Word",
      language: "de", duration_ms: 1000, words: 2, model: "m",
    }));
    await openApp(page, { db: { history } }, "Verlauf");
    await expect(page.getByRole("heading", { level: 2 })).toHaveText(["Heute", "Gestern"]);
    await expect(page.locator(".entry")).toHaveCount(100);
    await page.getByRole("button", { name: "Mehr laden" }).click();
    await expect(page.locator(".entry")).toHaveCount(150);
    await expect(page.getByRole("button", { name: "Mehr laden" })).toHaveCount(0);

    await page.getByRole("searchbox").fill("gibt es nicht");
    await page.getByRole("button", { name: "Filter zurücksetzen" }).click();
    await expect(page.locator(".entry")).toHaveCount(150);
  });

  test("Eine langsame ältere Suche überschreibt die neuere nicht", async ({ page }) => {
    await openApp(page, {}, "Verlauf");
    await expect(page.locator(".entry").first()).toBeVisible();
    await page.evaluate(() => {
      const w = window as any;
      const invoke = w.__TAURI_INTERNALS__.invoke;
      w.__TAURI_INTERNALS__.invoke = async (command: string, args: any) => {
        const result = await invoke(command, args);
        if (command === "history_query" && args.query.search === "Test") await new Promise((r) => setTimeout(r, 600));
        return result;
      };
    });
    const search = page.getByRole("searchbox");
    await search.fill("Test");
    await page.waitForTimeout(250);
    await search.fill("Refactor");
    await page.waitForTimeout(900);
    await expect(page.locator(".entry")).toHaveCount(1);
    await expect(page.locator(".entry")).toContainText("Refactor");
  });
});

test.describe("Menü „Text bearbeiten“", () => {
  const session = { selection: "Erster Text", app: "Word", actions: [{ id: "shorten", label: "Kürzen", instruction: "shorter" }], translate_target: "" };

  test.beforeEach(async ({ page }) => {
    await installBackend(page);
    await page.goto("/editmenu.html");
    await waitForListener(page, "editmenu-voice");
    // Antworten der KI kommen, wenn der Test sie freigibt.
    await page.evaluate(() => {
      const w = window as any;
      const invoke = w.__TAURI_INTERNALS__.invoke;
      w.pending = [];
      w.__TAURI_INTERNALS__.invoke = (command: string, args: any) =>
        command === "editmenu_run"
          ? (invoke(command, args), new Promise((resolve, reject) => w.pending.push({ resolve, reject })))
          : invoke(command, args);
    });
    await emit(page, "editmenu-open", session);
  });

  test("Eine späte Antwort landet nicht in der nächsten Sitzung", async ({ page }) => {
    await page.getByRole("button", { name: "Kürzen" }).click();
    await expect(page.getByText("Schreibe …")).toBeVisible();
    await emit(page, "editmenu-open", { ...session, selection: "Zweiter Text" });
    await page.evaluate(() => (window as any).pending[0].resolve("Antwort zum ersten Text"));
    await page.waitForTimeout(100);
    await expect(page.getByText("Zweiter Text")).toBeVisible();
    await expect(page.locator(".em-result")).toHaveCount(0);
  });

  test("Nochmal zeigt Fortschritt und Fehler neben dem Ergebnis", async ({ page }) => {
    await page.getByRole("button", { name: "Kürzen" }).click();
    await page.evaluate(() => (window as any).pending[0].resolve("Kurz."));
    await expect(page.locator(".em-result")).toHaveValue("Kurz.");
    await page.getByRole("button", { name: "Nochmal" }).click();
    await expect(page.getByRole("button", { name: "Ersetzen" })).toBeDisabled();
    await page.evaluate(() => (window as any).pending[1].reject("Zeitüberschreitung"));
    await expect(page.getByRole("alert")).toHaveText("Zeitüberschreitung");
    await expect(page.locator(".em-result")).toHaveValue("Kurz.");
  });

  test("Enter auf einem Knopf drückt diesen Knopf", async ({ page }) => {
    await page.getByRole("button", { name: "Kürzen" }).click();
    await page.evaluate(() => (window as any).pending[0].resolve("Kurz."));
    await page.getByRole("button", { name: "Kopieren" }).press("Enter");
    await expect.poll(() => calls(page, "editmenu_copy")).toEqual([{ text: "Kurz." }]);
    expect(await calls(page, "editmenu_apply")).toEqual([]);
  });

  test("Kommt keine Sprache an, hört das Mikrofon sichtbar auf", async ({ page }) => {
    const mic = page.getByRole("button", { name: "Anweisung sprechen" });
    await mic.click();
    await expect(mic).toHaveAttribute("aria-pressed", "true");
    await emit(page, "editmenu-voice", "");
    await expect(mic).toHaveAttribute("aria-pressed", "false");
    await emit(page, "editmenu-voice", "auf Englisch");
    await expect.poll(() => calls(page, "editmenu_run")).toEqual([{ instruction: "auf Englisch" }]);
  });
});

test("Nach dem Loslassen außerhalb klebt das Floating Icon nicht am Zeiger", async ({ page }) => {
  await installBackend(page);
  await page.goto("/overlay.html");
  const bubble = page.locator(".bubble");
  await expect(bubble).toBeVisible();
  await bubble.dispatchEvent("mousedown", { button: 0, buttons: 1, screenX: 10, screenY: 10 });
  await bubble.dispatchEvent("mousemove", { buttons: 0, screenX: 60, screenY: 60 });
  expect(await calls(page, "plugin:window|start_dragging")).toEqual([]);
  await bubble.dispatchEvent("mousedown", { button: 0, buttons: 1, screenX: 10, screenY: 10 });
  await bubble.dispatchEvent("mousemove", { buttons: 1, screenX: 60, screenY: 60 });
  await expect.poll(() => calls(page, "plugin:window|start_dragging")).toHaveLength(1);
});
