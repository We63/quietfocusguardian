// Auto-detect API base:
// - If frontend is served by Vite/LiveServer (5173), talk to backend on 3000
// - If frontend is served by backend, use same origin
const DEFAULT_BACKEND = "http://127.0.0.1:3000";
const API =
  (location.port === "5173" || location.port === "5500" || location.port === "5501")
    ? DEFAULT_BACKEND
    : location.origin;

document.getElementById("apiUrl").textContent = API;

const liveBadge = document.getElementById("liveBadge");
const lastSeen = document.getElementById("lastSeen");

const tVal = document.getElementById("tVal");
const hVal = document.getElementById("hVal");
const nVal = document.getElementById("nVal");
const lVal = document.getElementById("lVal");
const mVal = document.getElementById("mVal");
const dVal = document.getElementById("dVal");

const alertsBox = document.getElementById("alerts");
const scoreBox = document.getElementById("scoreBox");
const scoreMeta = document.getElementById("scoreMeta");
const runScoreBtn = document.getElementById("runScore");

const deviceIdInput = document.getElementById("deviceId");
const tempInput = document.getElementById("temp");
const humInput = document.getElementById("hum");
const noiseInput = document.getElementById("noise");
const lightInput = document.getElementById("light");
const motionInput = document.getElementById("motion");
const sendBtn = document.getElementById("sendBtn");
const simBtn = document.getElementById("simBtn");
const sendMsg = document.getElementById("sendMsg");

const canvas = document.getElementById("chart");
const ctx = canvas.getContext("2d");

let jwtToken = null;
let simTimer = null;

// ---------- Auto-Sim UI + Timer ----------
function setSimUI(on) {
  if (!simBtn) return;

  simBtn.classList.toggle("on", on);
  simBtn.classList.toggle("off", !on);

  simBtn.setAttribute("aria-pressed", String(on));
  simBtn.textContent = on ? "Auto-Sim ON" : "Auto-Sim OFF";
}

// أول ما الصفحة تفتح
setSimUI(false);

// NOTE: لو عندك بالفعل function اسمها sendTest() أو sendSensor() استخدمها هنا.
// لو مفيش، هنضغط زر Send تلقائيًا.
function fireSend() {
  // لو عندك function جاهزة للإرسال في مشروعك ضع اسمها هنا بدل click
  // مثال: sendTest();
  if (sendBtn) sendBtn.click();
}

if (simBtn) {
  simBtn.addEventListener("click", () => {
    const isOn = !simBtn.classList.contains("on");

    if (isOn) {
      setSimUI(true);
      // كل 2 ثانية يبعت (غيرها لو تحب: 1000 = كل ثانية)
      simTimer = setInterval(fireSend, 2000);
    } else {
      setSimUI(false);
      clearInterval(simTimer);
      simTimer = null;
    }
  });
}

// Helper: عرض الرد بشكل لطيف (لو تحب تستخدمها في كود الإرسال عندك)
function showSendMsg(data) {
  if (!sendMsg) return;
  sendMsg.hidden = false;
  sendMsg.textContent = typeof data === "string" ? data : JSON.stringify(data, null, 2);
}


function fmt(x, unit = "") {
  if (x === null || x === undefined) return "—";
  if (typeof x === "number") return `${x.toFixed(1)}${unit}`;
  return `${x}${unit}`;
}

function setLive(on) {
  liveBadge.classList.toggle("on", on);
  liveBadge.classList.toggle("off", !on);
  liveBadge.textContent = on ? "LIVE CONNECTED" : "OFFLINE";
}

function setSnapshot(r) {
  if (!r) return;
  tVal.textContent = fmt(r.temperature, " °C");
  hVal.textContent = fmt(r.humidity, " %");
  nVal.textContent = fmt(r.noise_db, " dB");
  lVal.textContent = fmt(r.light, "");
  mVal.textContent = r.motion === 1 ? "YES" : "NO";
  dVal.textContent = r.device_id || "—";
  lastSeen.textContent = `Updated: ${new Date(r.created_at).toLocaleString()}`;
}

