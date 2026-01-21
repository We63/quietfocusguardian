use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use redis::AsyncCommands;
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::{net::SocketAddr, sync::Arc};
use tower_http::{
    cors::{Any, CorsLayer},
    services::ServeDir,
};

mod auth;
mod db;
mod ws;
mod validate;
mod models;
mod anomaly;

use auth::{require_jwt, sign_token};
use db::init_db;
use models::*;
use validate::validate;
use anomaly::HistRow;


#[derive(Clone)]
struct AppState {
    pool: PgPool,
    redis_url: String,
    jwt_secret: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "3000".into())
        .parse()
        .unwrap();

    // Inside docker-compose use db / redis service names
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@db:5432/quietfocus".into());
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://redis:6379".into());
    let jwt_secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "change_me".into());

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    init_db(&pool).await?;

    let st = Arc::new(AppState {
        pool,
        redis_url,
        jwt_secret,
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let api = Router::new()
        .route("/health", get(|| async { Json(serde_json::json!({ "ok": true })) }))
        .route("/api/auth/token", post(auth_token))
        .route("/api/sensor-data", post(ingest))
        .route("/api/readings", get(get_readings))
        .route("/api/readings/latest", get(get_latest))
        .route("/api/alerts", get(get_alerts))
        .route("/api/scores", post(post_score))
        .route("/api/scores/latest", get(get_latest_score))
        .route("/api/scores/run-now", post(run_score_now))
        .route("/ws", get(ws_handler))
        .with_state(st)
        .layer(cors);

    // Serve static UI from backend/public as fallback (does not shadow /ws or /api)
    let app = api.fallback_service(
        ServeDir::new("public").append_index_html_on_directories(true),
    );

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("QuietFocus Guardian: http://{}", addr);

    axum::serve(tokio::net::TcpListener::bind(addr).await?, app).await?;
    Ok(())
}

async fn auth_token(
    State(st): State<Arc<AppState>>,
    Json(body): Json<TokenReq>,
) -> impl IntoResponse {
    let device_id = body.device_id.unwrap_or_else(|| "SIM-1".to_string());
    let token = sign_token(&device_id, &st.jwt_secret);
    Json(TokenResp { device_id, token })
}

// Rule-based alerting (simple thresholds)
fn compute_alert(r: &Ingest) -> Option<(String, String)> {
    if let Some(n) = r.noise_db {
        if n >= 70.0 {
            return Some(("DANGER".into(), format!("High noise: {} dB", n)));
        }
        if n >= 55.0 {
            return Some(("WARN".into(), format!("Noise elevated: {} dB", n)));
        }
    }
    if r.motion == Some(1) {
        return Some(("WARN".into(), "Motion detected (possible distraction)".into()));
    }
    if let Some(t) = r.temperature {
        if t >= 30.0 {
            return Some(("WARN".into(), format!("Hot room: {} °C", t)));
        }
        if t <= 16.0 {
            return Some(("WARN".into(), format!("Cold room: {} °C", t)));
        }
    }
    None
}

// Ingest sensor data (JWT protected), write DB, cache Redis, push alerts
async fn ingest(
    State(st): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Ingest>,
) -> impl IntoResponse {
    let claims = match require_jwt(&headers, &st.jwt_secret) {
        Ok(c) => c,
        Err(_) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error":"Unauthorized"})),
            )
                .into_response()
        }
    };

    if body.device_id != claims.device_id {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error":"device_id mismatch"})),
        )
            .into_response();
    }

    if let Err(msg) = validate(&body) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": msg})),
        )
            .into_response();
    }

    // 1) Load recent history for anomaly baseline (BEFORE insert)
    let history: Vec<HistRow> = sqlx::query_as::<_, HistRow>(
        r#"
        SELECT noise_db, motion, temperature, humidity, light
        FROM readings
        WHERE device_id = $1
        ORDER BY id DESC
        LIMIT 60
        "#,
    )
    .bind(&body.device_id)
    .fetch_all(&st.pool)
    .await
    .unwrap_or_default();

    // 2) Insert reading into DB
    let row: ReadingRow = match sqlx::query_as::<_, ReadingRow>(
        r#"
        INSERT INTO readings (device_id, temperature, humidity, noise_db, light, motion)
        VALUES ($1,$2,$3,$4,$5,$6)
        RETURNING id, device_id, temperature, humidity, noise_db, light, motion, created_at
        "#,
    )
    .bind(&body.device_id)
    .bind(body.temperature)
    .bind(body.humidity)
    .bind(body.noise_db)
    .bind(body.light)
    .bind(body.motion)
    .fetch_one(&st.pool)
    .await
    {
        Ok(r) => r,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error":"db error"})),
            )
                .into_response()
        }
    };

    // 3) Cache readings in Redis (for fast live UI)
    if let Ok(client) = redis::Client::open(st.redis_url.clone()) {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let payload = serde_json::to_string(&row).unwrap();
            let _: redis::RedisResult<i64> = conn.lpush("qf:readings", payload).await;
            let _: redis::RedisResult<()> = conn.ltrim("qf:readings", 0, 99).await;
            let _: redis::RedisResult<()> = conn.expire("qf:readings", 7200).await;
        }
    }

    // 4) Alerts: rule-based first, then anomaly-based
    let mut alert_to_create = compute_alert(&body);
    if alert_to_create.is_none() {
        alert_to_create = compute_anomaly_alert(&body, &history);
    }

    if let Some((level, reason)) = alert_to_create {
        let alert: AlertRow = sqlx::query_as::<_, AlertRow>(
            r#"
            INSERT INTO alerts (device_id, level, reason, reading_id)
            VALUES ($1,$2,$3,$4)
            RETURNING id, device_id, created_at, level, reason, reading_id
            "#,
        )
        .bind(&body.device_id)
        .bind(&level)
        .bind(&reason)
        .bind(row.id)
        .fetch_one(&st.pool)
        .await
        .unwrap();

        // Cache alerts in Redis
        if let Ok(client) = redis::Client::open(st.redis_url.clone()) {
            if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
                let payload = serde_json::to_string(&alert).unwrap();
                let _: redis::RedisResult<i64> = conn.lpush("qf:alerts", payload).await;
                let _: redis::RedisResult<()> = conn.ltrim("qf:alerts", 0, 49).await;
                let _: redis::RedisResult<()> = conn.expire("qf:alerts", 7200).await;
            }
        }

        return Json(serde_json::json!({"ok":true,"id":row.id,"alert":alert})).into_response();
    }

    Json(serde_json::json!({"ok":true,"id":row.id,"alert":null})).into_response()
}

