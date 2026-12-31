use std::{
    fs, path::{Path, PathBuf}, process::Command,
};

use log::{debug, info, trace, warn};

use crate::{
    consts::*,
    loopert_errors::{LResult, LoopertError},
    media_players::MediaPlayer,
    sync_protocols::SyncProtocol,
};

pub struct LoopertApi {
    pub(crate) media_player: Option<Box<dyn MediaPlayer>>,
    pub(crate) sync_protocol: Option<Box<dyn SyncProtocol>>,
    pub(crate) drive: Option<DriveId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopertMode {
    Loop,
    Sync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveId {
    node: PathBuf, 
    sectors: u64,
    mode: LoopertMode,
}

impl LoopertApi {
    pub fn new() -> Self {
        Self {
            media_player: None,
            sync_protocol: None,
            drive: None,
        }
    }

    pub fn probe() -> Option<DriveId> {
        let (device, mode) = Self::find_device()?;
        let node = fs::canonicalize(&device).ok()?;
        let sectors = Self::partition_size(&device)?;
        Some(DriveId { node, sectors, mode })
    }

    /// Size of a partition in 512-byte sectors, read from sysfs.
    fn partition_size(dev: &Path) -> Option<u64> {
        let real = fs::canonicalize(dev).ok()?; // e.g. /dev/sda2
        let name = real.file_name()?.to_str()?; // "sda2"
        let sectors = fs::read_to_string(format!("/sys/class/block/{name}/size")).ok()?;
        trace!("partition_size: {name} has {} sectors", sectors.trim());
        sectors.trim().parse().ok()
    }

    /// Finds the device on the USB port identified by `tag`.
    /// Returns the largest partition, or the whole disk if there is no partition table.
    fn find_on_port(tag: &str) -> Option<PathBuf> {
        let entries = match fs::read_dir("/dev/disk/by-path") {
            Ok(rd) => rd,
            Err(e) => {
                warn!("find_on_port: cannot read /dev/disk/by-path: {e}");
                return None;
            }
        };

        let mut parts: Vec<(u64, PathBuf)> = Vec::new();
        let mut whole: Option<PathBuf> = None;

        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.contains(tag) {
                continue;
            }
            let path = entry.path();
            if name.contains("-part") {
                match Self::partition_size(&path) {
                    Some(size) => parts.push((size, path)),
                    None => warn!("find_on_port: cannot read size of {}", path.display()),
                }
            } else {
                whole = Some(path); // no partition table
            }
        }

        trace!("find_on_port: tag {tag}, partitions {parts:?}, whole disk {whole:?}");
        parts
            .into_iter()
            .max_by_key(|(size, _)| *size)
            .map(|(_, path)| path)
            .or(whole)
    }

    /// Finds a drive on either port. The mode comes from the port it was found on.
    /// If both ports are occupied, the sync port wins.
    fn find_device() -> Option<(PathBuf, LoopertMode)> {
        for (tag, mode) in [(SYNC_TAG, LoopertMode::Sync), (LOOP_TAG, LoopertMode::Loop)] {
            if let Some(device) = Self::find_on_port(tag) {
                debug!("find_device: found {} on the {mode:?} port", device.display());
                return Some((device, mode));
            }
        }
        trace!("find_device: no device on any port");
        None
    }

    /// Finds the first video file in `MOUNT_POINT`, alphabetically.
    fn find_video_path() -> Option<PathBuf> {
        let mut videos: Vec<PathBuf> = fs::read_dir(MOUNT_POINT)
            .ok()?
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| EXTS.contains(&x.to_lowercase().as_str()))
                    .unwrap_or(false)
            })
            .collect();

        videos.sort();
        trace!("find_video_path: candidates {videos:?}");

        let video = videos.into_iter().next();
        if let Some(v) = &video {
            debug!("find_video_path: selected {}", v.display());
        }
        video
    }

    /// Mounts the drive found on either USB port, read-only.
    pub fn mount(&mut self) -> LResult<LoopertMode> {
        let (device, mode) = Self::find_device().ok_or(LoopertError::NoDevice)?;

        debug!("mount: mounting {} at {MOUNT_POINT}", device.display());
        fs::create_dir_all(MOUNT_POINT)?;

        let output = Command::new("mount")
            .args(["-o", "ro,noatime,nodev,nosuid,noexec"])
            .arg(&device)
            .arg(MOUNT_POINT)
            .output()?;

        if !output.status.success() {
            return Err(LoopertError::MountFailed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }

        info!("mount: mounted {} ({mode:?} mode)", device.display());

        let sectors = Self::partition_size(device.as_path()).unwrap();
        self.drive = Some(DriveId {
            node: device,
            sectors,
            mode,
        });

        Ok(mode)
    }

    /// Lazily unmounts `MOUNT_POINT`, so it also works after the drive was pulled.
    pub fn unmount(&mut self) -> LResult<()> {
        debug!("unmount: unmounting {MOUNT_POINT}");

        let output = Command::new("umount").arg("-l").arg(MOUNT_POINT).output()?;

        if !output.status.success() {
            return Err(LoopertError::UnmountFailed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }

        self.drive = None;

        info!("unmount: unmounted {MOUNT_POINT}");
        Ok(())
    }

    /// Shows the logo until something replaces it.
    pub fn display_logo(&mut self) -> LResult<()> {
        let player = self.media_player.as_mut().ok_or(LoopertError::NoPlayer)?;

        debug!("display_logo: showing logo until replacement");
        player.hold_logo()?;

        info!("display_logo: logo shown");
        Ok(())
    }

    pub fn display_error(&mut self, error: LoopertError) -> LResult<()> {
        let path = match error {
            LoopertError::NoDevice => LOGO_ERR_DRIVE,
            LoopertError::MountFailed(_) => LOGO_ERR_DRIVE,
            LoopertError::UnmountFailed(_) => LOGO_ERR_DRIVE,
            LoopertError::NoVideo => LOGO_ERR_VIDEO,
            LoopertError::NoPlayer => LOGO,
            LoopertError::Io(_) => LOGO_ERR_DRIVE,
            LoopertError::Other(_) => LOGO,
        };

        let player = self.media_player.as_mut().ok_or(LoopertError::NoPlayer)?;
        player.hold_image(path.into())?;

        Ok(())
    }

    /// Starts looping the first video on the drive, or whatever is provided. Returns once playback has started.
    pub fn loop_video(&mut self, path: Option<PathBuf>) -> LResult<()> {
        let video_path = match path {
            Some(p) => p,
            None => Self::find_video_path().ok_or(LoopertError::NoVideo)?
        };

        let player = self.media_player.as_mut().ok_or(LoopertError::NoPlayer)?;

        debug!("loop_video: starting {}", video_path.display());
        player.loop_video(video_path.clone())?;

        info!("loop_video: looping {}", video_path.display());
        Ok(())
    }

    /// Stops playback. Call this before `unmount`.
    pub fn stop_player(&mut self) -> LResult<()> {
        let player = self.media_player.as_mut().ok_or(LoopertError::NoPlayer)?;

        debug!("stop_video: stopping playback");
        player.stop_player()?;

        info!("stop_video: playback stopped");
        Ok(())
    }

    pub fn player_alive(&mut self) -> bool {
        self.media_player
            .as_mut()
            .map(|p| p.is_alive())
            .unwrap_or(false)
    }
}