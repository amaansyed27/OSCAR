//! Attachments: validation, isolated parsing, passages and page previews.
use crate::{
    action::ImportAttachment,
    domain::AttachmentRef,
    store::Store,
    text::{count, fts, re},
};
use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read},
    path::Path,
};
pub const MAX_FILE: usize = 25 * 1024 * 1024;
const MAX_TEXT: usize = 12_000_000;

/// A stored original file.
#[derive(Clone, Debug)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub bytes: i64,
    pub path: String,
}

/// A picture a vision model can look at.
#[derive(Clone, Debug)]
pub struct Image {
    pub name: String,
    pub url: String,
}
impl Image {
    fn new(name: String, mime: &str, bytes: &[u8]) -> Self {
        Self {
            name,
            url: format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
        }
    }
    pub fn part(&self) -> Value {
        json!({"type": "image_url", "image_url": {"url": self.url}})
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Passage {
    Text {
        attachment: String,
        name: String,
        chunk: i64,
        text: String,
    },
    Coverage {
        attachment: String,
        name: String,
        total_chunks: i64,
        retrieval: &'static str,
    },
}

/// What attachments contribute to one turn.
#[derive(Default)]
pub struct Evidence {
    pub passages: Vec<Passage>,
    pub images: Vec<Image>,
    /// Documents whose pages or pictures need looking at.
    pub visual: Vec<Attachment>,
}

#[derive(Serialize)]
pub struct Imported {
    #[serde(flatten)]
    pub file: AttachmentRef,
    pub chunks: usize,
}
fn mime(name: &str, bytes: &[u8]) -> Result<&'static str> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let image = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    };
    if let Some(m) = image {
        return Ok(m);
    }
    match ext.as_str(){"pdf" if bytes.starts_with(b"%PDF")=>Ok("application/pdf"),"docx"=>Ok("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),"xlsx"=>Ok("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),"pptx"=>Ok("application/vnd.openxmlformats-officedocument.presentationml.presentation"),"txt"|"md"|"rs"|"py"|"js"|"ts"|"html"|"css"|"json"|"jsonl"|"log"|"csv"|"tsv"|"xml"|"yaml"|"yml"|"sql"|"toml"=>{std::str::from_utf8(bytes).map_err(|_|anyhow!("This text file is not UTF-8."))?;Ok("text/plain")},_=>Err(anyhow!("Unsupported file type. Audio, video, executable files and macro-enabled documents are not accepted."))}
}
fn zip_guard(bytes: &[u8]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    if zip.len() > 5000 {
        return Err(anyhow!("Document contains too many entries."));
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let file = zip.by_index(i)?;
        let name = file.name().to_lowercase();
        if file.enclosed_name().is_none()
            || name.contains("vbaproject")
            || name.ends_with(".exe")
            || file.is_symlink()
        {
            return Err(anyhow!("Unsafe document package."));
        }
        total = total.saturating_add(file.size());
        if total > 50_000_000
            || file.size() > 20_000_000
            || file.size() > file.compressed_size().saturating_mul(300).max(1_000_000)
        {
            return Err(anyhow!("Document expansion exceeds safe limits."));
        }
    }
    Ok(())
}
pub fn extract(bytes: &[u8], name: &str) -> Result<String> {
    let kind = mime(name, bytes)?;
    if kind.starts_with("image/") {
        return Ok(String::new());
    }
    if kind == "text/plain" {
        return Ok(std::str::from_utf8(bytes)?.to_owned());
    }
    if kind == "application/pdf" {
        return pdf_extract::extract_text_from_mem(bytes).map_err(|_| {
            anyhow!("PDF could not be extracted; scanned PDFs need an available vision workflow.")
        });
    }
    zip_guard(bytes)?;
    if name.to_lowercase().ends_with(".xlsx") {
        use calamine::{open_workbook_auto_from_rs, Reader};
        let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))?;
        let mut text = String::new();
        for sheet in workbook.sheet_names().to_owned() {
            text.push_str(&format!("\nSheet: {sheet}\n"));
            if let Ok(range) = workbook.worksheet_range(&sheet) {
                if range.height().saturating_mul(range.width()) > 500000 {
                    return Err(anyhow!("Workbook exceeds the supported cell limit."));
                }
                for row in range.rows() {
                    text.push_str(
                        &row.iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("\t"),
                    );
                    text.push('\n');
                    if text.len() > MAX_TEXT {
                        return Err(anyhow!("Workbook extracted text exceeds the limit."));
                    }
                }
            }
        }
        return Ok(text);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut names: Vec<String> = zip
        .file_names()
        .filter(|n| {
            *n == "word/document.xml" || (n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        })
        .map(String::from)
        .collect();
    names.sort_by_key(|n| {
        re(r"\d+")
            .find(n)
            .and_then(|m| m.as_str().parse::<usize>().ok())
            .unwrap_or(0)
    });
    let mut text = String::new();
    for name in names {
        let mut xml = String::new();
        zip.by_name(&name)?
            .take(20_000_001)
            .read_to_string(&mut xml)?;
        let mut reader = quick_xml::Reader::from_str(&xml);
        let mut in_text = false;
        loop {
            match reader.read_event() {
                Ok(quick_xml::events::Event::Start(e)) => {
                    in_text = e.local_name().as_ref() == b"t";
                }
                Ok(quick_xml::events::Event::Text(e)) if in_text => {
                    text.push_str(&quick_xml::escape::unescape(&e.decode()?)?);
                    text.push(' ');
                }
                Ok(quick_xml::events::Event::End(e)) => {
                    if e.local_name().as_ref() == b"p" {
                        text.push('\n');
                    }
                    in_text = false;
                }
                Ok(quick_xml::events::Event::Eof) => break,
                Err(_) => return Err(anyhow!("Document XML is invalid.")),
                _ => {}
            }
        }
        text.push('\n');
    }
    if text.trim().is_empty() {
        return Err(anyhow!("No readable document text was found."));
    }
    Ok(text)
}
pub struct Staged {
    id: String,
    name: String,
    kind: String,
    bytes: usize,
    path: std::path::PathBuf,
    digest: String,
    text: String,
}
pub fn stage(dir: &Path, file: &ImportAttachment) -> Result<Staged> {
    let name = file.name.as_str();
    if name.is_empty()
        || name.len() > 240
        || Path::new(name).file_name().and_then(|s| s.to_str()) != Some(name)
        || name.contains(['/', '\\', '\0'])
    {
        return Err(anyhow!("Invalid attachment name."));
    }
    let raw = file.data.as_str();
    if raw.len() > MAX_FILE * 4 / 3 + 8 {
        return Err(anyhow!("Attachment exceeds 25 MiB."));
    }
    let bytes = STANDARD
        .decode(raw)
        .map_err(|_| anyhow!("Invalid file data."))?;
    if bytes.len() > MAX_FILE {
        return Err(anyhow!("Attachment exceeds 25 MiB."));
    }
    let kind = mime(name, &bytes)?;
    if kind.starts_with("image/") {
        let (width, height) = image::ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions()
            .map_err(|_| anyhow!("Image header is invalid."))?;
        if width == 0
            || height == 0
            || width > 16000
            || height > 16000
            || u64::from(width) * u64::from(height) > 64000000
        {
            return Err(anyhow!("Image dimensions exceed safe limits."));
        }
    }

    if kind.contains("openxml") {
        zip_guard(&bytes)?;
    }
    let id = uuid::Uuid::new_v4().to_string();
    std::fs::create_dir_all(dir)?;
    let path = crate::home::free_name(dir, name);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes))?;
    // Native parsing executes in a resource-limited helper process; it cannot stall the UI.
    let text = if kind.starts_with("image/") {
        String::new()
    } else {
        match isolated_extract(&path, name) {
            Ok(t) => t,
            Err(e) => {
                let _ = std::fs::remove_file(&path);
                return Err(e);
            }
        }
    };
    if text.len() > MAX_TEXT {
        let _ = std::fs::remove_file(&path);
        return Err(anyhow!("Extracted text exceeds 12 MB; split the document."));
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    Ok(Staged {
        id,
        name: name.into(),
        kind: kind.into(),
        bytes: bytes.len(),
        path,
        digest,
        text,
    })
}
pub fn commit(s: &Store, staged: Staged) -> Result<Imported> {
    let text: Vec<char> = staged.text.trim().chars().collect();
    s.transaction(|| {
        s.db.execute(
            "INSERT INTO attachments(id,name,mime,bytes,path,sha256) VALUES(?,?,?,?,?,?)",
            params![
                staged.id,
                staged.name,
                staged.kind,
                staged.bytes as i64,
                staged.path.to_string_lossy(),
                staged.digest
            ],
        )?;
        for (ordinal, start) in (0..text.len()).step_by(1800).enumerate() {
            let chunk: String = text[start..(start + 2200).min(text.len())].iter().collect();
            s.db.execute(
                "INSERT INTO attachment_chunks(attachment,ordinal,text) VALUES(?,?,?)",
                params![staged.id, ordinal as i64, chunk],
            )?;
        }
        Ok(())
    })?;
    Ok(Imported {
        chunks: text.len().div_ceil(1800),
        file: AttachmentRef {
            id: staged.id,
            name: staged.name,
            mime: staged.kind,
            bytes: staged.bytes as i64,
        },
    })
}

