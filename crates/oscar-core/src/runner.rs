//! The runner: files in, code or a command, a time and memory limit, cancel, files out.
//! The first backend is the OSCAR Box (a WSL2 distro OSCAR owns). Slice 08 adds a native
//! backend behind the same interface. Fixture tests use [`Fake`].
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

/// The distro's name. OSCAR only ever imports, resets or removes this one.
pub const BOX: &str = "oscar-box";
/// Longest a run may take.
pub const MAX_WAIT: Duration = Duration::from_secs(600);
/// Most output kept from a run's stdout or stderr.
const MAX_OUTPUT: usize = 64 * 1024;
/// Most bytes of files a run may bring back.
const MAX_FILES_OUT: u64 = 200 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Python,
    Node,
    Shell,
}
impl Language {
    fn program(self) -> (&'static str, &'static str) {
        match self {
            Language::Python => ("python3", "main.py"),
            Language::Node => ("node", "main.js"),
            Language::Shell => ("sh", "main.sh"),
        }
    }
}

/// One run.
#[derive(Clone, Debug)]
pub struct Job {
    /// Files placed in the run's folder before it starts: (name or relative path, bytes).
    pub files: Vec<(String, Vec<u8>)>,
    /// Folders copied in whole (a skill's engine), as (local folder, name inside the run).
    pub folders: Vec<(PathBuf, String)>,
    /// What to run: code in a language, or a command line inside the run's folder.
    pub code: Option<(Language, String)>,
    pub command: Vec<String>,
    pub timeout: Duration,
    pub memory_mb: u32,
    /// Off unless the caller allowed it; then the run has its own empty network.
    pub network: bool,
}
impl Default for Job {
    fn default() -> Self {
        Self {
            files: vec![],
            folders: vec![],
            code: None,
            command: vec![],
            timeout: Duration::from_secs(120),
            memory_mb: 2048,
            network: false,
        }
    }
}

/// What a run left behind.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Outcome {
    pub exit: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    /// Files the run made or changed, copied out, as paths relative to the out folder.
    pub files: Vec<String>,
}

#[async_trait]
pub trait Runner: Send + Sync {
    fn name(&self) -> &'static str;
    /// Runs `job`; files it made are copied into `out`.
    async fn run(&self, job: Job, out: &Path, cancel: &CancellationToken) -> Result<Outcome>;
}

pub type Shared = Arc<dyn Runner>;

fn cap(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_OUTPUT)]).into_owned();
    if bytes.len() > MAX_OUTPUT {
        format!("{s}\n…[cut]")
    } else {
        s
    }
}

/// A name inside the run's folder: relative, no `..`, no drive.
fn safe_relative(name: &str) -> Result<PathBuf> {
    let p = Path::new(name);
    if name.is_empty()
        || p.is_absolute()
        || name.contains(':')
        || p.components().any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(anyhow!("{name} is not a file name inside the run."));
    }
    Ok(p.to_owned())
}

fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            if entry.file_name() != "__pycache__" {
                copy_folder(&entry.path(), &target)?;
            }
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Puts a job's files into `work`. Returns the inputs' names, so they aren't sent back.
fn stage(job: &Job, work: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(work)?;
    let mut inputs = vec![];
    for (name, bytes) in &job.files {
        let rel = safe_relative(name)?;
        let path = work.join(&rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, bytes)?;
        inputs.push(rel);
    }
    for (folder, name) in &job.folders {
        let rel = safe_relative(name)?;
        copy_folder(folder, &work.join(&rel))?;
        inputs.push(rel);
    }
    if let Some((language, code)) = &job.code {
        let file = PathBuf::from(language.program().1);
        std::fs::write(work.join(&file), code)?;
        inputs.push(file);
    }
    Ok(inputs)
}

/// The command line a job runs, inside its folder.
fn command_of(job: &Job) -> Result<Vec<String>> {
    if let Some((language, _)) = &job.code {
        let (program, file) = language.program();
        return Ok(vec![program.into(), file.into()]);
    }
    if job.command.is_empty() {
        return Err(anyhow!("Nothing to run."));
    }
    Ok(job.command.clone())
}

/// Copies what the run made (everything but its inputs) from `work` into `out`.
fn collect(work: &Path, inputs: &[PathBuf], out: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, root: &Path, inputs: &[PathBuf], found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(root).unwrap_or(&path).to_owned();
            if inputs.iter().any(|i| rel.starts_with(i)) {
                continue;
            }
            match entry.file_type() {
                Ok(t) if t.is_dir() => walk(&path, root, inputs, found),
                Ok(t) if t.is_file() => found.push(rel),
                _ => {}
            }
        }
    }
    let mut found = vec![];
    walk(work, work, inputs, &mut found);
    found.sort();
    let mut total = 0;
    let mut names = vec![];
    for rel in found {
        let from = work.join(&rel);
        total += from.metadata().map(|m| m.len()).unwrap_or(0);
        if total > MAX_FILES_OUT {
            return Err(anyhow!("The run made more than 200 MB of files."));
        }
        let to = out.join(&rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&from, &to)?;
        names.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(names)
}

// ---- The OSCAR Box ----

fn wsl() -> tokio::process::Command {
    let mut c = tokio::process::Command::new("wsl.exe");
    // wsl.exe's own messages in UTF-8, not UTF-16.
    c.env("WSL_UTF8", "1");
    c.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    c
}

/// Runs wsl.exe with `args` and returns its output; an error carries what WSL said.
pub async fn wsl_run(args: &[&str], wait: Duration) -> Result<String> {
    let mut c = wsl();
    c.args(args);
    let child = crate::mcp::contained(c).spawn().context("wsl.exe is not available")?;
    let out = tokio::time::timeout(wait, Box::into_pin(child.wait_with_output()))
        .await
        .map_err(|_| anyhow!("WSL did not answer within {} s.", wait.as_secs()))??;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .replace('\0', "");
    if out.status.success() {
        Ok(text)
    } else {
        Err(anyhow!("{}", text.trim()))
    }
}

