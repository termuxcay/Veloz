"use strict";

const $ = (s) => document.querySelector(s);

function initTheme() {
  const saved = localStorage.getItem("veloz.theme");
  const prefersLight = window.matchMedia("(prefers-color-scheme: light)").matches;
  document.documentElement.dataset.theme = saved || (prefersLight ? "light" : "dark");
}
$("#theme-toggle").addEventListener("click", () => {
  const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = next;
  localStorage.setItem("veloz.theme", next);
});

/* ================= copy buttons ================= */
document.querySelectorAll(".copy-btn").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const text = btn.dataset.copy;
    try {
      await navigator.clipboard.writeText(text);
      btn.innerHTML = `<svg class="ic"><use href="#ic-check"/></svg>`;
      setTimeout(() => {
        btn.innerHTML = `<svg class="ic"><use href="#ic-copy"/></svg>`;
      }, 1600);
    } catch (_) { /* clipboard blocked */ }
  });
});

/* ================= offline link detector ================= */
const PLATFORMS = [
  { id: "youtube", name: "YouTube", icon: "ic-youtube", hosts: ["youtube.com", "youtu.be", "music.youtube.com"] },
  { id: "tiktok", name: "TikTok", icon: "ic-tiktok", hosts: ["tiktok.com", "vm.tiktok.com", "vt.tiktok.com"] },
  { id: "instagram", name: "Instagram", icon: "ic-instagram", hosts: ["instagram.com", "instagr.am"] },
  { id: "facebook", name: "Facebook", icon: "ic-facebook", hosts: ["facebook.com", "fb.watch", "fb.com"] },
  { id: "twitter", name: "X (Twitter)", icon: "ic-x", hosts: ["x.com", "twitter.com", "t.co"] },
  { id: "pinterest", name: "Pinterest", icon: "ic-pinterest", hosts: ["pinterest.com", "pin.it", "pinterest.pt"] },
];

function detectOffline(raw) {
  let s = (raw || "").trim();
  if (!s) return null;
  if (!s.includes("://")) s = "https://" + s;
  let u;
  try { u = new URL(s); } catch (_) { return null; }
  if (u.protocol !== "http:" && u.protocol !== "https:") return null;
  const host = u.hostname.toLowerCase().replace(/^(www\.|m\.|mobile\.)/, "");
  const p = PLATFORMS.find((x) => x.hosts.some((h) => host === h || host.endsWith("." + h)));
  const path = u.pathname;
  let type = "conteúdo";
  if (p) {
    if (path.startsWith("/shorts/")) type = "shorts";
    else if (path.startsWith("/reel/") || path.startsWith("/reels/")) type = "reels";
    else if (path.startsWith("/playlist") || path.startsWith("/photo/") || path.startsWith("/p/")) type = "álbum / mídia";
    else if (path.startsWith("/watch") || path.includes("/video/") || u.hostname === "youtu.be") type = "vídeo";
    else if (path.startsWith("/pin/")) type = "imagem / pin";
  }
  return {
    url: u.toString(),
    platform: p ? p.name : `Genérico (${host})`,
    icon: p ? p.icon : "ic-generic",
    type,
    supported: !!p,
  };
}

let connectedBase = null;

async function checkConnection() {
  const base = $("#api-base").value.trim().replace(/\/+$/, "");
  const pill = $("#conn-status");
  pill.className = "conn-pill";
  pill.textContent = "verificando...";
  try {
    const res = await fetch(`${base}/api/health`);
    const data = await res.json();
    if (data && data.status === "ok") {
      connectedBase = base;
      const yt = data.engine && data.engine.yt_dlp ? `yt-dlp ${data.engine.yt_dlp}` : "yt-dlp ausente";
      pill.className = "conn-pill ok";
      pill.textContent = `conectado · ${yt}`;
      return;
    }
  } catch (_) { /* offline */ }
  connectedBase = null;
  pill.className = "conn-pill err";
  pill.textContent = "sem resposta (rode cargo run)";
}

async function runDemo() {
  const raw = $("#demo-url").value.trim();
  const resBox = $("#demo-result");
  const apiOut = $("#api-extract-out");
  apiOut.hidden = true;

  const d = detectOffline(raw);
  if (!d) {
    resBox.hidden = true;
    return;
  }
  $("#demo-icon").querySelector("use").setAttribute("href", `#${d.icon}`);
  $("#demo-plat").textContent = d.platform;
  $("#demo-type").textContent = `${d.type} · ${d.url}`;
  $("#demo-sup").textContent = d.supported ? "suporte dedicado" : "via yt-dlp genérico";
  resBox.hidden = false;

  if (connectedBase) {
    apiOut.hidden = false;
    apiOut.textContent = "extraindo metadados da instância conectada...";
    try {
      const r = await fetch(`${connectedBase}/api/extract`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url: d.url }),
      });
      const json = await r.json();
      if (!r.ok) {
        apiOut.textContent = `erro: ${(json.error && json.error.message) || r.status}`;
        return;
      }
      apiOut.innerHTML = `<strong>${json.title}</strong> — ${json.formats.length} formatos disponíveis. <a href="${connectedBase}" target="_blank" rel="noopener">Abrir interface completa ↗</a>`;
    } catch (e) {
      apiOut.textContent = "falha ao consultar /api/extract na instância.";
    }
  }
}

$("#check-btn").addEventListener("click", checkConnection);
$("#demo-btn").addEventListener("click", runDemo);
$("#demo-url").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); runDemo(); }
});

initTheme();
