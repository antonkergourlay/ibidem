//! Signals of the exclusive and private command line sessions (spec
//! `docs/superpowers/specs/2026-12-06-cli-complete-design.md`, section 6.5).
//!
//! The first session of the process starts a thread named `cli-signals` that runs a
//! current-thread tokio runtime on Ctrl-C, plus SIGTERM and SIGHUP on Unix and Ctrl-Break and
//! Ctrl-Close on Windows, and hands every signal to the process [`Hub`]. The hub delivers the
//! first signal to the attached session ([`Interrupts`]): during a `--wait` it ends the wait at
//! once, afterwards it cancels the jobs and the session ends cleanly. A second signal, or a
//! signal while no session is attached, exits the process at once with the code of the signal.
//! Read and annotation commands never install anything: their writes are atomic.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// A signal that stops a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// SIGINT, Ctrl-C (also Ctrl-Break on Windows).
    Interrupt,
    /// SIGTERM.
    Terminate,
    /// SIGHUP (Ctrl-Close on Windows: the console window was closed).
    Hangup,
}

impl Signal {
    /// Exit code of a process stopped by this signal (128 + the Unix signal number).
    pub fn exit_code(self) -> i32 {
        match self {
            Signal::Interrupt => 130,
            Signal::Terminate => 143,
            Signal::Hangup => 129,
        }
    }
}

/// What the first signal does to one session.
type OnFirst = Box<dyn Fn(Signal) + Send>;

/// Signals received by one session: the first one is recorded and handed to the current
/// callback (end the lock wait, or cancel the jobs).
#[derive(Default)]
pub(crate) struct Interrupts {
    first: Mutex<Option<Signal>>,
    /// Held while the callback runs, so that replacing it waits for a running one.
    on_first: Mutex<Option<OnFirst>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Interrupts {
    pub(crate) fn new() -> Arc<Interrupts> {
        Arc::new(Interrupts::default())
    }

    /// The first signal received, if any.
    pub(crate) fn received(&self) -> Option<Signal> {
        *lock(&self.first)
    }

    /// Replaces the callback of the first signal (`None` removes it). Waits until a callback
    /// that is running returns, so that what it holds is released when this returns.
    pub(crate) fn set_on_first(&self, callback: Option<OnFirst>) {
        let previous = std::mem::replace(&mut *lock(&self.on_first), callback);
        drop(previous);
    }

    /// Records `signal` and runs the callback when it is the first one; `false` when a signal
    /// was already recorded (the caller then exits at once).
    pub(crate) fn deliver(&self, signal: Signal) -> bool {
        {
            let mut first = lock(&self.first);
            if first.is_some() {
                return false;
            }
            *first = Some(signal);
        }
        if let Some(callback) = lock(&self.on_first).as_ref() {
            callback(signal);
        }
        true
    }
}

/// Exits the process with a code (`std::process::exit`; tests record the code).
type Exit = Box<dyn Fn(i32) + Send + Sync>;

/// Receiver of the signals of the process: the session attached, if any.
pub(crate) struct Hub {
    current: Mutex<Option<Arc<Interrupts>>>,
    exit: Exit,
}

impl Hub {
    pub(crate) fn new(exit: Exit) -> Hub {
        Hub {
            current: Mutex::new(None),
            exit,
        }
    }

    /// Makes `interrupts` the receiver of the next signals.
    pub(crate) fn attach(&self, interrupts: &Arc<Interrupts>) {
        *lock(&self.current) = Some(interrupts.clone());
    }

    /// Detaches `interrupts` if it is still the receiver: later signals exit at once.
    pub(crate) fn detach(&self, interrupts: &Arc<Interrupts>) {
        let mut current = lock(&self.current);
        if current
            .as_ref()
            .is_some_and(|attached| Arc::ptr_eq(attached, interrupts))
        {
            *current = None;
        }
    }

    /// A signal arrived: the first one goes to the attached session; a second one, or one
    /// without a session, exits with the code of the signal.
    pub(crate) fn deliver(&self, signal: Signal) {
        let target = lock(&self.current).clone();
        if !target.is_some_and(|interrupts| interrupts.deliver(signal)) {
            (self.exit)(signal.exit_code());
        }
    }
}

/// The hub of this process. The first call installs the signal handlers and starts the
/// `cli-signals` thread; when that fails (logged), signals keep their default behaviour.
pub(crate) fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    static LISTENING: OnceLock<()> = OnceLock::new();
    let hub = HUB.get_or_init(|| Hub::new(Box::new(|code| std::process::exit(code))));
    LISTENING.get_or_init(|| listen(hub));
    hub
}

/// Installs the handlers on the calling thread (so that no signal is missed once this returns)
/// and serves them on the `cli-signals` thread.
fn listen(hub: &'static Hub) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            log::warn!("signals are not handled: no runtime: {e}");
            return;
        }
    };
    let streams = {
        let _context = runtime.enter();
        match Streams::new() {
            Ok(streams) => streams,
            Err(e) => {
                log::warn!("signals are not handled: {e}");
                return;
            }
        }
    };
    let spawned = std::thread::Builder::new()
        .name("cli-signals".to_string())
        .spawn(move || {
            let mut streams = streams;
            runtime.block_on(async move {
                while let Some(signal) = streams.next().await {
                    hub.deliver(signal);
                }
            });
        });
    if let Err(e) = spawned {
        log::warn!("signals are not handled: cannot start their thread: {e}");
    }
}

