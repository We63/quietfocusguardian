import time, random, requests

API="http://127.0.0.1:3000"
DEVICE_ID="SIM-1"

token = requests.post(f"{API}/api/auth/token", json={"device_id": DEVICE_ID}).json()["token"]
headers={"Authorization": f"Bearer {token}"}

print("Simulator started. Sending readings to", API)

while True:
    t = 24 + random.uniform(-0.5, 0.5)
    h = 50 + random.uniform(-2, 2)
    n = 30 + random.uniform(0, 20)
    l = 200 + random.uniform(-40, 40)
    m = 1 if random.random() > 0.9 else 0

    if random.random() > 0.97:
        n = 80  # anomaly

    requests.post(f"{API}/api/sensor-data", json={
        "device_id": DEVICE_ID,
        "temperature": round(t,1),
        "humidity": round(h,1),
        "noise_db": round(n,1),
        "light": round(l,0),
        "motion": m
    }, headers=headers)
    time.sleep(2)
