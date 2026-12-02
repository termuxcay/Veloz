"use strict";

/* ================= helpers ================= */
const $ = (s) => document.querySelector(s);

const els = {
  form: $("#search-form"), input: $("#url-input"), paste: $("#paste-btn"), clear: $("#clear-btn"), go: $("#go-btn"),
  wrap: $("#input-wrap"), err: $("#input-error"),
  chip: $("#detect-chip"), chipIcon: $("#chip-icon"), chipName: $("#chip-name"),
  chipType: $("#chip-type"), chipWarn: $("#chip-warn"),
  result: $("#result"), skeleton: $("#skeleton"), media: $("#media-card"),
  progress: $("#progress-card"), resErr: $("#result-error"),
  thumbWrap: $("#m-thumb-wrap"), thumb: $("#m-thumb"), duration: $("#m-duration"),
  badge: $("#m-badge"), badgeName: $("#m-badge-name"),
  title: $("#m-title"), meta: $("#m-meta"), tabs: $("#m-tabs"), formats: $("#m-formats"),
  dlBtn: $("#download-btn"), dlHint: $("#download-hint"),
  pThumb: $("#p-thumb"), pTitle: $("#p-title"), pFormat: $("#p-format"), pStatus: $("#p-status"),
  barWrap: $("#p-bar-wrap"), bar: $("#p-bar"),
  sPercent: $("#s-percent"), sBytes: $("#s-bytes"), sSpeed: $("#s-speed"), sEta: $("#s-eta"),
  cancel: $("#cancel-btn"), save: $("#save-btn"), again: $("#again-btn"), fileList: $("#file-list"),
  histSection: $("#history-section"), histList: $("#history-list"), clearHist: $("#clear-history"),
  toast: $("#toast"), toastMsg: $("#toast-msg"), toastIc: $("#toast-ic"),
  theme: $("#theme-toggle"), engine: $("#engine-line"),
};

const TYPE_LABELS = {
  video: "vídeo", short: "shorts", reel: "reels", image: "imagem",
  album: "álbum", audio: "áudio", post: "publicação", unknown: "conteúdo",
};
const ICONS = {
  youtube: "ic-youtube", tiktok: "ic-tiktok", instagram: "ic-instagram",
  facebook: "ic-facebook", twitter: "ic-x", pinterest: "ic-pinterest", generic: "ic-generic",
};
const KIND_TABS = [
  { kind: "video", label: "vídeo", icon: "ic-download" },
  { kind: "audio", label: "áudio", icon: "ic-music" },
  { kind: "image", label: "imagem", icon: "ic-image" },
];

const state = {
  detected: null, media: null, selected: null, tab: null,
  jobId: null, poll: null, busy: false, extractCtrl: null,
};

async function api(path, opts) {
  const res = await fetch(path, opts);
  let body = null;
  try { body = await res.json(); } catch (_) { /* respondeu fora de JSON */ }
  if (!res.ok) {
    const err = body && body.error ? body.error : { code: "NETWORK", message: "falha de rede" };
    const e = new Error(err.message || "erro desconhecido");
    e.code = err.code;
    throw e;
  }
  return body;
}

function fmtBytes(n) {
  if (n === null || n === undefined) return "—";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0, v = Number(n);
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v >= 10 || i === 0 ? Math.round(v) : v.toFixed(1)} ${u[i]}`;
}
function fmtSpeed(bps) { return bps ? `${fmtBytes(bps)}/s` : "—"; }
function fmtEta(s) {
  if (s === null || s === undefined) return "—";
  s = Math.round(s);
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}min ${s % 60}s`;
  return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}min`;
}
function fmtDuration(sec) {
  if (sec === null || sec === undefined) return null;
  sec = Math.round(sec);
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  const p = (n) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${p(m)}:${p(s)}` : `${m}:${p(s)}`;
}
function fmtAgo(ts) {
  const d = Math.floor((Date.now() - ts) / 1000);
  if (d < 60) return "agora";
  if (d < 3600) return `há ${Math.floor(d / 60)}min`;
  if (d < 86400) return `há ${Math.floor(d / 3600)}h`;
  return `há ${Math.floor(d / 86400)}d`;
}
function icon(id) { return `<svg class="ic"><use href="#${id}"></use></svg>`; }

/* ================= tema ================= */
function initTheme() {
  const saved = localStorage.getItem("veloz.theme");
  const prefersLight = window.matchMedia("(prefers-color-scheme: light)").matches;
  const theme = saved || (prefersLight ? "light" : "dark");
  document.documentElement.dataset.theme = theme;
}
els.theme.addEventListener("click", () => {
  const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = next;
  localStorage.setItem("veloz.theme", next);
});

