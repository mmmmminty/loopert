use anyhow::{Ok, Result};
use log::info;
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
};

use crate::{consts::LOGO, media_players::MediaPlayer};

// Because for some reason VLC won't run as root. All commands to `cvlc` must be run through this.
const VLC_USER: &str = "loopert";

impl Vlc {
    pub fn new() -> Self {
        Self { child: None }
    }

    fn vlc_cmd() -> Command {
        let mut c = Command::new("setpriv");
        c.args([
            &format!("--reuid={VLC_USER}"),
            &format!("--regid={VLC_USER}"),
            "--init-groups",
            "cvlc",
            "--quiet",
            "--no-video-title-show",
        ])
        .env("HOME", format!("/home/{VLC_USER}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null());
        c
    }
}

pub struct Vlc {
    child: Option<Child>,
}

impl MediaPlayer for Vlc {
    fn display_logo(&mut self, secs: u64) -> Result<()> {
        let status = Self::vlc_cmd()
            .arg("--play-and-exit")
            .arg(format!("--image-duration={secs}"))
            .arg(LOGO)
            .status()?;

        if !status.success() {
            info!("show_logo: vlc exited with {}", status);
        }
        info!("show_logo: ended");
        Ok(())
    }

    fn loop_video(&mut self, path: PathBuf) -> Result<()> {
        // Kill the previous player just in casse.
        if let Some(mut old) = self.child.take() {
            let _ = old.kill();
            let _ = old.wait();
        }

        let child = Self::vlc_cmd()
            .arg("--loop")
            .arg(&path)
            .stderr(Stdio::inherit())
            .spawn()?;

        info!("loop_video: vlc started (pid {})", child.id());
        self.child = Some(child);
        Ok(())
    }

    /// Kills vlc and waits for it to exit, so the files are released before unmounting.
    fn stop_video(&mut self) -> Result<()> {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        info!("stop_video: vlc stopped");
        Ok(())
    }
}
