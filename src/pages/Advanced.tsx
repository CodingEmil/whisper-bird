import { FolderOpen } from "lucide-react";
import { api, type Accelerator, type PasteMethod } from "../lib/api";
import { Card, Row, Segmented, Select, Toggle, useApp } from "../lib/app";
import { ChipInput } from "./Words";
import { isMac } from "../lib/platform";

export default function Advanced() {
  const { t, settings: s, update, report } = useApp();

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("adv.title")}</h1>
      </header>

      <Card title={t("adv.insert")}>
        <Row label={t("adv.method")} hint={t("adv.method_hint")}>
          <Segmented<PasteMethod>
            value={s.paste_method}
            options={[
              ["clipboard", t("adv.clipboard")],
              ["type", t("adv.type")],
            ]}
            onChange={(paste_method) => update({ paste_method })}
          />
        </Row>
        <Row label={t("adv.copy")} hint={t("adv.copy_hint")}>
          <Toggle value={s.copy_to_clipboard} onChange={(copy_to_clipboard) => update({ copy_to_clipboard })} />
        </Row>
        <Row label={t("adv.trailing_space")}>
          <Toggle value={s.trailing_space} onChange={(trailing_space) => update({ trailing_space })} />
        </Row>
        <Row label={t("adv.auto_enter")} hint={t("adv.auto_enter_hint")} stack>
          <ChipInput
            values={s.auto_enter_apps}
            onChange={(apps) =>
              update({
                auto_enter_apps: [
                  ...new Set(
                    apps.map((a) => {
                      const x = a.toLowerCase();
                      // Windows vergleicht mit dem EXE-Namen, macOS mit dem App-Namen.
                      return isMac || x.endsWith(".exe") ? x : `${x}.exe`;
                    }),
                  ),
                ],
              })
            }
            placeholder={t("adv.auto_enter_placeholder")}
          />
        </Row>
      </Card>

      <Card title={t("adv.system")}>
        <Row label={t("adv.ui_language")}>
          <Segmented
            value={s.ui_language}
            options={[
              ["de", "Deutsch"],
              ["en", "English"],
            ]}
            onChange={(ui_language) => update({ ui_language })}
          />
        </Row>
        <Row label={t("adv.autostart")}>
          <Toggle value={s.autostart} onChange={(autostart) => update({ autostart })} />
        </Row>
        <Row label={t("adv.start_hidden")}>
          <Toggle value={s.start_hidden} onChange={(start_hidden) => update({ start_hidden })} />
        </Row>
        <Row label={t("adv.check_updates")} hint={t("adv.check_updates_hint")}>
          <Toggle value={s.check_updates} onChange={(check_updates) => update({ check_updates })} />
        </Row>
      </Card>

      <Card title={t("adv.performance")}>
        <Row label={t("adv.accelerator")}>
          <Select<Accelerator>
            value={s.accelerator}
            options={[
              ["auto", t("adv.accel_auto")],
              ["gpu", t("adv.accel_gpu")],
              ["cpu", t("adv.accel_cpu")],
            ]}
            onChange={(accelerator) => update({ accelerator })}
          />
        </Row>
        <Row label={t("adv.unload")}>
          <Select
            value={String(s.unload_after_min)}
            options={[
              ["0", t("adv.never")],
              ["5", t("adv.minutes", { n: 5 })],
              ["15", t("adv.minutes", { n: 15 })],
              ["60", t("adv.minutes", { n: 60 })],
            ]}
            onChange={(v) => update({ unload_after_min: Number(v) })}
          />
        </Row>
      </Card>

      <Card title={t("adv.debug")}>
        <Row label={t("adv.debug_log")} hint={t("adv.debug_log_hint")}>
          <Toggle value={s.debug_logging} onChange={(debug_logging) => update({ debug_logging })} />
        </Row>
        <Row label={t("adv.open_logs")}>
          <button type="button" className="btn small" onClick={() => api.openDataDir("logs").catch(report)}>
            <FolderOpen size={14} /> {t("common.open")}
          </button>
        </Row>
        <Row label={t("adv.open_data")}>
          <button type="button" className="btn small" onClick={() => api.openDataDir("data").catch(report)}>
            <FolderOpen size={14} /> {t("common.open")}
          </button>
        </Row>
      </Card>
    </>
  );
}
