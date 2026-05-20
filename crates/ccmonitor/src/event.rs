use std::time::Duration;

use crossterm::event::{Event as CtEvent, EventStream};
use tokio::sync::mpsc;
use tokio::time::interval;
use tokio_stream::StreamExt;

pub enum Event {
    /// Re-collect a snapshot from the watchers.
    Tick,
    /// Advance the animation frame; no data re-collection.
    AnimTick,
    Term(CtEvent),
}

pub fn spawn(poll: Duration) -> mpsc::Receiver<Event> {
    let (tx, rx) = mpsc::channel(64);

    let tx_snap = tx.clone();
    tokio::spawn(async move {
        let mut iv = interval(poll);
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            iv.tick().await;
            if tx_snap.send(Event::Tick).await.is_err() {
                break;
            }
        }
    });

    let tx_anim = tx.clone();
    tokio::spawn(async move {
        let mut iv = interval(Duration::from_millis(120));
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            iv.tick().await;
            if tx_anim.send(Event::AnimTick).await.is_err() {
                break;
            }
        }
    });

    tokio::spawn(async move {
        let mut stream = EventStream::new();
        while let Some(Ok(ev)) = stream.next().await {
            if tx.send(Event::Term(ev)).await.is_err() {
                break;
            }
        }
    });

    rx
}