/* ================= toast ================= */
let toastTimer = null;
function toast(msg, kind) {
  els.toastMsg.textContent = msg;
  els.toastIc.querySelector("use").setAttribute("href", kind === "ok" ? "#ic-check" : "#ic-alert");
  els.toast.classList.toggle("ok", kind === "ok");
  els.toast.hidden = false;
  requestAnimationFrame(() => els.toast.classList.add("show"));
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    els.toast.classList.remove("show");
    setTimeout(() => { els.toast.hidden = true; }, 320);
  }, 3800);
}

function showInputError(msg) {
  els.err.textContent = msg;
  els.err.hidden = false;
  els.wrap.classList.remove("shake");
  void els.wrap.offsetWidth;
  els.wrap.classList.add("shake");
}
function hideInputError() { els.err.hidden = true; }

function showResultError(msg) {
  els.resErr.textContent = msg;
  els.resErr.hidden = false;
}
function hideResultError() { els.resErr.hidden = true; }

/* ================= chip de deteccao ================= */
function showChip(d) {
  const iconId = ICONS[d.platform.id] || "ic-generic";
  els.chipIcon.querySelector("use").setAttribute("href", `#${iconId}`);
  els.chipName.textContent = d.platform.name;
  els.chipType.textContent = TYPE_LABELS[d.content_type] || "conteúdo";
  els.chipWarn.hidden = d.supported;
  els.chip.hidden = false;
  els.chip.style.animation = "none";
  void els.chip.offsetWidth;
  els.chip.style.animation = "";
}
function hideChip() { els.chip.hidden = true; }

/* ================= thumb ================= */
function setThumb(wrap, img, url, fallbackIcon) {
  wrap.querySelectorAll(".no-img").forEach((n) => n.remove());
  const placeholder = () => {
    img.hidden = true;
    img.removeAttribute("src");
    const ph = document.createElement("span");
    ph.className = "no-img";
    ph.innerHTML = icon(fallbackIcon || "ic-generic");
    wrap.appendChild(ph);
  };
  if (url) {
    img.hidden = false;
    img.onerror = placeholder;
    img.src = url;
  } else {
    placeholder();
  }
}

/* ================= fluxo principal ================= */
function setLoading(on) {
  state.busy = on;
  els.go.classList.toggle("loading", on);
  els.go.disabled = on;
}

function resetAll() {
  stopPoll();
  state.detected = null; state.media = null; state.selected = null;
  state.jobId = null; state.tab = null;
  els.result.hidden = true;
  hideChip(); hideInputError(); hideResultError();
  els.input.value = "";
  els.clear.hidden = true;
  els.input.focus();
}

async function analyze(rawUrl, auto) {
  const url = (rawUrl || "").trim();
  hideInputError();
  if (!url) { hideChip(); return; }
  if (/\s/.test(url)) {
    if (!auto) showInputError("o link não pode ter espaços — cole a URL inteira.");
    return;
  }

  if (state.extractCtrl) {
    state.extractCtrl.abort();
    state.extractCtrl = null;
  }
  const ctrl = new AbortController();
  state.extractCtrl = ctrl;

  setLoading(true);
  try {
    const d = await api(`/api/detect?url=${encodeURIComponent(url)}`, { signal: ctrl.signal });
    state.detected = d;
    showChip(d);

    // em modo automatico, so extrai quando o link parece completo (path/query)
    let deep = false;
    try {
      const u = new URL(d.url);
      deep = u.pathname.replace(/\/$/, "") !== "" || u.search.length > 1;
    } catch (_) { deep = false; }
    if (auto && !deep) { setLoading(false); return; }

    await runExtract(d.url, ctrl.signal);
  } catch (e) {
    if (e.name === "AbortError") return;
    setLoading(false);
    if (auto) {
      hideChip();
    } else {
      showInputError(e.message || "não consegui ler esse link.");
    }
  }
}

async function runExtract(url, signal) {
  hideChipIfNeeded(true);
  hideResultError();
  els.result.hidden = false;
  els.skeleton.hidden = false;
  els.media.hidden = true;
  els.progress.hidden = true;

  try {
    const media = await api("/api/extract", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url }),
      signal,
    });
    state.media = media;
    renderMedia(media);
  } catch (e) {
    if (e.name === "AbortError") return;
    els.skeleton.hidden = true;
    showResultError(e.message || "falha ao processar o link.");
    if (e.code === "RATE_LIMITED") toast(e.message, "err");
  } finally {
    if (!signal || !signal.aborted) {
      setLoading(false);
    }
  }
}