#[cfg(unix)]
struct Streams {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
    hangup: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Streams {
    fn new() -> std::io::Result<Streams> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Streams {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    /// The next signal; `None` once every stream is closed.
    async fn next(&mut self) -> Option<Signal> {
        tokio::select! {
            Some(()) = self.interrupt.recv() => Some(Signal::Interrupt),
            Some(()) = self.terminate.recv() => Some(Signal::Terminate),
            Some(()) = self.hangup.recv() => Some(Signal::Hangup),
            else => None,
        }
    }
}

#[cfg(windows)]
struct Streams {
    ctrl_c: tokio::signal::windows::CtrlC,
    ctrl_break: tokio::signal::windows::CtrlBreak,
    ctrl_close: tokio::signal::windows::CtrlClose,
}

#[cfg(windows)]
impl Streams {
    fn new() -> std::io::Result<Streams> {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        Ok(Streams {
            ctrl_c: ctrl_c()?,
            ctrl_break: ctrl_break()?,
            ctrl_close: ctrl_close()?,
        })
    }

    /// The next signal; `None` once every stream is closed.
    async fn next(&mut self) -> Option<Signal> {
        tokio::select! {
            Some(()) = self.ctrl_c.recv() => Some(Signal::Interrupt),
            Some(()) = self.ctrl_break.recv() => Some(Signal::Interrupt),
            Some(()) = self.ctrl_close.recv() => Some(Signal::Hangup),
            else => None,
        }
    }
}

#[cfg(not(any(unix, windows)))]
struct Streams;

#[cfg(not(any(unix, windows)))]
impl Streams {
    fn new() -> std::io::Result<Streams> {
        Err(std::io::Error::other("no signal support on this platform"))
    }

    async fn next(&mut self) -> Option<Signal> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn exit_codes_follow_the_unix_convention() {
        assert_eq!(Signal::Interrupt.exit_code(), 130);
        assert_eq!(Signal::Terminate.exit_code(), 143);
        assert_eq!(Signal::Hangup.exit_code(), 129);
    }

    fn recording_hub() -> (Hub, mpsc::Receiver<i32>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let hub = Hub::new(Box::new(move |code| {
            let _ = lock(&tx).send(code);
        }));
        (hub, rx)
    }

    #[test]
    fn the_first_signal_goes_to_the_session_and_the_second_exits() {
        let (hub, exits) = recording_hub();
        let interrupts = Interrupts::new();
        let (seen_tx, seen) = mpsc::channel();
        interrupts.set_on_first(Some(Box::new(move |signal| {
            let _ = seen_tx.send(signal);
        })));
        hub.attach(&interrupts);

        hub.deliver(Signal::Terminate);
        assert_eq!(seen.try_recv(), Ok(Signal::Terminate));
        assert_eq!(interrupts.received(), Some(Signal::Terminate));
        assert!(exits.try_recv().is_err(), "the first signal does not exit");

        hub.deliver(Signal::Interrupt);
        assert_eq!(exits.try_recv(), Ok(130));
        assert!(seen.try_recv().is_err(), "the callback runs once");
        assert_eq!(interrupts.received(), Some(Signal::Terminate));
    }

    #[test]
    fn without_a_session_a_signal_exits_at_once() {
        let (hub, exits) = recording_hub();
        hub.deliver(Signal::Hangup);
        assert_eq!(exits.try_recv(), Ok(129));

        let interrupts = Interrupts::new();
        hub.attach(&interrupts);
        hub.detach(&interrupts);
        hub.deliver(Signal::Interrupt);
        assert_eq!(exits.try_recv(), Ok(130));
        assert_eq!(interrupts.received(), None);
    }

    #[test]
    fn detaching_another_session_keeps_the_current_one() {
        let (hub, exits) = recording_hub();
        let old = Interrupts::new();
        let current = Interrupts::new();
        hub.attach(&old);
        hub.attach(&current);
        hub.detach(&old);
        hub.deliver(Signal::Interrupt);
        assert!(exits.try_recv().is_err());
        assert_eq!(current.received(), Some(Signal::Interrupt));
        assert_eq!(old.received(), None);
    }

    #[test]
    fn a_signal_without_a_callback_is_recorded() {
        let interrupts = Interrupts::new();
        assert!(interrupts.deliver(Signal::Interrupt));
        assert!(!interrupts.deliver(Signal::Terminate));
        assert_eq!(interrupts.received(), Some(Signal::Interrupt));
    }

    #[test]
    fn removing_the_callback_drops_what_it_holds() {
        let interrupts = Interrupts::new();
        let held = Arc::new(());
        let inside = held.clone();
        interrupts.set_on_first(Some(Box::new(move |_| {
            let _ = &inside;
        })));
        assert_eq!(Arc::strong_count(&held), 2);
        interrupts.set_on_first(None);
        assert_eq!(Arc::strong_count(&held), 1);
    }
}
