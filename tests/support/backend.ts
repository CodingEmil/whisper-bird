import { expect, type Page } from "@playwright/test";

/**
 * Nachgebaute Tauri-Brücke mit Beispieldaten: ganze App im Browser, ohne Backend.
 * Genutzt von den UI-Tests und von den Bildschirmfotos der README (scripts/readme-shots.ts).
 *
 * Im Browser stehen danach bereit:
 *   calls            alle Aufrufe als { command, args }
 *   emit(name, x)    ein Event des Backends
 *   db               die Daten, veränderbar
 *   fail[command]    Fehlermeldung, mit der ein Befehl scheitern soll
 */
export interface BackendOptions {
  settings?: Record<string, unknown>;
  /** Einzelne Datensätze ersetzen, z. B. { history: [] }. */
  db?: Record<string, unknown>;
  platform?: string;
  /** Fester „Jetzt“-Zeitpunkt der Beispieldaten. */
  now?: number;
}

const settings = {
  ui_language: "de",
  onboarding_done: true,
  asr_model: "parakeet-ultra",
  asr_remote_url: "",
  asr_remote_key: "",
  asr_remote_model: "whisper-1",
  meeting_asr_model: "cohere-transcribe-2.0",
  language: "auto",
  activation: "hybrid",
  shortcut_dictate: "Ctrl+Shift+Space",
  shortcut_dictate_enhance: "Ctrl+Opt+Space",
  shortcut_edit: "Ctrl+Shift+E",
  shortcut_meeting: "",
  microphone: null,
  accelerator: "auto",
  unload_after_min: 0,
  show_floating_icon: true,
  floating_pos: null,
  overlay_position: "bottom_center",
  sounds: true,
  sound_volume: 0.5,
  audio_ducking: true,
  ducking_level: 0.3,
  paste_method: "clipboard",
  copy_to_clipboard: false,
  trailing_space: true,
  auto_enter_apps: ["slack.exe"],
  custom_words: ["Whisper Bird", "Kubernetes", "Jana Köhler", "Tauri"],
  snippets: [{ trigger: "meine signatur", text: "Viele Grüße\nJana" }],
  remove_fillers: true,
  enhance_mode: "second_shortcut",
  enhance_provider: "local",
  enhance_local_model: "gemma-4-e4b",
  enhance_unload_after_min: 5,
  enhance_cli_preset: "claude",
  enhance_cli_command: "claude -p --model haiku",
  enhance_api_base_url: "http://localhost:11434/v1",
  enhance_api_key: "",
  enhance_api_model: "gemma4:e4b",
  enhance_system_prompt: "",
  enhance_timeout_sec: 30,
  edit_actions: [
    { id: "improve", label: "Schreibstil verbessern", instruction: "Improve the writing." },
    { id: "grammar", label: "Rechtschreibung & Grammatik", instruction: "Fix spelling and grammar." },
    { id: "shorten", label: "Kürzen", instruction: "Make the text shorter." },
    { id: "professional", label: "Professioneller", instruction: "Use a business tone." },
    { id: "bullets", label: "Stichpunkte", instruction: "Convert to a bullet list." },
    { id: "translate", label: "Übersetzen", instruction: "Translate into {target}." },
  ],
  translate_target: "Englisch",
  edit_menu_stays_open: true,
  history_limit: 1000,
  meeting_source: "both",
  meeting_auto_notes: true,
  file_output_dir: null,
  autostart: true,
  start_hidden: false,
  check_updates: true,
  last_version: "0.2.8",
  debug_logging: false,
};

const model = (id: string, name: string, kind: string, size: number, de: string, extra = {}) => ({
  id, name, kind, size, description_de: de, description_en: de, family: "", languages: [], speed: 3, accuracy: 3,
  recommended: false, installed: false, downloading: false, ...extra,
});

