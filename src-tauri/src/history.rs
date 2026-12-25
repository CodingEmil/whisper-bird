//! Verlauf und Statistiken (SQLite). Statistiken werden separat gezählt,
//! damit Löschen im Verlauf sie nicht zurücksetzt.

use rusqlite::{functions::FunctionFlags, params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub created_at: i64,
    pub text: String,
    pub raw_text: String,
    pub source: String,
    pub app: String,
    pub language: Option<String>,
    pub duration_ms: i64,
    pub words: i64,
    pub model: String,
}

pub struct NewEntry {
    pub text: String,
    pub raw_text: String,
    /// "dictation" | "enhanced" | "edit" | "file" | "meeting"
    pub source: &'static str,
    pub app: String,
    pub language: Option<String>,
    pub duration_ms: i64,
    pub model: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub search: String,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub oldest_first: bool,
    pub source: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LanguageStat {
    pub language: String,
    pub count: i64,
    pub words: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DayStat {
    pub day: String,
    pub count: i64,
    pub words: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Stats {
    pub count: i64,
    pub duration_ms: i64,
    pub words: i64,
    pub enhanced: i64,
    pub edits: i64,
    pub files: i64,
    pub meetings: i64,
    pub languages: Vec<LanguageStat>,
    pub days: Vec<DayStat>,
    pub first_use: Option<i64>,
}

pub struct History {
    conn: Mutex<Connection>,
}

impl History {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        // LIKE kennt bei Umlauten keine Groß-/Kleinschreibung („über“ fände „Über“ nicht)
        // und liest % und _ als Platzhalter.
        conn.create_scalar_function(
            "contains_ci",
            2,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            |ctx| {
                let text = ctx.get_raw(0).as_str().unwrap_or_default().to_lowercase();
                Ok(text.contains(ctx.get_raw(1).as_str().unwrap_or_default()))
            },
        )?;
        // secure_delete: Gelöschte Texte werden überschrieben, statt in freien Seiten zu bleiben.
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA secure_delete=ON;
             CREATE TABLE IF NOT EXISTS entries (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               created_at INTEGER NOT NULL,
               text TEXT NOT NULL,
               raw_text TEXT NOT NULL,
               source TEXT NOT NULL,
               app TEXT NOT NULL DEFAULT '',
               language TEXT,
               duration_ms INTEGER NOT NULL DEFAULT 0,
               words INTEGER NOT NULL DEFAULT 0,
               model TEXT NOT NULL DEFAULT '',
               meeting_id TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_entries_created ON entries(created_at);
             CREATE TABLE IF NOT EXISTS stats (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS lang_stats (language TEXT PRIMARY KEY, count INTEGER NOT NULL, words INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS daily_stats (day TEXT PRIMARY KEY, count INTEGER NOT NULL, words INTEGER NOT NULL);",
        )?;
        // Bis 0.2.6 hatten Meeting-Kopien im Verlauf keine Verknüpfung.
        let linked: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('entries') WHERE name = 'meeting_id')",
            [], |row| row.get(0),
        )?;
        if !linked {
            conn.execute_batch("ALTER TABLE entries ADD COLUMN meeting_id TEXT;")?;
        }
        // Bis 0.2.8 blieb Gelöschtes in der Datei liegen: einmal aufräumen.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            wipe(&conn);
            conn.execute_batch("PRAGMA user_version=1;")?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn add(&self, e: NewEntry, limit: u32) -> anyhow::Result<Entry> {
        self.insert(e, limit, None)
    }

    pub fn add_meeting(&self, id: &str, e: NewEntry, limit: u32) -> anyhow::Result<Entry> {
        self.insert(e, limit, Some(id))
    }

    fn insert(&self, e: NewEntry, limit: u32, meeting_id: Option<&str>) -> anyhow::Result<Entry> {
        let now = chrono::Utc::now().timestamp_millis();
        let words = crate::text::word_count(&e.text) as i64;
        let mut guard = self.conn.lock().unwrap();
        // Eintrag und Zähler gehören zusammen: ganz oder gar nicht.
        let conn = guard.transaction()?;
        conn.execute(
            "INSERT INTO entries (created_at, text, raw_text, source, app, language, duration_ms, words, model, meeting_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![now, e.text, e.raw_text, e.source, e.app, e.language, e.duration_ms, words, e.model, meeting_id],
        )?;
        let id = conn.last_insert_rowid();

        let bump = |key: &str, by: i64| {
            conn.execute(
                "INSERT INTO stats (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = value + excluded.value",
                params![key, by],
            )
        };
        bump("count", 1)?;
        bump("duration_ms", e.duration_ms)?;
        bump("words", words)?;
        match e.source {
            "enhanced" => bump("enhanced", 1)?,
            "edit" => bump("edits", 1)?,
            "file" => bump("files", 1)?,
            "meeting" => bump("meetings", 1)?,
            _ => 0,
        };
        conn.execute(
            "INSERT INTO stats (key, value) VALUES ('first_use', ?1) ON CONFLICT(key) DO NOTHING",
            params![now],
        )?;
        if let Some(lang) = &e.language {
            conn.execute(
                "INSERT INTO lang_stats (language, count, words) VALUES (?1, 1, ?2)
                 ON CONFLICT(language) DO UPDATE SET count = count + 1, words = words + excluded.words",
                params![lang, words],
            )?;
        }
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        conn.execute(
            "INSERT INTO daily_stats (day, count, words) VALUES (?1, 1, ?2)
             ON CONFLICT(day) DO UPDATE SET count = count + 1, words = words + excluded.words",
            params![day, words],
        )?;
        if limit > 0 {
            conn.execute(
                "DELETE FROM entries WHERE id NOT IN (SELECT id FROM entries ORDER BY created_at DESC LIMIT ?1)",
                params![limit],
            )?;
        }
        conn.commit()?;
        Ok(Entry {
            id,
            created_at: now,
            text: e.text,
            raw_text: e.raw_text,
            source: e.source.to_string(),
            app: e.app,
            language: e.language,
            duration_ms: e.duration_ms,
            words,
            model: e.model,
        })
    }

    pub fn query(&self, q: &Query) -> anyhow::Result<Vec<Entry>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from(
            "SELECT id, created_at, text, raw_text, source, app, language, duration_ms, words, model FROM entries WHERE 1=1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if !q.search.trim().is_empty() {
            sql.push_str(" AND (contains_ci(text, ?1) OR contains_ci(raw_text, ?1) OR contains_ci(app, ?1))");
            args.push(Box::new(q.search.trim().to_lowercase()));
        }
        if let Some(from) = q.from {
            sql.push_str(&format!(" AND created_at >= ?{}", args.len() + 1));
            args.push(Box::new(from));
        }
        if let Some(to) = q.to {
            sql.push_str(&format!(" AND created_at <= ?{}", args.len() + 1));
            args.push(Box::new(to));
        }
        if let Some(source) = &q.source {
            sql.push_str(&format!(" AND source = ?{}", args.len() + 1));
            args.push(Box::new(source.clone()));
        }
        sql.push_str(if q.oldest_first { " ORDER BY created_at ASC" } else { " ORDER BY created_at DESC" });
        sql.push_str(&format!(
            " LIMIT {} OFFSET {}",
            q.limit.unwrap_or(200).min(2000),
            q.offset.unwrap_or(0)
        ));
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter().map(|a| a.as_ref())), row_to_entry)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn last(&self) -> Option<Entry> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, created_at, text, raw_text, source, app, language, duration_ms, words, model
             FROM entries ORDER BY created_at DESC LIMIT 1",
            [],
            row_to_entry,
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn delete(&self, id: i64) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM entries WHERE id = ?1", params![id])?;
        flush_wal(&conn);
        Ok(())
    }