impl Store {
    pub fn attachment(&self, id: &str) -> Result<Attachment> {
        self.row(
            "SELECT id,name,mime,bytes,path FROM attachments WHERE id=?",
            [id],
            |r| {
                Ok(Attachment {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    mime: r.get(2)?,
                    bytes: r.get(3)?,
                    path: r.get(4)?,
                })
            },
        )?
        .ok_or_else(|| anyhow!("Attachment unavailable."))
    }
    pub fn attachment_info(&self, id: &str) -> Result<Option<AttachmentRef>> {
        self.row(
            "SELECT id,name,mime,bytes FROM attachments WHERE id=?",
            [id],
            |r| {
                Ok(AttachmentRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    mime: r.get(2)?,
                    bytes: r.get(3)?,
                })
            },
        )
    }
    pub fn attachment_preview(&self, id: &str, chunk: i64) -> Result<Value> {
        let a = self.attachment(id)?;
        if a.mime.starts_with("image/") {
            let image = Image::new(a.name, &a.mime, &std::fs::read(&a.path)?);
            return Ok(json!({"name": image.name, "image": image.url}));
        }
        let text: Vec<String> = self.rows(
            "SELECT text FROM attachment_chunks WHERE attachment=? AND ordinal>=? ORDER BY ordinal LIMIT 3",
            params![id, chunk],
            |r| r.get(0),
        )?;
        Ok(json!({"name": a.name, "text": text.join("\n\n"), "excerpt": true, "chunk": chunk}))
    }
}