/// Whether the box is imported.
pub async fn box_registered() -> bool {
    wsl_run(&["--list", "--quiet"], Duration::from_secs(30))
        .await
        .map(|l| l.lines().any(|n| n.trim() == BOX))
        .unwrap_or(false)
}

/// The OSCAR Box as a runner. Each run gets `/exchange/<id>`, which Windows reaches at
/// `\\wsl.localhost\oscar-box\exchange\<id>`.
pub struct WslBox;

impl WslBox {
    fn exchange(id: &str) -> PathBuf {
        PathBuf::from(format!(r"\\wsl.localhost\{BOX}\exchange\{id}"))
    }
    async fn root(args: &[&str], wait: Duration) -> Result<String> {
        let mut all = vec!["-d", BOX, "-u", "root", "--exec"];
        all.extend_from_slice(args);
        wsl_run(&all, wait).await
    }
}

#[async_trait]
impl Runner for WslBox {
    fn name(&self) -> &'static str {
        "box"
    }
    async fn run(&self, job: Job, out: &Path, cancel: &CancellationToken) -> Result<Outcome> {
        if !box_registered().await {
            return Err(anyhow!("The OSCAR Box is not set up yet. Set it up in Settings → Storage."));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let inside = format!("/exchange/{id}");
        Self::root(&["mkdir", "-p", &format!("{inside}/work")], Duration::from_secs(60)).await?;
        Self::root(&["chown", "-R", "box:box", &inside], Duration::from_secs(30)).await?;
        let work = Self::exchange(&id).join("work");
        let result = async {
            let staged = job.clone();
            let work_in = work.clone();
            let inputs = tokio::task::spawn_blocking(move || stage(&staged, &work_in)).await??;
            let timeout = job.timeout.min(MAX_WAIT);
            let (wall, memory, net) = (
                timeout.as_secs().max(1).to_string(),
                job.memory_mb.clamp(128, 8192).to_string(),
                if job.network { "1" } else { "0" },
            );
            let command = command_of(&job)?;
            let mut c = wsl();
            c.args(["-d", BOX, "-u", "root", "--exec", "/usr/local/bin/oscar-run"])
                .args([inside.as_str(), wall.as_str(), memory.as_str(), net, "--"])
                .args(&command);
            let child = crate::mcp::contained(c).spawn()?;
            let output = tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = Self::root(&["pkill", "-KILL", "-u", "box"], Duration::from_secs(20)).await;
                    return Err(anyhow!("Stopped."));
                }
                r = tokio::time::timeout(timeout + Duration::from_secs(30), Box::into_pin(child.wait_with_output())) => match r {
                    Err(_) => {
                        let _ = Self::root(&["pkill", "-KILL", "-u", "box"], Duration::from_secs(20)).await;
                        return Ok(Outcome { timed_out: true, ..Default::default() });
                    }
                    Ok(r) => r?,
                },
            };
            let code = output.status.code();
            // `timeout -s KILL` ends the run with 137 when its time is up.
            let timed_out = code == Some(137);
            let (work_out, out_dir) = (work.clone(), out.to_owned());
            let files =
                tokio::task::spawn_blocking(move || collect(&work_out, &inputs, &out_dir)).await??;
            Ok(Outcome {
                exit: code,
                stdout: cap(&output.stdout),
                stderr: cap(&output.stderr),
                timed_out,
                files,
            })
        }
        .await;
        let _ = Self::root(&["rm", "-rf", &inside], Duration::from_secs(60)).await;
        result
    }
}

// ---- Fixture backend ----

/// A runner for fixture tests: runs nothing. It answers with what the test scripted, and
/// writes the scripted files into the out folder. It records every job it was given.
#[derive(Default)]
pub struct Fake {
    pub answer: std::sync::Mutex<Outcome>,
    /// Files to "make": (relative path, bytes).
    pub makes: std::sync::Mutex<Vec<(String, Vec<u8>)>>,
    pub jobs: std::sync::Mutex<Vec<Job>>,
}

#[async_trait]
impl Runner for Fake {
    fn name(&self) -> &'static str {
        "fake"
    }
    async fn run(&self, job: Job, out: &Path, _: &CancellationToken) -> Result<Outcome> {
        command_of(&job)?;
        self.jobs.lock().unwrap().push(job);
        let mut outcome = self.answer.lock().unwrap().clone();
        for (name, bytes) in self.makes.lock().unwrap().iter() {
            let path = out.join(safe_relative(name)?);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, bytes)?;
            outcome.files.push(name.clone());
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_run() {
        assert!(safe_relative("a/b.txt").is_ok());
        for bad in ["../x", "/etc/passwd", "C:\\x", "a/../../b", ""] {
            assert!(safe_relative(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_what_the_run_made_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let (work, out) = (dir.path().join("work"), dir.path().join("out"));
        let job = Job {
            files: vec![("data/in.csv".into(), b"a,b".to_vec())],
            code: Some((Language::Python, "print(1)".into())),
            ..Default::default()
        };
        let inputs = stage(&job, &work).unwrap();
        std::fs::create_dir_all(work.join("out")).unwrap();
        std::fs::write(work.join("out/chart.png"), b"png").unwrap();
        let files = collect(&work, &inputs, &out).unwrap();
        assert_eq!(files, vec!["out/chart.png"]);
        assert_eq!(command_of(&job).unwrap(), vec!["python3", "main.py"]);
    }
}