async fn get_readings(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    // try redis first
    if let Ok(client) = redis::Client::open(st.redis_url.clone()) {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let list: Vec<String> = conn.lrange("qf:readings", 0, 99).await.unwrap_or_default();
            if !list.is_empty() {
                return Json(serde_json::json!(list));
            }
        }
    }

    let rows: Vec<ReadingRow> = sqlx::query_as::<_, ReadingRow>(
        r#"
        SELECT id, device_id, temperature, humidity, noise_db, light, motion, created_at
        FROM readings ORDER BY id DESC LIMIT 100
        "#,
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_default();

    Json(serde_json::json!(rows))
}

async fn get_latest(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    if let Ok(client) = redis::Client::open(st.redis_url.clone()) {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let list: Vec<String> = conn.lrange("qf:readings", 0, 0).await.unwrap_or_default();
            if let Some(x) = list.first() {
                return Json(serde_json::json!(x));
            }
        }
    }

    let row: Option<ReadingRow> = sqlx::query_as::<_, ReadingRow>(
        r#"
        SELECT id, device_id, temperature, humidity, noise_db, light, motion, created_at
        FROM readings ORDER BY id DESC LIMIT 1
        "#,
    )
    .fetch_optional(&st.pool)
    .await
    .ok()
    .flatten();

    Json(serde_json::json!(row))
}

