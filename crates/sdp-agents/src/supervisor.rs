use std::future::Future as _;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

use crate::remote::redact;
use crate::{AgentEvent, Backend, RunSpec};

const STDERR_TAIL: usize = 2048;
const KILL_GRACE: Duration = Duration::from_secs(2);

/// Runs agent CLIs with a cap on how many run at once.
#[derive(Clone)]
pub struct Supervisor {
    slots: Arc<Semaphore>,
    places: Arc<Mutex<Places>>,
}

struct Places {
    max: usize,
    /// Places that are gone, but a live run still sits on them. The next runs that end give them back.
    owed: usize,
}

/// The place of a live run.
struct Slot {
    permit: Option<OwnedSemaphorePermit>,
    places: Arc<Mutex<Places>>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut places = self.places.lock().unwrap_or_else(|e| e.into_inner());
        if places.owed > 0
            && let Some(permit) = self.permit.take()
        {
            places.owed -= 1;
            permit.forget();
        }
        // Still under the lock: `set_max_parallel` must not run between the look at `owed` and this.
        self.permit = None;
    }
}

/// A started run. `events` ends with exactly one `Done` or `Error`, then closes.
pub struct RunHandle {
    pub run_id: String,
    pub events: mpsc::UnboundedReceiver<AgentEvent>,
    cancel: CancellationToken,
}

impl RunHandle {
    pub fn canceller(&self) -> RunCanceller {
        RunCanceller(self.cancel.clone())
    }
}

#[derive(Clone)]
pub struct RunCanceller(CancellationToken);

impl RunCanceller {
    pub fn cancel(&self) {
        self.0.cancel();
    }
}

impl Supervisor {
    pub fn new(max_parallel: usize) -> Supervisor {
        let max = max_parallel.max(1);
        Supervisor { slots: Arc::new(Semaphore::new(max)), places: Arc::new(Mutex::new(Places { max, owed: 0 })) }
    }

    /// More places start waiting runs now. Fewer places stop no live run: the places go away as runs end.
    pub fn set_max_parallel(&self, max_parallel: usize) {
        let max = max_parallel.max(1);
        let mut places = self.places.lock().unwrap_or_else(|e| e.into_inner());
        if max >= places.max {
            let more = max - places.max;
            let kept = more.min(places.owed);
            places.owed -= kept;
            self.slots.add_permits(more - kept);
        } else {
            let fewer = places.max - max;
            places.owed += fewer - self.slots.forget_permits(fewer);
        }
        places.max = max;
    }

    /// Queues the run. Must be called inside a tokio runtime.
    pub fn start(&self, backend: Arc<dyn Backend>, spec: RunSpec) -> RunHandle {
        let (tx, events) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let (pool, token, run_id) = (self.clone(), cancel.clone(), spec.run_id.clone());
        tokio::spawn(async move {
            let last = match run(backend, spec, pool, &tx, token).await {
                // The one way out for an error text: from here it goes to the screen, to the files and to the team.
                AgentEvent::Error(text) => AgentEvent::Error(redact(&text)),
                last => last,
            };
            let _ = tx.send(last);
        });
        RunHandle { run_id, events, cancel }
    }
}

