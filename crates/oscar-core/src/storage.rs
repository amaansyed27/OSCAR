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

/// Moves everything in the OSCAR folder into `to` (empty or new). Returns the new homes.
pub fn move_folder(homes: &Homes, to: &Path) -> Result<Homes> {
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
        for entry in std::fs::read_dir(&homes.folder)? {
            let entry = entry?;
            crate::home::move_item(&entry.path(), &to.join(entry.file_name()))?;
        }
        let _ = std::fs::remove_dir(&homes.folder);
    }
    let mut moved = homes.clone();
    moved.folder = to.to_owned();
    moved.save()?;
    Ok(moved)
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
        let moved = sandbox::relocate(&self.homes(), &to).await?;
        *self.homes.lock().unwrap() = moved;
        self.storage().await
    }
    pub async fn move_oscar_folder(&self, to: PathBuf) -> Result<Value> {
        let homes = self.homes();
        let moved = {
            let (h, t) = (homes.clone(), to.clone());
            tokio::task::spawn_blocking(move || move_folder(&h, &t)).await??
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
        let moved = move_folder(&homes, &to).unwrap();
        assert_eq!(std::fs::read(to.join("Creations/Plan/a.pdf")).unwrap(), b"a");
        assert!(to.join("mine.txt").exists() && !homes.folder.exists());
        assert_eq!(Homes::at(&insides).folder, moved.folder);
        // Not into a folder with things in it, and not into the insides.
        assert!(move_folder(&moved, &insides.join("x")).is_err());
        let full = dir.path().join("full");
        std::fs::create_dir_all(&full).unwrap();
        std::fs::write(full.join("x"), b"x").unwrap();
        assert!(move_folder(&moved, &full).is_err());
    }
}
