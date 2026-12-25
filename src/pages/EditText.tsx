import { Info, Plus, RotateCcw, Trash2 } from "lucide-react";
import { api, type EditAction } from "../lib/api";
import { Card, DraftInput, DraftTextarea, Row, Segmented, useApp } from "../lib/app";
import { useConfirm } from "../lib/confirm";
import { WithShortcut } from "./Home";

export default function EditText() {
  const { t, settings: s, update } = useApp();
  const confirm = useConfirm();

  const setActions = (edit_actions: EditAction[]) => update({ edit_actions });
  const patch = (i: number, p: Partial<EditAction>) =>
    setActions(s.edit_actions.map((a, j) => (j === i ? { ...a, ...p } : a)));

  return (
    <>
      <header className="page-header">
        <h1 className="page-title">{t("edit.title")}</h1>
      </header>
      <p className="page-sub">
        <WithShortcut text={t("edit.subtitle")} shortcut={s.shortcut_edit} />
      </p>

      <div className="notice">
        <Info size={18} />
        <div>{t("edit.needs_enhance")}</div>
      </div>

      <Card>
        <Row label={t("edit.translate_target")}>
          <DraftInput
            className="input"
            type="text"
            aria-label={t("edit.translate_target")}
            value={s.translate_target}
            onSave={(v) => v.trim() && update({ translate_target: v.trim() })}
          />
        </Row>
        <Row label={t("edit.click_away")} hint={t("edit.click_away_hint")}>
          <Segmented
            value={s.edit_menu_stays_open ? "open" : "close"}
            options={[
              ["open", t("edit.stays_open")],
              ["close", t("edit.closes")],
            ]}
            onChange={(v) => update({ edit_menu_stays_open: v === "open" })}
          />
        </Row>
      </Card>

      <Card
        title={t("edit.actions")}
        actions={
          <>
            <button
              type="button"
              className="btn ghost small"
              onClick={async () => {
                const ok = await confirm({
                  title: t("edit.reset_confirm"),
                  body: t("edit.reset_body"),
                  action: t("common.reset"),
                  icon: RotateCcw,
                });
                if (ok) setActions(await api.defaultEditActions());
              }}
            >
              <RotateCcw size={14} /> {t("edit.reset")}
            </button>
            <button
              type="button"
              className="btn small"
              onClick={() =>
                setActions([...s.edit_actions, { id: `custom-${Date.now()}`, label: "", instruction: "" }])
              }
            >
              <Plus size={14} /> {t("edit.add")}
            </button>
          </>
        }
      >
        {s.edit_actions.map((a, i) => (
          <div className="row fields" key={a.id}>
            <label className="field">
              <span>{t("edit.label")}</span>
              <DraftInput className="input" type="text" value={a.label} onSave={(label) => patch(i, { label })} />
            </label>
            <label className="field">
              <span>{t("edit.instruction")}</span>
              <DraftTextarea className="textarea" rows={2} value={a.instruction} onSave={(instruction) => patch(i, { instruction })} />
            </label>
            <button
              type="button"
              className="btn ghost icon danger"
              aria-label={t("common.delete")}
              onClick={() => setActions(s.edit_actions.filter((_, j) => j !== i))}
            >
              <Trash2 size={15} />
            </button>
          </div>
        ))}
      </Card>
    </>
  );
}
