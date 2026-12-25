import { useEffect, useRef, useState, type ReactNode } from "react";
import { AlertTriangle, ChevronLeft, ChevronRight, FileText, LoaderCircle, Mic, Monitor, Printer, Sparkles, Square, Trash2, Users } from "lucide-react";
import { save } from "@tauri-apps/plugin-dialog";
import { api, formatDuration, type Meeting, type MeetingSource, type MeetingSummary, type ModelStatus } from "../lib/api";
import { Card, CopyButton, Row, Segmented, Toggle, useApp, useEvent } from "../lib/app";
import { Bird } from "../lib/bird";
import { useConfirm } from "../lib/confirm";
import { ModelRow, useModels } from "./Models";

// Pastelltöne aus dem Eisvogel (tokens.css). Sie unterscheiden nur Sprecher:
// der Name steht immer daneben, die Farbe trägt keine Bedeutung allein.
const SPEAKER_TINTS = [1, 2, 3, 4, 5, 6].map((n) => `var(--color-speaker-${n})`);

function speakerName(m: Meeting, i: number) {
  return m.speakers[i] ?? (i >= 0 ? `#${i + 1}` : "");
}

/** **fett** und `Code` innerhalb einer Zeile. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((part, i) => {
    if (/^\*\*[^*]+\*\*$/.test(part)) return <strong key={i}>{part.slice(2, -2)}</strong>;
    if (/^`[^`]+`$/.test(part)) return <code key={i}>{part.slice(1, -1)}</code>;
    return part;
  });
}

/** Sehr kleiner Markdown-Renderer für die Notizen (Überschriften, Listen, Aufgaben). */
function Notes({ text }: { text: string }) {
  return (
    <div className="notes selectable">
      {text.split("\n").map((line, i) => {
        const l = line.trimEnd();
        const heading = l.match(/^#{1,6} (.*)$/);
        if (heading) return <h3 key={i}>{inline(heading[1])}</h3>;
        const task = l.match(/^\s*[-*] \[( |x)\] (.*)$/i);
        if (task)
          return (
            <div key={i} className="note-task">
              <span className={`note-box ${task[1].toLowerCase() === "x" ? "done" : ""}`} />
              <span>{inline(task[2])}</span>
            </div>
          );
        if (/^\s*[-*] /.test(l)) return <div key={i} className="note-bullet"><span>{inline(l.replace(/^\s*[-*] /, ""))}</span></div>;
        if (!l.trim()) return <div key={i} className="note-gap" />;
        return <p key={i}>{inline(l)}</p>;
      })}
    </div>
  );
}

function Transcript({ m }: { m: Meeting }) {
  // Aufeinanderfolgende Beiträge desselben Sprechers zusammenfassen.
  const blocks: { speaker: number; start: number; text: string }[] = [];
  for (const s of m.segments) {
    const last = blocks[blocks.length - 1];
    if (last && last.speaker === s.speaker) last.text += " " + s.text;
    else blocks.push({ speaker: s.speaker, start: s.start_ms, text: s.text });
  }
  return (
    <div className="transcript selectable">
      {blocks.map((b, i) => (
        <div key={i} className="transcript-block">
          <div className="transcript-head">
            {b.speaker >= 0 && <span className="speaker-dot" style={{ background: SPEAKER_TINTS[b.speaker % SPEAKER_TINTS.length] }} />}
            <strong>{b.speaker >= 0 ? speakerName(m, b.speaker) : ""}</strong>
            <span className="muted num">{formatDuration(b.start)}</span>
          </div>
          <div className="pre">{b.text}</div>
        </div>
      ))}
    </div>
  );
}

function transcriptText(m: Meeting) {
  const lines: string[] = [];
  let last = -2;
  for (const s of m.segments) {
    if (s.speaker === last && lines.length) lines[lines.length - 1] += " " + s.text;
    else lines.push(`${s.speaker >= 0 ? speakerName(m, s.speaker) + ": " : ""}${s.text}`);
    last = s.speaker;
  }
  return lines.join("\n\n");
}

function Detail({ id, onBack }: { id: string; onBack: () => void }) {
  const { t, lang, report } = useApp();
  const confirm = useConfirm();
  const [missing, setMissing] = useState<string | null>(null);
  const [m, setM] = useState<Meeting | null>(null);
  const [tab, setTab] = useState<"notes" | "transcript">("transcript");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState<number | null>(null);
  const [progress, setProgress] = useState<number | null>(null);

  useEffect(() => {
    api.meetingGet(id).then((x) => {
      setM(x);
      if (x.notes) setTab("notes");
    }).catch((e) => setMissing(String(e)));
  }, [id]);
  useEvent<Meeting>("meeting-update", (x) => x.id === id && setM(x), [id]);
  useEvent<[string, number]>("meeting-progress", ([mid, p]) => mid === id && setProgress(p), [id]);

  if (missing) {
    return (
      <>
        <header className="page-header">
          <button type="button" className="btn ghost small back" onClick={onBack}>
            <ChevronLeft size={15} /> {t("meet.back")}
          </button>
        </header>
        <div className="notice danger" role="alert">
          <AlertTriangle size={16} />
          <div>{missing}</div>
        </div>
      </>
    );
  }
  if (!m) return null;
  const locked = m.status === "processing" || m.status === "recording";
  const saveChanges = async (title?: string, speakers?: string[]) => {
    try {
      setM(await api.meetingUpdate(id, title, speakers));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };
  const renameSpeaker = async (i: number, name: string) => {
    // Enter schließt das Feld, dessen `blur` käme sonst ein zweites Mal hier an.
    if (editing !== i) return;
    setEditing(null);
    const speakers = [...m.speakers];
    if (!name.trim() || name.trim() === speakers[i]) return;
    speakers[i] = name.trim();
    await saveChanges(undefined, speakers);
  };

  const generate = async () => {
    setBusy(true);
    setError(null);
    try {
      setM(await api.meetingNotes(m.id));
      setTab("notes");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const fullText = () => `${m.title}\n${new Date(m.created_at).toLocaleString(lang)}\n\n${m.notes ? m.notes + "\n\n---\n\n" : ""}${transcriptText(m)}`;

  return (
    <>
      <div className="print-area">
        <header className="page-header detail">
          <button type="button" className="btn ghost small back no-print" onClick={onBack}>
            <ChevronLeft size={15} /> {t("meet.back")}
          </button>
          <input
            className="title-input"
            aria-label={t("meet.title")}
            defaultValue={m.title}
            key={m.id}
            disabled={locked}
            onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            onBlur={(e) => {
              const title = e.target.value.trim();
              if (!title) e.target.value = m.title;
              else if (title !== m.title) void saveChanges(title);
            }}
          />
        </header>
        <p className="page-sub meta">
          <time dateTime={new Date(m.created_at).toISOString()}>{new Date(m.created_at).toLocaleString(lang, { dateStyle: "full", timeStyle: "short" })}</time>
          <span className="num">{formatDuration(m.duration_ms)}</span>
        </p>

        {m.status === "processing" && (
          <div className="notice no-print" role="status">
            <LoaderCircle size={16} className="spin" />
            <div className="spacer">{t("meet.processing")}</div>
            {progress !== null && <span className="num">{Math.round(progress * 100)} %</span>}
          </div>
        )}
        {m.error && (
          <div className="notice danger" role="alert">
            <AlertTriangle size={16} />
            <div>{m.error}</div>
          </div>
        )}

        {m.speakers.length > 0 && (
          <Card title={t("meet.speakers")} sub={<span className="no-print">{t("meet.rename_hint")}</span>}>
            <div className="card-body chips">
              {m.speakers.map((name, i) =>
                editing === i ? (
                  <input
                    key={i}
                    autoFocus
                    className="input small"
                    aria-label={t("meet.rename_hint")}
                    style={{ width: "10rem" }}
                    defaultValue={name}
                    onBlur={(e) => renameSpeaker(i, e.target.value)}
                    onFocus={(e) => e.target.select()}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void renameSpeaker(i, e.currentTarget.value);
                      else if (e.key === "Escape") setEditing(null);
                    }}
                  />
                ) : (
                  <button type="button" key={i} className="chip" disabled={locked} onClick={() => setEditing(i)}>
                    <span className="speaker-dot" style={{ background: SPEAKER_TINTS[i % SPEAKER_TINTS.length] }} />
                    {name}
                  </button>
                ),
              )}
            </div>
          </Card>
        )}

        <div className="hstack wrap no-print">
          <Segmented
            value={tab}
            label={t("meet.transcript")}
            options={[
              ["notes", t("meet.notes")],
              ["transcript", t("meet.transcript")],
            ]}
            onChange={setTab}
          />
          <div className="spacer" />
          <button type="button" className="btn small" disabled={busy || locked || m.segments.length === 0} aria-busy={busy} onClick={generate}>
            {busy ? <LoaderCircle size={14} className="spin" /> : <Sparkles size={14} />}
            {busy ? t("meet.generating") : t("meet.generate_notes")}
          </button>
          <CopyButton text={transcriptText(m)} icon />
          <button
            type="button"
            className="btn small"
            onClick={async () => {
              const path = await save({
                defaultPath: `${m.title.replace(/[\\/:*?"<>|]/g, "-")}.txt`,
                filters: [{ name: "Text", extensions: ["txt", "md"] }],
              });
              if (path) await api.saveTextFile(path, fullText()).catch(report);
            }}
          >
            <FileText size={14} /> {t("meet.export_txt")}
          </button>
          <button type="button" className="btn small" onClick={() => window.print()}>
            <Printer size={14} /> {t("meet.export_pdf")}
          </button>
          <button
            type="button"
            className="btn ghost icon danger"
            title={t("common.delete")}
            aria-label={t("common.delete")}
            disabled={locked}
            onClick={async () => {
              const ok = await confirm({
                title: t("meet.delete_confirm"),
                body: t("meet.delete_body"),
                action: t("common.delete"),
              });
              if (!ok) return;
              try {
                await api.meetingDelete(m.id);
                onBack();
              } catch (e) {
                setError(String(e));
              }
            }}
          >
            <Trash2 size={15} />
          </button>
        </div>
        {error && (
          <div className="notice danger no-print" role="alert">
            <AlertTriangle size={16} />
            <div>{error}</div>
          </div>
        )}

        {(tab === "notes" || m.notes) && (
          <div className={tab === "notes" ? "" : "print-only"}>
            <Card title={t("meet.notes")}>
              <div className="card-body">
                {m.notes ? <Notes text={m.notes} /> : <div className="muted">{t("meet.no_notes")}</div>}
              </div>
            </Card>
          </div>
        )}
        <div className={tab === "transcript" ? "" : "print-only"}>
          <Card title={t("meet.transcript")}>
            <div className="card-body">
              {m.segments.length ? <Transcript m={m} /> : <div className="muted">{t("meet.no_transcript")}</div>}
            </div>
          </Card>
        </div>
      </div>
    </>
  );
}

function Level({ value, icon }: { value: number; icon: ReactNode }) {
  return (
    <div className="level">
      {icon}
      <div className="progress">
        <div style={{ transform: `scaleX(${Math.max(0, Math.min(1, value))})` }} />
      </div>
    </div>
  );
}

function LiveView({ id }: { id: string }) {
  const { t, report } = useApp();
  const [m, setM] = useState<Meeting | null>(null);
  const [levels, setLevels] = useState({ mic: 0, system: 0, duration_ms: 0 });
  const list = useRef<HTMLDivElement>(null);
  /** Wer im Transkript nach oben blättert, liest dort: nicht wieder ans Ende ziehen. */
  const atEnd = useRef(true);

  useEffect(() => {
    api.meetingGet(id).then(setM).catch(report);
  }, [id]);
  useEvent<Meeting>("meeting-update", (x) => x.id === id && setM(x), [id]);
  useEvent<{ id: string; mic: number; system: number; duration_ms: number }>("meeting-level", (l) => l.id === id && setLevels(l), [id]);
  // Nur die Liste scrollen, nicht die Seite dahinter.
  useEffect(() => {
    const el = list.current;
    if (el && atEnd.current) el.scrollTo({ top: el.scrollHeight, behavior: "smooth" });
  }, [m?.segments.length]);

  return (
    <>
      {/* Die laufende Aufnahme trägt das Siegel: Aprikose, wie die Brust des Vogels. */}
      <section className="live">
        <div>
          <div className="live-state" role="status">{t("meet.recording")}</div>
          <div className="live-timer">{formatDuration(levels.duration_ms)}</div>
        </div>
        <button type="button" className="btn seal" onClick={() => api.meetingStop()}>
          <Square size={13} fill="currentColor" /> {t("meet.stop")}
        </button>
        <div className="levels">
          {m?.source !== "system" && <Level value={levels.mic} icon={<Mic size={15} />} />}
          {m?.source !== "microphone" && <Level value={levels.system} icon={<Monitor size={15} />} />}
        </div>
      </section>
      <Card title={t("meet.transcript")}>
        <div
          className="card-body live-transcript selectable"
          ref={list}
          onScroll={(e) => {
            const el = e.currentTarget;
            atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
          }}
        >
          {!m || m.segments.length === 0 ? (
            <span className="muted">{t("meet.waiting")}</span>
          ) : (
            m.segments.map((s, i) => (
              <p key={i}>
                <time>{formatDuration(s.start_ms)}</time>
                {s.text}
              </p>
            ))
          )}
        </div>
      </Card>
    </>
  );
}

export default function Meetings() {
  const { t, settings: s, update, lang, report } = useApp();
  const [list, setList] = useState<MeetingSummary[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { models, progress, refresh } = useModels();

  const load = () => {
    api.meetingList().then(setList);
    api.meetingRecording().then(setActive).catch(report);
  };
  useEffect(load, []);
  useEvent<Meeting>("meeting-update", (m) => {
    if (m.status !== "recording") setActive((a) => (a === m.id ? null : a));
    else setActive(m.id);
    api.meetingList().then(setList);
  });
  useEvent<string>("meeting-error", setError);

  const others = list.filter((m) => m.id !== active);

  if (selected) return <Detail id={selected} onBack={() => (setSelected(null), load())} />;

  const diarizer = models.find((m: ModelStatus) => m.kind === "diarize");
  const vad = models.find((m: ModelStatus) => m.kind === "vad");

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("meet.title")}</h1>
      </header>
      <p className="page-sub">{t("meet.subtitle")}</p>

      {error && (
        <div className="notice danger" role="alert">
          <AlertTriangle size={15} />
          <div>{error}</div>
        </div>
      )}
      {active ? (
        <LiveView id={active} />
      ) : (
        <Card>
          <Row label={t("meet.source")}>
            <Segmented<MeetingSource>
              value={s.meeting_source}
              options={[
                ["microphone", t("meet.mic")],
                ["system", t("meet.system")],
                ["both", t("meet.both")],
              ]}
              onChange={(meeting_source) => update({ meeting_source })}
            />
          </Row>
          <Row label={t("meet.auto_notes")} hint={t("meet.auto_notes_hint")}>
            <Toggle value={s.meeting_auto_notes} onChange={(meeting_auto_notes) => update({ meeting_auto_notes })} />
          </Row>
          {diarizer && !diarizer.installed && (
            <ModelRow model={diarizer} progress={progress[diarizer.id]} onChanged={refresh} />
          )}
          {vad && !vad.installed && <ModelRow model={vad} progress={progress[vad.id]} onChanged={refresh} />}
          <div className="row">
            <div className="spacer" />
            <button
              type="button"
              className="btn primary large"
              onClick={async () => {
                setError(null);
                try {
                  setActive(await api.meetingStart());
                } catch (e) {
                  setError(String(e));
                }
              }}
            >
              <Users size={17} /> {t("meet.start")}
            </button>
          </div>
        </Card>
      )}

      <Card title={t("meet.list")}>
        {others.length === 0 ? (
          <div className="empty">
            <Bird size={56} />
            <p>{t("meet.empty")}</p>
          </div>
        ) : (
          others
            .map((m) => (
              <button type="button" key={m.id} className="row clickable" onClick={() => setSelected(m.id)}>
                <span className="row-text">
                  <span className="row-label block">{m.title}</span>
                  <span className="meta row-hint">
                    <time dateTime={new Date(m.created_at).toISOString()}>{new Date(m.created_at).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" })}</time>
                    <span className="num">{formatDuration(m.duration_ms)}</span>
                    {m.speakers > 0 && <span>{t(m.speakers === 1 ? "meet.speaker_count_1" : "meet.speaker_count", { n: m.speakers })}</span>}
                  </span>
                  {m.preview && <span className="preview clamp">{m.preview}</span>}
                </span>
                {m.status === "processing" && <LoaderCircle size={16} className="spin muted" />}
                {m.status === "error" && <span className="badge danger">{t("common.error")}</span>}
                <ChevronRight size={16} className="chev" />
              </button>
            ))
        )}
      </Card>
    </>
  );
}
