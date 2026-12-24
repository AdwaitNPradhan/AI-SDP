//! What Home and the Home row of the sidebar show, read off the UI thread.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::*;
use sdp_agents::{Engine, HomeData, RecentLine};

/// The lines of "Recent", and the lines after "Show more".
const RECENT: usize = 12;
const RECENT_MORE: usize = 50;

pub struct HomeModel {
    engine: Arc<Engine>,
    /// None until the first read ends, so that the first frame does not wait.
    pub data: Option<HomeData>,
    pub recent: Vec<RecentLine>,
    /// Why the last read failed.
    pub error: Option<String>,
    /// The app may not read the studio. The alert says so.
    pub refused: bool,
    /// The privacy rules of macOS refuse it, not the rights of the folder.
    pub by_macos: bool,
    /// "and 4 more" is open.
    pub all_needs: bool,
    limit: usize,
    reading: bool,
    /// Something changed during a read: 1 more read follows it.
    again: bool,
    /// Redraws the running times each second while a run works.
    tick: Option<Task<()>>,
    #[cfg(test)]
    pub reads: usize,
}

impl HomeModel {
    pub fn new(engine: Arc<Engine>) -> HomeModel {
        HomeModel {
            engine,
            data: None,
            recent: vec![],
            error: None,
            refused: false,
            by_macos: false,
            all_needs: false,
            limit: RECENT,
            reading: false,
            again: false,
            tick: None,
            #[cfg(test)]
            reads: 0,
        }
    }

    /// True when "Show more" can show more lines.
    pub fn has_more_recent(&self) -> bool {
        self.limit < RECENT_MORE && self.recent.len() == self.limit
    }

    /// No project is on the list because the app cannot read them, not because there is none.
    pub fn unreadable(&self) -> bool {
        self.refused || self.data.as_ref().is_some_and(|d| !d.problems.is_empty())
    }

    pub fn show_more(&mut self, cx: &mut Context<Self>) {
        self.limit = RECENT_MORE;
        self.refresh(cx);
    }

    pub fn show_all_needs(&mut self, cx: &mut Context<Self>) {
        self.all_needs = true;
        cx.notify();
    }

    /// Reads all projects again, 1 read at a time.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.reading {
            self.again = true;
            return;
        }
        self.reading = true;
        #[cfg(test)]
        {
            self.reads += 1;
        }
        let (engine, limit) = (self.engine.clone(), self.limit);
        let read = cx.background_spawn(async move { (engine.home(), engine.recent(limit)) });
        cx.spawn(async move |this, cx| {
            let (home, recent) = read.await;
            let _ = this.update(cx, |this, cx| this.take(home.and_then(|h| Ok((h, recent?))), cx));
        })
        .detach();
    }

    fn take(&mut self, read: Result<(HomeData, Vec<RecentLine>), sdp_agents::EngineError>, cx: &mut Context<Self>) {
        self.reading = false;
        self.refused = read.as_ref().is_err_and(|e| e.refused());
        self.by_macos = read.as_ref().is_err_and(|e| e.by_macos());
        match read {
            Ok((data, recent)) => {
                (self.data, self.recent, self.error) = (Some(data), recent, None);
            }
            Err(_) if self.refused => self.error = None,
            Err(e) => self.error = Some(format!("Could not read the studio repo: {e}. Check the studio folder.")),
        }
        if self.working() && self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let go_on = this.update(cx, |this, cx| {
                        cx.notify();
                        let working = this.working();
                        if !working {
                            this.tick = None;
                        }
                        working
                    });
                    if !matches!(go_on, Ok(true)) {
                        break;
                    }
                }
            }));
        }
        if std::mem::take(&mut self.again) {
            self.refresh(cx);
        }
        cx.notify();
    }

    fn working(&self) -> bool {
        self.data.as_ref().is_some_and(|d| !d.working.is_empty())
    }
}
