// The voice hangs from a line, like Devanagari from its headline.
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const pill = document.getElementById("pill"), cv = document.getElementById("voice"), note = document.getElementById("note"), g = cv.getContext("2d");
const N = 22, bars = new Array(N).fill(0), still = matchMedia("(prefers-reduced-motion: reduce)").matches;
let state = "hidden", level = 0, last = 0, since = 0, hide, frame;

function draw(t) {
  frame = null;
  if (state === "hidden" || state === "note") return;
  const r = devicePixelRatio || 1, W = cv.clientWidth, H = cv.clientHeight;
  if (cv.width !== W * r) { cv.width = W * r; cv.height = H * r; }
  g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, W, H); g.lineCap = "round";
  if (state === "listening" && t - last > 55) { last = t; bars.shift(); bars.push(level); }
  if (state !== "listening") for (let i = 0; i < N; i++) bars[i] *= .8;
  const top = 7, step = (W - 8) / (N - 1);
  g.lineWidth = 3.6;
  for (let i = 0; i < N; i++) {
    const x = 4 + i * step, len = bars[i] ** 1.3 * (H - top - 6);
    if (len < 1) continue;
    g.strokeStyle = i === N - 1 ? "#ff6ba6" : "#ffffff";
    g.beginPath(); g.moveTo(x, top); g.lineTo(x, top + len); g.stroke();
  }
  g.lineWidth = 3.6; g.strokeStyle = state === "writing" ? "#7185cf" : "#ffffff";
  g.beginPath(); g.moveTo(3, top); g.lineTo(W - 3, top); g.stroke();
  if (state === "writing") {
    // the pen runs along the line while the text is written
    const p = still ? .5 : ((t - since) / 700) % 1, x = 3 + p * (W - 6);
    g.strokeStyle = "#ffffff"; g.beginPath(); g.moveTo(Math.max(3, x - 40), top); g.lineTo(Math.min(W - 3, x), top); g.stroke();
  }
  frame = requestAnimationFrame(draw);
}
function set(p) {
  clearTimeout(hide);
  if (p.state === "listening" && state !== "listening") bars.fill(0);
  state = p.state; since = performance.now();
  pill.className = state === "listening" && p.locked ? "locked" : "";
  note.hidden = state !== "note"; cv.style.display = state === "note" ? "none" : "";
  if (state === "note") { note.textContent = p.text; hide = setTimeout(away, Math.max(3500, p.text.length * 70)); }
  if (state === "done") hide = setTimeout(away, 90);
  if (state === "hidden") pill.className = "off";
  if (!frame) frame = requestAnimationFrame(draw);
}
function away() { pill.className = "off"; state = "hidden"; hide = setTimeout(() => invoke("hide_pill"), 170); }
listen("pill", e => set(e.payload));
listen("level", e => level = e.payload);
document.getElementById("stop").onclick = () => invoke("talk", { what: "stop" });
document.getElementById("cancel").onclick = () => invoke("talk", { what: "cancel" });
