use sqlx::PgPool;

pub async fn init_db(pool: &PgPool) -> Result<(), sqlx::Error> {
    // -------- readings --------
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS readings (
            id BIGSERIAL PRIMARY KEY,
            device_id TEXT NOT NULL,
            temperature REAL,
            humidity REAL,
            noise_db REAL,
            light REAL,              -- ✅ مهم: REAL (مش INTEGER)
            motion INTEGER,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );
        "#,
    )
    .execute(pool)
    .await?;

    // add missing columns safely
    sqlx::query(r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS temperature REAL;"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS humidity REAL;"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS noise_db REAL;"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS light REAL;"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS motion INTEGER;"#)
        .execute(pool)
        .await?;
    sqlx::query(
        r#"ALTER TABLE readings ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW();"#,
    )
    .execute(pool)
    .await?;

    // ✅ لو عندك light قديم INTEGER: حوّله لـ REAL بدون مسح البيانات
    sqlx::query(
        r#"
        ALTER TABLE readings
        ALTER COLUMN light TYPE REAL
        USING light::REAL;
        "#,
    )
    .execute(pool)
    .await
    .ok(); // لو العمود already REAL مش هيفشل عندك

    // -------- alerts --------
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS alerts (
            id BIGSERIAL PRIMARY KEY,
            device_id TEXT NOT NULL,
            level TEXT NOT NULL,
            reason TEXT NOT NULL,
            reading_id BIGINT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT fk_reading
                FOREIGN KEY (reading_id)
                REFERENCES readings(id)
                ON DELETE SET NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(r#"ALTER TABLE alerts ADD COLUMN IF NOT EXISTS reading_id BIGINT;"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"ALTER TABLE alerts ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW();"#)
        .execute(pool)
        .await?;

    // -------- focus_scores --------
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS focus_scores (
            id BIGSERIAL PRIMARY KEY,
            day TEXT NOT NULL,
            focus_score REAL NOT NULL,
            notes TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );
        "#,
    )
    .execute(pool)
    .await?;

    // indexes
    sqlx::query(r#"CREATE INDEX IF NOT EXISTS idx_readings_device_time ON readings(device_id, created_at DESC);"#)
        .execute(pool)
        .await?;
    sqlx::query(r#"CREATE INDEX IF NOT EXISTS idx_alerts_device_time ON alerts(device_id, created_at DESC);"#)
        .execute(pool)
        .await?;

    Ok(())
}