/// The helper process that parses one untrusted document. The host executable
/// must call this before doing anything else.
pub fn run_extract_helper(args: &[String]) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some("--extract-document") {
        return None;
    }
    let work = || -> Result<()> {
        use std::io::Write;
        // Wait until the parent has applied resource limits.
        std::io::stdin().read_exact(&mut [0u8; 1])?;
        let (Some(path), Some(name)) = (args.get(2), args.get(3)) else {
            return Err(anyhow!("Missing file."));
        };
        let bytes = std::fs::read(path)?;
        if bytes.len() > MAX_FILE {
            return Err(anyhow!("File limit."));
        }
        let text = extract(&bytes, name)?;
        if text.len() > MAX_TEXT {
            return Err(anyhow!("Text limit."));
        }
        Ok(std::io::stdout().write_all(text.as_bytes())?)
    };
    Some(if work().is_ok() { 0 } else { 2 })
}

fn isolated_extract(path: &Path, name: &str) -> Result<String> {
    use std::process::{Command, Stdio};
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--extract-document")
        .arg(path)
        .arg(name)
        .env_clear()
        .env(
            "SystemRoot",
            std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn()?;
    #[cfg(windows)]
    let _limits = ParserJob::attach(&child).inspect_err(|_| {
        let _ = child.kill();
    })?;

    {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(b"1")?;
    }
    let output = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        let _ = output.take(12_000_001).read_to_end(&mut bytes);
        bytes
    });
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed().as_secs() > 12 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!(
                "Document parsing timed out; no partial extraction was accepted."
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let bytes = reader
        .join()
        .map_err(|_| anyhow!("Document parser failed."))?;
    if !status.success() || bytes.len() > MAX_TEXT {
        return Err(anyhow!(
            "Document parser could not safely extract this file."
        ));
    }
    Ok(String::from_utf8(bytes)?)
}
pub fn evidence(s: &Store, ids: &[String], text: &str, budget: usize) -> Result<Evidence> {
    if ids.len() > 8 {
        return Err(anyhow!("Attach at most eight files per message."));
    }
    let mut found = Evidence::default();
    let mut used = 0;
    let query = fts(text);
    let visual_request = re(r"(?i)\b(figure|diagram|chart|scan|ocr|layout|illustration|visual|embedded image|page\s+\d+)\b").is_match(text);
    for id in ids {
        let a = s.attachment(id)?;
        if a.mime.starts_with("image/") {
            if a.bytes > 20_000_000 {
                return Err(anyhow!("Image exceeds 20 MB."));
            }
            let bytes = std::fs::read(&a.path)?;
            found.images.push(Image::new(a.name, &a.mime, &bytes));
            continue;
        }
        let read = |r: &rusqlite::Row<'_>| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?));
        let mut rows = if query.is_empty() {
            vec![]
        } else {
            s.rows("SELECT c.ordinal,c.text FROM attachment_fts f JOIN attachment_chunks c ON c.id=f.rowid WHERE attachment_fts MATCH ? AND c.attachment=? ORDER BY rank LIMIT 8", params![query, id], read)?
        };
        if rows.is_empty() {
            rows = s.rows("SELECT ordinal,text FROM attachment_chunks WHERE attachment=? ORDER BY ordinal LIMIT 8", [id], read)?;
        }
        for (chunk, text) in rows {
            let cost = count(&text) + 40;
            if used + cost <= budget {
                used += cost;
                found.passages.push(Passage::Text {
                    attachment: id.clone(),
                    name: a.name.clone(),
                    chunk,
                    text,
                });
            }
        }
        let total_chunks = s.number(
            "SELECT count(*) FROM attachment_chunks WHERE attachment=?",
            [id],
        )?;
        found.passages.push(Passage::Coverage {
            attachment: id.clone(),
            name: a.name.clone(),
            total_chunks,
            retrieval: "Selected passages only when the document exceeds available context. Original file retained; do not claim all pages were reviewed.",
        });
        let pdf = a.mime == "application/pdf";
        if (pdf && (total_chunks == 0 || visual_request))
            || (a.mime.contains("openxmlformats") && visual_request)
        {
            found.visual.push(a);
        }
    }
    Ok(found)
}