function hideChipIfNeeded(keep) {
  if (!keep) hideChip();
}

/* ================= render da midia ================= */
function renderMedia(m) {
  els.skeleton.hidden = true;
  els.progress.hidden = true;
  els.media.hidden = false;

  const fallbackIcon = ICONS[m.platform.id] || "ic-generic";
  setThumb(els.thumbWrap, els.thumb, m.thumbnail, "ic-generic");
  els.badge.querySelector("use").setAttribute("href", `#${fallbackIcon}`);
  els.badgeName.textContent = m.platform.name;

  const dur = fmtDuration(m.duration);
  els.duration.hidden = !dur;
  if (dur) els.duration.textContent = dur;

  els.title.textContent = m.title;

  const meta = [];
  if (m.uploader) meta.push(`<span>${escapeHtml(m.uploader)}</span>`);
  if (dur) meta.push(`<span>${icon("ic-clock")}${dur}</span>`);
  if (m.entry_count && m.entry_count > 1) meta.push(`<span>${m.entry_count} itens</span>`);
  if (m.source) meta.push(`<span>fonte: ${escapeHtml(m.source)}</span>`);
  els.meta.innerHTML = meta.join("");

  // tabs: so as que tem formato
  const kinds = KIND_TABS.filter((t) => m.formats.some((f) => f.kind === t.kind));
  els.tabs.innerHTML = kinds.map((t, i) =>
    `<button type="button" class="tab${i === 0 ? " active" : ""}" data-kind="${t.kind}" role="tab">
       ${icon(t.icon)}<span>${t.label}</span>
     </button>`).join("");
  state.tab = kinds.length ? kinds[0].kind : null;

  els.tabs.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      els.tabs.querySelectorAll(".tab").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.tab = btn.dataset.kind;
      renderFormats();
    });
  });

  renderFormats();

  els.dlBtn.disabled = true;
  els.dlHint.textContent = "escolha uma qualidade";
  els.media.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

function renderFormats() {
  const m = state.media;
  if (!m) return;
  let list = m.formats.filter((f) => f.kind === state.tab);

  // melhor qualidade primeiro nos videos
  if (state.tab === "video") {
    list = list.slice().sort((a, b) => {
      const dh = (b.height || 0) - (a.height || 0);
      if (dh !== 0) return dh;
      return a.id === "video:best" ? -1 : b.id === "video:best" ? 1 : 0;
    });
  }

  els.formats.innerHTML = list.map((f, i) => {
    const size = f.filesize ? `<span class="fmt-size">${fmtBytes(f.filesize)}</span>` : "";
    const note = f.note ? `<span class="fmt-note">${escapeHtml(f.note)}</span>` : "";
    return `<label class="fmt${i === 0 ? " sel" : ""}" data-id="${escapeHtml(f.id)}">
      <input type="radio" name="fmt" ${i === 0 ? "checked" : ""}>
      <span class="fmt-top">
        <span class="fmt-label">${escapeHtml(f.label)}</span>
        <span class="fmt-ext">${escapeHtml(f.ext)}</span>
      </span>${note}${size}
    </label>`;
  }).join("");

  const cards = els.formats.querySelectorAll(".fmt");
  cards.forEach((card) => {
    card.addEventListener("click", () => {
      cards.forEach((c) => c.classList.remove("sel"));
      card.classList.add("sel");
      const fmt = m.formats.find((f) => f.id === card.dataset.id);
      selectFormat(fmt);
    });
  });

  selectFormat(list[0] || null);
}

function selectFormat(f) {
  state.selected = f;
  els.dlBtn.disabled = !f;
  els.dlHint.textContent = f ? `${f.label} · ${f.ext.toUpperCase()}` : "escolha uma qualidade";
}

/* ================= download + progresso ================= */
async function startDownload() {
  const m = state.media, f = state.selected;
  if (!m || !f || state.busy) return;
  setLoading(true);
  hideResultError();
  try {
    const res = await api("/api/download", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url: m.url, format_id: f.id }),
    });
    state.jobId = res.id;
    showProgress(m, f);
    startPoll();
  } catch (e) {
    toast(e.message || "não consegui iniciar o download.", "err");
  } finally {
    setLoading(false);
  }
}

