use crate::models::Ingest;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct HistRow {
    pub noise_db: Option<f32>,
    pub motion: Option<i32>,
    pub temperature: Option<f32>,
    pub humidity: Option<f32>,
    pub light: Option<i32>,
}

/// Processed / anomaly alert (simple z-score baseline).
pub fn compute_anomaly_alert(body: &Ingest, history: &[HistRow]) -> Option<(String, String)> {
    if history.len() < 20 {
        return None;
    }

    let noises: Vec<f32> = history.iter().filter_map(|h| h.noise_db).collect();
    let motions: Vec<f32> = history.iter().filter_map(|h| h.motion).map(|m| m as f32).collect();

    let mean_noise = avg(&noises);
    let std_noise = stddev(&noises, mean_noise).max(1.0);

    let mean_motion = avg(&motions);

    if let Some(n) = body.noise_db {
        let z = (n - mean_noise) / std_noise;
        if z >= 2.5 {
            return Some((
                "WARN".into(),
                format!("Anomaly: noise spike (z={:.2}, current={:.1}dB)", z, n),
            ));
        }
    }

    if let Some(m) = body.motion {
        if (m as f32) >= (mean_motion + 1.5) {
            return Some((
                "WARN".into(),
                format!("Anomaly: motion spike (current={}, avg={:.2})", m, mean_motion),
            ));
        }
    }

    None
}

fn avg(v: &[f32]) -> f32 {
    if v.is_empty() { return 0.0; }
    v.iter().sum::<f32>() / v.len() as f32
}

fn stddev(v: &[f32], mean: f32) -> f32 {
    if v.len() < 2 { return 0.0; }
    let var = v.iter().map(|x| {
        let d = x - mean;
        d * d
    }).sum::<f32>() / (v.len() as f32 - 1.0);
    var.sqrt()
}
