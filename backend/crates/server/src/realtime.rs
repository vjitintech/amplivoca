//! In-process real-time hub: one broadcast channel per deal.
use dashmap::DashMap;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct Hub {
    channels: Arc<DashMap<Uuid, broadcast::Sender<Value>>>,
}

impl Hub {
    pub fn sender(&self, topic: Uuid) -> broadcast::Sender<Value> {
        self.channels
            .entry(topic)
            .or_insert_with(|| broadcast::channel(256).0)
            .clone()
    }
    pub fn publish(&self, topic: Uuid, event: &str, data: Value) {
        let _ = self
            .sender(topic)
            .send(serde_json::json!({ "type": event, "topic": topic, "data": data }));
    }
    pub fn subscribe(&self, topic: Uuid) -> broadcast::Receiver<Value> {
        self.sender(topic).subscribe()
    }
}