async fn get_alerts(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    if let Ok(client) = redis::Client::open(st.redis_url.clone()) {
        if let Ok(mut conn) = client.get_multiplexed_async_connection().await {
            let list: Vec<String> = conn.lrange("qf:alerts", 0, 49).await.unwrap_or_default();
            return Json(serde_json::json!(list));
        }
    }

    let rows: Vec<AlertRow> = sqlx::query_as::<_, AlertRow>(
        r#"
        SELECT id, device_id, created_at, level, reason, reading_id
        FROM alerts ORDER BY id DESC LIMIT 50
        "#,
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_default();

    Json(serde_json::json!(rows))
}

async fn post_score(
    State(st): State<Arc<AppState>>,
    Json(s): Json<ScoreIn>,
) -> impl IntoResponse {
    let row: ScoreRow = sqlx::query_as::<_, ScoreRow>(
        r#"
        INSERT INTO focus_scores (day, focus_score, notes)
        VALUES ($1,$2,$3)
        RETURNING id, day, focus_score, notes, created_at
        "#,
    )
    .bind(&s.day)
    .bind(s.focus_score)
    .bind(&s.notes)
    .fetch_one(&st.pool)
    .await
    .unwrap();

    Json(serde_json::json!({"ok":true,"score":row}))
}

async fn get_latest_score(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let row: Option<ScoreRow> = sqlx::query_as::<_, ScoreRow>(
        r#"
        SELECT id, day, focus_score, notes, created_at
        FROM focus_scores ORDER BY id DESC LIMIT 1
        "#,
    )
    .fetch_optional(&st.pool)
    .await
    .unwrap_or(None);

    Json(serde_json::json!(row))
}

// Run processed score now (demo button)
async fn run_score_now(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let rows: Vec<(Option<f32>, Option<i32>)> = sqlx::query_as(
        r#"
        SELECT noise_db, motion
        FROM readings
        WHERE created_at >= NOW() - interval '24 hours'
        "#,
    )
    .fetch_all(&st.pool)
    .await
    .unwrap_or_default();

    if rows.is_empty() {
        return Json(serde_json::json!({"ok":false,"error":"no data"}));
    }

    let mut sum_noise = 0.0f32;
    let mut cnt_noise = 0.0f32;
    let mut sum_motion = 0.0f32;
    let mut cnt = 0.0f32;

    for (n, m) in rows {
        if let Some(x) = n {
            sum_noise += x;
            cnt_noise += 1.0;
        }
        if let Some(mm) = m {
            sum_motion += mm as f32;
        }
        cnt += 1.0;
    }

    let avg_noise = if cnt_noise > 0.0 { sum_noise / cnt_noise } else { 0.0 };
    let avg_motion = sum_motion / cnt;
    let score = (100.0 - (avg_noise * 0.8 + avg_motion * 20.0)).max(0.0);

    let day = time::OffsetDateTime::now_utc().date().to_string();
    let notes = format!("avg_noise={:.1}, avg_motion={:.2}", avg_noise, avg_motion);

    let row: ScoreRow = sqlx::query_as::<_, ScoreRow>(
        r#"
        INSERT INTO focus_scores (day, focus_score, notes)
        VALUES ($1,$2,$3)
        RETURNING id, day, focus_score, notes, created_at
        "#,
    )
    .bind(&day)
    .bind(score)
    .bind(&notes)
    .fetch_one(&st.pool)
    .await
    .unwrap();

    Json(serde_json::json!({"ok":true,"score":row}))
}

async fn ws_handler(
    State(st): State<Arc<AppState>>,
    ws_up: WebSocketUpgrade,
) -> impl IntoResponse {
    let redis_url = st.redis_url.clone();
    ws_up.on_upgrade(move |socket| async move {
        ws::ws_stream(socket, redis_url).await
    })
}
