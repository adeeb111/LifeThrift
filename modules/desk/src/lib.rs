//! Notes and tasks (IDEA-003 workspace, IDEA-012 note history, IDEA-013 views).
//! Plain text notes with their earlier versions; one task table shown as a list,
//! a board or a calendar. Deleting only hides (undo brings it back).

use chrono::{DateTime, NaiveDate, Utc};
use lt_core::{Command, CoreError, Feature, Id, Outcome, Result, Vault};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "desk";
/// Saves closer together than this update the latest version instead of adding one.
pub const FOLD_MINUTES: i64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum DeskCmd {
    /// `at` comes from the device that saved, so a replay lands identically.
    SaveNote { id: Id, title: String, body: String, #[serde(default)] folder: String, at: DateTime<Utc> },
    PinNote { id: Id, pinned: bool },
    DeleteNote { id: Id, #[serde(default)] at: Option<DateTime<Utc>> },
    RestoreNote { id: Id, #[serde(default)] at: Option<DateTime<Utc>> },
    /// Put an earlier version back (the current text becomes a version too). The text itself is
    /// filled in when recorded, because version numbers can differ between devices.
    RestoreVersion { note_id: Id, version: i64, at: DateTime<Utc>, #[serde(default)] title: Option<String>, #[serde(default)] body: Option<String> },
    SaveTask { id: Id, title: String, #[serde(default)] notes: Option<String>, #[serde(default)] due_on: Option<NaiveDate>, #[serde(default)] note_id: Option<Id>, at: DateTime<Utc> },
    /// Board drag: new column and place (0 = top).
    MoveTask { id: Id, status: String, position: i64, at: DateTime<Utc> },
    DeleteTask { id: Id, #[serde(default)] at: Option<DateTime<Utc>> },
    RestoreTask { id: Id, #[serde(default)] at: Option<DateTime<Utc>> },
}

impl DeskCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

const MAX_NOTE: usize = 1_000_000;

fn add_version(tx: &Transaction, id: &str, title: &str, body: &str, at: &DateTime<Utc>) -> Result<()> {
    let last: Option<(i64, String, String, String)> = tx
        .query_row(
            "SELECT version, title, body, saved_at FROM note_version WHERE note_id=?1 ORDER BY version DESC LIMIT 1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    match last {
        Some((_, t, b, _)) if t == title && b == body => {}
        // Typing on this device: fold into the version started less than FOLD_MINUTES ago
        // (its start time stays, so long sessions still get a version every few minutes).
        // Saves from another device always get their own version, so no text is lost.
        Some((v, _, _, when))
            if !lt_core::replaying()
                && DateTime::parse_from_rfc3339(&when).map(|w| { let m = (*at - w.with_timezone(&Utc)).num_minutes(); (0..FOLD_MINUTES).contains(&m) }).unwrap_or(false) =>
        {
            tx.execute("UPDATE note_version SET title=?3, body=?4 WHERE note_id=?1 AND version=?2", params![id, v, title, body])?;
        }
        Some((v, ..)) => {
            tx.execute("INSERT INTO note_version(note_id,version,title,body,saved_at) VALUES(?1,?2,?3,?4,?5)", params![id, v + 1, title, body, at.to_rfc3339()])?;
        }
        None => {
            tx.execute("INSERT INTO note_version(note_id,version,title,body,saved_at) VALUES(?1,1,?2,?3,?4)", params![id, title, body, at.to_rfc3339()])?;
        }
    }
    Ok(())
}

/// Fixed-width time so text comparison orders it correctly.
fn stamp(at: &DateTime<Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn place(tx: &Transaction, id: &str, status: &str, position: i64) -> Result<()> {
    let mut ids: Vec<String> = {
        let mut st = tx.prepare("SELECT id FROM task WHERE status=?1 AND deleted=0 AND id!=?2 ORDER BY position, created_at")?;
        let r = st.query_map(params![status, id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        r
    };
    ids.insert((position.max(0) as usize).min(ids.len()), id.to_string());
    for (i, t) in ids.iter().enumerate() {
        tx.execute("UPDATE task SET position=?2 WHERE id=?1", params![t, i as i64])?;
    }
    Ok(())
}

pub struct DeskFeature;

impl Feature for DeskFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Notes & tasks"
    }
    fn icon(&self) -> &'static str {
        "list"
    }
    fn on_by_default(&self) -> bool {
        false
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql"))]
    }

    /// A restore carries the text it puts back, so every device restores the same words.
    fn prepare(&self, tx: &Transaction, cmd: Command) -> Result<Command> {
        Ok(match cmd.parse::<DeskCmd>()? {
            DeskCmd::RestoreVersion { note_id, version, at, title: None, .. } => {
                let (t, b): (String, String) = tx
                    .query_row("SELECT title, body FROM note_version WHERE note_id=?1 AND version=?2", params![note_id, version], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("that version".into()))?;
                DeskCmd::RestoreVersion { note_id, version, at, title: Some(t), body: Some(b) }.into_command()
            }
            _ => cmd,
        })
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<DeskCmd>()? {
            DeskCmd::SaveNote { title, body, .. } => {
                if title.trim().is_empty() && body.trim().is_empty() {
                    return bad("an empty note isn't saved");
                }
                if body.len() > MAX_NOTE {
                    return bad("this note is too long; split it");
                }
                Ok(())
            }
            DeskCmd::SaveTask { title, .. } if title.trim().is_empty() => bad("name the task"),
            DeskCmd::MoveTask { status, .. } if !matches!(status.as_str(), "todo" | "doing" | "done") => bad("to do, doing or done"),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let out = Outcome::default();
        match cmd.parse::<DeskCmd>()? {
            DeskCmd::SaveNote { id, title, body, folder, at } => {
                let title = if title.trim().is_empty() { body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(60).collect::<String>() } else { title.trim().to_string() };
                // Newest save wins on every device, whatever order saves arrive in; an older
                // save never brings back a note deleted later.
                let n = tx.execute(
                    "INSERT INTO note(id,title,body,folder,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)
                     ON CONFLICT(id) DO UPDATE SET title=excluded.title, body=excluded.body, folder=excluded.folder, updated_at=excluded.updated_at, deleted=0
                     WHERE excluded.updated_at > note.updated_at",
                    params![id, title, body, folder.trim(), stamp(&at)],
                )?;
                // Every save is kept in the history, even one that arrived late.
                add_version(tx, &id, &title, &body, &at)?;
                let _ = n;
            }
            DeskCmd::PinNote { id, pinned } => {
                if tx.execute("UPDATE note SET pinned=?2 WHERE id=?1", params![id, pinned])? == 0 {
                    return Err(CoreError::NotFound(format!("note {id}")));
                }
            }
            DeskCmd::DeleteNote { id, at } | DeskCmd::RestoreNote { id, at } => {
                let del = matches!(cmd.parse::<DeskCmd>()?, DeskCmd::DeleteNote { .. });
                let when = at.map(|a| stamp(&a)).unwrap_or_else(lt_core::event_time);
                if tx.execute("UPDATE note SET deleted=?2, updated_at=MAX(updated_at, ?3) WHERE id=?1", params![id, del, when])? == 0 && !lt_core::replaying() {
                    return Err(CoreError::NotFound(format!("note {id}")));
                }
            }
            DeskCmd::RestoreVersion { note_id, version, at, title, body } => {
                let (t, b): (String, String) = match (title, body) {
                    (Some(t), Some(b)) => (t, b),
                    _ => tx
                        .query_row("SELECT title, body FROM note_version WHERE note_id=?1 AND version=?2", params![note_id, version], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?
                        .ok_or_else(|| CoreError::NotFound("that version".into()))?,
                };
                // Start a fresh version so the text being replaced stays in the history.
                let latest: i64 = tx.query_row("SELECT COALESCE(MAX(version),0) FROM note_version WHERE note_id=?1", params![note_id], |r| r.get(0))?;
                tx.execute("INSERT INTO note_version(note_id,version,title,body,saved_at) VALUES(?1,?2,?3,?4,?5)", params![note_id, latest + 1, t, b, at.to_rfc3339()])?;
                tx.execute("UPDATE note SET title=?2, body=?3, updated_at=?4, deleted=0 WHERE id=?1 AND updated_at < ?4", params![note_id, t, b, stamp(&at)])?;
            }
            DeskCmd::SaveTask { id, title, notes, due_on, note_id, at } => {
                let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM task WHERE id=?1)", params![id], |r| r.get(0))?;
                if exists {
                    // Newest edit wins on every device.
                    tx.execute(
                        "UPDATE task SET title=?2, notes=?3, due_on=?4, note_id=?5, updated_at=?6 WHERE id=?1 AND updated_at < ?6",
                        params![id, title.trim(), notes, due_on.map(|d| d.to_string()), note_id, stamp(&at)],
                    )?;
                } else {
                    let pos: i64 = tx.query_row("SELECT COALESCE(MAX(position)+1,0) FROM task WHERE status='todo'", [], |r| r.get(0))?;
                    tx.execute(
                        "INSERT INTO task(id,title,notes,status,due_on,position,note_id,created_at,updated_at) VALUES(?1,?2,?3,'todo',?4,?5,?6,?7,?7)",
                        params![id, title.trim(), notes, due_on.map(|d| d.to_string()), pos, note_id, stamp(&at)],
                    )?;
                }
            }
            DeskCmd::MoveTask { id, status, position, at } => {
                let old: String = tx
                    .query_row("SELECT status FROM task WHERE id=?1", params![id], |r| r.get(0))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("task {id}")))?;
                let newer: bool = tx.query_row("SELECT updated_at < ?2 FROM task WHERE id=?1", params![id, stamp(&at)], |r| r.get(0))?;
                if !newer {
                    return Ok(out);
                }
                tx.execute("UPDATE task SET updated_at=?2 WHERE id=?1", params![id, stamp(&at)])?;
                let done_at = if status == "done" { Some(stamp(&at)) } else { None };
                tx.execute(
                    "UPDATE task SET status=?2, done_at=CASE WHEN ?2='done' THEN COALESCE(CASE WHEN status='done' THEN done_at END, ?3) ELSE NULL END WHERE id=?1",
                    params![id, status, done_at],
                )?;
                place(tx, &id, &status, position)?;
                if old != status {
                    // Close the gap left behind.
                    let ids: Vec<String> = {
                        let mut st = tx.prepare("SELECT id FROM task WHERE status=?1 AND deleted=0 ORDER BY position, created_at")?;
                        let r = st.query_map(params![old], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
                        r
                    };
                    for (i, t) in ids.iter().enumerate() {
                        tx.execute("UPDATE task SET position=?2 WHERE id=?1", params![t, i as i64])?;
                    }
                }
            }
            DeskCmd::DeleteTask { id, at } | DeskCmd::RestoreTask { id, at } => {
                let del = matches!(cmd.parse::<DeskCmd>()?, DeskCmd::DeleteTask { .. });
                let when = at.map(|a| stamp(&a)).unwrap_or_else(lt_core::event_time);
                if tx.execute("UPDATE task SET deleted=?2, updated_at=MAX(updated_at, ?3) WHERE id=?1", params![id, del, when])? == 0 && !lt_core::replaying() {
                    return Err(CoreError::NotFound(format!("task {id}")));
                }
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- read side

#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub id: Id,
    pub title: String,
    pub body: String,
    pub folder: String,
    pub pinned: bool,
    pub updated_at: String,
    pub versions: i64,
}

pub fn notes(v: &Vault, q: &str) -> Result<Vec<Note>> {
    let like = format!("%{}%", q.trim().to_lowercase());
    let mut st = v.conn().prepare(
        "SELECT n.id,n.title,n.body,n.folder,n.pinned,n.updated_at,(SELECT COUNT(*) FROM note_version x WHERE x.note_id=n.id)
         FROM note n WHERE n.deleted=0 AND LOWER(n.title||' '||n.body) LIKE ?1 ORDER BY n.pinned DESC, n.updated_at DESC",
    )?;
    let rows = st.query_map(params![like], |r| {
        Ok(Note { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, folder: r.get(3)?, pinned: r.get::<_, i64>(4)? != 0, updated_at: r.get(5)?, versions: r.get(6)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn versions(v: &Vault, note_id: &str) -> Result<Vec<serde_json::Value>> {
    let mut st = v.conn().prepare("SELECT version,title,body,saved_at FROM note_version WHERE note_id=?1 ORDER BY version DESC")?;
    let rows = st
        .query_map(params![note_id], |r| {
            Ok(serde_json::json!({ "version": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "body": r.get::<_, String>(2)?, "saved_at": r.get::<_, String>(3)? }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

#[derive(Debug, Clone, Serialize)]
pub struct Task {
    pub id: Id,
    pub title: String,
    pub notes: Option<String>,
    pub status: String,
    pub due_on: Option<String>,
    pub position: i64,
    pub note_id: Option<Id>,
    pub done_at: Option<String>,
}

pub fn tasks(v: &Vault) -> Result<Vec<Task>> {
    let mut st = v.conn().prepare(
        "SELECT id,title,notes,status,due_on,position,note_id,done_at FROM task WHERE deleted=0
         ORDER BY CASE status WHEN 'doing' THEN 0 WHEN 'todo' THEN 1 ELSE 2 END, position, created_at",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Task { id: r.get(0)?, title: r.get(1)?, notes: r.get(2)?, status: r.get(3)?, due_on: r.get(4)?, position: r.get(5)?, note_id: r.get(6)?, done_at: r.get(7)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Every note as a Markdown file and the tasks as a CSV, into a new folder inside `dir`
/// (never over files already there). Returns the folder and how many files were written.
pub fn export(v: &Vault, dir: &std::path::Path) -> Result<(std::path::PathBuf, usize)> {
    let io = |e: std::io::Error| CoreError::Invalid(e.to_string());
    let stamp = chrono::Local::now().format("%Y-%m-%d %H%M").to_string();
    let mut target = dir.join(format!("LifeThrift notes {stamp}"));
    let mut k = 2;
    while target.exists() {
        target = dir.join(format!("LifeThrift notes {stamp} ({k})"));
        k += 1;
    }
    let dir = target.as_path();
    std::fs::create_dir_all(dir).map_err(io)?;
    let mut n = 0;
    let mut used = std::collections::HashSet::new();
    for note in notes(v, "")? {
        let mut base: String = note.title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect::<String>().trim().chars().take(60).collect();
        if base.is_empty() {
            base = "note".into();
        }
        // Names Windows keeps for itself (CON, NUL, COM1...) can't be files.
        let up = base.to_uppercase();
        if ["CON", "PRN", "AUX", "NUL"].contains(&up.as_str()) || ((up.starts_with("COM") || up.starts_with("LPT")) && up.len() == 4 && up.ends_with(|c: char| c.is_ascii_digit())) {
            base = format!("_{base}");
        }
        let mut name = format!("{base}.md");
        let mut i = 2;
        while !used.insert(name.to_lowercase()) {
            name = format!("{base} ({i}).md");
            i += 1;
        }
        std::fs::write(dir.join(&name), format!("# {}\n\n{}\n", note.title, note.body)).map_err(io)?;
        n += 1;
    }
    let mut w = csv::Writer::from_path(dir.join("tasks.csv")).map_err(|e| CoreError::Invalid(e.to_string()))?;
    let safe = |x: &str| if x.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{x}") } else { x.to_string() };
    w.write_record(["title", "status", "due", "notes"]).map_err(|e| CoreError::Invalid(e.to_string()))?;
    for t in tasks(v)? {
        w.write_record([safe(&t.title), t.status, t.due_on.unwrap_or_default(), safe(t.notes.as_deref().unwrap_or(""))]).map_err(|e| CoreError::Invalid(e.to_string()))?;
    }
    w.flush().map_err(io)?;
    Ok((dir.to_path_buf(), n + 1))
}
