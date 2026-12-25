// Bildschirmfotos für die README: die echte Oberfläche mit Beispieldaten aus
// tests/support/backend.ts, gerahmt wie ein Fenster, als WebP nach docs/readme.
// Aufruf: bun run shots
//
// Die App nutzt Segoe UI. Wo die Schrift fehlt (Linux), ersetzt README_FONT sie durch
// eine andere, z. B. README_FONT=/pfad/zu/Inter.woff2.
import { test, type Browser, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { emit, installBackend, openApp, waitForListener } from "../tests/support/backend";

const out = join(dirname(fileURLToPath(import.meta.url)), "..", "docs", "readme");
const SCALE = 2;
/** Fester Zeitpunkt, damit ein neuer Lauf nicht jedes Bild ändert: ein Dienstagnachmittag. */
const NOW = new Date(2026, 0, 20, 15, 12).getTime();

const font = process.env.README_FONT
  ? `@font-face{font-family:README;src:url(data:font/woff2;base64,${readFileSync(process.env.README_FONT).toString("base64")});font-weight:100 900}
     :root{--font-display:README!important;--font-body:README!important}`
  : "";

async function open(browser: Browser, width: number, height: number): Promise<Page> {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: SCALE, reducedMotion: "reduce", locale: "de-DE" });
  const page = await context.newPage();
  await page.clock.setFixedTime(NOW);
  return page;
}

async function snap(page: Page): Promise<string> {
  await page.addStyleTag({ content: font });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  const png = await page.screenshot({ omitBackground: true });
  await page.context().close();
  return `data:image/png;base64,${png.toString("base64")}`;
}

/** Ein Fenster mit Titelleiste in den Farben der App (lib.rs: style_title_bar). */
const frame = (src: string, width: number, style = "") => `
  <figure class="window" style="width:${width}px;${style}">
    <figcaption>Whisper Bird<i></i></figcaption>
    <img src="${src}">
  </figure>`;

/** Setzt die Bilder zusammen, auf durchsichtigem Grund für helle und dunkle Seiten. */
async function compose(browser: Browser, name: string, width: number, height: number, html: string) {
  const page = await open(browser, width, height);
  await page.setContent(`<style>
    ${font}
    :root { font-family: README, "Segoe UI", system-ui, sans-serif; }
    body { margin: 0; position: relative; width: ${width}px; height: ${height}px; }
    figure { margin: 0; }
    img { display: block; width: 100%; }
    .window { position: absolute; overflow: hidden; border-radius: 12px; background: #142227; box-shadow: 0 0 0 1px #35474e, 0 6px 18px rgb(8 20 26 / 0.28); }
    figcaption { position: relative; padding: 9px 16px; color: #d2cdc2; font-size: 12px; line-height: 16px; }
    /* Minimieren, Maximieren, Schließen */
    figcaption i { position: absolute; top: 12px; right: 16px; width: 92px; height: 10px;
      background: url("data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="92" height="10" fill="none" stroke="#a0b2b4"><path d="M0 5.5h10M41.5.5h9v9h-9zM82 .5l9 9m0-9l-9 9"/></svg>')}"); }
    .float { position: absolute; filter: drop-shadow(0 6px 12px rgb(8 20 26 / 0.4)); }
  </style>${html}`);
  await page.waitForTimeout(200);
  const png = await page.screenshot({ omitBackground: true });
  await page.context().close();
  await sharp(png).webp({ quality: 88, alphaQuality: 100, effort: 6 }).toFile(join(out, `${name}.webp`));
}

async function app(browser: Browser, nav: string, height: number, prepare?: (page: Page) => Promise<unknown>) {
  const page = await open(browser, 1100, height);
  await openApp(page, { now: NOW }, nav);
  await prepare?.(page);
  return snap(page);
}

async function pill(browser: Browser, state: object, width = 280) {
  const page = await open(browser, width, 64);
  await installBackend(page);
  await page.goto("/overlay.html");
  await waitForListener(page, "meeting-update");
  await emit(page, "overlay-state", { message: null, enhance: false, progress: null, floating: true, ...state });
  // Sieben Sekunden später: Der Zähler der Pille läuft weiter.
  await page.clock.setFixedTime(NOW + 7000);
  for (let i = 0; i < 24; i++) await emit(page, "audio-level", 0.15 + 0.75 * Math.abs(Math.sin(i * 0.9) * Math.cos(i * 0.37)));
  return snap(page);
}

async function editMenu(browser: Browser) {
  const page = await open(browser, 600, 470);
  await installBackend(page);
  await page.goto("/editmenu.html");
  await waitForListener(page, "editmenu-selection");
  const actions = await page.evaluate(() => (window as any).settings.edit_actions);
  await emit(page, "editmenu-open", {
    selection: "Whisper Bird macht aus Sprache Text und zwar in jeder App wo man gerade ist.",
    app: "Word", actions, translate_target: "Englisch",
  });
  await page.getByRole("button", { name: "Schreibstil verbessern" }).hover();
  return snap(page);
}

test("Übersicht mit Overlay", async ({ browser }) => {
  const home = await app(browser, "Übersicht", 760, async (page) => {
    await emit(page, "dictation-status", { status: "recording", mode: "enhance" });
    await page.getByRole("textbox", { name: "Ausprobieren" }).fill("Hallo Jana, passt dir Donnerstag um zehn?");
  });
  const recording = await pill(browser, { phase: "recording", enhance: true });
  await compose(browser, "app", 1180, 900, `${frame(home, 1100, "left:40px;top:20px")}
    <img class="float" src="${recording}" style="width:420px;left:380px;top:796px">`);
});

test("Text bearbeiten, Verlauf, Meeting, Statistiken", async ({ browser }) => {
  test.slow();
  const menu = await editMenu(browser);
  await compose(browser, "bearbeiten", 660, 520, `<img class="float" src="${menu}" style="width:600px;left:30px;top:18px">`);
  const shots: [string, string, ((page: Page) => Promise<unknown>)?][] = [
    ["verlauf", "Verlauf"],
    ["meeting", "Meetings", (page) => page.getByText("Produktrunde Januar").click()],
    ["statistik", "Statistiken"],
  ];
  for (const [name, nav, prepare] of shots) {
    await compose(browser, name, 1140, 800, frame(await app(browser, nav, 720, prepare), 1100, "left:20px;top:12px"));
  }
});

test("Die Pille in ihren Zuständen", async ({ browser }) => {
  const states = [
    await pill(browser, { phase: "recording" }),
    await pill(browser, { phase: "transcribing" }),
    await pill(browser, { phase: "enhancing", enhance: true }),
    await pill(browser, { phase: "done", enhance: true }, 160),
  ];
  const widths = [280, 280, 280, 160];
  let left = 20;
  const html = states.map((src, i) => {
    const img = `<img class="float" src="${src}" style="width:${widths[i]}px;left:${left}px;top:8px">`;
    left += widths[i] + 16;
    return img;
  });
  await compose(browser, "pille", left + 4, 84, html.join(""));
});
