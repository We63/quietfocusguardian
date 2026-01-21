use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenReq {
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResp {
    pub device_id: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ingest {
    pub device_id: String,
    pub temperature: Option<f32>,
    pub humidity: Option<f32>,
    pub noise_db: Option<f32>,
    pub light: Option<f32>,
    pub motion: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreIn {
    pub day: String,
    pub focus_score: f32,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ScoreRow {
    pub id: i64,
    pub day: String,
    pub focus_score: f32,
    pub notes: Option<String>,

    #[serde(with = "time::serde::rfc3339")]
    pub created_at: time::OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ReadingRow {
    pub id: i64,
    pub device_id: String,
    pub temperature: Option<f32>,
    pub humidity: Option<f32>,
    pub noise_db: Option<f32>,
    pub light: Option<f32>,
    pub motion: Option<i32>,

    #[serde(with = "time::serde::rfc3339")]
    pub created_at: time::OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct AlertRow {
    pub id: i64,
    pub device_id: String,

    #[serde(with = "time::serde::rfc3339")]
    pub created_at: time::OffsetDateTime,

    pub level: String,
    pub reason: String,
    pub reading_id: i64,
}

// ✅ JWT Claims (عشان خطأ: no Claims in models)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub device_id: String,
    pub exp: usize,
}