    pub fn delete_meeting(&self, id: &str, created_at: i64, duration_ms: i64, transcript: &str) -> anyhow::Result<()> {
        // Nie über den (veränderlichen und nicht eindeutigen) Titel löschen. Bei Altbeständen
        // nur eine eindeutige Kopie mit exakt gleichem Inhalt und gleicher Dauer entfernen.
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM entries WHERE source = 'meeting' AND (
                meeting_id = ?1 OR (
                    length(?1) = 19 AND
                    id = (SELECT min(id) FROM entries WHERE source = 'meeting' AND meeting_id IS NULL
                          AND created_at >= ?2 AND duration_ms = ?3 AND text = ?4 HAVING count(*) = 1)
                )
             )",
            params![id, created_at, duration_ms, transcript],
        )?;
        flush_wal(&conn);
        Ok(())
    }

    pub fn clear_legacy_meetings(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM entries WHERE source = 'meeting' AND meeting_id IS NULL", [])?;
        wipe(&conn);
        Ok(())
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM entries", [])?;
        wipe(&conn);
        Ok(())
    }

    pub fn reset_stats(&self) -> anyhow::Result<()> {
        self.conn
            .lock()
            .unwrap()
            .execute_batch("DELETE FROM stats; DELETE FROM lang_stats; DELETE FROM daily_stats;")?;
        Ok(())
    }

    pub fn stats(&self) -> anyhow::Result<Stats> {
        let conn = self.conn.lock().unwrap();
        let get = |key: &str| -> i64 {
            conn.query_row("SELECT value FROM stats WHERE key = ?1", params![key], |r| r.get(0))
                .unwrap_or(0)
        };
        let mut stats = Stats {
            count: get("count"),
            duration_ms: get("duration_ms"),
            words: get("words"),
            enhanced: get("enhanced"),
            edits: get("edits"),
            files: get("files"),
            meetings: get("meetings"),
            first_use: Some(get("first_use")).filter(|v| *v > 0),
            ..Default::default()
        };
        let mut stmt = conn.prepare("SELECT language, count, words FROM lang_stats ORDER BY count DESC")?;
        stats.languages = stmt
            .query_map([], |r| {
                Ok(LanguageStat {
                    language: r.get(0)?,
                    count: r.get(1)?,
                    words: r.get(2)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        let mut stmt = conn.prepare("SELECT day, count, words FROM daily_stats ORDER BY day DESC LIMIT 30")?;
        stats.days = stmt
            .query_map([], |r| {
                Ok(DayStat {
                    day: r.get(0)?,
                    count: r.get(1)?,
                    words: r.get(2)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        stats.days.reverse();
        Ok(stats)
    }
}

/// Leert das WAL: Dort stünden gelöschte Texte sonst, bis SQLite es von selbst überschreibt.
fn flush_wal(conn: &Connection) {
    if let Err(e) = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())) {
        log::warn!("Verlauf: WAL nicht geleert: {e}");
    }
}

/// Schreibt die Datei neu, ohne Reste gelöschter Einträge.
fn wipe(conn: &Connection) {
    if let Err(e) = conn.execute_batch("VACUUM;") {
        log::warn!("Verlauf nicht aufgeräumt: {e}");
    }
    flush_wal(conn);
}

fn row_to_entry(r: &rusqlite::Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        created_at: r.get(1)?,
        text: r.get(2)?,
        raw_text: r.get(3)?,
        source: r.get(4)?,
        app: r.get(5)?,
        language: r.get(6)?,
        duration_ms: r.get(7)?,
        words: r.get(8)?,
        model: r.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> NewEntry {
        NewEntry {
            text: text.into(), raw_text: String::new(), source: "meeting", app: "Gleicher Titel".into(),
            language: None, duration_ms: 42000, model: "local".into(),
        }
    }

    #[test]
    fn loeschen_nutzt_meeting_id_auch_nach_umbenennung() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.add_meeting("first", entry("gleich"), 0).unwrap();
        let second = h.add_meeting("second", entry("gleich"), 0).unwrap();
        h.delete_meeting("first", 0, 42000, "neuer Sprecher: gleich").unwrap();
        let rows = h.query(&Query::default()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, second.id);
    }

    /// Steht `needle` noch irgendwo in der Datenbank oder ihren Begleitdateien?
    fn on_disk(dir: &Path, needle: &str) -> bool {
        std::fs::read_dir(dir).unwrap().flatten().any(|f| {
            let bytes = std::fs::read(f.path()).unwrap();
            bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
        })
    }

    #[test]
    fn geloeschtes_ist_auch_aus_der_datei_weg() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.db");
        let h = History::open(&path).unwrap();
        let one = h.add(entry("Kennwort Eisvogel"), 0).unwrap();
        h.add(entry("bleibt Amsel"), 0).unwrap();
        assert!(on_disk(dir.path(), "Kennwort Eisvogel"));
        h.delete(one.id).unwrap();
        assert!(!on_disk(dir.path(), "Kennwort Eisvogel"));
        assert!(on_disk(dir.path(), "bleibt Amsel"));
        h.clear().unwrap();
        assert!(!on_disk(dir.path(), "bleibt Amsel"));
    }

    #[test]
    fn reste_aus_alten_versionen_werden_einmal_entfernt() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.db");
        drop(History::open(&path).unwrap());
        {
            // Wie bis 0.2.8: gelöscht ohne Überschreiben.
            let old = Connection::open(&path).unwrap();
            old.execute_batch("PRAGMA secure_delete=OFF; PRAGMA user_version=0;").unwrap();
            old.execute("INSERT INTO entries (created_at, text, raw_text, source) VALUES (1, 'alter Zaunkönig', '', 'edit')", []).unwrap();
            old.execute("DELETE FROM entries", []).unwrap();
        }
        assert!(on_disk(dir.path(), "alter Zaunkönig"));
        let _h = History::open(&path).unwrap();
        assert!(!on_disk(dir.path(), "alter Zaunkönig"));
    }

    #[test]
    fn suche_findet_umlaute_und_sonderzeichen() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.add(entry("Über den Bäumen"), 0).unwrap();
        h.add(entry("50 % Rabatt auf snake_case"), 0).unwrap();
        let find = |search: &str| h.query(&Query { search: search.into(), ..Default::default() }).unwrap().len();
        assert_eq!(find("über"), 1);
        assert_eq!(find("BÄUMEN"), 1);
        assert_eq!(find("50 %"), 1);
        assert_eq!(find("e_c"), 1);
        assert_eq!(find("%"), 1);
        assert_eq!(find("_"), 1);
        assert_eq!(find("gleicher titel"), 2, "App-Name");
        assert_eq!(find("fehlt"), 0);
    }

    #[test]
    fn alte_kopien_nur_eindeutig_oder_auf_wunsch_loeschen() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.add(entry("alt"), 0).unwrap();
        h.delete_meeting("2026-12-01_12-00-00", 0, 42000, "alt").unwrap();
        assert!(h.last().is_none());
        h.add(entry("doppelt"), 0).unwrap();
        h.add(entry("doppelt"), 0).unwrap();
        h.add_meeting("new", entry("doppelt"), 0).unwrap();
        h.add(NewEntry { source: "dictation", ..entry("doppelt") }, 0).unwrap();
        h.delete_meeting("2026-12-01_12-00-00", 0, 42000, "doppelt").unwrap();
        assert_eq!(h.query(&Query::default()).unwrap().len(), 4);
        h.clear_legacy_meetings().unwrap();
        assert_eq!(h.query(&Query::default()).unwrap().len(), 2);
    }
}
