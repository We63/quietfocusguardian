import os, datetime
import pandas as pd
import psycopg2
import requests

API = os.getenv("API", "http://backend:3000")
DB  = os.getenv("DATABASE_URL", "postgresql://postgres:postgres@db:5432/quietfocus")

def main():
    conn = psycopg2.connect(DB)
    cur = conn.cursor()
    cur.execute("""
      SELECT temperature, humidity, noise_db, light, motion, created_at
      FROM readings
      WHERE created_at >= NOW() - interval '24 hours'
    """)
    rows = cur.fetchall()
    if not rows:
        print("no data")
        return

    df = pd.DataFrame(rows, columns=["t","h","n","l","m","ts"])
    noise_pen = df["n"].fillna(0).mean()
    motion_pen = df["m"].fillna(0).mean() * 20
    temp_pen = abs(df["t"].fillna(24).mean() - 24) * 2

    score = max(0, 100 - (noise_pen*0.8 + motion_pen + temp_pen))
    day = datetime.date.today().isoformat()
    notes = f"avg_noise={noise_pen:.1f}, avg_motion={df['m'].mean():.2f}, avg_temp={df['t'].mean():.1f}"

    r = requests.post(f"{API}/api/scores", json={"day": day, "focus_score": float(score), "notes": notes})
    print("posted score", r.status_code, r.text[:200])

if __name__ == "__main__":
    main()
