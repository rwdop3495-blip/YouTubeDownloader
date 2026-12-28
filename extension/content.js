(() => {
  "use strict";

  function sendMessage(message) {
    const runtime = typeof browser !== "undefined" ? browser.runtime :
      typeof chrome !== "undefined" ? chrome.runtime : null;
    if (!runtime) {
      return Promise.reject(new Error("Reload this YouTube page to reconnect the extension."));
    }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        reject(new Error("The extension did not respond. Reload this YouTube page and try again."));
      }, 10000);
      const finish = (error, reply) => {
        clearTimeout(timer);
        if (error) reject(error);
        else resolve(reply);
      };
      try {
        if (typeof browser !== "undefined") {
          Promise.resolve(runtime.sendMessage(message)).then(
            reply => finish(null, reply), error => finish(error)
          );
        } else {
          runtime.sendMessage(message, reply => {
            const error = runtime.lastError;
            finish(error ? new Error(error.message) : null, reply);
          });
        }
      } catch (error) {
        finish(error);
      }
    });
  }

  const BOX_CLASS = "ytdl-ext";
  const INSTANCE_ID = Math.random().toString(36).slice(2);
  const POLL_MS = 600;
  let busy = false;
  let panelOpen = false;
  let queueEls = null;
  let lastSnapshot = "";
  const seenDone = new Set();
  let firstSnapshot = true;

  function isVideoPage() {
    if (location.pathname === "/watch" && new URLSearchParams(location.search).has("v")) return true;
    return /^\/shorts\/[A-Za-z0-9_-]{6,}/.test(location.pathname);
  }

  function findAnchor() {
    return (
      document.querySelector("ytd-masthead #start") ||
      document.querySelector("#masthead-container #start") ||
      null
    );
  }

  function removeBoxes() {
    document.querySelectorAll("." + BOX_CLASS).forEach((el) => el.remove());
    document.querySelectorAll(".ytdl-q-panel").forEach((el) => el.remove());
    queueEls = null;
  }

  function buildQueueWidget(box) {
    const root = document.createElement("div");
    root.className = "ytdl-q";

    const tab = document.createElement("button");
    tab.type = "button";
    tab.className = "ytdl-q-tab";
    tab.title = "Queue";
    tab.setAttribute("aria-label", "Queue");
    const badge = document.createElement("span");
    badge.className = "ytdl-q-count";
    const badgeNum = document.createElement("span");
    badgeNum.className = "ytdl-q-count-num";
    badgeNum.textContent = "0";
    badge.appendChild(badgeNum);
    tab.append(badge);
    tab.addEventListener("click", () => openPanel(!panelOpen));
    root.appendChild(tab);

    const panel = document.createElement("div");
    panel.className = "ytdl-q-panel";
    panel.hidden = true;

    const head = document.createElement("div");
    head.className = "ytdl-q-head";
    const title = document.createElement("span");
    title.className = "ytdl-q-title";
    title.textContent = "Queue";
    const clear = document.createElement("button");
    clear.type = "button";
    clear.className = "ytdl-q-clear";
    clear.setAttribute("aria-label", "Clear finished downloads");
    clear.title = "Remove finished downloads from the list";
    clear.addEventListener("click", async () => {
      try {
        await sendMessage({ type: "clear" });
      } catch {}
      refreshQueue();
    });
    head.append(title, clear);

    const list = document.createElement("div");
    list.className = "ytdl-q-list";
    panel.append(head, list);
    document.body.appendChild(panel);

    box.appendChild(root);
    queueEls = { root, panel, list, badge, badgeNum, tab };
    lastSnapshot = "";
    panel.hidden = !panelOpen;
    tab.classList.toggle("is-active", panelOpen);
    return queueEls;
  }

  function pulseQueueTab() {
    if (!queueEls) return;
    const tab = queueEls.tab;
    tab.classList.remove("is-pulse");
    void tab.offsetWidth;
    tab.classList.add("is-pulse");
    clearTimeout(pulseQueueTab.timer);
    pulseQueueTab.timer = setTimeout(() => tab.classList.remove("is-pulse"), 1400);
  }

  function positionPanel() {
    if (!queueEls) return;
    const rect = queueEls.tab.getBoundingClientRect();
    const width = queueEls.panel.offsetWidth || 300;
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8));
    queueEls.panel.style.top = `${Math.round(rect.bottom + 10)}px`;
    queueEls.panel.style.left = `${Math.round(left)}px`;
  }

  function ensureButtons() {
    if (!isVideoPage()) {
      removeBoxes();
      return;
    }
    const anchor = findAnchor();
    if (!anchor) return;
    const existing = anchor.querySelector("." + BOX_CLASS);
    if (existing?.dataset.ytdlInstance === INSTANCE_ID) return;

    // The header re-rendered and removed our box: build it again.
    removeBoxes();

    const box = document.createElement("div");
    box.className = BOX_CLASS;
    box.dataset.ytdlInstance = INSTANCE_ID;

    const makeBtn = (format, text, tip) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "ytdl-btn";
      btn.dataset.format = format;
      btn.textContent = text;
      btn.title = tip;
      btn.addEventListener("click", () => enqueue(btn, format, text, tip));
      return btn;
    };

    box.appendChild(makeBtn("mp4", "MP4", "Add the video to the queue as MP4 (best quality)"));
    box.appendChild(makeBtn("mp3", "MP3", "Add the sound to the queue as MP3 (320 kbps)"));
    buildQueueWidget(box);
    anchor.appendChild(box);
    if (panelOpen) positionPanel();
  }

  function setBusy(value) {
    busy = value;
    document.querySelectorAll(".ytdl-btn").forEach((btn) => {
      btn.disabled = value;
    });
  }

  // ---------- floating message bubble ----------

  function showNote(text) {
    let note = document.getElementById("ytdl-note");
    if (!note) {
      note = document.createElement("span");
      note.id = "ytdl-note";
      note.className = "ytdl-note";
      document.body.appendChild(note);
    }
    note.textContent = text;
    note.hidden = false;
    clearTimeout(showNote.timer);
    showNote.timer = setTimeout(() => {
      note.hidden = true;
    }, 6000);
  }

  async function enqueue(btn, format, text, tip) {
    if (busy) return;
    setBusy(true);
    btn.classList.add("ytdl-active");
    btn.textContent = "Queuing...";
    try {
      const res = await sendMessage({ type: "enqueue", url: location.href, format });
      if (!res?.ok) throw new Error(res?.error || "Could not add this video to the queue.");
      btn.textContent = "Queued \u2713";
      pulseQueueTab();
      refreshQueue();
    } catch (error) {
      btn.textContent = text;
      btn.title = error?.message || tip;
      showNote(error?.message || "Something went wrong.");
    }
    setTimeout(() => {
      btn.textContent = text;
      btn.title = tip;
      btn.classList.remove("ytdl-active");
    }, 2000);
    setBusy(false);
  }

  // ---------- small "Saved" popup ----------

  function showToast(filename) {
    document.querySelectorAll(".ytdl-toast").forEach((el) => el.remove());
    const toast = document.createElement("div");
    toast.className = "ytdl-toast";

    const check = document.createElement("span");
    check.className = "ytdl-toast-check";
    check.textContent = "\u2713";

    const text = document.createElement("span");
    text.className = "ytdl-toast-text";
    text.textContent = filename ? `Saved: ${filename}` : "Saved";
    text.title = text.textContent;

    const open = document.createElement("button");
    open.type = "button";
    open.className = "ytdl-toast-btn";
    open.title = "Open folder";
    open.setAttribute("aria-label", open.title);
    open.addEventListener("click", () => {
      sendMessage({ type: "openFolder" }).catch(() => {});
      toast.remove();
    });

    toast.append(check, text, open);
    document.body.appendChild(toast);
    setTimeout(() => toast.remove(), 10000);
  }

  // ---------- queue panel ----------

  function openPanel(open) {
    panelOpen = open;
    if (!queueEls) return;
    queueEls.panel.hidden = !open;
    queueEls.tab.classList.toggle("is-active", open);
    if (open) {
      positionPanel();
      refreshQueue();
    }
  }

  function percentText(value) {
    const n = Math.max(0, Math.min(100, Math.round(Number(value) || 0)));
    return `${n}%`;
  }

  function formatBytes(value) {
    const bytes = Number(value) || 0;
    if (bytes <= 0) return "";
    const mb = bytes / (1024 * 1024);
    if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
    if (mb >= 100) return `${Math.round(mb)} MB`;
    if (mb >= 10) return `${mb.toFixed(1)} MB`;
    return `${mb.toFixed(2)} MB`;
  }

  function formatProgressSize(downloaded, total) {
    const dl = Math.max(0, Number(downloaded) || 0);
    const tot = Math.max(0, Number(total) || 0);
    if (tot > 0) {
      const dlText = dl > 0 ? formatBytes(Math.min(dl, tot)) : "0 MB";
      return `${dlText} / ${formatBytes(tot)}`;
    }
    return dl > 0 ? formatBytes(dl) : "";
  }

  function formatSpeed(bps) {
    const v = Number(bps) || 0;
    if (v <= 0) return "";
    if (v >= 1024 * 1024 * 1024) return `${(v / (1024 * 1024 * 1024)).toFixed(2)} GB/s`;
    if (v >= 1024 * 1024) return `${(v / (1024 * 1024)).toFixed(2)} MB/s`;
    if (v >= 1024) return `${Math.round(v / 1024)} KB/s`;
    return `${Math.round(v)} B/s`;
  }

  function renderQueue(items) {
    if (!queueEls) return;
    const els = queueEls;
    const active = items.find((i) => i.status === "running" || i.status === "starting");
    els.badgeNum.textContent = String(items.length);
    if (active) {
      const pct = Math.max(0, Math.min(100, Number(active.percent) || 0));
      els.badge.style.setProperty("--p", String(pct));
      els.tab.classList.add("is-progress");
      els.tab.title = `Downloading \u00b7 ${Math.round(pct)}%`;
    } else {
      els.badge.style.setProperty("--p", "0");
      els.tab.classList.remove("is-progress");
      els.tab.title = "Open the download queue";
    }
    els.list.replaceChildren();

    if (!items.length) {
      const empty = document.createElement("div");
      empty.className = "ytdl-q-empty";
      empty.textContent = "No downloads yet.";
      els.list.appendChild(empty);
      return;
    }

    for (const item of items) {
      const row = document.createElement("div");
      row.className = "ytdl-q-item";
      row.dataset.status = item.status;

      const main = document.createElement("div");
      main.className = "ytdl-q-main";

      const top = document.createElement("div");
      top.className = "ytdl-q-row";
      const name = document.createElement("span");
      name.className = "ytdl-q-name";
      const tagText = item.format === "mp3" ? "MP3" : "MP4";
      name.textContent = item.title || (item.format === "mp3" ? "MP3 download" : "Video download");
      name.title = item.filename || item.title || "";
      const tag = document.createElement("span");
      tag.className = "ytdl-q-tag";
      tag.textContent = tagText;
      top.append(name, tag);

      const sub = document.createElement("div");
      sub.className = "ytdl-q-sub";
      if (item.status === "failed") {
        sub.textContent = item.error || "Failed";
      } else if (item.status === "done") {
        sub.textContent = "Saved";
      } else if (item.status === "waiting") {
        sub.textContent = "Waiting";
      } else {
        const parts = [item.phase || "Downloading", percentText(item.percent)];
        const size = formatProgressSize(item.downloadedBytes, item.totalBytes);
        if (size) parts.push(size);
        const speed = formatSpeed(item.speedBps);
        if (speed) parts.push(speed);
        sub.textContent = parts.join(" \u00b7 ");
      }

      const bar = document.createElement("div");
      bar.className = "ytdl-q-bar";
      const fill = document.createElement("div");
      fill.className = "ytdl-q-fill";
      fill.style.width = item.status === "done" ? "100%" : `${Math.max(0, Math.min(100, Number(item.percent) || 0))}%`;
      bar.appendChild(fill);

      main.append(top, sub, bar);

      const side = document.createElement("div");
      side.className = "ytdl-q-side";
      if (item.status === "done") {
        const open = document.createElement("button");
        open.type = "button";
        open.className = "ytdl-q-btn";
        open.title = "Open folder";
        open.setAttribute("aria-label", open.title);
        open.addEventListener("click", () => {
          sendMessage({ type: "openFolder" }).catch(() => {});
        });
        side.appendChild(open);
      }
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "ytdl-q-x";
      remove.textContent = "\u00d7";
      remove.title = "Remove from list";
      remove.setAttribute("aria-label", remove.title);
      remove.addEventListener("click", async () => {
        try {
          await sendMessage({ type: "remove", id: item.id });
        } catch {}
        refreshQueue();
      });
      side.appendChild(remove);

      row.append(main, side);
      els.list.appendChild(row);
    }
  }

  async function refreshQueue() {
    if (refreshQueue.pending) return;
    refreshQueue.pending = true;
    let res;
    try {
      res = await sendMessage({ type: "queue" });
    } catch {
      return;
    } finally {
      refreshQueue.pending = false;
    }
    if (!res?.ok || !Array.isArray(res.items)) return;
    const items = res.items;

    if (firstSnapshot) {
      firstSnapshot = false;
      for (const item of items) {
        if (item.status === "done") seenDone.add(item.id);
      }
    } else {
      for (const item of items) {
        if (item.status === "done" && !seenDone.has(item.id)) {
          seenDone.add(item.id);
          showToast(item.filename);
        }
      }
    }

    const snapshot = JSON.stringify(items);
    if (snapshot === lastSnapshot) return;
    lastSnapshot = snapshot;
    renderQueue(items);
  }

  document.addEventListener(
    "mousedown",
    (event) => {
      if (!panelOpen || !queueEls) return;
      const target = event.target;
      if (queueEls.panel.contains(target) || queueEls.root.contains(target)) return;
      openPanel(false);
    },
    true
  );
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && panelOpen) openPanel(false);
  });

  // ---------- tell the app which YouTube video is open ----------

  let sentWatch = null;
  function reportWatch(force) {
    const url = isVideoPage() ? location.href : "";
    if (!force && url === sentWatch) return;
    sentWatch = url;
    sendMessage({ type: "watch", url }).catch(() => {});
  }
  setInterval(() => reportWatch(true), 10000);
  window.addEventListener("yt-navigate-finish", () => reportWatch(false));
  document.addEventListener("yt-page-data-updated", () => reportWatch(false));
  window.addEventListener("pagehide", () => {
    sentWatch = "";
    sendMessage({ type: "watch", url: "" }).catch(() => {});
  });
  reportWatch(true);

  setInterval(ensureButtons, 700);
  setInterval(refreshQueue, POLL_MS);
  window.addEventListener("yt-navigate-finish", ensureButtons);
  document.addEventListener("yt-page-data-updated", ensureButtons);
  window.addEventListener("resize", () => {
    if (panelOpen) positionPanel();
  });
  ensureButtons();
  refreshQueue();
})();
