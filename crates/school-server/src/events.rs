use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
};
use std::{
    collections::VecDeque,
    convert::Infallible,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};

use crate::{Json, Result, Studio, Value, json};

#[derive(Clone)]
pub(crate) struct Events {
    sender: broadcast::Sender<Value>,
    recent: Arc<Mutex<VecDeque<Value>>>,
}

impl Default for Events {
    fn default() -> Self {
        Self {
            sender: broadcast::channel(128).0,
            recent: Default::default(),
        }
    }
}

impl Events {
    pub fn emit(
        &self,
        event: &str,
        class: u32,
        item: Option<u32>,
        stage: &str,
        percent: u8,
        status: &str,
    ) {
        let value = json!({"type":event,"classId":class,"itemId":item,"stage":stage,"percent":percent,"status":status});
        let mut recent = self.recent.lock().unwrap();
        recent.push_front(value.clone());
        recent.truncate(50);
        let _ = self.sender.send(value);
    }
}

pub async fn subscribe(
    State(app): State<Studio>,
) -> Sse<impl Stream<Item = std::result::Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(app.events.sender.subscribe()).map(|result| {
        let value = result.unwrap_or_else(|_| json!({"type":"resync"}));
        Ok(Event::default().data(value.to_string()))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn activity(State(app): State<Studio>) -> Result<Json<Value>> {
    let active: Vec<(u32,u32,Option<String>,Option<u8>)> = sqlx::query_as(
        "SELECT i.class_id, i.id, j.stage, j.percent FROM class_items i
         LEFT JOIN jobs j ON j.item_id=i.id AND j.status='active' WHERE i.status='active' ORDER BY i.class_id")
        .fetch_all(&app.db).await?;
    let active: Vec<_> = active
        .into_iter()
        .map(|(class, item, stage, percent)| {
            json!({
                "classId":class,"itemId":item,"stage":stage,"percent":percent,"status":"active"
            })
        })
        .collect();
    let recent = app.events.recent.lock().unwrap();
    Ok(Json(json!({"active":active,"events":*recent})))
}
