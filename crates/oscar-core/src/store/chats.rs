//! Projects and chats. A project is a focus, not a separate brain: memory, identity and
//! recall stay one. Chat 0 is home (the main chat) and has no row.
use super::Store;
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: i64,
    pub name: String,
    /// 1..=6, the palette slot (--p1 … --p6).
    pub color: i64,
    pub folder: String,
    pub archived: bool,
    pub chats: i64,
    /// When the owner or OSCAR last talked in it, if ever.
    pub last: Option<String>,
    /// An unread reply from OSCAR is waiting in it.
    pub unread: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: i64,
    pub project: Option<i64>,
    pub title: String,
    pub folder: String,
    pub archived: bool,
    pub last: Option<String>,
    pub count: i64,
    /// The owner's first words in it, for a chat without a title.
    pub first: Option<String>,
}

/// A per-chat setting: home keeps the old key, so Clear and Reset survive the upgrade.
pub(crate) fn chat_key(base: &str, chat: i64) -> String {
    if chat == 0 { base.to_owned() } else { format!("{base}.{chat}") }
}

const LAST: &str = "(SELECT MAX(m.created) FROM messages m WHERE m.chat=c.id)";

impl Store {
    /// The open chat.
    pub fn chat(&self) -> i64 {
        self.value("chat", 0)
    }
    pub(crate) fn chat_key(&self, base: &str) -> String {
        chat_key(base, self.chat())
    }
    /// Opens a chat (0 is home). Opening one marks it read.
    pub fn open_chat(&self, id: i64) -> Result<()> {
        if id != 0 {
            self.chat_row(id)?;
        }
        // The chat being left was open while its finished replies landed: the owner saw them.
        // A reply still being written stays unread until it lands.
        let left = self.chat();
        if left != id {
            let seen = self.number("SELECT coalesce(max(id),0) FROM messages WHERE chat=? AND (role<>'assistant' OR status='complete')", [left])?;
            self.set(&chat_key("read", left), seen)?;
        }
        self.set("chat", id)?;
        self.set(&chat_key("read", id), self.number("SELECT coalesce(max(id),0) FROM messages WHERE chat=?", [id])?)
    }
    pub fn chat_row(&self, id: i64) -> Result<Chat> {
        self.row(
            &format!("SELECT c.id,c.project,c.title,c.folder,c.archived,{LAST},(SELECT COUNT(*) FROM messages m WHERE m.chat=c.id),(SELECT substr(m.content,1,80) FROM messages m WHERE m.chat=c.id AND m.role='user' ORDER BY m.id LIMIT 1) FROM chats c WHERE c.id=?"),
            [id],
            chat,
        )?
        .ok_or_else(|| anyhow!("There is no chat {id}."))
    }
    /// A project's chats (or the loose ones, with None), newest talk first.
    pub fn chats(&self, project: Option<i64>, archived: bool) -> Result<Vec<Chat>> {
        self.rows(
            &format!("SELECT c.id,c.project,c.title,c.folder,c.archived,{LAST},(SELECT COUNT(*) FROM messages m WHERE m.chat=c.id),(SELECT substr(m.content,1,80) FROM messages m WHERE m.chat=c.id AND m.role='user' ORDER BY m.id LIMIT 1) FROM chats c WHERE c.project IS ? AND c.archived=? ORDER BY COALESCE({LAST},c.created) DESC"),
            params![project, archived],
            chat,
        )
    }
    /// Every project, the most recently used first.
    pub fn projects(&self, archived: bool) -> Result<Vec<Project>> {
        let mut out = self.rows(
            "SELECT p.id,p.name,p.color,p.folder,p.archived,(SELECT COUNT(*) FROM chats c WHERE c.project=p.id AND c.archived=0),(SELECT MAX(m.created) FROM messages m JOIN chats c ON c.id=m.chat WHERE c.project=p.id) FROM projects p WHERE p.archived=? ORDER BY COALESCE((SELECT MAX(m.created) FROM messages m JOIN chats c ON c.id=m.chat WHERE c.project=p.id),p.created) DESC",
            [archived],
            |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    folder: r.get(3)?,
                    archived: r.get(4)?,
                    chats: r.get(5)?,
                    last: r.get(6)?,
                    unread: false,
                })
            },
        )?;
        let open = self.chat();
        for p in &mut out {
            // Unread: a finished reply newer than the last time its chat was open.
            for c in self.chats(Some(p.id), false)? {
                let newest = self.number("SELECT coalesce(max(id),0) FROM messages WHERE chat=? AND role='assistant' AND status='complete'", [c.id])?;
                if c.id != open && newest > self.value(&chat_key("read", c.id), 0i64) {
                    p.unread = true;
                }
            }
        }
        Ok(out)
    }
    pub fn project(&self, id: i64) -> Result<Project> {
        self.projects(false)?
            .into_iter()
            .chain(self.projects(true)?)
            .find(|p| p.id == id)
            .ok_or_else(|| anyhow!("There is no project {id}."))
    }
    /// Makes a project with its first chat, and opens that chat.
    pub fn create_project(&self, name: &str) -> Result<(i64, i64)> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("A project needs a name."));
        }
        self.transaction(|| {
            let color = self.number("SELECT COUNT(*) FROM projects", [])? % 6 + 1;
            self.db.execute("INSERT INTO projects(name,color) VALUES(?,?)", params![name, color])?;
            let project = self.db.last_insert_rowid();
            let chat = self.new_chat(Some(project))?;
            Ok((project, chat))
        })
    }
    pub fn rename_project(&self, id: i64, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("A project needs a name."));
        }
        self.changed(self.db.execute("UPDATE projects SET name=? WHERE id=?", params![name, id])?, "project", id)
    }
    /// Archives (or brings back) a project. Its chats and things stay; leaving it opens home.
    pub fn archive_project(&self, id: i64, archived: bool) -> Result<()> {
        self.changed(self.db.execute("UPDATE projects SET archived=? WHERE id=?", params![archived, id])?, "project", id)?;
        if archived && self.chat_project(self.chat())? == Some(id) {
            self.open_chat(0)?;
        }
        Ok(())
    }
    /// Works in `folder`: the open chat's project takes it (a loose chat keeps it itself); at
    /// home a new project named `name` is made for it and opened.
    pub fn use_folder(&self, folder: &str, name: &str) -> Result<()> {
        let chat = self.chat();
        if chat == 0 {
            let (project, _) = self.create_project(name)?;
            return self.set_project_folder(project, folder);
        }
        match self.chat_row(chat)?.project {
            Some(project) => self.set_project_folder(project, folder),
            None => self.changed(self.db.execute("UPDATE chats SET folder=? WHERE id=?", params![folder, chat])?, "chat", chat),
        }
    }
    pub fn set_project_folder(&self, id: i64, folder: &str) -> Result<()> {
        self.changed(self.db.execute("UPDATE projects SET folder=? WHERE id=?", params![folder, id])?, "project", id)
    }
    /// A new, empty chat in a project (or loose), opened.
    pub fn new_chat(&self, project: Option<i64>) -> Result<i64> {
        self.db.execute("INSERT INTO chats(project) VALUES(?)", [project])?;
        let id = self.db.last_insert_rowid();
        self.open_chat(id)?;
        Ok(id)
    }
    pub fn rename_chat(&self, id: i64, title: &str) -> Result<()> {
        self.changed(self.db.execute("UPDATE chats SET title=? WHERE id=?", params![title.trim(), id])?, "chat", id)
    }
    pub fn archive_chat(&self, id: i64, archived: bool) -> Result<()> {
        self.changed(self.db.execute("UPDATE chats SET archived=? WHERE id=?", params![archived, id])?, "chat", id)?;
        if archived && self.chat() == id {
            self.open_chat(0)?;
        }
        Ok(())
    }
    /// Moves a chat into a project (or out, with None).
    pub fn move_chat(&self, id: i64, project: Option<i64>) -> Result<()> {
        if let Some(p) = project {
            self.project(p)?;
        }
        self.changed(self.db.execute("UPDATE chats SET project=? WHERE id=?", params![project, id])?, "chat", id)
    }
    /// Moves home talk from `from` on into a new chat in a project, and opens it. Home is not
    /// a project, so this is how a thread started there gets its own focus. Set-aside lines
    /// and OSCAR's own posts stay home.
    pub fn move_home_tail(&self, from: i64, project: i64) -> Result<i64> {
        self.project(project)?;
        self.transaction(|| {
            self.db.execute("INSERT INTO chats(project) VALUES(?)", [project])?;
            let chat = self.db.last_insert_rowid();
            let moved = self.db.execute(
                "UPDATE messages SET chat=? WHERE chat=0 AND id>=? AND COALESCE(origin,'') NOT LIKE 'automation%'",
                params![chat, from],
            )?;
            if moved == 0 {
                return Err(anyhow!("Nothing to move from there."));
            }
            self.open_chat(chat)?;
            Ok(chat)
        })
    }
    /// The project a chat sits in, if any.
    pub fn chat_project(&self, chat: i64) -> Result<Option<i64>> {
        if chat == 0 {
            return Ok(None);
        }
        Ok(self.row("SELECT project FROM chats WHERE id=?", [chat], |r| r.get(0))?.flatten())
    }
    /// What the sidebar needs: live projects, the open chat and its project's chats.
    pub fn projects_view(&self) -> Result<serde_json::Value> {
        let chat = self.chat();
        let project = self.chat_project(chat)?;
        Ok(serde_json::json!({
            "projects": self.projects(false)?,
            "archived": self.number("SELECT COUNT(*) FROM projects WHERE archived=1", [])?,
            "chat": chat,
            "project": project,
            "chats": match project { Some(p) => self.chats(Some(p), false)?, None => vec![] },
        }))
    }
    fn changed(&self, n: usize, what: &str, id: i64) -> Result<()> {
        if n == 0 { Err(anyhow!("There is no {what} {id}.")) } else { Ok(()) }
    }
}

fn chat(r: &rusqlite::Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: r.get(0)?,
        project: r.get(1)?,
        title: r.get(2)?,
        folder: r.get(3)?,
        archived: r.get(4)?,
        last: r.get(5)?,
        count: r.get(6)?,
        first: r.get(7)?,
    })
}
