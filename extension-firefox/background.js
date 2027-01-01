const api = typeof browser !== "undefined" ? browser : chrome;
const APP = "http://127.0.0.1:3210";
const OFFLINE = "The YouTube Downloader app is not open. Open the app, then try again.";
const MAX_ITEMS = 25;

api.runtime.onInstalled.addListener(({ reason }) => {
  if (reason === "install") {
    api.tabs.create({ url: "https://github.com/rwdop3495-blip/YouTubeDownloader/releases/latest" });
  }
});

async function appFetch(path, options) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(),
    path === "/api/info" ? 100000 : path === "/api/download" ? 180000 : 5000);
  try {
    const res = await fetch(APP + path, { ...options, signal: controller.signal });
    let data = null;
    try {
      data = await res.json();
    } catch {}
    return { ok: res.ok, status: res.status, data, error: data?.error || "" };
  } catch (error) {
    return { ok: false, offline: error?.name !== "AbortError",
      error: error?.name === "AbortError" ? "The app took too long to respond. Try again." : OFFLINE };
  } finally {
    clearTimeout(timeout);
  }
}

function postJson(path, body) {
  return appFetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}

let browserFetchPolling = false;
let lastBrowserFetchPoll = -Infinity;
async function pollBrowserFetch() {
  if (browserFetchPolling || performance.now() - lastBrowserFetchPoll < 1500) return;
  browserFetchPolling = true;
  lastBrowserFetchPoll = performance.now();
  try {
    const response = await appFetch("/api/browser-fetch");
    const request = response.data;
    if (!response.ok || !request?.pending || !request.id) return;
    let url = "";
    let error = "";
    try {
      const tabs = await api.tabs.query({ url: ["https://www.youtube.com/*"] });
      const videos = tabs.filter(tab => {
        try {
          const candidate = new URL(tab.url);
          return candidate.hostname === "www.youtube.com" &&
            ((candidate.pathname === "/watch" && candidate.searchParams.get("v")) ||
              /^\/shorts\/[^/]+/.test(candidate.pathname));
        } catch {
          return false;
        }
      });
      videos.sort((a, b) => Number(Boolean(b.active)) - Number(Boolean(a.active)) ||
        (b.lastAccessed || 0) - (a.lastAccessed || 0));
      url = videos[0]?.url || "";
    } catch {
      error = "Could not read YouTube tabs.";
    }
    await postJson("/api/browser-fetch-result", { id: request.id, url, error: error || undefined });
  } finally {
    browserFetchPolling = false;
  }
}

// Works independently of automatic watch reports from YouTube pages.
setInterval(() => { pollBrowserFetch().catch(() => {}); }, 2000);
pollBrowserFetch().catch(() => {});

async function startDownload(url, format, extensionId) {
  const info = await postJson("/api/info", { url });
  if (!info.ok || !info.data) {
    return { ok: false, error: info.error || "Could not read this video." };
  }

  const data = info.data;
  const title = data.title || "";
  let reply;
  if (format === "mp3") {
    if (!data.audio) {
      return { ok: false, error: "This video has no audio to save as MP3." };
    }
    reply = await postJson("/api/download", {
      token: data.token,
      extensionId,
      format: "mp3",
      bitrate: 320,
    });
  } else {
    const best = data.options && data.options[0];
    if (!best) {
      return { ok: false, error: "This video has no video quality to download." };
    }
    reply = await postJson("/api/download", {
      token: data.token,
      extensionId,
      optionId: best.id,
      format: "mp4",
    });
  }

  if (!reply.ok || !reply.data?.jobId) {
    return { ok: false, error: reply.error || "The download did not start." };
  }
  return { ok: true, jobId: reply.data.jobId, title };
}

// ---------- queue ----------

let queue = [];
let loaded = false;
let loading = null;
let starting = false;
let polling = false;
let lastPoll = -Infinity;

function loadQueue() {
  if (!loading) {
    loading = (async () => {
      if (loaded) return;
      try {
        const data = await api.storage.local.get("queue");
        if (Array.isArray(data?.queue)) {
          queue = data.queue.map((item) =>
            item.status === "starting" ? { ...item, status: "waiting", percent: 0, phase: "Waiting" } : item
          );
        }
      } catch {}
      loaded = true;
    })();
  }
  return loading;
}

let lastPending = "";
let lastSent = 0;
let sending = false;
async function syncPending() {
  if (sending) return;
  const items = queue.filter(item => ["waiting","starting"].includes(item.status))
    .map(({id, title, url, format, status}) => ({id, title:title || url, format, status}));
  const signature = JSON.stringify(items);
  if (signature === lastPending && (!items.length || Date.now() - lastSent < 15000)) return;
  sending = true;
  try {
    const result = await postJson("/api/extension-queue", {client:api.runtime.getURL(""), items});
    if (result.ok) {
      lastPending = signature;
      lastSent = Date.now();
    }
  } finally {
    sending = false;
  }
}