/// Pages or embedded pictures of documents that need looking at.
pub fn render_visuals(documents: &[Attachment], page: Option<usize>) -> Result<Vec<Image>> {
    if documents.len() > 2 {
        return Err(anyhow!(
            "Attach at most two documents requiring visual review per turn."
        ));
    }
    let mut images = vec![];
    for document in documents {
        images.extend(if document.mime == "application/pdf" {
            render_pdf_preview(document, page)?
        } else {
            embedded_visuals(document)?
        });
    }
    Ok(images)
}

/// Render an explicitly bounded PDF preview outside the database lock.
fn render_pdf_preview(pdf: &Attachment, requested_page: Option<usize>) -> Result<Vec<Image>> {
    use std::process::{Command, Stdio};
    let temp = tempfile::tempdir()?;
    let prefix = temp.path().join("page");
    let mut command = Command::new("pdftoppm");
    let first = requested_page.unwrap_or(1);
    let last = requested_page.unwrap_or(2);
    command
        .args([
            "-f",
            &first.to_string(),
            "-l",
            &last.to_string(),
            "-scale-to",
            "1600",
            "-png",
        ])
        .arg(&pdf.path)
        .arg(&prefix)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env(
            "SystemRoot",
            std::env::var_os("SystemRoot").unwrap_or_default(),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|_| anyhow!("PDF visual review requires Poppler's pdftoppm on PATH."))?;
    #[cfg(windows)]
    let _limits = ParserJob::attach(&child).inspect_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
    })?;
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed().as_secs() >= 12 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("PDF preview rendering timed out."));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    if !status.success() {
        return Err(anyhow!(
            "Could not render the PDF preview. Check that the PDF opens and is unlocked."
        ));
    }
    let mut files = std::fs::read_dir(temp.path())?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|file| file.file_name());
    let rendered_last = first + files.len().min(2).saturating_sub(1);
    let mut pages = Vec::new();
    for (index, file) in files.into_iter().take(2).enumerate() {
        if file.metadata()?.len() > 8_000_000 {
            return Err(anyhow!("Rendered PDF page exceeds the image limit."));
        }
        let name = format!(
            "{} (PDF page {}; visual preview covers only pages {}–{})",
            pdf.name,
            first + index,
            first,
            rendered_last
        );
        pages.push(Image::new(name, "image/png", &std::fs::read(file.path())?));
    }
    if pages.is_empty() {
        return Err(anyhow!("PDF had no renderable preview pages."));
    }
    Ok(pages)
}

