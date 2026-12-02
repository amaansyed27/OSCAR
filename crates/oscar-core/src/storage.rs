//! Storage: OSCAR's three places (its insides, the box, the OSCAR folder) with live sizes, and
//! moving the box or the OSCAR folder somewhere else.
use crate::{
    home::{repoint_attachments, size_of, Homes},
    runtime::Runtime,
    sandbox,
};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Free and total bytes on the drive that holds `path`.
fn drive(path: &Path) -> Option<(u64, u64)> {
    let mut at = path.to_owned();
    while !at.exists() {
        at = at.parent()?.to_owned();
    }
    space(&at)
}

#[cfg(windows)]
fn space(at: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = at.as_os_str().encode_wide().chain(Some(0)).collect();
    let (mut free, mut total, mut all_free) = (0u64, 0u64, 0u64);
    // SAFETY: a NUL-terminated path and three valid out-pointers.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut all_free) };
    (ok != 0).then_some((free, total))
}

#[cfg(not(windows))]
fn space(_: &Path) -> Option<(u64, u64)> {
    None
}

fn place(path: &Path, bytes: u64) -> Value {
    let (free, total) = drive(path).unwrap_or_default();
    json!({
        "path": path.display().to_string(),
        "bytes": bytes,
        "drive": path.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default(),
        "free": free, "total": total,
    })
}

/// Free and total bytes on the drive a path is (or would be) on, for the move confirm.
pub fn space_at(path: &Path) -> Value {
    let (free, total) = drive(path).unwrap_or_default();
    json!({"path": path.display().to_string(), "free": free, "total": total})
}

fn human(b: u64) -> String {
    let gb = b as f64 / 1e9;
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", b as f64 / 1e6) }
}

/// Room for `bytes` at `to`, with a little to spare.
fn room_for(to: &Path, bytes: u64) -> Result<()> {
    const SPARE: u64 = 256 << 20;
    if let Some((free, _)) = drive(to) {
        if free < bytes + SPARE {
            return Err(anyhow!(
                "That drive has {} free; this needs {}.",
                human(free),
                human(bytes + SPARE)
            ));
        }
    }
    Ok(())
}

/// Every plain file under `dir`, relative, with its size.
fn listing(dir: &Path) -> Result<std::collections::BTreeMap<PathBuf, u64>> {
    let mut all = std::collections::BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            let t = e.file_type()?;
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file() {
                all.insert(e.path().strip_prefix(dir)?.to_owned(), e.metadata()?.len());
            }
        }
    }
    Ok(all)
}

/// Copies a tree of plain files and folders, telling `step` the bytes copied so far.
fn copy_tree(from: &Path, to: &Path, done: &mut u64, step: &mut dyn FnMut(u64)) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = e.file_type()?;
        let target = to.join(e.file_name());
        if t.is_dir() {
            copy_tree(&e.path(), &target, done, step)?;
        } else if t.is_file() {
            *done += std::fs::copy(e.path(), &target)?;
            step(*done);
        }
    }
    Ok(())
}

/// Empties a folder OSCAR just filled, after a failed move.
fn clear(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
}

/// Copies `from` into `to`, checks every file arrived whole, then removes `from`. On any
/// failure the copy is cleared and `from` is left as it was.
fn copy_verified(from: &Path, to: &Path, step: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let before = listing(from)?;
    let total: u64 = before.values().sum();
    let mut done = 0;
    let copied = copy_tree(from, to, &mut done, &mut |d| step(d, total));
    let same = copied.is_ok() && listing(to).map(|after| after == before).unwrap_or(false);
    if !same {
        clear(to);
        return Err(match copied {
            Err(e) => anyhow!("The copy stopped ({e}); nothing was moved."),
            Ok(()) => anyhow!("The copy did not match the original; nothing was moved."),
        });
    }
    std::fs::remove_dir_all(from)?;
    Ok(())
}

/// Moves the OSCAR folder into `to` (empty or new). On one drive it is a rename; across
/// drives every file is copied, the copy is checked file by file, and only then is the old
/// folder removed. A failed or mismatched copy is cleared again and nothing moves.
pub fn move_folder(homes: &Homes, to: &Path, step: &mut dyn FnMut(u64, u64)) -> Result<Homes> {
    if to == homes.folder || to.starts_with(&homes.folder) {
        return Err(anyhow!("That is where the OSCAR folder already is."));
    }
    if to.starts_with(&homes.insides) {
        return Err(anyhow!("The OSCAR folder can't live inside OSCAR's own files."));
    }
    std::fs::create_dir_all(to)?;
    if std::fs::read_dir(to)?.next().is_some() {
        return Err(anyhow!("Pick an empty folder for the OSCAR folder."));
    }
    if homes.folder.is_dir() {
        let total: u64 = listing(&homes.folder)?.values().sum();
        // One drive: a rename moves it whole, or not at all.
        let renamed = std::fs::remove_dir(to).is_ok() && std::fs::rename(&homes.folder, to).is_ok();
        if renamed {
            step(total, total);
        } else {
            std::fs::create_dir_all(to)?;
            room_for(to, total)?;
            copy_verified(&homes.folder, to, step)?;
        }
    }
    let mut moved = homes.clone();
    moved.folder = to.to_owned();
    moved.save()?;
    Ok(moved)
}

async fn size_of_async(p: PathBuf) -> u64 {
    tokio::task::spawn_blocking(move || size_of(&p)).await.unwrap_or(0)
}

