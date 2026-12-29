use super::*;

/// One action queued on the injection worker thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InjectAction {
    /// Type text; line breaks become Enter and tabs become spaces.
    TypeText(String),
    /// Send one control key event.
    TapControl(ControlKey),
    /// Replace the last `backspaces` characters with `text` (used when a
    /// suggestion differs from the typed prefix in Arabic hamza forms).
    Replace { backspaces: usize, text: String },
    /// Hold modifiers around one key tap.
    TapChord {
        mods: Vec<Modifier>,
        key: ControlKey,
    },
}

/// Result of one queued injection action, in the same order as queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InjectDone {
    pub id: u64,
    pub result: std::result::Result<(), String>,
}

/// Error message of an action stopped by [`InjectHandle::cancel`].
pub(crate) const CANCELLED: &str = "cancelled";

/// True when a job was queued before the latest cancel request.
///
/// Every queued action carries the cancel generation it was queued in, and
/// [`InjectHandle::cancel`] advances the generation, so actions queued
/// afterwards still run.
pub(crate) fn job_cancelled(generation: &AtomicU64, job: u64) -> bool {
    generation.load(Ordering::SeqCst) != job
}

/// Handle to the key-injection worker thread.
///
/// The backend connection lives on its own thread, so typing long text (a long
/// clipboard entry or a translation result) never blocks the GTK main loop.
pub struct InjectHandle {
    tx: Sender<(u64, u64, InjectAction)>,
    cancel_generation: Arc<AtomicU64>,
}

impl InjectHandle {
    /// Connect the requested backend and start its worker thread. The returned
    /// receiver gets one [`InjectDone`] for every queued action, in order.
    pub fn spawn(kind: BackendKind) -> Result<(Self, Receiver<InjectDone>)> {
        Self::spawn_with_notify(kind, || {})
    }

    /// Like [`InjectHandle::spawn`], and call `notify` on the worker thread
    /// after every [`InjectDone`] is sent so the UI can drain the receiver on
    /// its own main loop instead of polling it with a timer.
    pub fn spawn_with_notify<F>(
        kind: BackendKind,
        notify: F,
    ) -> Result<(Self, Receiver<InjectDone>)>
    where
        F: Fn() + Send + 'static,
    {
        let (job_tx, job_rx) = mpsc::channel::<(u64, u64, InjectAction)>();
        let (done_tx, done_rx) = mpsc::channel::<InjectDone>();
        let (ready_tx, ready_rx) = mpsc::channel::<std::result::Result<(), String>>();
        let cancel_generation = Arc::new(AtomicU64::new(0));
        let worker_generation = Arc::clone(&cancel_generation);
        thread::Builder::new()
            .name("vk-inject".into())
            .spawn(move || {
                let mut injector = match Injector::connect(kind) {
                    Ok(injector) => {
                        let _ = ready_tx.send(Ok(()));
                        injector
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(format!("{err:#}")));
                        return;
                    }
                };
                while let Ok((id, generation, action)) = job_rx.recv() {
                    let cancelled = || job_cancelled(&worker_generation, generation);
                    let result = if cancelled() {
                        Err(CANCELLED.to_string())
                    } else {
                        match action {
                            InjectAction::TypeText(text) => injector.type_block(&text, &cancelled),
                            InjectAction::TapControl(key) => injector.tap_control(key),
                            InjectAction::TapChord { mods, key } => injector.tap_chord(&mods, key),
                            InjectAction::Replace { backspaces, text } => (|| {
                                for _ in 0..backspaces {
                                    if cancelled() {
                                        bail!("cancelled");
                                    }
                                    injector.tap_control(ControlKey::Backspace)?;
                                }
                                injector.type_block(&text, &cancelled)
                            })(
                            ),
                        }
                        .map_err(|err| format!("{err:#}"))
                    };
                    if done_tx.send(InjectDone { id, result }).is_err() {
                        break;
                    }
                    notify();
                }
            })
            .context("cannot start the key injection thread")?;
        match ready_rx
            .recv()
            .context("key injection thread stopped before it was ready")?
        {
            Ok(()) => Ok((
                Self {
                    tx: job_tx,
                    cancel_generation,
                },
                done_rx,
            )),
            Err(message) => bail!("{message}"),
        }
    }

    /// Queue one action. Returns an error string when the worker has stopped.
    pub fn send(&self, id: u64, action: InjectAction) -> std::result::Result<(), String> {
        let generation = self.cancel_generation.load(Ordering::SeqCst);
        self.tx
            .send((id, generation, action))
            .map_err(|_| "key injection thread is not running".to_string())
    }

    /// Stop the action being executed and drop every action queued before this
    /// call. Actions queued afterwards run normally. Stopped actions report
    /// `Err("cancelled")` on the done receiver.
    pub fn cancel(&self) {
        self.cancel_generation.fetch_add(1, Ordering::SeqCst);
    }
}