/// Returns the run's final event; everything before it is sent on `tx`.
async fn run(
    backend: Arc<dyn Backend>,
    spec: RunSpec,
    pool: Supervisor,
    tx: &mpsc::UnboundedSender<AgentEvent>,
    cancel: CancellationToken,
) -> AgentEvent {
    let mut turn = Box::pin(pool.slots.acquire_owned());
    let place = tokio::select! {
        s = &mut turn => Some(s.expect("semaphore never closes")),
        _ = cancel.cancelled() => None,
    };
    let Some(place) = place else {
        // A place can come at this moment. Places move only under this lock, so the last look at `turn` is sure,
        // and `Slot` pays what is owed before the next run can take the place.
        let lock = pool.places.lock().unwrap_or_else(|e| e.into_inner());
        let late = turn.as_mut().poll(&mut Context::from_waker(Waker::noop()));
        drop(turn);
        drop(lock);
        drop(Slot { permit: if let Poll::Ready(s) = late { s.ok() } else { None }, places: pool.places });
        return AgentEvent::Error("cancelled".into());
    };
    let _slot = Slot { permit: Some(place), places: pool.places };
    let mut cmd = match backend.command(&spec) {
        Ok(c) => c,
        Err(e) => return AgentEvent::Error(format!("could not prepare the run: {e}")),
    };
    let program = cmd.as_std().get_program().to_string_lossy().into_owned();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return AgentEvent::Error(format!("claude not found at {program}. Install Claude Code and log in."));
        }
        Err(e) => return AgentEvent::Error(format!("could not start {program}: {e}")),
    };
    let pid = child.id().unwrap_or_default();
    let _ = tx.send(AgentEvent::Spawned { pid });

    // Feed the message on stdin, then close it so the CLI starts.
    if let Some(mut stdin) = child.stdin.take() {
        let message = spec.message.clone();
        tokio::spawn(async move {
            let _ = stdin.write_all(message.as_bytes()).await;
        });
    }
    let stderr_tail = Arc::new(Mutex::new(Vec::<u8>::new()));
    let stderr_task = child.stderr.take().map(|mut stderr| {
        let tail = stderr_tail.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while let Ok(n) = stderr.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut t = tail.lock().expect("tail lock");
                t.extend_from_slice(&buf[..n]);
                let excess = t.len().saturating_sub(STDERR_TAIL);
                t.drain(..excess);
            }
        })
    });
    let raw_path = spec.run_dir.join("raw.log");
    // Raw output is a debugging aid; the run goes on without it.
    let mut raw = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&raw_path).await.ok();

    let stdout = child.stdout.take().expect("stdout is piped");
    let mut lines = BufReader::new(stdout).lines();
    let mut parser = backend.new_parser();
    let mut last: Option<AgentEvent> = None;
    let deadline = tokio::time::sleep(spec.timeout);
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) => {
                    if let Some(f) = raw.as_mut() {
                        let _ = f.write_all(format!("{line}\n").as_bytes()).await;
                    }
                    for ev in parser.parse(&line) {
                        if ev.is_final() {
                            last.get_or_insert(ev);
                        } else {
                            let _ = tx.send(ev);
                        }
                    }
                }
                _ => break,
            },
            _ = &mut deadline => {
                flush(&mut raw).await;
                kill_group(&mut child, pid).await;
                return AgentEvent::Error(format!("timed out after {:?}", spec.timeout));
            }
            _ = cancel.cancelled() => {
                flush(&mut raw).await;
                kill_group(&mut child, pid).await;
                return AgentEvent::Error("cancelled".into());
            }
        }
    }

    flush(&mut raw).await;
    let status = tokio::select! {
        s = child.wait() => s.ok(),
        _ = &mut deadline => {
            kill_group(&mut child, pid).await;
            return AgentEvent::Error(format!("timed out after {:?}", spec.timeout));
        }
        _ = cancel.cancelled() => {
            kill_group(&mut child, pid).await;
            return AgentEvent::Error("cancelled".into());
        }
    };
    if let Some(ev) = last.as_ref().filter(|e| !matches!(e, AgentEvent::Error(_))) {
        return ev.clone();
    }
    // The process can exit before its stderr is drained; a grandchild may hold the pipe, so wait at most 1 s.
    if let Some(task) = stderr_task {
        let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
    }
    let tail = stderr_tail.lock().expect("tail lock").clone();
    // A full tail can start inside a URL, and then `redact` does not see its login: drop the first word.
    let cut =
        if tail.len() < STDERR_TAIL { 0 } else { tail.iter().position(u8::is_ascii_whitespace).unwrap_or(tail.len()) };
    let tail = String::from_utf8_lossy(&tail[cut..]).trim().to_string();
    match last {
        // The result line names the kind of error; stderr says why ("No conversation found …").
        Some(AgentEvent::Error(e)) if !tail.is_empty() => AgentEvent::Error(format!("{e}: {tail}")),
        Some(ev) => ev,
        None => {
            let code = status.and_then(|s| s.code()).map_or("none".to_string(), |c| c.to_string());
            AgentEvent::Error(format!("CLI exited with code {code}: {tail}"))
        }
    }
}

/// The file writes in the background: without this the last line can come after the end of the run.
async fn flush(raw: &mut Option<tokio::fs::File>) {
    if let Some(f) = raw {
        let _ = f.flush().await;
    }
}

/// SIGTERM to the whole process group, SIGKILL if it is still there after the grace period.
async fn kill_group(child: &mut tokio::process::Child, pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::killpg(pid as libc::pid_t, libc::SIGTERM);
    }
    if tokio::time::timeout(KILL_GRACE, child.wait()).await.is_err() {
        #[cfg(unix)]
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
        let _ = child.kill().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BackendError, LineParser, SessionMode, ToolPolicy};

    /// A run that gets a place ends at once, with an error.
    struct NoStart;

    impl Backend for NoStart {
        fn command(&self, _: &RunSpec) -> Result<tokio::process::Command, BackendError> {
            Err(std::io::Error::other("no start").into())
        }
        fn new_parser(&self) -> Box<dyn LineParser> {
            unreachable!("no run starts")
        }
    }

    /// A waiting run gets a place, then the limit goes down, and then the run is cancelled before it looks.
    /// The place must not go to the next run. The order of the looks is random, so the test does it many times.
    #[tokio::test]
    async fn a_cancelled_wait_gives_no_place_over_a_lower_limit() {
        let spec = || RunSpec {
            run_id: "r".into(),
            model: None,
            system_prompt: String::new(),
            message: String::new(),
            cwd: "/".into(),
            policy: ToolPolicy::ReadOnly,
            timeout: Duration::from_secs(1),
            json_schema: None,
            session: SessionMode::New("s".into()),
            run_dir: "/".into(),
            effort: None,
            max_usd: None,
            fallback_model: None,
        };
        for _ in 0..50 {
            let pool = Supervisor::new(2);
            let live = |permit| Slot { permit: Some(permit), places: pool.places.clone() };
            let _long = live(pool.slots.clone().try_acquire_owned().unwrap());
            let short = live(pool.slots.clone().try_acquire_owned().unwrap());
            let first = pool.start(Arc::new(NoStart), spec());
            let mut next = pool.start(Arc::new(NoStart), spec());
            tokio::task::yield_now().await; // both wait now
            drop(short);
            pool.set_max_parallel(1);
            first.canceller().cancel();
            for _ in 0..5 {
                tokio::task::yield_now().await;
            }
            assert!(next.events.try_recv().is_err(), "1 run is live, and 1 is the limit");
            assert_eq!((pool.slots.available_permits(), pool.places.lock().unwrap().owed), (0, 0));
        }
    }
}
