import { useEffect, useLayoutEffect, useRef, useState, type ComponentType } from "react";
import {
  BookText,
  Boxes,
  ChartColumn,
  CircleHelp,
  FileAudio,
  History as HistoryIcon,
  House,
  Keyboard,
  Mic,
  PenLine,
  RefreshCw,
  ShieldAlert,
  SlidersHorizontal,
  Sparkles,
  Users,
  type LucideIcon,
} from "lucide-react";
import { api, on, type UpdateStatus } from "./lib/api";
import { useApp, useWindowShortcuts } from "./lib/app";
import type { TKey } from "./lib/i18n";
import { UpdateNotice, useUpdate } from "./lib/update";
import Home from "./pages/Home";
import Dictation from "./pages/Dictation";
import Models from "./pages/Models";
import Shortcuts from "./pages/Shortcuts";
import Enhance from "./pages/Enhance";
import EditText from "./pages/EditText";
import Words from "./pages/Words";
import History from "./pages/History";
import Stats from "./pages/Stats";
import Meetings from "./pages/Meetings";
import Files from "./pages/Files";
import Advanced from "./pages/Advanced";
import Help from "./pages/Help";
import Onboarding from "./pages/Onboarding";
import { Bird } from "./lib/bird";
import { usePermissions } from "./lib/permissions";

export type PageId =
  | "home"
  | "dictation"
  | "models"
  | "shortcuts"
  | "enhance"
  | "edit"
  | "words"
  | "history"
  | "stats"
  | "meetings"
  | "files"
  | "advanced"
  | "help";

interface PageDef {
  id: PageId;
  key: TKey;
  icon: LucideIcon;
  comp: ComponentType<{ navigate: (p: PageId) => void }>;
}

interface NavGroup {
  heading?: TKey;
  /** Steht am Fuß der Seitenleiste. */
  foot?: boolean;
  pages: PageDef[];
}

const NAV: NavGroup[] = [
  { pages: [{ id: "home", key: "nav.home", icon: House, comp: Home }] },
  {
    heading: "nav.group_dictate",
    pages: [
      { id: "dictation", key: "nav.dictation", icon: Mic, comp: Dictation },
      { id: "models", key: "nav.models", icon: Boxes, comp: Models },
      { id: "shortcuts", key: "nav.shortcuts", icon: Keyboard, comp: Shortcuts },
      { id: "enhance", key: "nav.enhance", icon: Sparkles, comp: Enhance },
      { id: "edit", key: "nav.edit", icon: PenLine, comp: EditText },
      { id: "words", key: "nav.words", icon: BookText, comp: Words },
    ],
  },
  {
    heading: "nav.group_recordings",
    pages: [
      { id: "meetings", key: "nav.meetings", icon: Users, comp: Meetings },
      { id: "files", key: "nav.files", icon: FileAudio, comp: Files },
      { id: "history", key: "nav.history", icon: HistoryIcon, comp: History },
      { id: "stats", key: "nav.stats", icon: ChartColumn, comp: Stats },
    ],
  },
  {
    foot: true,
    pages: [
      { id: "advanced", key: "nav.advanced", icon: SlidersHorizontal, comp: Advanced },
      { id: "help", key: "nav.help", icon: CircleHelp, comp: Help },
    ],
  },
];

const PAGES = NAV.flatMap((g) => g.pages);

/** Ganz unten in der Seitenleiste: die Version, der Stand der Update-Suche und ein Knopf für eine neue Suche. */
function VersionFoot({ status, onOpen }: { status: UpdateStatus | null; onOpen: () => void }) {
  const { t } = useApp();
  if (!status) return null;
  if (status.latest) {
    return (
      <div className="nav-version">
        <button type="button" className="nav-version-update" onClick={onOpen}>
          {t("update.available", { version: status.latest })}
        </button>
      </div>
    );
  }
  const state = status.checking
    ? t("update.short_checking")
    : status.error
      ? t("update.short_failed")
      : status.checked_at
        ? t("update.short_current")
        : null;
  return (
    <div className="nav-version">
      <span className="num" title={status.error ?? undefined}>
        v{status.current}
        {state && ` · ${state}`}
      </span>
      <button
        type="button"
        className="nav-version-check"
        title={t("update.check")}
        aria-label={t("update.check")}
        disabled={status.checking}
        onClick={() => void api.updateCheck()}
      >
        <RefreshCw size={12} className={status.checking ? "spin" : undefined} />
      </button>
    </div>
  );
}

