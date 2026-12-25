import { useEffect, useState } from "react";
import { AlertTriangle, Check, Download, FlaskConical, LoaderCircle, RotateCcw, ShieldAlert } from "lucide-react";
import { api, formatBytes, type DownloadProgress, type EnhanceMode, type EnhanceProvider, type LlamaStatus } from "../lib/api";
import { Card, DraftInput, DraftTextarea, Progress, Row, Segmented, Select, useApp, useEvent } from "../lib/app";
import { ModelRow, useModels } from "./Models";

// Ohne Werkzeuge, siehe src-tauri/src/enhance/cli.rs. Ein Test vergleicht beide Listen.
const CLI_PRESETS: Record<string, string> = {
  claude: 'claude -p --model haiku --tools "" --strict-mcp-config',
  codex: 'codex exec --skip-git-repo-check --ignore-user-config --sandbox read-only --disable shell_tool --disable view_image --disable image_generation --disable apps --disable plugins -c web_search=disabled -',
  gemini: 'gemini --skip-trust -m gemini-2.5-flash -e none --policy no-tools.toml -p " "',
  pi: 'pi -p --no-session --no-tools',
  copilot: 'copilot -s --no-ask-user --available-tools="" --disable-builtin-mcps --deny-tool=shell --deny-tool=write --deny-tool=read --deny-tool=url --deny-tool=memory',
};

/** Ohne eine dieser Optionen darf die KI Werkzeuge benutzen, etwa Dateien lesen. */
const RESTRICTION: Record<string, RegExp> = {
  claude: /--tools[ =](""|''|" "|')/,
  codex: /--disable[ =]shell_tool/,
  gemini: /--policy[ =]/,
  pi: /(^|\s)(--no-tools|-nt)(\s|$)/,
  copilot: /--available-tools=(""|'')|--deny-tool/,
};

/** Programmname im Befehl, auch mit Pfad und Endung: „C:\\…\\claude.cmd“ → „claude“. */
function cliName(command: string): string {
  const program = command.trim().match(/^"([^"]+)"|^\S+/);
  return (program?.[1] ?? program?.[0] ?? "").split(/[\\/]/).pop()!.toLowerCase().replace(/\.(exe|cmd|bat|ps1)$/, "");
}

/** Bekannte KI-CLI, deren angepasster Befehl Werkzeuge zulässt? */
function allowsTools(command: string): boolean {
  const restriction = RESTRICTION[cliName(command)];
  return !!restriction && !restriction.test(command);
}

