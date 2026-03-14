use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc;

use aeromiku_core::error::{CoreError, CoreResult};
use aeromiku_core::ports::{Clock, CommandSender, SpawnHandle, Timer};

// TokioSpawnHandle

/// Spawns futures onto the current tokio runtime.
#[derive(Debug, Clone, Copy)]
pub struct TokioSpawnHandle;

impl SpawnHandle for TokioSpawnHandle {
    fn spawn(&self, fut: Pin<Box<dyn Future<Output = ()> + Send>>) {
        tokio::spawn(fut);
    }
}

// TokioTimer

/// Produces sleep futures backed by `tokio::time::sleep`.
#[derive(Debug, Clone, Copy)]
pub struct TokioTimer;

impl Timer for TokioTimer {
    fn sleep(&self, d: Duration) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(tokio::time::sleep(d))
    }
}

// SystemClock

/// Returns the current wall-clock time in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before Unix epoch")
            .as_millis() as u64
    }
}

// TokioCommandSender / TokioCommandReceiver

/// Sends commands over a `tokio::sync::mpsc` unbounded channel.
#[derive(Debug)]
pub struct TokioCommandSender<T> {
    tx: mpsc::UnboundedSender<T>,
}

impl<T> Clone for TokioCommandSender<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
        }
    }
}

impl<T: Send> CommandSender<T> for TokioCommandSender<T> {
    fn send(&self, cmd: T) -> CoreResult<()> {
        self.tx.send(cmd).map_err(|_| {
            CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "command receiver dropped",
            ))
        })
    }
}

/// Receives commands from a `tokio::sync::mpsc` unbounded channel.
#[derive(Debug)]
pub struct TokioCommandReceiver<T> {
    rx: mpsc::UnboundedReceiver<T>,
}

impl<T> TokioCommandReceiver<T> {
    /// Receive the next command, returning `None` when all senders are dropped.
    pub async fn recv(&mut self) -> Option<T> {
        self.rx.recv().await
    }
}

// Channel constructor

/// Create a new unbounded command channel pair.
pub fn command_channel<T>() -> (TokioCommandSender<T>, TokioCommandReceiver<T>) {
    let (tx, rx) = mpsc::unbounded_channel();
    (TokioCommandSender { tx }, TokioCommandReceiver { rx })
}
