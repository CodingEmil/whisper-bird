import { useEffect, useRef, useState } from "react";
import { ChevronDown, Search, Sparkles, Trash2 } from "lucide-react";
import { api, formatDuration, type HistoryEntry } from "../lib/api";
import { Card, CopyButton, Row, Segmented, Select, useApp, useEvent } from "../lib/app";
import { Bird } from "../lib/bird";
import { useConfirm } from "../lib/confirm";
import { languageName, type TKey } from "../lib/i18n";

const SOURCE_KEY: Record<HistoryEntry["source"], TKey> = {
  dictation: "hist.dictation",
  enhanced: "hist.enhanced",
  edit: "hist.edit",
  file: "hist.file",
  meeting: "hist.meeting",
};

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** „Heute“, „Gestern“, davor das Datum. */
function dayLabel(ms: number, lang: string): string {
  // Gerundet, weil ein Tag mit Zeitumstellung 23 oder 25 Stunden hat.
  const days = Math.round((startOfDay(ms) - startOfDay(Date.now())) / 86_400_000);
  if (days === 0 || days === -1) {
    const word = new Intl.RelativeTimeFormat(lang, { numeric: "auto" }).format(days, "day");
    return word[0].toUpperCase() + word.slice(1);
  }
  const sameYear = new Date(ms).getFullYear() === new Date().getFullYear();
  return new Date(ms).toLocaleDateString(lang, { weekday: "long", day: "numeric", month: "long", year: sameYear ? undefined : "numeric" });
}

/** `showDay`: Der Tag steht nicht schon in einer Überschrift darüber. */
export function HistoryItem({ entry, showDay, onDelete }: { entry: HistoryEntry; showDay?: boolean; onDelete?: () => void }) {
  const { t, lang, report } = useApp();
  const [open, setOpen] = useState(false);
  const [flash, setFlash] = useState(false);
  const date = new Date(entry.created_at);
  const long = entry.text.length > 280;
  const hasRaw = entry.raw_text && entry.raw_text !== entry.text;
  const today = startOfDay(entry.created_at) === startOfDay(Date.now());
  const time = date.toLocaleTimeString(lang, { timeStyle: "short" });

  return (
    <div
      className={`row top entry ${flash ? "flash" : ""}`}
      onDoubleClick={async () => {
        try {
          await api.copyText(entry.text);
          setFlash(true);
          setTimeout(() => setFlash(false), 500);
        } catch (e) {
          report(e);
        }
      }}
      title={t("hist.double_click")}
    >
      <div className="row-text">
        <div className="meta">
          <time className="num" dateTime={date.toISOString()}>{showDay && !today ? `${dayLabel(entry.created_at, lang)}, ${time}` : time}</time>
          {entry.app && <span className="app">{entry.app}</span>}
          <span className={`badge ${entry.source === "enhanced" ? "accent" : ""}`}>
            {entry.source === "enhanced" && <Sparkles size={11} />}
            {t(SOURCE_KEY[entry.source])}
          </span>
          {entry.language && <span>{languageName(entry.language)}</span>}
          {entry.duration_ms > 0 && <span className="num">{formatDuration(entry.duration_ms)}</span>}
        </div>
        <div className="entry-text selectable">
          {long && !open ? entry.text.slice(0, 280) + " …" : entry.text}
        </div>
        {open && hasRaw && (
          <div className="entry-raw selectable">
            <strong>{t("hist.raw")}:</strong> {entry.raw_text}
          </div>
        )}
        {open && entry.model && <div className="entry-raw">{t("enh.model")}: {entry.model}</div>}
      </div>
      <div className="row-control">
        {(long || hasRaw) && (
          <button
            type="button"
            className="btn ghost icon"
            aria-expanded={open}
            title={t(open ? "hist.less" : "hist.more")}
            aria-label={t(open ? "hist.less" : "hist.more")}
            onClick={() => setOpen(!open)}
          >
            <ChevronDown size={16} className="chev" />
          </button>
        )}
        <CopyButton text={entry.text} icon />
        {onDelete && (
          <button type="button" className="btn ghost icon danger" title={t("common.delete")} aria-label={t("common.delete")} onClick={onDelete}>
            <Trash2 size={15} />
          </button>
        )}
      </div>
    </div>
  );
}

