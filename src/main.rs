use std::time::{Duration, Instant};

use anyhow::Result;
use log::{error, info, warn};

mod consts;
mod loopert_api;
mod loopert_errors;
mod media_players;
mod sync_protocols;

use crate::{
    consts::*, loopert_api::{DriveId, LoopertApi, LoopertMode}, loopert_errors::{LResult, LoopertError}, media_players::{MediaPlayer, mpv::Mpv, vlc::Vlc},
};

fn make_player(name: &str) -> Result<Box<dyn MediaPlayer>> {
    match name {
        "vlc" => Ok(Box::new(Vlc::new())),
        "mpv" => Ok(Box::new(Mpv::new())),
        other => anyhow::bail!("unknown player: {other}"),
    }
}

/// Mounts the drive (retrying, since partitions can appear late) and starts playback.
fn bring_up(api: &mut LoopertApi) -> LResult<()> {
    // clear any stale mount left by a stick that was pulled without unmounting
    let _ = api.unmount();

    let mut attempt = 1;
    let mode = loop {
        match api.mount() {
            Ok(mode) => break mode,
            Err(LoopertError::NoDevice) => return Err(LoopertError::NoDevice),
            Err(e) if attempt >= MOUNT_RETRIES => return Err(e),
            Err(e) => {
                warn!("bring_up: mount attempt {attempt} failed: {e}");
                attempt += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    };

    match mode {
        LoopertMode::Loop => {
            info!("bring_up: usb mounted in loop mode");
            // stop whatever is on screen (the idle logo) before swapping players
            let _ = api.stop_player();
            api.media_player = Some(make_player(DEFAULT_PLAYER_LOOP)?);
            api.loop_video(None)?;
        }
        LoopertMode::Sync => {
            // not built yet, so don't panic in the middle of the poll loop
            warn!("bring_up: sync mode not implemented yet");
        }
    }
    Ok(())
}

/// Stops playback first so nothing holds the drive open, then unmounts lazily.
fn tear_down(api: &mut LoopertApi) {
    if let Err(e) = api.stop_player() {
        warn!("tear_down: {e}");
    }
    if let Err(e) = api.unmount() {
        warn!("tear_down: {e}");
    }
}

/// Goes back to the idle logo with the default player.
fn show_idle(api: &mut LoopertApi) -> Result<()> {
    api.media_player = Some(make_player(DEFAULT_PLAYER)?);
    if let Err(e) = api.stop_player() {
        warn!("show_idle: {e}");
    }

    api.display_logo()?;
    Ok(())
}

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
    info!("main: starting");

    let mut api = LoopertApi::new();
    show_idle(&mut api)?;

    let mut current: Option<DriveId> = None;
    let mut pending_error = Some((
        Instant::now() + Duration::from_millis(ERROR_DISPLAY_DELAY_MS),
        LoopertError::NoDevice,
    ));

    loop {
        let seen = LoopertApi::probe();

        if seen != current {
            if current.is_some() {
                info!("main: drive removed or changed");
                tear_down(&mut api);
            }

            match &seen {
                Some(_) => {
                    pending_error = None;
                    if let Err(e) = bring_up(&mut api) {
                        error!("main: {e}");
                        tear_down(&mut api);
                        show_idle(&mut api)?;
                        pending_error = Some((
                            Instant::now() + Duration::from_millis(ERROR_DISPLAY_DELAY_MS),
                            e,
                        ));
                    }
                }
                None => {
                    show_idle(&mut api)?;
                    pending_error = Some((
                        Instant::now() + Duration::from_millis(ERROR_DISPLAY_DELAY_MS),
                        LoopertError::NoDevice,
                    ));
                }
            }

            current = seen;
        } else if current.is_some() && !api.player_alive() {
            warn!("main: player exited on its own, rebuilding");
            tear_down(&mut api);
            current = None; // next poll sees the drive as new and brings it up again
        }

        if pending_error
            .as_ref()
            .is_some_and(|(deadline, _)| Instant::now() >= *deadline)
            && let Some((_, error)) = pending_error.take() {
                let _ = api.display_error(error);
            }

        std::thread::sleep(Duration::from_millis(MOUNT_POLL_INTERVAL_MS));
    }
}