export default function App() {
  const { t, settings } = useApp();
  const [page, setPage] = useState<PageId>(() => PAGES.find((p) => p.id === window.__WB_PAGE__)?.id ?? "home");
  const [onboarding, setOnboarding] = useState(!settings.onboarding_done);
  const [meeting, setMeeting] = useState<string | null>(null);
  const content = useRef<HTMLElement>(null);
  const { status: update } = useUpdate();
  const perms = usePermissions();
  useWindowShortcuts();

  // Jede Seite beginnt oben, auch wenn die vorige weit gescrollt war.
  useLayoutEffect(() => {
    content.current?.scrollTo(0, 0);
  }, [page]);

  useEffect(() => {
    document.documentElement.lang = settings.ui_language;
  }, [settings.ui_language]);

  useEffect(() => {
    const off1 = on<string>("navigate", (p) => {
      if (p === "onboarding") setOnboarding(true);
      else if (PAGES.some((x) => x.id === p)) setPage(p as PageId);
    });
    api.meetingRecording().then(setMeeting).catch(() => {});
    // Auch ein anderes Meeting meldet sich, etwa wenn es umbenannt wird; die Aufnahme läuft dann weiter.
    const off2 = on<{ id: string; status: string }>("meeting-update", (m) =>
      setMeeting((cur) => (m.status === "recording" ? m.id : cur === m.id ? null : cur)),
    );
    return () => {
      off1();
      off2();
    };
  }, []);

  if (onboarding) {
    return <Onboarding onDone={() => setOnboarding(false)} />;
  }

  const current = PAGES.find((p) => p.id === page) ?? PAGES[0];
  const Comp = current.comp;
  return (
    <div className="layout">
      <nav className="sidebar" aria-label={t("app.name")}>
        <div className="brand">
          <Bird size={36} />
          <div>
            <div className="brand-name">{t("app.name")}</div>
            <div className="brand-sub">{t("app.sub")}</div>
          </div>
        </div>
        {NAV.map((g, i) => (
          <div
            key={i}
            className={`nav-group${g.foot ? " foot" : ""}`}
            role={g.heading ? "group" : undefined}
            aria-labelledby={g.heading ? `nav-heading-${i}` : undefined}
          >
            {g.heading && (
              <div className="nav-heading" id={`nav-heading-${i}`}>
                {t(g.heading)}
              </div>
            )}
            {g.pages.map((p) => {
              const Icon = p.icon;
              return (
                <button
                  key={p.id}
                  type="button"
                  className="nav-item"
                  aria-current={p.id === page ? "page" : undefined}
                  title={t(p.key)}
                  onClick={() => setPage(p.id)}
                >
                  <Icon size={18} />
                  <span className="nav-label">{t(p.key)}</span>
                  {p.id === "meetings" && meeting && <span className="nav-badge">{t("meet.badge")}</span>}
                  {p.id === "help" && update?.latest && <span className="nav-badge update">{t("update.badge")}</span>}
                </button>
              );
            })}
          </div>
        ))}
        <VersionFoot status={update} onOpen={() => setPage("help")} />
      </nav>
      <main className="content" ref={content}>
        {perms?.required && !perms.accessibility && (
          <div className="notice warning" role="alert">
            <ShieldAlert size={18} />
            <div className="spacer">{t("perm.missing")}</div>
            <button type="button" className="btn small primary" onClick={() => api.permissionOpenSettings("accessibility")}>
              {t("perm.open_settings")}
            </button>
          </div>
        )}
        <div className="page" key={current.id}>
          <Comp navigate={setPage} />
        </div>
      </main>
      <UpdateNotice status={update} />
    </div>
  );
}
