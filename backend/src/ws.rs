use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use redis::AsyncCommands;
use serde_json::json;
use tokio::time::{self, Duration};

pub async fn ws_stream(socket: WebSocket, redis_url: String) {
    let client = match redis::Client::open(redis_url) {
        Ok(c) => c,
        Err(_) => return,
    };

    let conn = match client.get_multiplexed_async_connection().await {
        Ok(c) => c,
        Err(_) => return,
    };

    live_ws_loop(socket, conn).await;
}

async fn live_ws_loop(socket: WebSocket, mut conn: redis::aio::MultiplexedConnection) {
    let (mut sender, mut receiver) = socket.split();
    let mut tick = time::interval(Duration::from_millis(1000));

    loop {
        tokio::select! {
            _ = tick.tick() => {
                // last N items (chronological)
                let readings: Vec<String> = conn.lrange("qf:readings", -60, -1).await.unwrap_or_default();
                let alerts: Vec<String> = conn.lrange("qf:alerts", -50, -1).await.unwrap_or_default();

                let payload = json!({
                    "type": "live",
                    "readings": readings,
                    "alerts": alerts
                }).to_string();

                if sender.send(Message::Text(payload)).await.is_err() {
                    break;
                }
            }

            msg = receiver.next() => {
                match msg {
                    Some(Ok(Message::Close(_))) => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                    None => break,
                }
            }
        }
    }
}