impl Runtime {
    /// The three places, measured now.
    pub async fn storage(&self) -> Result<Value> {
        let homes = self.homes();
        let root = self.root.clone();
        let box_status = sandbox::status(&homes, &root).await;
        let h = homes.clone();
        let (insides, folder, creations, received) = tokio::task::spawn_blocking(move || {
            // The box's disk lives inside the insides by default: count it once, in the box.
            let all = size_of(&h.insides);
            let inner = if h.r#box.starts_with(&h.insides) { size_of(&h.r#box) } else { 0 };
            (
                all.saturating_sub(inner),
                size_of(&h.folder),
                size_of(&h.folder.join("Creations")),
                size_of(&h.folder.join("Received")),
            )
        })
        .await?;
        let mut boxed = place(&homes.r#box, box_status.disk_bytes + box_status.snapshot_bytes);
        boxed["status"] = serde_json::to_value(&box_status)?;
        let mut folder_v = place(&homes.folder, folder);
        folder_v["creations"] = json!(creations);
        folder_v["received"] = json!(received);
        Ok(json!({
            "insides": place(&homes.insides, insides),
            "box": boxed,
            "folder": folder_v,
        }))
    }
    pub async fn set_up_box(&self) -> Result<Value> {
        let homes = self.homes();
        let image = sandbox::find_image(&homes, &self.root)
            .ok_or_else(|| anyhow!("There is no OSCAR Box image on this computer yet."))?;
        sandbox::install(&homes, &image).await?;
        self.storage().await
    }
    pub async fn reset_box(&self) -> Result<Value> {
        sandbox::reset(&self.homes()).await?;
        self.storage().await
    }
    pub async fn move_box(&self, to: PathBuf) -> Result<Value> {
        let homes = self.homes();
        let need = size_of_async(homes.r#box.clone()).await;
        {
            let t = to.clone();
            tokio::task::spawn_blocking(move || room_for(&t, need)).await??;
        }
        // WSL's own move says nothing as it goes: the size of the new place (disk, then the
        // snapshot copied after it) is the progress.
        let (watch, stop) = (to.clone(), tokio_util::sync::CancellationToken::new());
        let ticker = {
            let (stop, me) = (stop.clone(), self.emitter.clone());
            tokio::spawn(async move {
                while !stop.is_cancelled() {
                    let w = watch.clone();
                    let done = tokio::task::spawn_blocking(move || size_of(&w)).await.unwrap_or(0);
                    me(crate::event::Event::Moving { what: "box".into(), done, total: need });
                    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                }
            })
        };
        let moved = sandbox::relocate(&homes, &to).await;
        stop.cancel();
        let _ = ticker.await;
        let moved = moved?;
        *self.homes.lock().unwrap() = moved;
        self.storage().await
    }
    pub async fn move_oscar_folder(&self, to: PathBuf) -> Result<Value> {
        let homes = self.homes();
        let moved = {
            let (h, t) = (homes.clone(), to.clone());
            let me = self.emitter.clone();
            tokio::task::spawn_blocking(move || {
                let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
                move_folder(&h, &t, &mut |done, total| {
                    if last.elapsed().as_millis() >= 200 || done == total {
                        last = std::time::Instant::now();
                        me(crate::event::Event::Moving { what: "folder".into(), done, total });
                    }
                })
            })
            .await??
        };
        let (old, new) = (homes.folder.clone(), moved.folder.clone());
        self.db(move |s| repoint_attachments(&s.db, &old, &new).map(|_| ())).await?;
        *self.homes.lock().unwrap() = moved;
        self.storage().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_moves_whole_and_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let insides = dir.path().join("insides");
        std::fs::create_dir_all(&insides).unwrap();
        let homes = Homes::at(&insides);
        std::fs::create_dir_all(homes.folder.join("Creations/Plan")).unwrap();
        std::fs::write(homes.folder.join("Creations/Plan/a.pdf"), b"a").unwrap();
        std::fs::write(homes.folder.join("mine.txt"), b"m").unwrap();
        let to = dir.path().join("elsewhere");
        let moved = move_folder(&homes, &to, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(to.join("Creations/Plan/a.pdf")).unwrap(), b"a");
        assert!(to.join("mine.txt").exists() && !homes.folder.exists());
        assert_eq!(Homes::at(&insides).folder, moved.folder);
        // Not into a folder with things in it, and not into the insides.
        assert!(move_folder(&moved, &insides.join("x"), &mut |_, _| {}).is_err());
        let full = dir.path().join("full");
        std::fs::create_dir_all(&full).unwrap();
        std::fs::write(full.join("x"), b"x").unwrap();
        assert!(move_folder(&moved, &full, &mut |_, _| {}).is_err());
    }

    #[test]
    fn a_copied_move_checks_every_file_before_the_old_one_goes() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        std::fs::create_dir_all(from.join("Creations/Plan")).unwrap();
        std::fs::write(from.join("Creations/Plan/a.pdf"), vec![7u8; 5000]).unwrap();
        std::fs::write(from.join("mine.txt"), b"m").unwrap();
        let mut seen = vec![];
        copy_verified(&from, &to, &mut |d, t| seen.push((d, t))).unwrap();
        assert_eq!(std::fs::read(to.join("Creations/Plan/a.pdf")).unwrap().len(), 5000);
        assert!(!from.exists(), "the old copy goes only after the check");
        assert_eq!(seen.last(), Some(&(5001, 5001)));
        // A copy that can't finish leaves the original whole and the target empty.
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("x.txt"), b"x").unwrap();
        let blocked = dir.path().join("blocked");
        std::fs::write(&blocked, b"a file where a folder should be").unwrap();
        assert!(copy_verified(&from, &blocked.join("sub"), &mut |_, _| {}).is_err());
        assert!(from.join("x.txt").exists());
    }
}
