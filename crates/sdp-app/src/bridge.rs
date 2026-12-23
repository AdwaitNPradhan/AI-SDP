//! Moves engine updates onto the UI thread in batches: one redraw per batch.

use gpui_kit::{App, WeakEntity};
use sdp_agents::EngineUpdate;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::state::coalesce;
use crate::views::workspace::Workspace;

pub fn spawn_update_pump(mut rx: UnboundedReceiver<EngineUpdate>, ws: WeakEntity<Workspace>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            while let Ok(more) = rx.try_recv() {
                batch.push(more);
            }
            let batch = coalesce(batch);
            let applied = ws.update(cx, |ws, cx| {
                ws.apply_updates(batch, cx);
                cx.notify();
            });
            if applied.is_err() {
                break; // the window is gone
            }
        }
    })
    .detach();
}
