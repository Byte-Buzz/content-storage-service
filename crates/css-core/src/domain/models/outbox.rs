#[derive(Debug, Clone)]
pub struct OutboxEvent {
    pub routing_key: String,
    pub payload: Vec<u8>,
}