/// Read embedded raster media from an already-supported Office document.
pub fn embedded_visuals(document: &Attachment) -> Result<Vec<Image>> {
    let bytes = std::fs::read(&document.path)?;
    if bytes.len() > MAX_FILE {
        return Err(anyhow!("Office document exceeds the attachment limit."));
    }
    zip_guard(&bytes)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut previews = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let path = entry.name().to_owned();
        if !["word/media/", "xl/media/", "ppt/media/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
            || entry.size() > 4_000_000
        {
            continue;
        }
        let mut bytes = Vec::new();
        (&mut entry).take(4_000_001).read_to_end(&mut bytes)?;
        if bytes.len() > 4_000_000 {
            continue;
        }
        let Ok(kind) = mime(&path, &bytes) else {
            continue;
        };
        if !kind.starts_with("image/") {
            continue;
        }
        let Ok((width, height)) = image::ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions()
        else {
            continue;
        };
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 32_000_000 {
            continue;
        }
        let name = format!(
            "{} (embedded image {}; document layout and other media not reviewed)",
            document.name,
            path.rsplit('/').next().unwrap_or("image")
        );
        previews.push(Image::new(name, kind, &bytes));
        if previews.len() == 2 {
            break;
        }
    }
    Ok(previews)
}

#[cfg(windows)]
struct ParserJob(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl ParserJob {
    fn attach(child: &std::process::Child) -> Result<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(anyhow!("Could not isolate document parser."));
        }
        let job = Self(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.ProcessMemoryLimit = 512 * 1024 * 1024;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        if unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as _,
                std::mem::size_of_val(&limits) as u32,
            )
        } == 0
            || unsafe { AssignProcessToJobObject(handle, child.as_raw_handle() as _) } == 0
        {
            return Err(anyhow!("Windows could not apply document parser limits."));
        }
        Ok(job)
    }
}
#[cfg(windows)]
impl Drop for ParserJob {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Only citations to exact passages actually supplied in this request are actionable.
pub fn ground_references(answer: &str, passages: &[Passage]) -> String {
    let supplied = |id: &str, ordinal: i64| {
        passages.iter().any(|p| {
            matches!(p, Passage::Text { attachment, chunk, .. } if attachment == id && *chunk == ordinal)
        })
    };
    re(r"\[D:([A-Za-z0-9-]+):(\d+)\]")
        .replace_all(answer, |c: &regex::Captures| {
            if supplied(&c[1], c[2].parse().unwrap_or(-1)) {
                c[0].to_string()
            } else {
                "[document source unavailable]".into()
            }
        })
        .into_owned()
}
