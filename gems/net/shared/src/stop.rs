//! Ends a server when someone asks for it from outside.

use std::io::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;

use astra_engine::prelude::*;

/// Notices when the process is asked to stop: by Ctrl+C, and on Unix also by `SIGTERM`,
/// which is what `kill`, systemd and containers send.
///
/// Whoever asks a second time does not want to wait, and ends the process at once.
#[derive(Resource, Clone, Debug)]
pub struct StopSignal(Arc<AtomicBool>);

impl StopSignal {
    /// Starts to listen. From now on the process no longer stops by itself.
    ///
    /// # Errors
    ///
    /// If the system does not allow it.
    pub fn listen() -> Result<Self> {
        let signal = Self(Arc::default());
        let asked = signal.0.clone();
        let (sender, is_ready) = sync_channel(1);
        std::thread::Builder::new()
            .name("stop signal".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                let runtime = match runtime {
                    Ok(runtime) => runtime,
                    Err(error) => return drop(sender.send(Err(error))),
                };
                runtime.block_on(async {
                    let mut wait = match Wait::new() {
                        Ok(wait) => wait,
                        Err(error) => return drop(sender.send(Err(error))),
                    };
                    let _ = sender.send(Ok(()));
                    wait.next().await;
                    log::info!("asked to stop");
                    asked.store(true, Ordering::Relaxed);
                    wait.next().await;
                    log::warn!("asked again, and stops at once");
                    std::process::exit(130);
                });
            })?;
        is_ready
            .recv()
            .unwrap_or_else(|_| Err(std::io::Error::other("the thread has ended")))?;
        Ok(signal)
    }

    /// Someone has asked.
    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(unix)]
struct Wait {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Wait {
    fn new() -> Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    async fn next(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
    }
}

#[cfg(windows)]
struct Wait {
    interrupt: tokio::signal::windows::CtrlC,
    close: tokio::signal::windows::CtrlBreak,
}

#[cfg(windows)]
impl Wait {
    fn new() -> Result<Self> {
        Ok(Self {
            interrupt: tokio::signal::windows::ctrl_c()?,
            close: tokio::signal::windows::ctrl_break()?,
        })
    }

    async fn next(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.close.recv() => {}
        }
    }
}

/// Ends an application after the current tick when the process is asked to stop. For servers
/// with one world; with [`Worlds`](crate::Worlds), use [`StopSignal`] and
/// [`close_all`](crate::Worlds::close_all).
#[derive(Clone, Copy, Debug, Default)]
pub struct StopGem;

impl Gem for StopGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        match StopSignal::listen() {
            Ok(signal) => {
                app.insert_resource(signal).add_systems(FixedLast, stop);
            }
            Err(error) => log::error!(%error, "cannot notice when it is asked to stop"),
        }
    }
}

fn stop(signal: Res<StopSignal>, mut exit: ResMut<ExitRequest>) {
    if signal.is_asked() {
        exit.exit(AppExit::Success);
    }
}
