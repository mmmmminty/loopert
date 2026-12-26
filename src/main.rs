use std::process::Command;

use anyhow::Result;
use log::{debug, error, info, trace, warn};

mod consts;
mod loopert_api;
mod media_players;
mod sync_protocols;

use crate::{
    consts::*,
    loopert_api::LoopertApi,
    media_players::{mpv::Mpv, vlc::Vlc},
};

/// STATE MACHINE OUTLINE
/// display logo until device is found- wait 3s and display a message if not found
/// poll every 500ms
/// when device is inserted, split into two paths- sync or loop
/// loop:
///      check for media, if none found display message
///      when media is detected, loop
///      on media disconnect, stop video and display logo with message
/// sync:
///      check for media, if none found display message
///      check for another device, if none found, declare self as master
///      if found, declare self as slave
///      master:
///          when media is detected, loop
///          broadcast self clock and frame number every 200ms
///          on media disconnect, stop video and cease signal
///      slave:
///          when media is detected and broadcast signal is recieved, align clock and loop
///          adjust playback speed to match signal, if discrepancy is >600ms, skip to frame
///          on signal loss, check for other devices, and redeclare as master if none found
fn main() -> Result<()> {
    env_logger::init();
    info!("starting server");
    let mut loopert = LoopertApi::new();

    let mode = loopert.mount()?;
    let output = Command::new("ls").arg("-la").arg(MOUNT_POINT).output()?;
    trace!("ls: {}", String::from_utf8_lossy(&output.stdout));

    match mode {
        loopert_api::LoopertMode::Loop => {
            info!("usb mounted in LOOP");
            loopert.media_player = match DEFAULT_PLAYER_LOOP {
                "vlc" => Some(Box::new(Vlc::new())),
                "mpv" => Some(Box::new(Mpv::new())),
                _ => anyhow::bail!("unknown default player"),
            };
            loopert.display_logo()?;
            loopert.loop_video()?;
        }
        loopert_api::LoopertMode::Sync => {
            info!("usb mounted in SYNC");
            todo!()
        }
    }

    loopert.unmount()?;

    info!("server shutting down");
    Ok(())
}
