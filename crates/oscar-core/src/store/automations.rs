//! Automations and their run history. Clearing the chat leaves both alone.
use super::Store;
use crate::automations::{Automation, Draft, Run};
use anyhow::{anyhow, Result};
use rusqlite::{params, Row};

const RUN: &str = "id,automation,started,finished,status,cause,output,error,ms,tokens,requests,cost,model,message";

fn run(r: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: r.get(0)?,
        automation: r.get(1)?,
        started: r.get(2)?,
        finished: r.get(3)?,
        status: r.get(4)?,
        cause: r.get(5)?,
        output: r.get(6)?,
        error: r.get(7)?,
        ms: r.get(8)?,
        tokens: r.get(9)?,
        requests: r.get(10)?,
        cost: r.get(11)?,
        model: r.get(12)?,
        message: r.get(13)?,
    })
}

/// How a run ended, written once.
#[derive(Debug, Default)]
pub struct Finish {
    pub status: String,
    pub output: String,
    pub error: String,
    pub ms: i64,
    pub tokens: i64,
    pub requests: i64,
    pub cost: f64,
    pub model: String,
}

impl Store {
    pub fn automations(&self) -> Result<Vec<Automation>> {
        let ids: Vec<i64> =
            self.rows("SELECT id FROM automations ORDER BY id", [], |r| r.get(0))?;
        ids.into_iter().map(|id| self.automation(id)).collect()
    }
    pub fn automation(&self, id: i64) -> Result<Automation> {
        let found = self.row(
            "SELECT id,draft,state,reason,failures,next_run,created,project FROM automations WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                ))
            },
        )?;
        let (id, draft, state, reason, failures, next_run, created, project) =
            found.ok_or_else(|| anyhow!("There is no automation {id}."))?;
        Ok(Automation {
            id,
            draft: serde_json::from_str(&draft)?,
            state,
            reason,
            failures,
            next_run,
            last_run: self.runs(id, 1)?.into_iter().next(),
            created,
            project,
        })
    }
    pub fn add_automation(&self, draft: &Draft, next_run: Option<&str>) -> Result<i64> {
        // Set up from a project's chat, it belongs to that project.
        let project = self.chat_project(self.chat())?;
        self.db.execute(
            "INSERT INTO automations(draft,next_run,project) VALUES(?,?,?)",
            params![serde_json::to_string(draft)?, next_run, project],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    /// An edit starts the automation fresh: its failure count and any watch baseline reset.
    pub fn update_automation(&self, id: i64, draft: &Draft, next_run: Option<&str>) -> Result<()> {
        let n = self.db.execute(
            "UPDATE automations SET draft=?,next_run=?,failures=0,digest='' WHERE id=?",
            params![serde_json::to_string(draft)?, next_run, id],
        )?;
        if n == 0 {
            return Err(anyhow!("There is no automation {id}."));
        }
        Ok(())
    }
    pub fn delete_automation(&self, id: i64) -> Result<()> {
        self.transaction(|| {
            self.db
                .execute("DELETE FROM automation_runs WHERE automation=?", [id])?;
            self.db
                .execute("DELETE FROM automations WHERE id=?", [id])?;
            Ok(())
        })
    }
    pub fn set_automation_state(&self, id: i64, state: &str, reason: &str) -> Result<()> {
        self.db.execute(
            "UPDATE automations SET state=?,reason=? WHERE id=?",
            params![state, reason, id],
        )?;
        Ok(())
    }
    pub fn set_next_run(&self, id: i64, next_run: Option<&str>) -> Result<()> {
        self.db.execute(
            "UPDATE automations SET next_run=? WHERE id=?",
            params![next_run, id],
        )?;
        Ok(())
    }
    /// Counts consecutive failures; a success resets the count. Returns the new count.
    pub fn count_failure(&self, id: i64, failed: bool) -> Result<i64> {
        self.db.execute(
            "UPDATE automations SET failures=CASE WHEN ? THEN failures+1 ELSE 0 END WHERE id=?",
            params![failed, id],
        )?;
        self.number("SELECT failures FROM automations WHERE id=?", [id])
    }
    /// Active automations whose time has come.
    pub fn due_automations(&self, now: &str) -> Result<Vec<(i64, String)>> {
        self.rows(
            "SELECT id,next_run FROM automations WHERE state='active' AND next_run IS NOT NULL AND next_run<=? ORDER BY next_run",
            [now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }
    pub fn digest(&self, id: i64) -> Result<String> {
        Ok(self
            .row("SELECT digest FROM automations WHERE id=?", [id], |r| {
                r.get(0)
            })?
            .unwrap_or_default())
    }
    pub fn set_digest(&self, id: i64, digest: &str) -> Result<()> {
        self.db.execute(
            "UPDATE automations SET digest=? WHERE id=?",
            params![digest, id],
        )?;
        Ok(())
    }

    pub fn start_run(
        &self,
        automation: i64,
        started: &str,
        status: &str,
        cause: &str,
    ) -> Result<i64> {
        self.db.execute(
            "INSERT INTO automation_runs(automation,started,status,cause) VALUES(?,?,?,?)",
            params![automation, started, status, cause],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn set_run_status(&self, run: i64, status: &str) -> Result<()> {
        self.db.execute(
            "UPDATE automation_runs SET status=? WHERE id=?",
            params![status, run],
        )?;
        Ok(())
    }
    pub fn finish_run(&self, run: i64, finished: &str, f: &Finish) -> Result<()> {
        self.db.execute(
            "UPDATE automation_runs SET finished=?,status=?,output=?,error=?,ms=?,tokens=?,requests=?,cost=?,model=? WHERE id=?",
            params![finished, f.status, f.output, f.error, f.ms, f.tokens, f.requests, f.cost, f.model, run],
        )?;
        Ok(())
    }
    pub fn set_run_message(&self, run: i64, message: i64) -> Result<()> {
        self.db.execute(
            "UPDATE automation_runs SET message=? WHERE id=?",
            params![message, run],
        )?;
        Ok(())
    }
    pub fn run(&self, id: i64) -> Result<Run> {
        self.row(
            &format!("SELECT {RUN} FROM automation_runs WHERE id=?"),
            [id],
            run,
        )?
        .ok_or_else(|| anyhow!("There is no run {id}."))
    }
    /// Newest first. automation 0 means every automation.
    pub fn runs(&self, automation: i64, limit: i64) -> Result<Vec<Run>> {
        self.rows(
            &format!("SELECT {RUN} FROM automation_runs WHERE ?1=0 OR automation=?1 ORDER BY id DESC LIMIT ?2"),
            params![automation, limit],
            run,
        )
    }
    /// Runs that started at or after `since` (UTC RFC 3339), for daily limits.
    pub fn runs_since(&self, automation: i64, since: &str) -> Result<i64> {
        self.number(
            "SELECT count(*) FROM automation_runs WHERE automation=? AND started>=? AND status NOT IN ('skipped','missed')",
            params![automation, since],
        )
    }
    /// Runs left running when OSCAR last closed: they did not finish.
    pub fn close_interrupted_runs(&self, now: &str) -> Result<usize> {
        Ok(self.db.execute(
            "UPDATE automation_runs SET status='stopped',finished=?,error='OSCAR closed while this was running.' WHERE status IN ('running','waiting')",
            [now],
        )?)
    }
    pub fn add_proposal(&self, message: i64, stored: &str, tainted: bool) -> Result<i64> {
        self.db.execute(
            "INSERT INTO automation_proposals(message,draft,tainted) VALUES(?,?,?)",
            params![message, stored, tainted],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    /// (id, stored, tainted, state, automation) for one reply's cards.
    #[allow(clippy::type_complexity)]
    pub fn proposals(&self, message: i64) -> Result<Vec<(i64, String, bool, String, Option<i64>)>> {
        self.rows(
            "SELECT id,draft,tainted,state,automation FROM automation_proposals WHERE message=? ORDER BY id",
            [message],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
    }
    pub fn proposal(&self, id: i64) -> Result<Option<(String, String)>> {
        self.row(
            "SELECT draft,state FROM automation_proposals WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }
    pub fn set_proposal(&self, id: i64, state: &str, automation: Option<i64>) -> Result<()> {
        self.db.execute(
            "UPDATE automation_proposals SET state=?,automation=? WHERE id=?",
            params![state, automation, id],
        )?;
        Ok(())
    }

    /// Moves a proposal from one state to another only if it is still in the first, so two
    /// clicks on Create cannot both make an automation. True when this call moved it.
    pub fn move_proposal(&self, id: i64, from: &str, to: &str) -> Result<bool> {
        Ok(self.db.execute(
            "UPDATE automation_proposals SET state=? WHERE id=? AND state=?",
            params![to, id, from],
        )? == 1)
    }

    /// An item OSCAR posts in the conversation on its own.
    pub fn add_initiated(&self, content: &str, origin: &str) -> Result<i64> {
        self.db.execute(
            "INSERT INTO messages(role,content,status,origin) VALUES('assistant',?,'complete',?)",
            params![content, origin],
        )?;
        Ok(self.db.last_insert_rowid())
    }
}
