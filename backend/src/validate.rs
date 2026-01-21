use crate::models::Ingest;

pub fn validate(i: &Ingest) -> Result<(), String> {
    if i.device_id.trim().is_empty() {
        return Err("device_id is required".into());
    }
    if let Some(t) = i.temperature {
        if !( -20.0..=60.0 ).contains(&t) {
            return Err("temperature out of range".into());
        }
    }
    if let Some(h) = i.humidity {
        if !(0.0..=100.0).contains(&h) {
            return Err("humidity out of range".into());
        }
    }
    if let Some(n) = i.noise_db {
        if !(0.0..=130.0).contains(&n) {
            return Err("noise_db out of range".into());
        }
    }
    if let Some(l) = i.light {
        if l < 0.0 {
            return Err("light must be >= 0".into());
        }
    }
    if let Some(m) = i.motion {
        if m != 0 && m != 1 {
            return Err("motion must be 0 or 1".into());
        }
    }
    Ok(())
}