function saveQueue() {
  syncPending();
  try {
    api.storage.local.set({ queue });
  } catch {}
}

function newId() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

async function advance() {
  if (starting) return;
  if (queue.some((item) => item.status === "starting" || item.status === "running")) return;
  const item = queue.find((entry) => entry.status === "waiting");
  if (!item) return;

  starting = true;
  item.status = "starting";
  item.phase = "Starting";
  saveQueue();
  try {
    const res = await startDownload(item.url, item.format, item.id);
    if (res.ok) {
      item.jobId = res.jobId;
      item.title = item.title || res.title || "";
      item.status = "running";
      item.phase = "Starting";
      item.percent = 0;
      item.downloadedBytes = 0;
      item.totalBytes = 0;
    } else {
      item.status = "failed";
      item.error = res.error || "The download did not start.";
    }
  } catch (error) {
    item.status = "failed";
    item.error = error?.message || "Something went wrong.";
  } finally {
    starting = false;
    saveQueue();
  }
}

async function pollQueue() {
  // All open YouTube tabs ask for the same queue. Share one job poll
  // across tabs and leave extension storage alone when the queue is idle.
  if (polling || starting || performance.now() - lastPoll < 450) return;
  if (queue.length <= MAX_ITEMS && !queue.some(item =>
    item.status === "running" || item.status === "waiting"
  )) return;
  polling = true;
  lastPoll = performance.now();
  const before = JSON.stringify(queue);
  try {
    const active = queue.filter((item) => item.status === "running" && item.jobId);
    for (const item of active) {
      const res = await appFetch("/api/jobs/" + encodeURIComponent(item.jobId));
      if (!res.ok) {
        item.status = "failed";
        item.speedBps = 0;
        item.phase = "Failed";
        item.error = res.status === 404
          ? "The app restarted or this download expired. Add the video again."
          : res.error || OFFLINE;
        continue;
      }
      const job = res.data;
      if (!job) continue;
      if (job.status === "done") {
        item.status = "done";
        item.percent = 100;
        item.speedBps = 0;
        item.downloadedBytes = item.totalBytes || item.downloadedBytes || 0;
        item.phase = "Done";
        item.filename = job.filename || "";
        item.folder = job.folder || "";
      } else if (job.status === "failed") {
        item.status = "failed";
        item.speedBps = 0;
        item.downloadedBytes = 0;
        item.totalBytes = 0;
        item.error = job.error || "The download failed.";
      } else {
        item.percent = Number(job.percent) || 0;
        item.phase = job.phase || "Downloading";
        item.speedBps = Number(job.speedBps) || 0;
        item.downloadedBytes = Number(job.downloadedBytes) || 0;
        item.totalBytes = Number(job.totalBytes) || 0;
      }
    }

    if (queue.length > MAX_ITEMS) {
      const excess = queue.length - MAX_ITEMS;
      const removable = queue
        .filter((item) => item.status === "done" || item.status === "failed")
        .slice(0, excess);
      if (removable.length) {
        queue = queue.filter((item) => !removable.includes(item));
      }
    }

    const hasActive = queue.some((item) => item.status === "running" || item.status === "starting");
    if (!hasActive && queue.some((item) => item.status === "waiting")) {
      advance();
    }
  } finally {
    polling = false;
    if (JSON.stringify(queue) !== before) saveQueue();
  }
}

api.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === "openFolder") {
    postJson("/api/open-folder", {}).then(sendResponse);
    return true;
  }
  if (msg?.type === "watch") {
    const url = typeof msg.url === "string" ? msg.url.trim() : "";
    postJson("/api/watch", { url }).then(() => sendResponse({ ok: true }));
    return true;
  }
  if (msg?.type === "enqueue") {
    (async () => {
      await loadQueue();
      const item = {
        id: newId(),
        url: msg.url,
        format: msg.format === "mp3" ? "mp3" : "mp4",
        title: "",
        status: "waiting",
        percent: 0,
        speedBps: 0,
        downloadedBytes: 0,
        totalBytes: 0,
        phase: "Waiting",
        filename: "",
        folder: "",
        error: "",
        jobId: "",
        addedAt: Date.now(),
      };
      queue.push(item);
      saveQueue();
      advance();
      sendResponse({ ok: true, id: item.id });
    })();
    return true;
  }
  if (msg?.type === "queue") {
    pollBrowserFetch().catch(() => {});
    (async () => {
      await loadQueue();
      await pollQueue();
      syncPending();
      sendResponse({ ok: true, items: queue });
    })();
    return true;
  }
  if (msg?.type === "remove") {
    (async () => {
      await loadQueue();
      queue = queue.filter((item) => item.id !== msg.id);
      saveQueue();
      sendResponse({ ok: true });
    })();
    return true;
  }
  if (msg?.type === "clear") {
    (async () => {
      await loadQueue();
      queue = queue.filter(
        (item) => item.status === "waiting" || item.status === "starting" || item.status === "running"
      );
      saveQueue();
      sendResponse({ ok: true });
    })();
    return true;
  }
});