function sampleData(now: number) {
  const min = 60_000;
  const day = 24 * 60 * min;
  const isoDay = (ms: number) => {
    const d = new Date(ms);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  };
  const entry = (id: number, ago: number, source: string, app: string, text: string, extra = {}) => ({
    id, created_at: now - ago, text, raw_text: text, source, app, language: "de", duration_ms: 9_000,
    words: text.split(/\s+/).length, model: "parakeet-ultra", ...extra,
  });
  const perDay = [420, 610, 180, 0, 0, 760, 890, 540, 1020, 670, 120, 0, 810, 930, 1180, 720, 640, 0, 90, 880, 1040, 760, 1310, 590, 0, 60, 940, 1220, 1090, 680];
  const meeting = {
    id: "2026-01-15_10-00-00_000",
    title: "Produktrunde Januar",
    created_at: now - 3 * 60 * min,
    duration_ms: 31 * min,
    source: "both",
    status: "done",
    diarized: true,
    error: null,
    speakers: ["Ich", "Tom", "Aylin"],
    segments: [
      { start_ms: 0, end_ms: 6000, speaker: 0, text: "Guten Morgen zusammen. Heute geht es um den Zeitplan für die neue Version." },
      { start_ms: 6500, end_ms: 14000, speaker: 1, text: "Die Tests sind durch. Offen ist nur noch die Anleitung für den Mac." },
      { start_ms: 14500, end_ms: 22000, speaker: 2, text: "Die übernehme ich. Bis Donnerstag habe ich einen Entwurf." },
      { start_ms: 22500, end_ms: 28000, speaker: 0, text: "Perfekt, dann veröffentlichen wir am Freitag." },
    ],
    notes: "## Zusammenfassung\nDie neue Version ist getestet. Es fehlt nur noch die **Mac-Anleitung**.\n\n## Entscheidungen\n- Veröffentlichung am Freitag\n\n## Aufgaben\n- [ ] Aylin: Entwurf der Mac-Anleitung bis Donnerstag\n- [x] Tom: Tests abschließen",
  };
  const summary = (m: any) => ({
    id: m.id, title: m.title, created_at: m.created_at, duration_ms: m.duration_ms, status: m.status,
    speakers: m.speakers.length, preview: m.segments.map((s: any) => s.text).join(" ").slice(0, 160),
  });
  const older = { ...meeting, id: "2026-01-14_14-00-00_000", title: "Kundengespräch Nordlicht", created_at: now - day - 2 * 60 * min, duration_ms: 47 * min, speakers: ["Ich", "Sprecher 1"] };
  return {
    models: [
      model("parakeet-ultra", "Parakeet Ultra", "asr", 740_363_168, "Der schnelle Standard. 25 europäische Sprachen, genauer als Parakeet v3.", { speed: 5, accuracy: 5, recommended: true, installed: true, languages: Array(25).fill("de") }),
      model("cohere-transcribe-2.0", "Cohere Transcribe 2", "asr", 2_352_361_856, "Am genauesten, auch auf Deutsch. 14 Sprachen. Braucht eine GPU, ideal für Meetings und Dateien.", { speed: 2, accuracy: 5, installed: true, languages: Array(14).fill("de") }),
      model("Qwen3-ASR-1.7B", "Qwen3-ASR 1.7B", "asr", 2_185_030_624, "Sehr genau. 30 Sprachen inkl. Chinesisch, Japanisch, Koreanisch.", { speed: 2, accuracy: 5, languages: Array(30).fill("de") }),
      model("whisper-large-v3-turbo", "Whisper Large v3 Turbo", "asr", 886_381_760, "Rund 100 Sprachen, genau. Mit GPU flott.", { speed: 3, accuracy: 4, languages: Array(99).fill("de") }),
      model("silero-vad-v6.2", "Silero VAD", "vad", 1_241_056, "Erkennt Sprache und Pausen (für Dateien und Meetings).", { installed: true }),
      model("nemotron-3-diarization", "Nemotron 3 (Sprechererkennung)", "diarize", 108_664_384, "Erkennt bis zu 8 Sprecher in Meetings.", { installed: true }),
      model("gemma-4-e4b", "Gemma 4 E4B", "llm", 4_590_807_392, "Empfohlen für Enhance. Sehr gute Texte, schnell auf der GPU.", { recommended: true, installed: true }),
      model("gemma-4-e2b", "Gemma 4 E2B", "llm", 2_841_481_184, "Kleiner und schneller, für Rechner ohne starke GPU."),
    ],
    history: [
      entry(1, 4 * min, "enhanced", "Outlook", "Hallo Tom,\n\npasst dir Donnerstag um 10 Uhr? Ich bringe die Unterlagen mit.\n\nViele Grüße\nJana", { raw_text: "hallo tom äh passt dir mittwoch nein donnerstag um zehn ich bringe die unterlagen mit" }),
      entry(2, 26 * min, "dictation", "Slack", "Die Tests sind durch, ich kümmere mich jetzt um die Anleitung."),
      entry(3, 70 * min, "edit", "Word", "Whisper Bird verwandelt Sprache in Text, direkt in der App, in der du gerade arbeitest.", { duration_ms: 0, language: null, model: "", raw_text: "Whisper Bird macht aus Sprache Text und zwar in jeder App wo man gerade ist." }),
      entry(4, 3 * 60 * min, "meeting", "Produktrunde Januar", "Ich: Guten Morgen zusammen. Heute geht es um den Zeitplan für die neue Version.", { raw_text: "", duration_ms: 31 * min, model: "cohere-transcribe-2.0" }),
      entry(5, day + 5 * 60 * min, "dictation", "VS Code", "Refactor the settings loader so a single broken field no longer resets everything.", { language: "en" }),
    ],
    stats: {
      count: 1284, duration_ms: 9.4 * 60 * min, words: 74_260, enhanced: 512, edits: 96, files: 23, meetings: 17,
      languages: [
        { language: "de", count: 1010, words: 58_000 },
        { language: "en", count: 231, words: 13_900 },
        { language: "fr", count: 43, words: 2_360 },
      ],
      days: perDay.map((words, i) => ({ day: isoDay(now - (29 - i) * day), words, count: Math.round(words / 55) })).filter((d) => d.words),
      first_use: now - 160 * day,
    },
    mics: [{ id: "usb", name: "USB-Mikrofon", is_default: true }],
    info: { version: "0.2.8", data_dir: "", models_dir: "", log_dir: "", devices: ["AMD Radeon RX 7800 XT (Vulkan)"], asr_loaded: "parakeet-ultra" },
    llama: { installed: true, running: false, downloading: false, size: 32_126_995 },
    files: [
      { id: 1, path: "C:\\Audio\\Interview.m4a", name: "Interview.m4a", status: "done", progress: 1, output: "C:\\Audio\\Interview.txt", error: null, preview: "Wie sind Sie auf die Idee gekommen? Eigentlich beim Spazierengehen. Ich wollte Gedanken festhalten, ohne stehen zu bleiben." },
      { id: 2, path: "C:\\Audio\\Vorlesung 04.mp4", name: "Vorlesung 04.mp4", status: "transcribing", progress: 0.62, output: null, error: null, preview: null },
      { id: 3, path: "C:\\Audio\\Sprachnotiz.ogg", name: "Sprachnotiz.ogg", status: "queued", progress: 0, output: null, error: null, preview: null },
    ],
    fileText: "Der vollständige Text der Aufnahme.",
    meetings: { [meeting.id]: meeting, [older.id]: older },
    meetingList: [summary(meeting), summary(older)],
    meetingActive: null as string | null,
    update: {
      current: "0.2.8", latest: null, url: null, installable: false, ready: false, installing: false, checking: false,
      checked_at: now - 20 * min, error: null, just_updated: false, notes: [],
    },
    permissions: { required: false, accessibility: true, microphone: "granted" },
    systemPrompt: "You are a dictation post-processor.",
    editActions: settings.edit_actions,
  };
}

