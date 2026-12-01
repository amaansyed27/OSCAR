//! Looking after the OSCAR Box: set it up from its image, reset it to the clean snapshot,
//! move it, and measure it. Only the distro named [`BOX`] is ever touched.
use crate::{
    home::{size_of, Homes},
    runner::{box_registered, wsl_run, BOX},
};
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// The clean snapshot, kept beside the box's disk; a reset imports it again.
const SNAPSHOT: &str = "clean.tar.gz";

#[derive(Debug, Serialize)]
pub struct BoxStatus {
    pub registered: bool,
    /// Where the box lives (its disk and snapshot).
    pub location: String,
    pub disk_bytes: u64,
    pub snapshot_bytes: u64,
    /// What /etc/oscar-box says: the architecture, Typst and the package snapshot.
    pub version: String,
    /// An image ready to set up from, when the box isn't set up yet.
    pub image: Option<String>,
}

fn arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "amd64",
    }
}

/// The built image to set up from: `OSCAR_BOX_IMAGE`, the snapshot already kept, or the one
/// `box/build.ps1` made beside the configuration root (development).
pub fn find_image(homes: &Homes, root: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("OSCAR_BOX_IMAGE").map(PathBuf::from) {
        return p.is_file().then_some(p);
    }
    let kept = homes.r#box.join(SNAPSHOT);
    if kept.is_file() {
        return Some(kept);
    }
    let built = root.join("box").join("out").join(format!("oscar-box-{}.tar.gz", arch()));
    built.is_file().then_some(built)
}

pub async fn status(homes: &Homes, root: &Path) -> BoxStatus {
    let registered = box_registered().await;
    let version = if registered {
        wsl_run(&["-d", BOX, "-u", "root", "--exec", "cat", "/etc/oscar-box"], Duration::from_secs(60))
            .await
            .map(|v| v.trim().to_owned())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let dir = homes.r#box.clone();
    let (disk, snapshot) = tokio::task::spawn_blocking(move || {
        (size_of(&dir.join("disk")), size_of(&dir.join(SNAPSHOT)))
    })
    .await
    .unwrap_or_default();
    BoxStatus {
        registered,
        location: homes.r#box.display().to_string(),
        disk_bytes: disk,
        snapshot_bytes: snapshot,
        version,
        image: find_image(homes, root).map(|p| p.display().to_string()),
    }
}

/// Imports the box from `image`, keeping a copy as the clean snapshot.
pub async fn install(homes: &Homes, image: &Path) -> Result<()> {
    if box_registered().await {
        return Err(anyhow!("The OSCAR Box is already set up."));
    }
    let snapshot = homes.r#box.join(SNAPSHOT);
    std::fs::create_dir_all(&homes.r#box)?;
    if image != snapshot {
        let (from, to) = (image.to_owned(), snapshot.clone());
        tokio::task::spawn_blocking(move || std::fs::copy(from, to)).await??;
    }
    import(homes).await
}

async fn import(homes: &Homes) -> Result<()> {
    let disk = homes.r#box.join("disk");
    std::fs::create_dir_all(&disk)?;
    let (disk, snapshot) = (disk.display().to_string(), homes.r#box.join(SNAPSHOT).display().to_string());
    wsl_run(
        &["--import", BOX, &disk, &snapshot, "--version", "2"],
        Duration::from_secs(1800),
    )
    .await?;
    // The disk gives space back to Windows as files are deleted inside.
    let _ = wsl_run(&["--manage", BOX, "--set-sparse", "true"], Duration::from_secs(120)).await;
    Ok(())
}

/// Throws the box away and imports the clean snapshot again.
pub async fn reset(homes: &Homes) -> Result<()> {
    if !homes.r#box.join(SNAPSHOT).is_file() {
        return Err(anyhow!("There is no clean snapshot to reset to."));
    }
    if box_registered().await {
        wsl_run(&["--unregister", BOX], Duration::from_secs(600)).await?;
    }
    import(homes).await
}

/// Moves the box (its disk and snapshot) into `to`. Returns the new homes.
pub async fn relocate(homes: &Homes, to: &Path) -> Result<Homes> {
    if to.starts_with(&homes.r#box) || homes.r#box == to {
        return Err(anyhow!("That is where the box already is."));
    }
    std::fs::create_dir_all(to)?;
    if std::fs::read_dir(to)?.next().is_some() {
        return Err(anyhow!("Pick an empty folder for the box."));
    }
    if box_registered().await {
        let _ = wsl_run(&["--terminate", BOX], Duration::from_secs(60)).await;
        let disk = to.join("disk").display().to_string();
        // WSL copies the disk and removes the old one itself; then the box must answer. WSL
        // lets go of a stopped box's disk only when its VM idles out, about a minute after the
        // last distro stops, so a busy disk is waited for, not fought over.
        let mut tries = 0;
        loop {
            match wsl_run(&["--manage", BOX, "--move", &disk], Duration::from_secs(3600)).await {
                Err(e) if e.to_string().contains("SHARING_VIOLATION") => {
                    if tries == 40 {
                        let _ = std::fs::remove_dir_all(to);
                        return Err(anyhow!("WSL is still using the box's disk, so nothing was moved. Close any other WSL window or Docker, wait a minute, and try again."));
                    }
                    tries += 1;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
                done => {
                    done?;
                    break;
                }
            };
        }
        let answers = wsl_run(&["-d", BOX, "-u", "root", "--exec", "cat", "/etc/oscar-box"], Duration::from_secs(120)).await;
        if !matches!(&answers, Ok(v) if !v.trim().is_empty()) {
            return Err(anyhow!("The box's disk moved to {} but the box does not start there. Reset it from Storage.", to.display()));
        }
    }
    // The snapshot: renamed on one drive; across drives copied, checked, then removed.
    let snapshot = homes.r#box.join(SNAPSHOT);
    if snapshot.is_file() {
        let target = to.join(SNAPSHOT);
        if std::fs::rename(&snapshot, &target).is_err() {
            let copied = std::fs::copy(&snapshot, &target);
            let whole = matches!(copied, Ok(n) if n == std::fs::metadata(&snapshot)?.len());
            if !whole {
                let _ = std::fs::remove_file(&target);
                return Err(anyhow!("The box moved, but its clean snapshot could not be copied; it stays in {}.", homes.r#box.display()));
            }
            std::fs::remove_file(&snapshot)?;
        }
    }
    let _ = std::fs::remove_dir(homes.r#box.join("disk"));
    let _ = std::fs::remove_dir(&homes.r#box);
    let mut moved = homes.clone();
    moved.r#box = to.to_owned();
    moved.save()?;
    Ok(moved)
}