function showProgress(m, f) {
  els.media.hidden = true;
  els.skeleton.hidden = true;
  els.progress.hidden = false;
  els.save.hidden = true;
  els.again.hidden = true;
  els.fileList.hidden = true;
  els.cancel.hidden = false;
  els.pTitle.textContent = m.title;
  els.pFormat.textContent = `${f.label} · ${f.ext.toUpperCase()}`;
  els.pThumb.onerror = () => { els.pThumb.removeAttribute("src"); };
  if (m.thumbnail) { els.pThumb.src = m.thumbnail; } else { els.pThumb.removeAttribute("src"); }
  setStatus("na fila", "");
  setBar(null);
  els.sPercent.textContent = "—";
  els.sBytes.textContent = "—";
  els.sSpeed.textContent = "—";
  els.sEta.textContent = "—";
  els.progress.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

function setStatus(text, cls) {
  els.pStatus.textContent = text;
  els.pStatus.className = "status-pill" + (cls ? ` ${cls}` : "");
}

function setBar(percent) {
  if (percent === null || percent === undefined) {
    els.barWrap.classList.add("indeterminate");
    els.bar.style.width = "0%";
  } else {
    els.barWrap.classList.remove("indeterminate");
    els.bar.style.width = `${percent.toFixed(1)}%`;
  }
}

function startPoll() {
  stopPoll();
  state.poll = setInterval(pollJob, 550);
  pollJob();
}

function stopPoll() {
  if (state.poll) { clearInterval(state.poll); state.poll = null; }
}

async function pollJob() {
  if (!state.jobId) return;
  let job;
  try {
    job = await api(`/api/jobs/${state.jobId}`);
  } catch (e) {
    stopPoll();
    toast(e.message || "perdi a conexão com o servidor.", "err");
    backToMedia();
    return;
  }

  switch (job.status) {
    case "queued":
      setStatus("na fila", "");
      setBar(null);
      break;

    case "running": {
      const p = job.progress || {};
      const statusText = p.stage
        ? p.stage
        : p.phase > 1
          ? `baixando · etapa ${p.phase}`
          : "baixando";
      setStatus(statusText, "");
      if (p.percent !== null && p.percent !== undefined) {
        setBar(p.percent);
        els.sPercent.textContent = `${Math.floor(p.percent)}%`;
        els.sBytes.textContent = `${fmtBytes(p.downloaded)} / ${fmtBytes(p.total)}`;
      } else {
        setBar(null);
        els.sPercent.textContent = "…";
        els.sBytes.textContent = fmtBytes(p.downloaded);
      }
      els.sSpeed.textContent = fmtSpeed(p.speed_bps);
      els.sEta.textContent = fmtEta(p.eta_s);
      break;
    }

    case "done":
      stopPoll();
      onDone(job);
      break;

    case "failed":
      stopPoll();
      toast(job.error || "o download falhou.", "err");
      backToMedia();
      break;

    case "canceled":
      stopPoll();
      toast("download cancelado.");
      backToMedia();
      break;
  }
}

function onDone(job) {
  setStatus("pronto", "ok");
  setBar(100);
  els.sPercent.textContent = "100%";
  els.sSpeed.textContent = "—";
  els.sEta.textContent = "0s";
  els.cancel.hidden = true;
  els.again.hidden = false;

  const files = job.files || [];
  if (files.length) {
    els.save.hidden = false;
    els.save.href = files[0].url;
    els.save.querySelector("span").textContent =
      files.length > 1 ? "salvar arquivo (1)" : "salvar arquivo";
    // baixa automaticamente o primeiro; o resto fica na lista
    triggerDownload(files[0].url);
    if (files.length > 1) {
      els.fileList.hidden = false;
      els.fileList.innerHTML = files.slice(1).map((f, i) =>
        `<a href="${f.url}" download>
           <span>${icon("ic-download")} ${escapeHtml(f.name)}</span>
           <span class="size">${fmtBytes(f.size)}</span>
         </a>`).join("");
    }
    pushHistory(job, files.length);
  }
  toast("download concluído — conferindo a pasta de downloads.", "ok");
}

function triggerDownload(url) {
  const a = document.createElement("a");
  a.href = url;
  a.rel = "noopener";
  document.body.appendChild(a);
  a.click();
  a.remove();
}

function backToMedia() {
  els.progress.hidden = true;
  if (state.media) {
    els.media.hidden = false;
    els.skeleton.hidden = true;
  } else {
    els.result.hidden = true;
  }
  els.dlBtn.disabled = !state.selected;
}

async function cancelJob() {
  if (!state.jobId) return;
  try { await api(`/api/jobs/${state.jobId}/cancel`, { method: "POST" }); } catch (_) { /* ja era */ }
  stopPoll();
  toast("download cancelado.");
  backToMedia();
}

/* ================= historico ================= */
const HKEY = "veloz.history";

function loadHistory() {
  try { return JSON.parse(localStorage.getItem(HKEY)) || []; } catch (_) { return []; }
}

function pushHistory(job, nfiles) {
  const list = loadHistory();
  list.unshift({
    url: job.url || (state.media && state.media.url) || "",
    title: job.title,
    platform: job.platform,
    format: job.format_label,
    thumb: job.thumbnail,
    nfiles,
    ts: Date.now(),
  });
  localStorage.setItem(HKEY, JSON.stringify(list.slice(0, 30)));
  renderHistory();
}

function renderHistory() {
  const list = loadHistory();
  els.histSection.hidden = list.length === 0;
  els.histList.innerHTML = list.map((h, i) => {
    const iconId = ICONS[(h.platform && h.platform.id) || "generic"] || "ic-generic";
    const thumb = h.thumb
      ? `<img class="h-thumb" src="${escapeHtml(h.thumb)}" alt="" referrerpolicy="no-referrer">`
      : `<span class="h-icon">${icon(iconId)}</span>`;
    const files = h.nfiles > 1 ? ` · ${h.nfiles} arquivos` : "";
    const clickable = h.url ? " h-clickable" : "";
    return `<li class="${clickable}" data-url="${escapeHtml(h.url || "")}">
      ${thumb}
      <span class="h-text">
        <span class="h-title">${escapeHtml(h.title)}</span>
        <span class="h-meta">${escapeHtml((h.platform && h.platform.name) || "")} · ${escapeHtml(h.format)}${files}</span>
      </span>
      <span class="h-when">${fmtAgo(h.ts)}</span>
      <button class="icon-btn" data-idx="${i}" aria-label="remover" style="width:32px;height:32px;border:none;background:transparent">
        ${icon("ic-x-close")}
      </button>
    </li>`;
  }).join("");

  els.histList.querySelectorAll("li.h-clickable").forEach((li) => {
    li.addEventListener("click", (e) => {
      if (e.target.closest("button[data-idx]")) return;
      const u = li.dataset.url;
      if (!u) return;
      els.input.value = u;
      els.clear.hidden = false;
      analyze(u, false);
      window.scrollTo({ top: 0, behavior: "smooth" });
    });
  });

  els.histList.querySelectorAll("button[data-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const l = loadHistory();
      l.splice(Number(btn.dataset.idx), 1);
      localStorage.setItem(HKEY, JSON.stringify(l));
      renderHistory();
    });
  });
}