/** Die abgesicherte Vorlage dieser CLI, mit dem Modell aus dem bisherigen Befehl. */
function secureCommand(command: string): string {
  const cli = cliName(command);
  const preset = CLI_PRESETS[cli];
  const model = command.match(/(?:^|\s)(?:--model|-m)[ =]("[^"]+"|\S+)/)?.[1];
  if (!model) return preset;
  if (/\s(--model|-m) \S+/.test(preset)) return preset.replace(/(\s(?:--model|-m) )\S+/, (_, flag) => flag + model);
  // Codex liest die Eingabe über das „-“ am Ende: Das Modell gehört davor.
  return preset.endsWith(" -") ? `${preset.slice(0, -2)} ${MODEL_FLAG[cli]} ${model} -` : `${preset} ${MODEL_FLAG[cli]} ${model}`;
}

/** Modell-Option je CLI, nach dem Programmnamen im Befehl – gilt auch, wenn der Befehl angepasst wurde. */
const MODEL_FLAG: Record<string, string> = { claude: "--model", codex: "-m", gemini: "-m", pi: "--model", copilot: "--model" };

export default function Enhance() {
  const { t, settings: s, update, report } = useApp();
  const { models, progress, refresh } = useModels();
  const [llama, setLlama] = useState<LlamaStatus | null>(null);
  const [llamaProgress, setLlamaProgress] = useState<DownloadProgress | null>(null);
  const [unpackError, setUnpackError] = useState<string | null>(null);
  const [defaultPrompt, setDefaultPrompt] = useState("");
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ ok: boolean; text: string } | null>(null);

  const modelFlag = MODEL_FLAG[cliName(s.enhance_cli_command)];
  const commandHint = modelFlag ? `${t("enh.command_hint")} ${t("enh.model_hint", { flag: modelFlag })}` : t("enh.command_hint");

  const refreshLlama = () => api.llamaStatus().then(setLlama);
  useEffect(() => {
    refreshLlama();
    api.defaultSystemPrompt().then(setDefaultPrompt);
  }, []);
  useEvent<DownloadProgress>("download-progress", (p) => {
    if (p.id === "llama-server") setLlamaProgress(p);
  });
  // Nach dem Download wird entpackt; erst dieses Event beendet die Installation.
  useEvent<{ Ok?: null; Err?: string }>("llama-installed", (result) => {
    setLlamaProgress(null);
    setUnpackError(result?.Err ?? null);
    refreshLlama();
  });

  const runTest = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      setTestResult({ ok: true, text: await api.enhanceTest() });
    } catch (e) {
      setTestResult({ ok: false, text: String(e) });
    } finally {
      setTesting(false);
      refreshLlama();
    }
  };

  const llamaDownloading = llama?.downloading || ["downloading", "verifying", "done"].includes(llamaProgress?.state ?? "");
  const llamaError = llamaProgress?.state === "error" ? llamaProgress.error : unpackError;

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("enh.title")}</h1>
      </header>
      <p className="page-sub">{t("enh.subtitle")}</p>

      <Card>
        <Row label={t("enh.mode")}>
          <Segmented<EnhanceMode>
            value={s.enhance_mode}
            options={[
              ["off", t("enh.off")],
              ["always", t("enh.always")],
              ["second_shortcut", t("enh.second")],
            ]}
            onChange={(enhance_mode) => update({ enhance_mode })}
          />
        </Row>
        {s.enhance_mode === "second_shortcut" && !s.shortcut_dictate_enhance && (
          <div className="card-inset">
            <div className="notice warning">
              <AlertTriangle size={15} />
              <div>{t("enh.second_missing")}</div>
            </div>
          </div>
        )}
        <Row
          label={t("enh.provider")}
          hint={s.enhance_provider === "local" ? t("enh.local_hint") : s.enhance_provider === "cli" ? t("enh.cli_hint") : t("enh.api_hint")}
        >
          <Segmented<EnhanceProvider>
            value={s.enhance_provider}
            options={[
              ["local", t("enh.local")],
              ["cli", t("enh.cli")],
              ["api", t("enh.api")],
            ]}
            onChange={(enhance_provider) => update({ enhance_provider })}
          />
        </Row>
      </Card>

      {s.enhance_provider === "local" && (
        <Card title={t("enh.local")}>
          <Row
            label={t("enh.runtime")}
            hint={llama?.installed ? undefined : t("enh.runtime_missing", { size: formatBytes(llama?.size ?? 0) })}
          >
            {llama?.installed ? (
              <span className="badge success">
                <Check size={12} /> {t("common.installed")}
              </span>
            ) : llamaDownloading ? (
              <LoaderCircle size={16} className="spin muted" />
            ) : (
              <button type="button" className="btn small primary" onClick={() => {
                setUnpackError(null);
                api.installLlama().then(refreshLlama).catch(report);
              }}>
                <Download size={14} /> {t("common.download")}
              </button>
            )}
          </Row>
          {llamaDownloading && llamaProgress && (
            <div className="card-inset">
              <Progress value={llamaProgress.total ? llamaProgress.downloaded / llamaProgress.total : 0} />
            </div>
          )}
          {llamaError && (
            <div className="card-inset">
              <div className="notice danger" role="alert">{llamaError}</div>
            </div>
          )}
          {models
            .filter((m) => m.kind === "llm")
            .map((m) => (
              <ModelRow
                key={m.id}
                model={m}
                progress={progress[m.id]}
                selected={s.enhance_local_model === m.id}
                onSelect={() => update({ enhance_local_model: m.id })}
                onChanged={refresh}
              />
            ))}
          <Row label={t("enh.unload")} hint={t("enh.unload_hint")}>
            {llama?.running && (
              <button
                type="button"
                className="btn ghost small"
                onClick={async () => {
                  await api.enhanceStopLocal();
                  refreshLlama();
                }}
              >
                {t("enh.unload_now")}
              </button>
            )}
            <Select
              value={String(s.enhance_unload_after_min)}
              options={[
                ["2", t("adv.minutes", { n: 2 })],
                ["5", t("adv.minutes", { n: 5 })],
                ["15", t("adv.minutes", { n: 15 })],
                ["60", t("adv.minutes", { n: 60 })],
                ["0", t("adv.never")],
              ]}
              onChange={(v) => update({ enhance_unload_after_min: Number(v) })}
            />
          </Row>
        </Card>
      )}

      {s.enhance_provider === "cli" && (
        <Card title={t("enh.cli")}>
          <Row label={t("enh.preset")}>
            <Select
              value={s.enhance_cli_preset}
              options={[
                ["claude", "Claude Code"],
                ["codex", "Codex CLI"],
                ["gemini", "Gemini CLI"],
                ["pi", "Pi"],
                ["copilot", "Copilot CLI"],
                ["custom", t("enh.custom")],
              ]}
              onChange={(preset) =>
                update({
                  enhance_cli_preset: preset,
                  ...(CLI_PRESETS[preset] ? { enhance_cli_command: CLI_PRESETS[preset] } : {}),
                })
              }
            />
          </Row>
          <Row label={t("enh.command")} hint={commandHint} stack>
            <DraftInput
              className="input wide mono"
              type="text"
              aria-label={t("enh.command")}
              value={s.enhance_cli_command}
              onSave={(enhance_cli_command) => update({ enhance_cli_command, enhance_cli_preset: "custom" })}
            />
          </Row>
          {allowsTools(s.enhance_cli_command) && (
            <div className="card-inset">
              <div className="notice warning" role="status">
                <ShieldAlert size={15} />
                <div className="spacer">{t("enh.cli_tools")}</div>
                <button type="button" className="btn small" onClick={() => update({ enhance_cli_command: secureCommand(s.enhance_cli_command) })}>
                  {t("enh.cli_secure")}
                </button>
              </div>
            </div>
          )}
        </Card>
      )}

      {s.enhance_provider === "api" && (
        <Card title={t("enh.api")}>
          <Row label={t("enh.base_url")} stack>
            <DraftInput
              className="input wide mono"
              type="text"
              aria-label={t("enh.base_url")}
              value={s.enhance_api_base_url}
              onSave={(v) => update({ enhance_api_base_url: v.trim() })}
            />
          </Row>
          <Row label={t("enh.api_key")} stack>
            <DraftInput
              className="input wide mono"
              type="password"
              autoComplete="off"
              aria-label={t("enh.api_key")}
              value={s.enhance_api_key}
              onSave={(v) => update({ enhance_api_key: v.trim() })}
            />
          </Row>
          <Row label={t("enh.api_model")} stack>
            <DraftInput
              className="input wide mono"
              type="text"
              aria-label={t("enh.api_model")}
              value={s.enhance_api_model}
              onSave={(v) => update({ enhance_api_model: v.trim() })}
            />
          </Row>
        </Card>
      )}

      <Card
        title={t("enh.prompt")}
        sub={t("enh.prompt_hint")}
        actions={
          s.enhance_system_prompt ? (
            <button type="button" className="btn ghost small" onClick={() => update({ enhance_system_prompt: "" })}>
              <RotateCcw size={14} /> {t("enh.prompt_reset")}
            </button>
          ) : undefined
        }
      >
        <div className="card-body">
          <DraftTextarea
            className="textarea mono"
            aria-label={t("enh.prompt")}
            rows={12}
            value={s.enhance_system_prompt || defaultPrompt}
            onSave={(v) => update({ enhance_system_prompt: v === defaultPrompt ? "" : v.trim() })}
          />
        </div>
        <Row label={t("enh.timeout")}>
          <DraftInput
            className="input num"
            type="number"
            aria-label={t("enh.timeout")}
            min={5}
            max={300}
            style={{ width: "6rem" }}
            value={String(s.enhance_timeout_sec)}
            onSave={(v) => update({ enhance_timeout_sec: Math.min(300, Math.max(5, Math.round(Number(v)) || 30)) })}
          />
        </Row>
      </Card>

      <Card>
        <Row label={t("enh.test")}>
          <button type="button" className="btn primary" disabled={testing} aria-busy={testing} onClick={runTest}>
            {testing ? <LoaderCircle size={15} className="spin" /> : <FlaskConical size={15} />}
            {testing ? t("enh.test_running") : t("common.test")}
          </button>
        </Row>
        {testResult && (
          <div className="card-inset">
            <div className={`notice ${testResult.ok ? "success" : "danger"}`}>
              <div className="selectable pre">
                {testResult.ok && <strong>{t("enh.test_ok")} </strong>}
                {testResult.text}
              </div>
            </div>
          </div>
        )}
      </Card>
    </>
  );
}
