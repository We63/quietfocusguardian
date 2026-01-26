# QuietFocus Guardian

Full-stack IoT dashboard for real-time sensor monitoring + alerts + processed focus score.

## Goals
- Ingest sensor readings from a device/simulator
- Validate incoming data (data quality)
- Store readings persistently (PostgreSQL)
- Generate alerts (rule-based + anomaly-based)
- Stream live updates to the dashboard (WebSocket)
- Compute and display a processed “Focus Score”

## Requirement Fit (Software-Focused)
The project matches the requested focus: **software and data processing**, not explaining the hardware.
- How data is processed (validation → storage → alerting → aggregation)
- Data properties (optional fields, timestamps, device_id, time-series)
- Displaying data (live readings + alerts + chart + processed score)

## Tech Stack
- Frontend: HTML/CSS/JavaScript (dashboard + chart)
- Backend: Rust (Axum) REST API + WebSocket
- Database: PostgreSQL (persistent storage)
- Optional: docker-compose / devcontainer (reproducible environment)

## Architecture
### Data Flow
1) Device requests a JWT token  
2) Device sends sensor reading to the API  
3) Backend validates data + checks authentication  
4) Backend inserts reading into PostgreSQL  
5) Backend generates alerts (threshold rules + anomaly detection)  
6) Backend broadcasts latest readings/alerts via WebSocket  
7) Backend computes a processed Focus Score from last 24h and stores it

### Components
- Frontend Dashboard: latest values + chart + alerts + score
- Backend API: ingest/read endpoints + scoring + WebSocket
- PostgreSQL: readings / alerts / focus_scores tables
- WebSocket: real-time delivery to UI

## Data Model & Properties
### Reading (Input)
Typical fields:
- device_id (e.g., SIM-1)
- noise_db (dB)
- motion (0/1)
- temperature (°C)
- humidity (%)
- light (value)
- created_at (timestamp)

Properties:
- Some fields are optional (robust ingestion)
- created_at enables time-series + 24h aggregation
- device_id supports multiple devices

### Stored Entities
- readings: raw sensor data
- alerts: generated alerts referencing reading_id
- focus_scores: processed/aggregated outputs

## Validation & Processing
### Validation
Before storing, the backend:
- verifies JWT and device_id match
- checks value ranges / consistency  
Invalid inputs return **400 Bad Request**.

### Alerting
#### Rule-Based Alerts (Thresholds)
Examples:
- high noise → WARN/DANGER
- motion detected → WARN
- temperature too high/low → WARN

#### Anomaly-Based Alerts (Baseline)
- loads recent history
- computes baseline mean/std for noise, average motion
- triggers WARN on spikes (simple z-score / deviation logic)

## Processed Data: Focus Score
The Focus Score is computed from the last 24 hours:
- query readings from the last 24h
- compute average noise and motion
- convert into score (0..100), higher noise/motion reduces the score
- store and display result on the dashboard

This is **processed data** (aggregation + transformation from multiple readings).

## Realtime Dashboard (WebSocket)
The UI connects to `/ws` and updates instantly:
- latest reading updates live
- chart refreshes with recent readings
- alerts list updates when an alert is created

This demonstrates a direct effect on the frontend from **real-time** data.

## API & WebSocket Interface
### REST API (Backend)
- `GET /health` → service status  
- `POST /api/auth/token` → returns JWT for a device_id  
- `POST /api/sensor-data` → ingest a reading (JWT protected)  
- `GET /api/readings` → last readings  
- `GET /api/readings/latest` → latest reading  
- `GET /api/alerts` → last alerts  
- `POST /api/scores` → store score manually (optional)  
- `GET /api/scores/latest` → latest focus score  
- `POST /api/scores/run-now` → compute score from last 24h  

### WebSocket (Live)
- `GET /ws`  
Backend pushes a `live` message containing recent readings and alerts (used by the dashboard).

## Project Structure
### Root
- `.devcontainer/devcontainer.json`: Codespaces setup (ports/services)
- `docker-compose.yml`: local stack (optional)
- `README.md`: overview + run instructions
- `REPORT.md`: this report

### backend/
- `Cargo.toml`: dependencies
- `src/main.rs`: routes + ingest + scoring + ws handler
- `src/ws.rs`: live streaming logic
- `src/models.rs`: structs + DB rows
- `src/auth.rs`: JWT
- `src/validate.rs`: validation
- `src/db.rs`: DB initialization
- `src/anomaly.rs`: anomaly detection

### frontend/
- `index.html`: UI
- `js/app.js`: WebSocket + API + chart + auto simulation
- `css/*`: styling

## How to Run (Demo)
### GitHub Codespaces
1) Open repository in Codespaces  
2) Run backend:
```bash
cd backend
cargo run