/** Vor `page.goto` aufrufen. */
export async function installBackend(page: Page, options: BackendOptions = {}) {
  const now = options.now ?? Date.now();
  await page.addInitScript(
    ({ settings, db, platform }) => {
      const w = window as any;
      if (platform) w.__WB_PLATFORM__ = platform;
      let nextId = 0;
      const callbacks: Record<number, (e: unknown) => void> = {};
      const listeners: Record<string, number[]> = {};
      w.settings = settings;
      w.db = db;
      w.calls = [];
      w.fail = {};
      const page = (q: any) => {
        const needle = (q.search ?? "").toLowerCase();
        return db.history
          .filter((e: any) => (!q.source || e.source === q.source) && e.text.toLowerCase().includes(needle))
          .slice(q.offset ?? 0, (q.offset ?? 0) + (q.limit ?? 200));
      };
      const commands: Record<string, (a: any) => unknown> = {
        get_settings: () => ({ ...w.settings }),
        set_settings: ({ patch }) => {
          w.settings = { ...w.settings, ...patch };
          return { settings: { ...w.settings }, shortcut_errors: [] };
        },
        default_system_prompt: () => db.systemPrompt,
        default_edit_actions: () => structuredClone(db.editActions),
        app_info: () => db.info,
        permissions_status: () => db.permissions,
        list_models: () => structuredClone(db.models),
        list_microphones: () => db.mics,
        llama_status: () => db.llama,
        history_query: ({ query }) => page(query),
        history_delete: ({ id }) => void (db.history = db.history.filter((e: any) => e.id !== id)),
        history_clear: () => void (db.history = []),
        stats: () => db.stats,
        files_list: () => db.files,
        files_text: () => db.fileText,
        meeting_list: () => db.meetingList,
        meeting_active: () => db.meetingActive,
        meeting_get: ({ id }) => {
          if (!db.meetings[id]) throw "Meeting nicht gefunden";
          return db.meetings[id];
        },
        meeting_update: ({ id, title, speakers }) => {
          db.meetings[id] = { ...db.meetings[id], ...(title && { title }), ...(speakers && { speakers }) };
          return db.meetings[id];
        },
        update_status: () => db.update,
        update_check: () => db.update,
      };
      // Abmelden muss wirken: React meldet im Strict Mode jeden Listener an, ab und wieder an.
      w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: (event: string, id: number) => {
          listeners[event] = (listeners[event] ?? []).filter((x) => x !== id);
        },
      };
      w.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
        transformCallback: (cb: (e: unknown) => void) => {
          callbacks[++nextId] = cb;
          return nextId;
        },
        invoke: async (command: string, args: any) => {
          if (command === "plugin:event|listen") {
            (listeners[args.event] ??= []).push(args.handler);
            return args.handler;
          }
          w.calls.push({ command, args });
          if (w.fail[command]) throw w.fail[command];
          return commands[command]?.(args) ?? null;
        },
      };
      w.hasListener = (event: string) => !!listeners[event]?.length;
      w.emit = (event: string, payload: unknown) => (listeners[event] ?? []).forEach((id) => callbacks[id]({ event, id, payload }));
    },
    {
      settings: { ...settings, ...options.settings } as any,
      db: { ...sampleData(now), ...options.db } as any,
      platform: options.platform,
    },
  );
}

/** Ganze App öffnen, optional auf einer Seite der Navigation. */
export async function openApp(page: Page, options: BackendOptions = {}, nav?: string) {
  await installBackend(page, options);
  await page.goto("/");
  if (nav) await page.getByRole("navigation").getByRole("button", { name: nav, exact: true }).click();
}

export const emit = (page: Page, event: string, payload: unknown) =>
  page.evaluate(([event, payload]) => (window as any).emit(event, payload), [event, payload] as const);

export const calls = (page: Page, command: string) =>
  page.evaluate((c) => (window as any).calls.filter((x: any) => x.command === c).map((x: any) => x.args) as any[], command);

export const waitForListener = (page: Page, event: string) =>
  expect.poll(() => page.evaluate((e) => (window as any).hasListener(e), event)).toBe(true);
