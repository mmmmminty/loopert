use anyhow::{Ok, Result};
use log::info;
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
};

use crate::{
    media_players::MediaPlayer,
};

impl Mpv {
    pub fn new() -> Self {
        Self { child: None }
    }
}

pub struct Mpv {
    child: Option<Child>,
}

impl MediaPlayer for Mpv {
    fn loop_video(&mut self, path: PathBuf) -> Result<()> {
        let child = Command::new("mpv")
            .args([
                "--vo=gpu",
                "--gpu-context=drm",
                "--drm-mode=preferred",
                "--hwdec=drm-copy",
                "--fs",
                "--loop-file=inf",
                "--no-osc",
                "--no-input-default-bindings",
                "--no-terminal",
            ])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit()) // mpv errors show up in logs / journalctl
            .spawn()?;
        info!("play_video: mpv started (pid {})", child.id());
        self.child = Some(child);

        Ok(())
    }

    /// Kills mpv and waits for it to exit, so the files are released before unmounting.
    fn stop_player(&mut self) -> Result<()> {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        info!("stop_video: mpv stopped");
        Ok(())
    }
    
    fn hold_image(&mut self, path: PathBuf) -> Result<()> {
        todo!()
    }
    
    fn is_alive(&mut self) -> bool {
        todo!()
    }
}
