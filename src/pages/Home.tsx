import { useEffect, useState } from "react";
import { ArrowRight, Boxes, Sparkles } from "lucide-react";
import { api, formatSpan, type HistoryEntry, type ModelStatus, type Stats } from "../lib/api";
import { Card, Figure, Kbd, useApp, useEvent } from "../lib/app";
import { Bird } from "../lib/bird";
import type { PageId } from "../App";
import { HistoryItem } from "./History";

/** Ersetzt „{shortcut}“ im Text durch die Tastenkappen. */
export function WithShortcut({ text, shortcut }: { text: string; shortcut: string }) {
  const [before, after] = text.split("{shortcut}");
  return (
    <>
      {before}
      <Kbd shortcut={shortcut} />
      {after}
    </>
  );
}

export default function Home({ navigate }: { navigate: (p: PageId) => void }) {
  const { t, settings, lang } = useApp();
  const [models, setModels] = useState<ModelStatus[]>([]);
  const [recent, setRecent] = useState<HistoryEntry[]>([]);
  const [stats, setStats] = useState<Stats | null>(null);
  const [loaded, setLoaded] = useState<string | null>(null);
  const [phase, setPhase] = useState("idle");

  const refresh = () => {
    api.listModels().then(setModels);
    api.historyQuery({ limit: 5 }).then(setRecent);
    api.stats().then(setStats);
    api.appInfo().then((i) => setLoaded(i.asr_loaded));
  };
  useEffect(refresh, []);
  useEvent("history-added", refresh);
  // Der Vogel macht mit: Er lauscht beim Aufnehmen und pickt, während das Modell arbeitet.
  useEvent<{ status: string }>("dictation-status", (s) => setPhase(s.status));
  const working = phase === "transcribing" || phase === "enhancing";

  const asr = models.find((m) => m.id === settings.asr_model);
  const remote = settings.asr_model === "remote" && settings.asr_remote_url !== "";
  const anyAsr = remote || models.some((m) => m.kind === "asr" && m.installed);
  const savedMin = stats ? Math.max(0, stats.words / 40 - stats.duration_ms / 60000) : 0;
  const enhanceLabel =
    settings.enhance_mode === "off"
      ? t("enh.off")
      : `${settings.enhance_mode === "always" ? t("enh.always") : t("enh.second")}, ${
          settings.enhance_provider === "local" ? t("enh.local") : settings.enhance_provider.toUpperCase()
        }`;

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("nav.home")}</h1>
      </header>

      {!anyAsr && (
        <div className="notice warning">
          <Boxes size={18} />
          <div className="spacer">{t("home.no_model")}</div>
          <button type="button" className="btn small primary" onClick={() => navigate("models")}>
            {t("home.get_model")}
          </button>
        </div>
      )}

      {/* Das Diktat selbst: der Shortcut als Tastenkappen, daneben der Vogel, darunter das Feld zum Ausprobieren. */}
      <section className="dictate" aria-labelledby="home-how">
        <div>
          <h2 className="card-title" id="home-how">{t("home.how")}</h2>
          <ol className="steps">
            <li>{t("home.step1")}</li>
            <li>
              <span>
                <WithShortcut text={t("home.step2")} shortcut={settings.shortcut_dictate} />
              </span>
            </li>
            <li>{t("home.step3")}</li>
          </ol>
        </div>
        <div className={`dictate-bird ${phase}`}>
          <Bird size={128} idle={phase === "idle"} open={phase === "recording" ? 0.7 : 0} className={working ? "peck" : ""} />
          <span className="dictate-state" role="status">
            {phase === "recording" ? t("editmenu.listening") : phase === "enhancing" ? t("overlay.enhancing") : working ? t("overlay.transcribing") : ""}
          </span>
        </div>
        <div className="try">
          <h3 className="try-label">
            <label htmlFor="home-try">{t("home.try")}</label>
          </h3>
          <textarea id="home-try" className="textarea" rows={3} placeholder={t("home.try_placeholder")} />
        </div>
      </section>

      <div className="grid-2">
        <Card title={t("home.status")}>
          <div className="row">
            <div className="row-text">
              <div className="row-label">{t("home.model")}</div>
              <div className="row-hint hstack wrap">
                {remote ? `Remote (${settings.asr_remote_model})` : asr?.installed ? asr.name : t("home.no_model")}
                {loaded && (remote ? "remote" : asr?.id) === loaded && <span className="badge success">{t("common.active")}</span>}
              </div>
            </div>
            <button type="button" className="btn ghost icon" aria-label={t("nav.models")} onClick={() => navigate("models")}>
              <ArrowRight size={16} />
            </button>
          </div>
          <div className="row">
            <div className="row-text">
              <div className="row-label hstack">
                <Sparkles size={14} className="muted" />
                {t("home.enhance")}
              </div>
              <div className="row-hint">{enhanceLabel}</div>
            </div>
            <button type="button" className="btn ghost icon" aria-label={t("nav.enhance")} onClick={() => navigate("enhance")}>
              <ArrowRight size={16} />
            </button>
          </div>
        </Card>
        <Card title={t("nav.stats")}>
          <div className="card-body figures compact" style={{ ["--cols" as string]: 2 }}>
            <div>
              <div className="figure-value">{(stats?.words ?? 0).toLocaleString(lang)}</div>
              <div className="figure-hint">{t("home.words_total")}</div>
            </div>
            <div>
              <div className="figure-value"><Figure value={formatSpan(savedMin * 60000)} /></div>
              <div className="figure-hint">{t("home.time_saved")}</div>
            </div>
          </div>
        </Card>
      </div>

      <Card
        title={t("home.recent")}
        actions={
          <button type="button" className="btn ghost small" onClick={() => navigate("history")}>
            {t("nav.history")} <ArrowRight size={14} />
          </button>
        }
      >
        {recent.length === 0 ? (
          <div className="empty">
            <Bird size={56} />
            <p>{t("home.no_recent")}</p>
          </div>
        ) : (
          recent.map((e) => <HistoryItem key={e.id} entry={e} showDay />)
        )}
      </Card>
    </>
  );
}