/* ================= utils ================= */
function escapeHtml(s) {
  return String(s ?? "")
    .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;").replaceAll("'", "&#39;");
}

/* ================= eventos ================= */
els.form.addEventListener("submit", (e) => {
  e.preventDefault();
  analyze(els.input.value, false);
});

let debounce = null;
els.input.addEventListener("input", () => {
  els.clear.hidden = els.input.value.length === 0;
  hideInputError();
  clearTimeout(debounce);
  const v = els.input.value.trim();
  if (v.length < 8) { hideChip(); return; }
  debounce = setTimeout(() => analyze(v, true), 700);
});

els.input.addEventListener("keydown", (e) => {
  if (e.key === "Escape") resetAll();
});

els.clear.addEventListener("click", resetAll);

els.paste.addEventListener("click", async () => {
  try {
    const text = await navigator.clipboard.readText();
    if (text && text.trim()) {
      els.input.value = text.trim();
      els.clear.hidden = false;
      analyze(text.trim(), false);
    } else {
      toast("área de transferência vazia.");
    }
  } catch (_) {
    els.input.focus();
    toast("pressione Ctrl+V para colar.");
  }
});

document.querySelectorAll(".example").forEach((btn) => {
  btn.addEventListener("click", () => {
    els.input.value = btn.dataset.url;
    els.clear.hidden = false;
    analyze(btn.dataset.url, false);
  });
});

els.dlBtn.addEventListener("click", startDownload);
els.cancel.addEventListener("click", cancelJob);
els.again.addEventListener("click", backToMedia);

els.clearHist.addEventListener("click", () => {
  localStorage.removeItem(HKEY);
  renderHistory();
  toast("histórico limpo.", "ok");
});

/* ================= boot ================= */
initTheme();
renderHistory();

fetch("/api/health")
  .then((r) => r.json())
  .then((h) => {
    const yt = h.engine && h.engine.yt_dlp;
    const ff = h.engine && h.engine.ffmpeg;
    if (yt) {
      els.engine.textContent = `motor: yt-dlp ${yt} · ffmpeg ${ff ? "ok" : "AUSENTE"}`;
    } else {
      els.engine.textContent = "motor: yt-dlp AUSENTE — instale com: winget install yt-dlp";
    }
  })
  .catch(() => { /* offline: rodamos sem a linha do motor */ });
