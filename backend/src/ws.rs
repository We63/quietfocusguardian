use axum::extract::ws::{Message, WebSocket};
use sqlx::PgPool;
use tokio::time::{interval, Duration};

use crate::models::{AlertRow, ReadingRow};

pub async fn ws_stream(mut socket: WebSocket, pool: PgPool) {
    let mut tick = interval(Duration::from_millis(1000));

    loop {
        tokio::select! {
            // لو العميل قفل الاتصال
            maybe_msg = socket.recv() => {
                if maybe_msg.is_none() { break; }
            }

            // كل ثانية ابعت snapshot
            _ = tick.tick() => {
                let readings: Vec<ReadingRow> = sqlx::query_as::<_, ReadingRow>(
                    r#"
                    SELECT id, device_id, temperature, humidity, noise_db, light, motion, created_at
                    FROM readings
                    ORDER BY id DESC
                    LIMIT 60
                    "#
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();

                let alerts: Vec<AlertRow> = sqlx::query_as::<_, AlertRow>(
                    r#"
                    SELECT id, device_id, created_at, level, reason, reading_id
                    FROM alerts
                    ORDER BY id DESC
                    LIMIT 50
                    "#
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();

                // UI بتعمل JSON.parse للـ strings، فنبعت strings
                let readings_json: WebSocketPayload = WebSocketPayload::from_readings_alerts(readings, alerts);

                let msg = serde_json::to_string(&readings_json).unwrap_or_else(|_| r#"{"type":"live","readings":[],"alerts":[]}"#.to_string());

                if socket.send(Message::Text(msg)).await.is_err() {
                    break;
                }
            }
        }
    }
}

#[derive(serde::Serialize)]
struct WebSocketPayload {
    r#type: &'static str,
    readings: Vec<String>,
    alerts: Vec<String>,
}

impl WebSocketPayload {
    fn from_readings_alerts(readings: Vec<ReadingRow>, alerts: Vec<AlertRow>) -> Self {
        let readings = readings
            .into_iter()
            .rev() // عشان يبقى من الأقدم للأحدث للرسم
            .map(|r| serde_json::to_string(&r).unwrap())
            .collect::<Vec<_>>();

        let alerts = alerts
            .into_iter()
            .rev()
            .map(|a| serde_json::to_string(&a).unwrap())
            .collect::<Vec<_>>();

        Self { r#type: "live", readings, alerts }
    }
}