function toInputDate(ms: number | null) {
  if (!ms) return "";
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

const PAGE_SIZE = 100;
/** Mehr liefert `history_query` auf einmal nicht. */
const MAX_ENTRIES = 2000;

export default function History() {
  const { t, settings: s, update, lang, report } = useApp();
  const confirm = useConfirm();
  const [entries, setEntries] = useState<HistoryEntry[] | null>(null);
  const [limit, setLimit] = useState(PAGE_SIZE);
  const [search, setSearch] = useState("");
  const [source, setSource] = useState("all");
  const [from, setFrom] = useState<number | null>(null);
  const [to, setTo] = useState<number | null>(null);
  const [oldestFirst, setOldestFirst] = useState(false);

  const latest = useRef(0);
  const load = async () => {
    const mine = ++latest.current;
    try {
      const found = await api.historyQuery({ search, source: source === "all" ? null : source, from, to, oldest_first: oldestFirst, limit });
      // Beim Tippen überholen sich Anfragen: Nur die letzte zählt.
      if (mine === latest.current) setEntries(found);
    } catch (e) {
      report(e);
    }
  };
  const filters = [search, source, from, to, oldestFirst, limit];
  useEffect(() => {
    const id = setTimeout(load, 150);
    return () => clearTimeout(id);
  }, filters);
  useEvent("history-added", load, filters);

  const filtered = search !== "" || source !== "all" || from !== null || to !== null;
  const resetFilters = () => {
    setSearch("");
    setSource("all");
    setFrom(null);
    setTo(null);
  };

  const days: { day: number; entries: HistoryEntry[] }[] = [];
  for (const e of entries ?? []) {
    const day = startOfDay(e.created_at);
    if (days.at(-1)?.day !== day) days.push({ day, entries: [] });
    days.at(-1)!.entries.push(e);
  }

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("hist.title")}</h1>
      </header>
      <p className="page-sub">{t("hist.double_click")}</p>

      <div className="toolbar" role="search">
        <div className="hstack wrap">
          <div className="search">
            <Search size={15} />
            <input
              className="input wide"
              type="search"
              aria-label={t("common.search")}
              placeholder={t("common.search")}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
          {/* Zeitraum als Einheit, damit er beim Umbrechen nicht zerfällt. */}
          <div className="range">
            <label htmlFor="hist-from">{t("hist.from")}</label>
            <input
              id="hist-from"
              className="input small"
              type="date"
              max={toInputDate(to) || undefined}
              value={toInputDate(from)}
              onChange={(e) => setFrom(e.target.value ? new Date(e.target.value + "T00:00").getTime() : null)}
            />
            <label htmlFor="hist-to">{t("hist.to")}</label>
            <input
              id="hist-to"
              className="input small"
              type="date"
              min={toInputDate(from) || undefined}
              value={toInputDate(to)}
              onChange={(e) => setTo(e.target.value ? new Date(e.target.value + "T23:59:59").getTime() : null)}
            />
          </div>
        </div>
        <div className="hstack wrap">
          <Segmented
            value={source}
            label={t("hist.source")}
            options={[
              ["all", t("hist.all")],
              ["dictation", t("hist.dictation")],
              ["enhanced", t("hist.enhanced")],
              ["edit", t("hist.edit")],
              ["file", t("hist.file")],
              ["meeting", t("hist.meeting")],
            ]}
            onChange={setSource}
          />
          <div className="spacer" />
          <Select
            value={oldestFirst ? "old" : "new"}
            label={t("hist.order")}
            options={[
              ["new", t("hist.newest")],
              ["old", t("hist.oldest")],
            ]}
            onChange={(v) => setOldestFirst(v === "old")}
          />
        </div>
      </div>

      {entries?.length === 0 && (
        <Card>
          <div className="empty">
            <Bird size={56} />
            <p>{t(filtered ? "hist.no_match" : "hist.empty")}</p>
            {filtered && (
              <button type="button" className="btn small" onClick={resetFilters}>
                {t("hist.reset_filters")}
              </button>
            )}
          </div>
        </Card>
      )}
      {days.map(({ day, entries }) => (
        <Card key={day} title={dayLabel(day, lang)}>
          {entries.map((e) => (
            <HistoryItem
              key={e.id}
              entry={e}
              onDelete={async () => {
                try {
                  await api.historyDelete(e.id);
                  setEntries((all) => all && all.filter((x) => x.id !== e.id));
                } catch (err) {
                  report(err);
                }
              }}
            />
          ))}
        </Card>
      ))}
      {entries && entries.length >= limit && limit < MAX_ENTRIES && (
        <button type="button" className="btn load-more" onClick={() => setLimit(limit + PAGE_SIZE)}>
          {t("hist.load_more")}
        </button>
      )}

      <Card>
        <Row label={t("hist.limit")}>
          <Select
            value={String(s.history_limit)}
            options={[
              ["100", "100"],
              ["500", "500"],
              ["1000", (1000).toLocaleString(lang)],
              ["5000", (5000).toLocaleString(lang)],
              ["0", t("hist.unlimited")],
            ]}
            onChange={(v) => update({ history_limit: Number(v) })}
          />
        </Row>
        {source === "meeting" && (
          <Row label={t("hist.legacy")} hint={t("hist.legacy_hint")}>
            <button
              type="button"
              className="btn danger"
              onClick={async () => {
                if (await confirm({ title: t("hist.legacy"), body: t("hist.legacy_hint"), action: t("common.delete") })) {
                  await api.historyClearLegacyMeetings().catch(report);
                  await load();
                }
              }}
            >
              {t("common.delete")}
            </button>
          </Row>
        )}
        <Row label={t("hist.clear")}>
          <button
            type="button"
            className="btn danger"
            onClick={async () => {
              const ok = await confirm({
                title: t("hist.clear_confirm"),
                body: t("hist.clear_body"),
                action: t("hist.clear"),
              });
              if (ok) {
                await api.historyClear().catch(report);
                await load();
              }
            }}
          >
            <Trash2 size={15} /> {t("hist.clear")}
          </button>
        </Row>
      </Card>
    </>
  );
}
