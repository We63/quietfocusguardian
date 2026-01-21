use axum::http::HeaderMap;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use time::OffsetDateTime;

use crate::models::Claims;

pub fn sign_token(device_id: &str, secret: &str) -> String {
    let exp = (OffsetDateTime::now_utc() + time::Duration::hours(24)).unix_timestamp() as usize;
    let claims = Claims {
        device_id: device_id.to_string(),
        exp,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .unwrap()
}

pub fn require_jwt(headers: &HeaderMap, secret: &str) -> anyhow::Result<Claims> {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let token = auth.strip_prefix("Bearer ").unwrap_or("");
    if token.is_empty() {
        anyhow::bail!("missing bearer token");
    }

    let mut validation = Validation::default();
    validation.validate_exp = true;

    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )?;

    Ok(data.claims)
}
