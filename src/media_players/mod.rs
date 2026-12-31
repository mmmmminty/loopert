use anyhow::Result;
use std::path::PathBuf;

use crate::consts::LOGO;

// use crate::loopert_errors::LoopertError;

pub mod mpv;
pub mod vlc;

pub trait MediaPlayer {
    fn hold_image(&mut self, path: PathBuf) -> Result<()>;

    fn hold_logo(&mut self) -> Result<()> {
        self.hold_image(LOGO.into())
    }

    fn loop_video(&mut self, path: PathBuf) -> Result<()>;

    fn stop_player(&mut self) -> Result<()>;

    fn is_alive(&mut self) -> bool;
}