function drawChart(readings) {
  const w = (canvas.width = canvas.clientWidth);
  const h = (canvas.height = 120);
  ctx.clearRect(0, 0, w, h);

  const slice = readings.slice(-60);
  if (slice.length < 2) {
    ctx.fillStyle = "rgba(255,255,255,.6)";
    ctx.fillText("No data yet", 10, 20);
    return;
  }

  const t = slice.map((r) => r.temperature ?? 0);
  const hum = slice.map((r) => r.humidity ?? 0);
  const noise = slice.map((r) => r.noise_db ?? 0);

  const maxY = Math.max(100, ...t, ...hum, ...noise);
  const minY = Math.min(0, ...t, ...hum, ...noise);

  function y(v) {
    const p = (v - minY) / (maxY - minY || 1);
    return h - 10 - p * (h - 20);
  }
  function x(i) {
    const p = i / (slice.length - 1);
    return 10 + p * (w - 20);
  }

  function line(arr, stroke) {
    ctx.beginPath();
    for (let i = 0; i < arr.length; i++) {
      const px = x(i),
        py = y(arr[i]);
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 2;
    ctx.stroke();
  }

  // Grid
  ctx.strokeStyle = "rgba(255,255,255,.08)";
  for (let i = 0; i < 6; i++) {
    const yy = 10 + (i * (h - 20)) / 5;
    ctx.beginPath();
    ctx.moveTo(10, yy);
    ctx.lineTo(w - 10, yy);
    ctx.stroke();
  }

  line(t, "rgba(96,165,250,.95)"); // temp
  line(hum, "rgba(34,197,94,.85)"); // humidity
  line(noise, "rgba(251,146,60,.85)"); // noise
}

function renderAlerts(alerts) {
  alertsBox.innerHTML = "";
  if (!alerts.length) {
    alertsBox.innerHTML = `<div class="muted">No alerts</div>`;
    return;
  }
  for (const a of alerts.slice(-12).reverse()) {
    const el = document.createElement("div");
    el.className = "item";
    const when = new Date(a.created_at).toLocaleTimeString();
    el.innerHTML = `<div><b>${a.level}</b> — ${a.reason}<div class="muted">${a.device_id} • ${when}</div></div>`;
    alertsBox.appendChild(el);
  }
}

async function getToken(deviceId) {
  const r = await fetch(`${API}/api/auth/token`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ device_id: deviceId }),
  });
  const j = await r.json();
  return j.token;
}

async function sendReading(payload) {
  if (!jwtToken) jwtToken = await getToken(payload.device_id);

  const r = await fetch(`${API}/api/sensor-data`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${jwtToken}`,
    },
    body: JSON.stringify(payload),
  });
  return r.json();
}

async function loadScore() {
  const r = await fetch(`${API}/api/scores/latest`);
  const j = await r.json();
  if (!j || j === null) {
    scoreBox.textContent = "—";
    scoreMeta.textContent = "No processed score yet";
    return;
  }
  scoreBox.textContent = `${Number(j.focus_score).toFixed(1)}`;
  scoreMeta.textContent = `${j.day} • ${new Date(j.created_at).toLocaleString()} • ${j.notes}`;
}

runScoreBtn?.addEventListener("click", async () => {
  runScoreBtn.textContent = "Running...";
  try {
    const r = await fetch(`${API}/api/scores/run-now`, { method: "POST" });
    const j = await r.json();
    await loadScore();
    runScoreBtn.textContent = j.ok ? "Run Score Now" : "Failed";
  } catch {
    runScoreBtn.textContent = "Failed";
  }
});

sendBtn.addEventListener("click", async () => {
  const payload = {
    device_id: deviceIdInput.value.trim() || "SIM-1",
    temperature: Number(tempInput.value),
    humidity: Number(humInput.value),
    noise_db: Number(noiseInput.value),
    light: Number(lightInput.value),
    motion: Number(motionInput.value),
  };
  try {
    const j = await sendReading(payload);
    sendMsg.textContent = JSON.stringify(j);
  } catch (e) {
    sendMsg.textContent = `Error: ${e}`;
  }
});

simBtn.addEventListener("click", () => {
  if (simTimer) {
    clearInterval(simTimer);
    simTimer = null;
    simBtn.textContent = "Auto-Sim ON";
    simBtn.classList.add("ghost");
    return;
  }
  simBtn.textContent = "Auto-Sim OFF";
  simBtn.classList.remove("ghost");

  simTimer = setInterval(async () => {
    const baseT = 24 + (Math.random() - 0.5);
    const baseH = 50 + (Math.random() - 0.5) * 4;
    let baseN = 30 + Math.random() * 15;
    const baseL = 200 + (Math.random() - 0.5) * 80;
    const motion = Math.random() > 0.9 ? 1 : 0;

    if (Math.random() > 0.97) baseN = 80; // anomaly

    const payload = {
      device_id: deviceIdInput.value.trim() || "SIM-1",
      temperature: Number(baseT.toFixed(1)),
      humidity: Number(baseH.toFixed(1)),
      noise_db: Number(baseN.toFixed(1)),
      light: Number(baseL.toFixed(0)),
      motion,
    };

    try {
      await sendReading(payload);
    } catch {}
  }, 2000);
});

function toWsUrl(apiBase) {
  // apiBase example: http://127.0.0.1:3000
  const u = new URL(apiBase);
  const proto = u.protocol === "https:" ? "wss:" : "ws:";
  return `${proto}//${u.host}/ws`;
}

function connectWS() {
  const wsUrl = toWsUrl(API);
  const ws = new WebSocket(wsUrl);

  ws.addEventListener("open", () => setLive(true));

  ws.addEventListener("close", () => {
    setLive(false);
    setTimeout(connectWS, 1500);
  });

  ws.addEventListener("message", (ev) => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.type !== "live") return;

      const readings = (msg.readings || []).map((x) => JSON.parse(x));
      const alerts = (msg.alerts || []).map((x) => JSON.parse(x));

      const latest = readings[readings.length - 1];
      setSnapshot(latest);
      drawChart(readings);
      renderAlerts(alerts);
    } catch {}
  });
}

(async function boot() {
  setLive(false);
  await loadScore();
  connectWS();
  setInterval(loadScore, 15000); // refresh processed score
})();


