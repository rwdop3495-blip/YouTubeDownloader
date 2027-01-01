(() => {
  "use strict";

  const elements = {
    form: document.getElementById("link-form"),
    urlInput: document.getElementById("url-input"),
    checkBtn: document.getElementById("check-btn"),
    pasteBtn: document.getElementById("paste-btn"),
    browserFetchBtn: document.getElementById("browser-fetch-btn"),
    errorBox: document.getElementById("error-box"),
    queuedToast: document.getElementById("queued-toast"),
    videoCard: document.getElementById("video-card"),
    clearVideoBtn: document.getElementById("clear-video-btn"),
    thumbnail: document.getElementById("thumbnail"),
    videoTitle: document.getElementById("video-title"),
    videoSub: document.getElementById("video-sub"),
    qualitySelect: document.getElementById("quality-select"),
    qualityInfo: document.getElementById("quality-info"),
    qualityLabel: document.getElementById("quality-label"),
    formatSwitch: document.getElementById("format-switch"),
    formatMp4: document.getElementById("format-mp4"),
    formatMp3: document.getElementById("format-mp3"),
    formatBadge: document.getElementById("format-badge"),
    downloadBtn: document.getElementById("download-btn"),
    progressPanel: document.getElementById("progress-panel"),
    dismissCanceledBtn: document.getElementById("dismiss-canceled-btn"),
    progressThumbnail: document.getElementById("progress-thumbnail"),
    progressTitle: document.getElementById("progress-title"),
    progressQuality: document.getElementById("progress-quality"),
    progressPhase: document.getElementById("progress-phase"),
    progressSpeed: document.getElementById("progress-speed"),
    progressSize: document.getElementById("progress-size"),
    progressPercent: document.getElementById("progress-percent"),
    progressBar: document.getElementById("progress-bar"),
    progressFill: document.getElementById("progress-fill"),
    progressActions: document.getElementById("progress-actions"),
    cancelDownloadBtn: document.getElementById("cancel-download-btn"),
    pauseDownloadBtn: document.getElementById("pause-download-btn"),
    successPanel: document.getElementById("success-panel"),
    successCloseBtn: document.getElementById("success-close-btn"),
    successFile: document.getElementById("success-file"),
    successFolder: document.getElementById("success-folder"),
    openFolderBtn: document.getElementById("open-folder-btn"),
    menuBtn: document.getElementById("menu-btn"),
    main: document.querySelector("main"),
    themeBtn: document.getElementById("theme-btn"),
    pinBtn: document.getElementById("pin-btn"),
    watchBanner: document.getElementById("watch-banner"),
    watchThumb: document.getElementById("watch-thumb"),
    watchText: document.getElementById("watch-text"),
    watchFetchBtn: document.getElementById("watch-fetch-btn"),
    downloadCard: document.getElementById("download-card"),
    tabDownload: document.getElementById("tab-download"),
    tabQueue: document.getElementById("tab-queue"),
    tabQueueCount: document.getElementById("tab-queue-count"),
    tabFiles: document.getElementById("tab-files"),
    tabLog: document.getElementById("tab-log"),
    queueCard: document.getElementById("queue-card"),
    queueList: document.getElementById("queue-list"),
    queueEmpty: document.getElementById("queue-empty"),
    queueClearBtn: document.getElementById("queue-clear-btn"),
    queueMsg: document.getElementById("queue-msg"),
    filesCard: document.getElementById("files-card"),
    filesList: document.getElementById("files-list"),
    filesEmpty: document.getElementById("files-empty"),
    filesFolder: document.getElementById("files-folder"),
    filesRefreshBtn: document.getElementById("files-refresh-btn"),
    filesMsg: document.getElementById("files-msg"),
    logCard: document.getElementById("log-card"),
    logList: document.getElementById("log-list"),
    logEmpty: document.getElementById("log-empty"),
    logMsg: document.getElementById("log-msg"),
    logRefreshBtn: document.getElementById("log-refresh-btn"),
    settingsModal: document.getElementById("settings-modal"),
    folderInput: document.getElementById("folder-input"),
    browseBtn: document.getElementById("browse-btn"),
    saveFolderBtn: document.getElementById("save-folder-btn"),
    closeSettingsBtn: document.getElementById("close-settings-btn"),
    settingsMsg: document.getElementById("settings-msg"),
    openFolderSettingsBtn: document.getElementById("open-folder-settings-btn"),
    startupOptions: document.getElementById("startup-options"),
    traySwitch: document.getElementById("tray-switch"),
    askFolderSwitch: document.getElementById("ask-folder-switch"),
  };

  const state = {
    info: null,
    format: "mp4",
    checking: false,
    browserFetching: false,
    queue: [],
    activeId: null,
    pollId: 0,
    pollTimer: null,
    view: "download",
    watchUrl: "",
    dismissedWatchUrl: "",
    watchPolling: false,
  };

  const MP3_BITRATES = [
    { kbps: 320, label: "320 kbps \u00b7 best quality" },
    { kbps: 256, label: "256 kbps" },
    { kbps: 192, label: "192 kbps" },
    { kbps: 128, label: "128 kbps \u00b7 smallest file" },
  ];

  // --- Sound effects (Web Audio, no audio files needed) ---
  let audioCtx = null;
  function getAudio() {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      try {
        audioCtx = new Ctx();
      } catch {
        return null;
      }
    }
    if (audioCtx && audioCtx.state === "suspended") {
      try { audioCtx.resume(); } catch {}
    }
    return audioCtx;
  }

  function tone(ctx, { freq, start, duration, type = "sine", gain = 0.12, slideTo = 0 }) {
    const osc = ctx.createOscillator();
    const amp = ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, start);
    if (slideTo) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(1, slideTo), start + duration);
    }
    amp.gain.setValueAtTime(0.0001, start);
    amp.gain.exponentialRampToValueAtTime(gain, start + 0.01);
    amp.gain.exponentialRampToValueAtTime(0.0001, start + duration);
    osc.connect(amp).connect(ctx.destination);
    osc.start(start);
    osc.stop(start + duration + 0.05);
  }

  function playClick() {
    const ctx = getAudio();
    if (!ctx) return;
    const t = ctx.currentTime;
    tone(ctx, { freq: 520, start: t, duration: 0.07, type: "triangle", gain: 0.10, slideTo: 720 });
    tone(ctx, { freq: 880, start: t + 0.04, duration: 0.09, type: "sine", gain: 0.08, slideTo: 1100 });
  }

  function playDone() {
    const ctx = getAudio();
    if (!ctx) return;
    const t = ctx.currentTime;
    tone(ctx, { freq: 659.25, start: t, duration: 0.16, type: "sine", gain: 0.12 });
    tone(ctx, { freq: 783.99, start: t + 0.16, duration: 0.18, type: "sine", gain: 0.12 });
    tone(ctx, { freq: 987.77, start: t + 0.34, duration: 0.28, type: "sine", gain: 0.11 });
  }

  function formatKbps(value) {
    const n = Number(value) || 0;
    if (n <= 0) return "not reported";
    return `${Math.round(n).toLocaleString("en-US")} kbps`;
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

  function formatDuration(value) {
    const total = Math.round(Number(value) || 0);
    if (total <= 0) return "";
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const pad = (n) => String(n).padStart(2, "0");
    return hours > 0 ? `${hours}:${pad(minutes)}:${pad(seconds)}` : `${minutes}:${pad(seconds)}`;
  }

  function showError(message) {
    elements.errorBox.textContent = message || "";
    elements.errorBox.hidden = !message;
  }

  function friendlyError(error) {
    if (error instanceof TypeError) {
      return "Cannot reach the app. Make sure the app window is still open, then try again.";
    }
    return error?.message || "Something went wrong. Try again.";
  }

  async function postJson(url, data) {
    const response = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(data),
    });
    let payload = null;
    try {
      payload = await response.json();
    } catch {}
    if (!response.ok) {
      throw new Error(payload?.error || "Something went wrong. Try again.");
    }
    return payload;
  }

  const icons = {
    "download": "M12 3v12m-5-5 5 5 5-5M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3",
    "folder": "M3 18V6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v2M3 18l3-7h16l-3 8a1.5 1.5 0 0 1-1.5 1H5a2 2 0 0 1-2-2Z",
    "refresh": "M20 5v6h-6M20 11a8 8 0 1 0-1.3 5.5",
    "pause": "M6 5h4v14H6Zm8 0h4v14h-4Z",
    "play": "M7 4v16l13-8Z",
    "cancel": "M5 5h14v14H5Z",
    "remove": "M6 6l12 12M18 6 6 18",
    "cc": "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Zm6 5H8a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h2m8-6h-2a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h2",
    "clear": "M3 5h17M3 11h10M3 17h6m4 0 3 3 6-7",
    "trim": "M9 6a3 3 0 1 1-6 0 3 3 0 1 1 6 0Zm0 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0ZM8 8l13 12M8 16 21 4",
    "add": "M4 5h16M4 11h10M4 17h6m7-4v8m-4-4h8",
    "busy": "M21 12a9 9 0 1 1-9-9"
  };

  function iconButton(button, icon, label, caption = "") {
    if (button.dataset.icon === icon && button.title === label) return;
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS(ns, "path");
    path.setAttribute("d", icons[icon]);
    svg.append(path);
    button.dataset.icon = icon;
    button.title = label;
    button.setAttribute("aria-label", label);
    button.replaceChildren(svg);
    if (caption) button.append(caption);
  }

  function updateControls() {
    const busy = state.checking || state.browserFetching;
    elements.browserFetchBtn.disabled = busy;
    elements.watchFetchBtn.disabled = busy;
    elements.browserFetchBtn.textContent = state.browserFetching ? "Finding video..." : "Fetch from YouTube";
    elements.checkBtn.disabled = busy;
    elements.checkBtn.textContent = state.checking ? "Checking..." : "Check video";
    elements.pasteBtn.disabled = busy;
    elements.urlInput.disabled = state.browserFetching;
    const useMp3 = state.format === "mp3";
    elements.downloadBtn.disabled = busy || !state.info;
    const format = useMp3 ? "MP3" : "MP4";
    iconButton(elements.downloadBtn, state.activeId ? "add" : "download",
      state.activeId ? "Add " + format + " to queue" : "Download " + format, format);
    elements.formatSwitch.classList.toggle("is-disabled", busy);
    elements.formatMp4.disabled = busy;
    elements.formatMp3.disabled = busy || Boolean(state.info && !state.info.audio);
    elements.clearVideoBtn.hidden = busy;
    byId("edit-clips").hidden = useMp3 || !state.info?.duration || state.info.pending;
    const clipsBtn = byId("edit-clips");
    const clipsLabel = state.info?.clips ? "Edit clips (" + state.info.clips.length + ")" : "Trim & join";
    if (clipsBtn.dataset.label !== clipsLabel) {
      clipsBtn.dataset.label = clipsLabel;
      const badge = document.createElement("span");
      badge.className = "beta-tag";
      badge.textContent = "Beta";
      iconButton(clipsBtn, "trim", clipsLabel, state.info?.clips ? String(state.info.clips.length) : "");
      clipsBtn.append(badge);
    }
  }

  function clearVideo() {
    if (state.checking) return;
    state.info = null;
    resetOutput();
    elements.videoCard.hidden = true;
    elements.urlInput.value = "";
    updateControls();
    elements.urlInput.focus();
  }

  function resetOutput() {
    showError("");
    elements.queuedToast.hidden = true;
    elements.successPanel.hidden = true;
    // Keep the progress panel while a queued download is active.
    if (!state.activeId) {
      elements.progressPanel.hidden = true;
      setProgress(0, "Starting");
    }
  }

  function updateQualityInfo() {
    if (!state.info) return;
    if (state.info.pending) {
      elements.qualityInfo.textContent = "Loading available qualities…";
      return;
    }
    if (state.format === "mp3") {
      const kbps = Number(elements.qualitySelect.value) || 320;
      const parts = [`MP3 at ${kbps} kbps`];
      const source = formatKbps(state.info.audio?.bitrateKbps);
      if (source !== "not reported") parts.push(`source audio ${source}`);
      elements.qualityInfo.textContent = parts.join(" \u00b7 ");
      return;
    }
    const option = state.info.options.find((item) => item.id === elements.qualitySelect.value);
    if (!option) return;
    const parts = [`Max video bitrate: ${formatKbps(option.bitrateKbps)}`];
    const size = formatBytes(option.sizeBytes);
    if (size) parts.push(`Estimated file size: ${size}`);
    elements.qualityInfo.textContent = parts.join(" \u00b7 ");
  }

  function renderQualitySelect() {
    elements.qualitySelect.replaceChildren();
    if (!state.info) return;
    if (state.format === "mp3") {
      for (const item of MP3_BITRATES) {
        const node = document.createElement("option");
        node.value = String(item.kbps);
        node.textContent = item.label;
        elements.qualitySelect.appendChild(node);
      }
      elements.qualitySelect.value = "320";
    } else {
      for (const option of state.info.options) {
        const node = document.createElement("option");
        node.value = option.id;
        node.textContent = state.info.pending ? option.label : `${option.label} \u2014 max bitrate ${formatKbps(option.bitrateKbps)}`;
        elements.qualitySelect.appendChild(node);
      }
      if (state.info.options[0]) elements.qualitySelect.value = state.info.options[0].id;
    }
    updateQualityInfo();
  }

  function applyFormatUi() {
    const useMp3 = state.format === "mp3";
    elements.formatSwitch.setAttribute("data-format", useMp3 ? "mp3" : "mp4");
    elements.formatMp4.classList.toggle("is-active", !useMp3);
    elements.formatMp3.classList.toggle("is-active", useMp3);
    elements.formatMp4.setAttribute("aria-selected", String(!useMp3));
    elements.formatMp3.setAttribute("aria-selected", String(useMp3));
    elements.qualityLabel.textContent = useMp3 ? "Choose MP3 bitrate" : "Choose quality and frame rate";
    elements.formatBadge.textContent = useMp3 ? "MP3 \u00b7 Audio" : "MP4 \u00b7 Max bitrate";
  }

  function setFormat(format) {
    const next = format === "mp3" ? "mp3" : "mp4";
    if (next === state.format) return;
    state.format = next;
    applyFormatUi();
    if (state.info) renderQualitySelect();
    updateControls();
    playClick();
  }

  const byId = id => document.getElementById(id);
  for (const [id, icon, label] of [
    ["queue-clear-btn", "clear", "Clear finished"], ["log-refresh-btn", "refresh", "Refresh log"],
    ["open-folder-btn", "folder", "Open folder"], ["open-folder-settings-btn", "folder", "Open folder"],
    ["subtitle-btn", "cc", "Subtitles"], ["saved-subtitles", "cc", "Subtitles"],
    ["pause-download-btn", "pause", "Pause"], ["cancel-download-btn", "cancel", "Cancel download"]
  ]) iconButton(byId(id), icon, label);
  byId("menu-btn").title = "Settings";
  const clipDialog = byId("clip-dialog");
  const rows = byId("clip-rows");

  function parseTime(input) {
    const text = input.trim();
    if (!/^\d+(?::\d{1,2}){0,2}(?:\.\d{1,3})?$/.test(text)) return NaN;
    const parts = text.split(":").map(Number);
    if (parts.slice(1).some(n => n >= 60)) return NaN;
    return parts.reduce((seconds, n) => seconds * 60 + n, 0);
  }

  function readClips() {
    const clips = Array.from(rows.children, row =>
      Array.from(row.querySelectorAll("input"), input => parseTime(input.value)));
    const valid = clips.length && clips.every(([a, b]) => b - a >= 0.1 && b <= state.info.duration);
    byId("clip-summary").textContent = valid
      ? "Combined length · " + clips.reduce((n, [a,b]) => n + b - a, 0).toFixed(2) + " seconds"
      : "Choose a start and end within the video, at least 0.1 seconds apart.";
    byId("clip-save").disabled = !valid;
    byId("clip-add").disabled = clips.length >= 12;
    return valid ? clips : null;
  }

  function addClip(start = "", end = "") {
    const row = document.createElement("div");
    row.className = "clip-row";
    row.innerHTML = '<input aria-label="Clip start" placeholder="0:00"><input aria-label="Clip end" placeholder="0:30"><button class="btn btn-mini btn-secondary" aria-label="Move clip up">↑</button><button class="btn btn-mini btn-secondary" aria-label="Remove clip">×</button>';
    const [a,b,up,remove] = row.children;
    a.value = start;
    b.value = end;
    up.onclick = () => {
      if (row.previousElementSibling) rows.insertBefore(row,row.previousElementSibling);
    };
    remove.onclick = () => { row.remove(); readClips(); };
    rows.append(row);
    readClips();
  }

  rows.oninput = readClips;
  byId("clip-help-btn").onclick = () => {
    const box = byId("clip-help-box");
    box.hidden = !box.hidden;
    byId("clip-help-btn").setAttribute("aria-expanded", String(!box.hidden));
  };
  byId("edit-clips").onclick = () => {
    byId("clip-help-box").hidden = true;
    byId("clip-help-btn").setAttribute("aria-expanded", "false");
    rows.replaceChildren();
    byId("clip-help").textContent = "Video length: " + formatDuration(state.info.duration) +
      ". Enter seconds or h:mm:ss. Only the selected clips download, in order, as one MP4.";
    for (const [a,b] of state.info.clips || [[0, state.info.duration]]) addClip(a,b);
    clipDialog.showModal();
  };
  byId("clip-add").onclick = () => { addClip(); rows.lastChild.firstChild.focus(); };
  byId("clip-close").onclick = () => clipDialog.close();
  byId("clip-save").onclick = () => {
    const clips = readClips();
    if (!clips) return;
    state.info.clips = clips;
    clipDialog.close();
    updateControls();
  };
  byId("clip-clear").onclick = () => {
    delete state.info.clips;
    clipDialog.close();
    updateControls();
  };

  let playlistId = "";
  const playlistItems = new Map();
  const listBox = byId("playlist-list");
  function selectionChanged() {
    const count = [...playlistItems.values()].filter(v => v.box.checked).length;
    byId("playlist-add").textContent = "Add " + count + " to queue";
    byId("playlist-add").disabled = !count;
    byId("playlist-all").checked = count > 0 && count === playlistItems.size;
    byId("playlist-all").indeterminate = count > 0 && count < playlistItems.size;
  }
  async function loadPlaylist(id, start = 1) {
    const panel = byId("playlist");
    const more = byId("playlist-more");
    if (start === 1) {
      playlistId = id;
      listBox.replaceChildren();
      playlistItems.clear();
      more.hidden = true;
    }
    more.disabled = true;
    try {
      const data = await postJson("/api/playlist", {list:id, start});
      if (playlistId !== id) return;
      byId("playlist-title").textContent = data.title || "Playlist";
      for (const video of data.videos) {
        if (playlistItems.has(video.url)) continue;
        const label = document.createElement("label");
        const box = document.createElement("input");
        box.type = "checkbox";
        box.checked = true;
        box.onchange = selectionChanged;
        label.append(box, document.createTextNode(video.title));
        listBox.append(label);
        playlistItems.set(video.url, {box,video});
      }
      if (!playlistItems.size && !data.more) throw new Error("No accessible videos in this playlist.");
      more.hidden = !data.more;
      more.onclick = () => loadPlaylist(id, start + 100).catch(e => showError(friendlyError(e)));
      panel.hidden = false;
      selectionChanged();
    } finally { more.disabled = false; }
  }
  byId("playlist-all").onchange = e => {
    for (const {box} of playlistItems.values()) box.checked = e.target.checked;
    selectionChanged();
  };
  byId("playlist-close").onclick = () => {
    byId("playlist").hidden = true;
    playlistId = "";
    elements.urlInput.focus();
  };
  byId("playlist-add").onclick = () => {
    const format = byId("playlist-format").value;
    let added = 0;
    for (const {box,video} of playlistItems.values()) {
      if (!box.checked) continue;
      const item = {...video, id:newQueueId(), format, status:"waiting", clips:[],
        label:format === "mp3" ? "MP3 · 320 kbps" : "Best available",
        optionId:format === "mp3" ? "" : "best", bitrate:format === "mp3" ? 320 : 0};
      if (!alreadyQueued(item)) { state.queue.push(item); added++; }
    }
    byId("playlist-close").click();
    elements.urlInput.value = "";
    if (!added) return showError("Those videos are already queued.");
    renderQueue();
    drainQueue();
    setView("queue");
  };

  let captionItem;
  function chooseCaptions(item) {
    if (!item?.captions?.length) return;
    captionItem = item;
    const select = byId("caption-language");
    select.replaceChildren();
    const names = new Intl.DisplayNames(["en"], {type:"language"});
    for (const code of item.captions) {
      let name = code;
      try { name = names.of(code.replace(/-orig$/, "")) || code; } catch {}
      select.add(new Option(name + " (" + code + ")",code));
    }
    byId("caption-description").textContent = item.title + " · Full video timing, saved beside the download.";
    byId("caption-dialog").showModal();
  }
  byId("subtitle-btn").onclick = () => chooseCaptions(activeQueueItem());
  byId("caption-close").onclick = () => byId("caption-dialog").close();
  byId("caption-save").onclick = async () => {
    const jobId = captionItem.jobId;
    const lang = byId("caption-language").value;
    byId("caption-dialog").close();
    const msg = byId("subtitle-msg");
    msg.hidden = false;
    msg.textContent = "Saving subtitles…";
    try {
      const result = await postJson("/api/subtitles", {jobId,lang});
      msg.textContent = "Saved " + result.name;
    } catch (e) { msg.textContent = friendlyError(e); }
  };

  function renderInfo(info) {
    elements.videoTitle.textContent = info.title || "Untitled video";
    const subParts = [];
    if (info.uploader) subParts.push(info.uploader);
    const duration = formatDuration(info.duration);
    if (duration) subParts.push(duration);
    elements.videoSub.textContent = subParts.join(" \u00b7 ");

    if (info.thumbnail) {
      elements.thumbnail.src = info.thumbnail;
      elements.thumbnail.hidden = false;
    } else {
      elements.thumbnail.removeAttribute("src");
      elements.thumbnail.hidden = true;
    }

    if (!info.audio && state.format === "mp3") {
      state.format = "mp4";
      applyFormatUi();
    }
    renderQualitySelect();
    elements.videoCard.hidden = false;
  }

  async function pasteFromClipboard() {
    if (state.checking || state.browserFetching) return;
    try {
      const data = await postJson("/api/clipboard", {});
      const text = String(data?.text || "").trim();
      if (!text) {
        showError("The clipboard is empty.");
        return;
      }
      elements.urlInput.value = text.split(/\r?\n/)[0].trim();
      showError("");
      elements.urlInput.focus();
      playClick();
      if (!state.checking) elements.form.requestSubmit();
    } catch (error) {
      showError(friendlyError(error));
    }
  }

  async function checkVideo(event) {
    event.preventDefault();
    if (state.checking) return;

    const url = elements.urlInput.value.trim();
    if (!url) {
      showError("Paste a YouTube link first.");
      elements.urlInput.focus();
      return;
    }

    resetOutput();
    state.info = null;
    elements.videoCard.hidden = true;
    state.checking = true;
    updateControls();

    try {
      playlistId = "";
      byId("playlist").hidden = true;
      let parsed;
      try { parsed = new URL(/^https?:/i.test(url) ? url : "https://" + url); } catch {}
      if (parsed && /(^|\.)youtube\.com$/i.test(parsed.hostname) && parsed.searchParams.has("list") &&
          (parsed.pathname === "/playlist" || parsed.pathname === "/watch")) {
        await loadPlaylist(parsed.searchParams.get("list"));
        return;
      }
      let info = await postJson("/api/info", { url, preview: true });
      state.info = info;
      renderInfo(info);
      if (info.pending) {
        state.checking = false;
        updateControls();
        refreshDetails(info);
      }
    } catch (error) {
      showError(friendlyError(error));
    } finally {
      state.checking = false;
      updateControls();
    }
  }

  async function refreshDetails(preview) {
    try {
      while (state.info === preview) {
        await new Promise(resolve => setTimeout(resolve, 500));
        if (state.info !== preview) return;
        const info = await postJson("/api/info-update", { token: preview.token });
        if (state.info !== preview || info.pending) continue;
        const bitrate = state.format === "mp3" && elements.qualitySelect.value;
        state.info = info;
        renderInfo(info);
        if (bitrate && state.format === "mp3") {
          elements.qualitySelect.value = bitrate;
          updateQualityInfo();
        }
        updateControls();
      }
    } catch (error) {
      if (state.info !== preview) return;
      state.info = null;
      elements.videoCard.hidden = true;
      showError(friendlyError(error));
      updateControls();
    }
  }

  function formatSpeed(bps) {
    const v = Number(bps) || 0;
    if (v <= 0) return "";
    if (v >= 1024 * 1024 * 1024) return `${(v / (1024 * 1024 * 1024)).toFixed(2)} GB/s`;
    if (v >= 1024 * 1024) return `${(v / (1024 * 1024)).toFixed(2)} MB/s`;
    if (v >= 1024) return `${Math.round(v / 1024)} KB/s`;
    return `${Math.round(v)} B/s`;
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

  function percentText(value, estimated) {
    return `${estimated ? "≈" : ""}${value.toFixed(2)}%`;
  }

  function setProgress(percent, phase, speedBps = 0, downloadedBytes = 0, totalBytes = 0, estimated = false) {
    const value = Math.min(100, Math.max(0, Number(percent) || 0));
    const unknown = downloadedBytes > 0 && !totalBytes && !value;
    elements.progressFill.classList.toggle("indeterminate", unknown);
    elements.progressFill.style.width = `${value}%`;
    elements.progressPercent.textContent = unknown ? "" : percentText(value, estimated);
    elements.progressPhase.textContent = phase || "Starting";
    const speed = formatSpeed(speedBps);
    elements.progressSpeed.textContent = speed;
    elements.progressSpeed.hidden = !speed;
    const size = formatProgressSize(downloadedBytes, totalBytes);
    elements.progressSize.textContent = size;
    elements.progressSize.hidden = !size;
    if (unknown) elements.progressBar.removeAttribute("aria-valuenow");
    else elements.progressBar.setAttribute("aria-valuenow", value.toFixed(2));
  }

  let queuedToastTimer = null;
  function showQueuedToast() {
    const toast = elements.queuedToast;
    clearTimeout(queuedToastTimer);
    toast.hidden = false;
    toast.classList.remove("is-showing");
    void toast.offsetWidth;
    toast.classList.add("is-showing");
    for (const node of [elements.tabQueue, elements.tabQueueCount]) {
      node.classList.remove("queue-ping");
      void node.offsetWidth;
      node.classList.add("queue-ping");
    }
    queuedToastTimer = setTimeout(() => { toast.hidden = true; }, 3200);
  }

  function showQueueMessage(text) {
    elements.queueMsg.textContent = text || "";
    elements.queueMsg.hidden = !text;
  }

  function activeQueueItem() {
    return state.activeId ? state.queue.find((item) => item.id === state.activeId) || null : null;
  }

  function newQueueId() {
    try {
      if (window.crypto?.randomUUID) return window.crypto.randomUUID();
    } catch {}
    return `q-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  }

  function queueStatusText(item) {
    const label = item.label || (item.format === "mp3" ? "MP3" : "MP4");
    if (item.status === "waiting") return `${label} \u00b7 Waiting in line`;
    if (item.status === "starting") return [label, item.phase].join(" · ");
    if (item.status === "done") {
      if (item.duplicate) return label + " · Already saved";
      const size = formatBytes(item.sizeBytes || item.totalBytes || item.downloadedBytes);
      return [label, "Done", size].filter(Boolean).join(" \u00b7 ");
    }
    if (item.status === "failed") return `${label} \u00b7 ${item.error || "The download failed. Try again."}`;
    if (item.status === "cancelled") return `${label} \u00b7 Canceled`;
    const parts = [item.phase || "Downloading"];
    if (item.status === "running" && (item.totalBytes || item.percent || !item.downloadedBytes)) {
      parts.push(percentText(item.percent, item.estimated));
    }
    const size = formatProgressSize(item.downloadedBytes, item.totalBytes);
    if (size) parts.push(size);
    const speed = formatSpeed(item.speedBps);
    if (item.status === "running" && speed) parts.push(speed);
    if (etaText(item)) parts.push(etaText(item));
    return parts.join(" \u00b7 ");
  }

  function queueActionFor(item) {
    if (item.status === "waiting") return { key: "remove", text: "Remove", disabled: false };
    if (item.status === "running") return { key: "cancel", text: "Cancel", disabled: false };
    if (item.status === "cancelling") return { key: "cancel", text: "Canceling\u2026", disabled: true };
    if (item.status === "done") return { key: "reveal", text: "Show in folder", disabled: false };
    if (item.status === "failed" || item.status === "cancelled") return { key: "remove", text: "Remove", disabled: false };
    return { key: "", text: "", disabled: true };
  }

  function updateQueueCount() {
    const pending = state.queue.filter((item) =>
      item.status === "waiting" || item.status === "starting" || item.status === "running" || item.status === "cancelling"
    ).length;
    const text = String(pending);
    if (elements.tabQueueCount.textContent === text && elements.tabQueueCount.hidden === (pending === 0)) return;
    elements.tabQueueCount.textContent = text;
    elements.tabQueue.setAttribute("aria-label", pending ? "Queue, " + pending + " pending" : "Queue");
    elements.tabQueueCount.hidden = pending === 0;
    updateTabIndicator();
  }

  const queueUi = new Map();
  let queueRowIds = "";

  function syncPause(button, fill, item) {
    const paused = Boolean(item?.paused && item.status === "running");
    const label = paused ? "Resume" : "Pause";
    iconButton(button, paused ? "play" : "pause", label);
    button.disabled = !item?.canPause || item.status !== "running" || Boolean(item.pausePending);
    fill.classList.toggle("is-paused", paused);
  }

  async function togglePause(item) {
    if (!item?.canPause || item.status !== "running" || item.pausePending) return;
    item.pausePending = true;
    renderQueue();
    showQueueMessage("");
    showError("");
    try {
      const action = item.paused ? "resume" : "pause";
      const job = await postJson(`/api/jobs/${encodeURIComponent(item.jobId)}/${action}`, {});
      if (item.extension || state.activeId === item.id) item.paused = job.paused;
    } catch (error) {
      if (item.extension || state.activeId === item.id) {
        if (state.view === "queue") showQueueMessage(friendlyError(error));
        else showError(friendlyError(error));
      }
    } finally {
      item.pausePending = false;
      renderQueue();
    }
  }

  const queueKey = "desktop-downloads-v1";
  let savedSignature = "";
  function unfinished(item) {
    return ["waiting","starting","running"].includes(item.status);
  }

  function alreadyQueued(item) {
    return state.queue.some(other => unfinished(other) && other.url === item.url &&
      other.format === item.format && other.label === item.label &&
      JSON.stringify(other.clips || []) === JSON.stringify(item.clips || []));
  }

  function persistQueue() {
    const pending = state.queue.filter(item => !item.extension && unfinished(item));
    const signature = pending.map(i => i.id + "/" + (i.jobId || "")).join(",");
    if (signature === savedSignature) return;
    try {
      const records = pending.map(({id,url,title,thumbnail,optionId,format,bitrate,label,clips,quality,jobId}) =>
        ({id,url,title,thumbnail,optionId,format,bitrate,label,clips,quality,jobId}));
      localStorage.setItem(queueKey, JSON.stringify(records));
      savedSignature = signature;
    } catch { showQueueMessage("Could not save this queue. Keep the app open."); }
  }

  function restoreQueue() {
    try {
      const records = JSON.parse(localStorage.getItem(queueKey) || "[]");
      state.queue = records.filter(i => i?.id && i.url && ["mp3","mp4"].includes(i.format))
        .map(i => ({...i, status:"waiting"}));
    } catch { showQueueMessage("Could not read the saved queue."); }
    renderQueue();
    drainQueue();
  }

  function etaText(item) {
    if (!item?.speedBps || item.paused || item.totalBytes <= item.downloadedBytes ||
        !item.phase?.startsWith("Downloading")) return "";
    const seconds = Math.ceil((item.totalBytes - item.downloadedBytes) / (item.averageSpeed || item.speedBps));
    return "About " + (seconds < 60 ? seconds + "s" : formatDuration(seconds)) + " left";
  }

  async function prepareItem(item) {
    for (let attempt = 0; ; attempt++) {
      try {
        const info = await postJson("/api/info", {url:item.url});
        item.token = info.token;
        item.captions = info.captions || [];
        item.thumbnail = info.thumbnail || item.thumbnail;
        item.title = info.title || item.title;
        if (item.format === "mp4" && item.optionId === "best" && info.options.length) {
          const top = info.options[0];
          item.optionId = top.id;
          item.quality = {height: top.height, fps: top.fps};
          item.label = top.label;
        } else if (item.quality) {
          const match = info.options.find(o => o.height === item.quality.height && o.fps === item.quality.fps);
          if (!match) throw new Error("That quality is no longer available. Check the video again.");
          item.optionId = match.id;
        }
        return;
      } catch (error) {
        if (attempt >= 2 || !/timed? out|too long|connection|network|temporar|HTTP Error 5|try again shortly|resolve host/i.test(error.message)) throw error;
        item.phase = "Retrying check " + (attempt + 1) + " of 2";
        elements.progressPhase.textContent = item.phase;
        renderQueue();
        await new Promise(resolve => setTimeout(resolve, 2000 * (attempt + 1)));
      }
    }
  }

  const dismissed = new Set();
  let syncingExtension = false;
  async function syncExtensionQueue() {
    if (syncingExtension) return;
    syncingExtension = true;
    try {
      const response = await fetch("/api/extension-queue", {cache:"no-store"});
      if (!response.ok) return;
      const rows = await response.json();
      const seen = new Set();
      let changed = false;
      for (const row of rows) {
        const id = "extension-" + row.id;
        if (seen.has(id) || dismissed.has(id)) continue;
        seen.add(id);
        const job = row.job;
        let item = state.queue.find(entry => entry.id === id);
        if (!item) {
          item = {id, extension:true};
          state.queue.push(item);
        }
        if (!job && item.jobId) continue;
        const signature = JSON.stringify(row);
        if (item.snapshot === signature) continue;
        item.snapshot = signature;
        changed = true;
        item.title = row.title || "Browser download";
        item.format = row.format;
        if (job) {
          const {id:jobId, ...progress} = job;
          Object.assign(item, progress, {jobId});
          if (job.status === "queued") item.status = "running";
          if (job.status === "finishing") item.status = "starting";
        } else {
          item.status = "starting";
          item.phase = row.status === "waiting" ? "Waiting in browser" : "Starting in browser";
        }
      }
      const before = state.queue.length;
      state.queue = state.queue.filter(item => !item.extension || seen.has(item.id) ||
        ["done","cancelled","failed"].includes(item.status));
      if (changed || before !== state.queue.length) renderQueue();
    } catch {
      // Keep the last snapshot while the local server is unavailable.
    } finally {
      syncingExtension = false;
    }
  }

  function renderQueue() {
    persistQueue();
    const current = activeQueueItem();
    const eta = etaText(current);
    const subtitles = current?.jobId && current.captions?.length && current.status === "running";
    byId("progress-details").hidden = !eta && !subtitles;
    byId("progress-eta").textContent = eta;
    byId("subtitle-btn").hidden = !subtitles;
    syncPause(elements.pauseDownloadBtn, elements.progressFill, activeQueueItem());
    const ids = state.queue.map((item) => item.id).join("|");
    if (ids !== queueRowIds) {
      queueRowIds = ids;
      queueUi.clear();
      elements.queueList.replaceChildren();
      for (const item of state.queue) {
        const row = document.createElement("div");
        row.className = "file-row queue-row";

        const tag = document.createElement("span");
        tag.className = "file-tag";

        const main = document.createElement("div");
        main.className = "file-main";
        const name = document.createElement("p");
        name.className = "file-name";
        const meta = document.createElement("p");
        meta.className = "file-meta";
        const bar = document.createElement("div");
        bar.className = "queue-bar";
        bar.hidden = true;
        const fill = document.createElement("div");
        fill.className = "progress-fill";
        bar.appendChild(fill);
        main.append(name, meta, bar);

        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn btn-secondary file-btn";

        const pause = btn.cloneNode(false);
        pause.addEventListener("click", () => togglePause(item));
        const actions = document.createElement("div");
        actions.className = "queue-actions";
        actions.append(pause, btn);
        row.append(tag, main, actions);
        elements.queueList.appendChild(row);
        queueUi.set(item.id, { tag, name, meta, bar, fill, btn, pause });
      }
    }
    for (const item of state.queue) {
      const ui = queueUi.get(item.id);
      if (!ui) continue;
      const isMp3 = item.format === "mp3";
      ui.tag.textContent = isMp3 ? "MP3" : "MP4";
      ui.tag.classList.toggle("is-audio", isMp3);
      ui.name.textContent = item.title || "Untitled video";
      ui.name.title = item.title || "";
      ui.meta.textContent = queueStatusText(item);
      const active = item.status === "starting" || item.status === "running" || item.status === "cancelling";
      ui.bar.hidden = !active;
      ui.pause.hidden = !active;
      syncPause(ui.pause, ui.fill, item);
      ui.fill.classList.toggle("indeterminate", item.downloadedBytes > 0 && !item.totalBytes && !item.percent);
      ui.fill.style.width = `${Math.max(0, Math.min(100, Number(item.percent) || 0))}%`;
      const action = queueActionFor(item);
      ui.btn.hidden = !action.key;
      ui.btn.disabled = action.disabled;
      if (action.key) iconButton(ui.btn, action.key === "reveal" ? "folder" : action.key, action.text);
      ui.btn.dataset.queueAction = action.key;
      ui.btn.dataset.queueId = item.id;
    }
    elements.queueEmpty.hidden = state.queue.length > 0;
    elements.queueClearBtn.hidden = !state.queue.some((item) =>
      item.status === "done" || item.status === "failed" || item.status === "cancelled"
    );
    updateQueueCount();
  }

  function removeQueueItem(item) {
    if (item.status === "starting" || item.status === "running" || item.status === "cancelling") return;
    if (item.extension) dismissed.add(item.id);
    state.queue = state.queue.filter((it) => it !== item);
    renderQueue();
  }

  async function revealQueueFile(item, btn) {
    if (!item.filename) return;
    btn.disabled = true;
    try {
      await postJson("/api/open-file", { name: item.filename, folder: item.folder || "" });
      showQueueMessage("");
    } catch (error) {
      showQueueMessage(friendlyError(error));
    } finally {
      btn.disabled = false;
    }
  }

  async function cancelQueueItem(item) {
    if (!item) return;
    if (item.status === "waiting") {
      removeQueueItem(item);
      return;
    }
    if (item.status !== "running" || !item.jobId) return;
    const cancelBtn = elements.cancelDownloadBtn;
    if (state.activeId === item.id) {
      cancelBtn.disabled = true;
      iconButton(cancelBtn, "busy", "Canceling…");
    }
    showError("");
    try {
      const job = await postJson(`/api/jobs/${encodeURIComponent(item.jobId)}/cancel`, {});
      if (item.extension) return syncExtensionQueue();
      if (job.status === "cancelled") {
        item.status = "cancelled";
        item.phase = "Canceled";
        item.speedBps = 0;
        handleActiveEnd(item);
      } else if (job.status === "cancelling") {
        item.status = "cancelling";
        item.phase = job.phase || "Canceling download";
        item.speedBps = 0;
        if (state.activeId === item.id) {
          setProgress(item.percent, item.phase, 0, item.downloadedBytes, item.totalBytes, item.estimated);
        }
        renderQueue();
      } else if (state.activeId === item.id) {
        cancelBtn.disabled = false;
        iconButton(cancelBtn, "cancel", "Cancel download");
      }
    } catch (error) {
      if (item.extension) showQueueMessage(friendlyError(error));
      if (state.activeId === item.id) {
        cancelBtn.disabled = false;
        iconButton(cancelBtn, "cancel", "Cancel download");
        showError(friendlyError(error));
      }
    }
  }

  function cancelDownload() {
    const item = activeQueueItem();
    if (!item || item.status !== "running" || elements.cancelDownloadBtn.disabled) return;
    cancelQueueItem(item);
  }

  function handleActiveEnd(item) {
    state.activeId = null;
    if (state.pollTimer) {
      clearTimeout(state.pollTimer);
      state.pollTimer = null;
    }
    state.pollId += 1;
    renderQueue();
    if (item.status === "done") {
      elements.progressPanel.hidden = true;
      elements.successPanel.hidden = false;
      elements.successPanel.querySelector("strong").textContent = item.duplicate ? "Already saved" : "Downloaded";
      elements.successFile.textContent = item.filename || "Video saved";
      byId("saved-subtitles").hidden = !item.jobId || !item.captions?.length;
      byId("saved-subtitles").onclick = () => chooseCaptions(item);
      elements.successFolder.textContent = item.folder ? `Saved in: ${item.folder}` : "";
      if (!item.duplicate) playDone();
    } else if (item.status === "failed") {
      elements.progressPanel.hidden = true;
      showError(item.error || "The download failed. Try again.");
    } else {
      elements.progressPanel.hidden = false;
      showError("");
      elements.progressPhase.textContent = "Download canceled";
      elements.dismissCanceledBtn.hidden = false;
      elements.progressSpeed.hidden = true;
      elements.progressSize.hidden = true;
      elements.progressPercent.hidden = true;
      elements.progressActions.hidden = true;
    }
    updateControls();
    drainQueue();
  }

  function pollActiveItem(item, jobId) {
    const pollId = ++state.pollId;
    const poll = async () => {
      if (pollId !== state.pollId) return;
      try {
        const response = await fetch(`/api/jobs/${encodeURIComponent(jobId)}`, { cache: "no-store" });
        let job = null;
        try {
          job = await response.json();
        } catch {}
        if (pollId !== state.pollId) return;
        if (!response.ok) {
          throw new Error(job?.error || "Lost track of the download. Check the downloads folder.");
        }
        if (["queued","running","finishing","cancelling"].includes(job.status)) {
          item.percent = Number(job.percent) || 0;
          item.canPause = job.canPause;
          item.paused = job.paused;
          item.estimated = job.estimated;
          item.phase = job.phase || "Downloading";
          item.speedBps = Number(job.speedBps) || 0;
          if (!item.speedBps) item.averageSpeed = 0;
          else if (item.downloadedBytes !== job.downloadedBytes) {
            item.averageSpeed = item.averageSpeed ? 0.8 * item.averageSpeed + 0.2 * item.speedBps : item.speedBps;
          }
          item.downloadedBytes = Number(job.downloadedBytes) || 0;
          item.totalBytes = Number(job.totalBytes) || 0;
          elements.cancelDownloadBtn.disabled = job.status === "finishing" || job.status === "cancelling";
          if (job.status === "cancelling") item.status = "cancelling";
          if (state.activeId === item.id) {
            setProgress(item.percent, item.phase, item.speedBps, item.downloadedBytes, item.totalBytes, item.estimated);
          }
          renderQueue();
          state.pollTimer = setTimeout(poll, 100);
          return;
        }
        if (job.status === "done") {
          item.status = "done";
          item.percent = 100;
          item.phase = "Done";
          item.speedBps = 0;
          item.filename = job.filename || "";
          item.sizeBytes = job.sizeBytes;
          item.folder = job.folder || "";
          item.totalBytes = Number(job.totalBytes) || item.totalBytes;
          item.downloadedBytes = item.totalBytes || item.downloadedBytes;
        } else if (job.status === "failed") {
          item.status = "failed";
          item.phase = "Failed";
          item.speedBps = 0;
          item.error = job.error || "The download failed. Try again.";
        } else {
          item.status = "cancelled";
          item.phase = "Canceled";
          item.speedBps = 0;
        }
        handleActiveEnd(item);
      } catch (error) {
        if (pollId !== state.pollId) return;
        item.status = "failed";
        item.phase = "Failed";
        item.speedBps = 0;
        item.error = friendlyError(error);
        handleActiveEnd(item);
      }
    };
    poll();
  }

  async function drainQueue() {
    if (state.activeId) return;
    const next = state.queue.find((item) => item.status === "waiting");
    if (!next) return;
    state.activeId = next.id;
    next.status = "starting";
    next.phase = "Checking video";
    next.percent = 0;
    next.speedBps = 0;
    next.downloadedBytes = 0;
    next.totalBytes = 0;
    elements.progressTitle.textContent = next.title;
    elements.progressQuality.textContent = next.format === "mp4" && next.label !== "MP4"
      ? `MP4 · ${next.label}` : next.label;
    const thumb = elements.progressThumbnail;
    thumb.parentElement.hidden = !next.thumbnail;
    if (next.thumbnail) thumb.src = next.thumbnail;
    else thumb.removeAttribute("src");
    elements.successPanel.hidden = true;
    elements.progressPanel.hidden = false;
    elements.progressActions.hidden = false;
    elements.dismissCanceledBtn.hidden = true;
    elements.progressPercent.hidden = false;
    elements.cancelDownloadBtn.disabled = true;
    iconButton(elements.cancelDownloadBtn, "cancel", "Cancel download");
    showError("");
    setProgress(0, next.phase);
    renderQueue();
    updateControls();

    try {
      if (next.jobId) {
        const response = await fetch("/api/jobs/" + encodeURIComponent(next.jobId));
        if (response.ok) {
          next.status = "running";
          const info = await postJson("/api/info", {url:next.url}).catch(() => null);
          next.captions = info?.captions || [];
          pollActiveItem(next,next.jobId);
          return;
        }
        if (response.status !== 404) throw new Error("Could not reconnect to this download.");
        next.jobId = "";
      }
      await prepareItem(next);
      elements.progressTitle.textContent = next.title;
      elements.progressQuality.textContent = next.format === "mp4" ? "MP4 · " + next.label : next.label;
      if (next.thumbnail) {
        thumb.parentElement.hidden = false;
        thumb.src = next.thumbnail;
      }
      const { jobId, duplicate, folder } = await postJson("/api/download", {
        desktop: true,
        token: next.token,
        optionId: next.optionId,
        format: next.format,
        bitrate: next.bitrate,
        clips: next.clips || [],
        skipExisting: true,
      });
      if (duplicate) {
        Object.assign(next, {status:"done", duplicate:true, filename:duplicate, folder});
        handleActiveEnd(next);
        return;
      }
      next.jobId = jobId;
      next.status = "running";
      if (state.activeId === next.id) elements.cancelDownloadBtn.disabled = false;
      renderQueue();
      pollActiveItem(next, jobId);
    } catch (error) {
      next.status = "failed";
      next.phase = "Failed";
      next.error = friendlyError(error);
      handleActiveEnd(next);
    }
  }

  function startDownload() {
    if (!state.info || state.checking || state.browserFetching) return;
    const useMp3 = state.format === "mp3";
    const info = state.info;
    let optionId = "";
    let label = "";
    let sizeBytes = 0;
    let bitrate = 0;
    if (useMp3) {
      bitrate = Number(elements.qualitySelect.value) || 320;
      label = `MP3 \u00b7 ${bitrate} kbps`;
    } else {
      optionId = elements.qualitySelect.value;
      const option = (info.options || []).find((item) => item.id === optionId);
      label = option?.label || "MP4";
      sizeBytes = Number(option?.sizeBytes) || 0;
    }
    const selected = info.options.find(o => o.id === optionId);
    const clips = useMp3 ? [] : info.clips || [];
    const item = {
      id: newQueueId(),
      url: info.url,
      quality: selected?.height ? {height:selected.height, fps:selected.fps} : null,
      clips,
      token: info.token,
      thumbnail: info.thumbnail,
      title: info.title || "Untitled video",
      optionId,
      format: useMp3 ? "mp3" : "mp4",
      bitrate,
      label: clips.length ? label + " · " + clips.length + " clip" + (clips.length > 1 ? "s" : "") : label,
      sizeBytes,
      status: "waiting",
      phase: "Waiting",
      percent: 0,
      speedBps: 0,
      downloadedBytes: 0,
      totalBytes: 0,
      filename: "",
      folder: "",
      error: "",
      jobId: "",
    };
    if (alreadyQueued(item)) return showError("This download is already in the queue.");
    state.queue.push(item);
    // Clear the picked video so the next link can be checked right away.
    state.info = null;
    elements.videoCard.hidden = true;
    elements.urlInput.value = "";
    showError("");
    showQueueMessage("");
    playClick();
    renderQueue();
    showQueuedToast();
    updateControls();
    drainQueue();
  }

  function showSettingsMessage(text, isError) {
    elements.settingsMsg.textContent = text || "";
    elements.settingsMsg.hidden = !text;
    elements.settingsMsg.classList.toggle("error", Boolean(isError));
    elements.settingsMsg.classList.toggle("success", !isError && Boolean(text));
  }

  function setSwitch(btn, on) {
    btn.classList.toggle("is-on", Boolean(on));
    btn.setAttribute("aria-checked", String(Boolean(on)));
  }

  let savedStartupMode = "off";
  let savingStartupMode = false;

  function selectStartupMode(mode) {
    for (const option of elements.startupOptions.querySelectorAll('input[name="startup-mode"]')) {
      option.checked = option.value === mode;
    }
  }

  function updateStartupMode(data) {
    savedStartupMode = !data.startOnStartup ? "off" : data.minimizeOnStartup ? "tray" : "window";
    selectStartupMode(savedStartupMode);
  }

  function updateSettingsSwitches(data) {
    if (data && !savingStartupMode) {
      updateStartupMode(data);
      elements.startupOptions.disabled = false;
    }
    setSwitch(elements.traySwitch, data?.closeToTray);
    setSwitch(elements.askFolderSwitch, data?.askWhereToSave);
  }

  async function saveStartupMode(event) {
    const mode = event.target.value;
    if (savingStartupMode || !["off", "window", "tray"].includes(mode)) return;
    const restoreFocus = document.activeElement === event.target;
    savingStartupMode = true;
    elements.startupOptions.disabled = true;
    try {
      const data = await postJson("/api/settings", {
        startOnStartup: mode !== "off",
        minimizeOnStartup: mode === "tray",
      });
      updateStartupMode(data);
      showSettingsMessage("", false);
      playClick();
    } catch (error) {
      selectStartupMode(savedStartupMode);
      showSettingsMessage(friendlyError(error), true);
    } finally {
      savingStartupMode = false;
      elements.startupOptions.disabled = false;
      if (restoreFocus && !elements.settingsModal.inert && document.activeElement === document.body) {
        elements.startupOptions.querySelector("input:checked")?.focus();
      }
    }
  }

  async function loadSettings() {
    try {
      const response = await fetch("/api/settings", { cache: "no-store" });
      const data = await response.json();
      if (response.ok) {
        if (data?.folder) elements.folderInput.value = data.folder;
        updateSettingsSwitches(data);
      }
    } catch {}
  }

  async function toggleOption(btn, key, label) {
    if (btn.disabled) return;
    const next = btn.getAttribute("aria-checked") !== "true";
    btn.disabled = true;
    try {
      const data = await postJson("/api/settings", { [key]: next });
      updateSettingsSwitches(data);
      showSettingsMessage("", false);
      playClick();
    } catch (error) {
      showSettingsMessage(friendlyError(error), true);
    } finally {
      btn.disabled = false;
    }
  }

  function openSettings() {
    elements.menuBtn.setAttribute("aria-expanded", "true");
    elements.settingsModal.inert = false;
    elements.settingsModal.classList.add("is-open");
    elements.main.inert = true;
    elements.closeSettingsBtn.focus({ preventScroll: true });
    showSettingsMessage("");
    loadSettings();
  }

  function closeSettings() {
    if (elements.settingsModal.inert) return;
    elements.settingsModal.inert = true;
    elements.settingsModal.classList.remove("is-open");
    elements.main.inert = false;
    elements.menuBtn.setAttribute("aria-expanded", "false");
    elements.menuBtn.focus({ preventScroll: true });
    showSettingsMessage("");
  }

  async function browseFolder() {
    elements.browseBtn.disabled = true;
    try {
      const data = await postJson("/api/pick-folder", {});
      if (data?.folder) elements.folderInput.value = data.folder;
    } catch (error) {
      showSettingsMessage(friendlyError(error), true);
    } finally {
      elements.browseBtn.disabled = false;
    }
  }

  async function saveFolder() {
    elements.saveFolderBtn.disabled = true;
    try {
      const data = await postJson("/api/settings", { folder: elements.folderInput.value.trim() });
      if (data?.folder) elements.folderInput.value = data.folder;
      closeSettings();
      playClick();
    } catch (error) {
      showSettingsMessage(friendlyError(error), true);
    } finally {
      elements.saveFolderBtn.disabled = false;
    }
  }

  async function openFolder() {
    elements.openFolderBtn.disabled = true;
    try {
      await postJson("/api/open-folder", {});
    } catch (error) {
      showError(friendlyError(error));
    } finally {
      elements.openFolderBtn.disabled = false;
    }
  }

  function applyTheme(theme) {
    const dark = theme === "dark";
    if (dark) {
      document.documentElement.setAttribute("data-theme", "dark");
    } else {
      document.documentElement.removeAttribute("data-theme");
    }
    const label = dark ? "Switch to light mode" : "Switch to dark mode";
    elements.themeBtn.setAttribute("aria-label", label);
    elements.themeBtn.setAttribute("title", label);
  }

  function initTheme() {
    let saved = null;
    try {
      saved = localStorage.getItem("theme");
    } catch {}
    applyTheme(saved === "dark" ? "dark" : "light");
  }

  function toggleTheme() {
    const dark = document.documentElement.getAttribute("data-theme") === "dark";
    const next = dark ? "light" : "dark";
    applyTheme(next);
    try {
      localStorage.setItem("theme", next);
    } catch {}
    playClick();
  }

  function showFilesMessage(text) {
    elements.filesMsg.textContent = text || "";
    elements.filesMsg.hidden = !text;
  }

  function formatDate(ms) {
    if (!ms) return "";
    try {
      return new Date(ms).toLocaleString(undefined, {
        day: "2-digit",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return "";
    }
  }

  async function openFileLocation(name, btn) {
    btn.disabled = true;
    try {
      await postJson("/api/open-file", { name });
    } catch (error) {
      showFilesMessage(friendlyError(error));
    } finally {
      btn.disabled = false;
    }
  }

  byId("recycle-close").onclick = () => byId("recycle-dialog").close();
  function confirmRecycle(file) {
    const dialog = byId("recycle-dialog");
    const folder = elements.filesFolder.textContent;
    byId("recycle-name").textContent = file.name;
    byId("recycle-save").onclick = async () => {
      dialog.close();
      try {
        await postJson("/api/recycle", {...file, folder});
        await loadFiles();
      } catch (e) { showFilesMessage(friendlyError(e)); }
    };
    dialog.showModal();
  }

  function renderFiles(files) {
    elements.filesList.replaceChildren();
    elements.filesEmpty.hidden = files.length > 0;
    for (const file of files) {
      const row = document.createElement("div");
      row.className = "file-row";

      const tag = document.createElement("span");
      const ext = String(file.ext || "").toLowerCase();
      tag.className = "file-tag";
      if (ext === "mp3" || ext === "m4a") tag.classList.add("is-audio");
      tag.textContent = ext ? ext.toUpperCase() : "FILE";

      const main = document.createElement("div");
      main.className = "file-main";
      const name = document.createElement("p");
      name.className = "file-name";
      name.textContent = file.name;
      name.title = file.name;
      const meta = document.createElement("p");
      meta.className = "file-meta";
      meta.textContent = [formatBytes(file.sizeBytes), formatDate(file.modifiedMs)].filter(Boolean).join(" \u00b7 ");
      main.append(name, meta);

      const actions = byId("file-actions").content.firstElementChild.cloneNode(true);
      const [btn, del] = actions.children;
      btn.addEventListener("click", () => openFileLocation(file.name, btn));
      del.onclick = () => confirmRecycle(file);
      row.append(tag, main, actions);
      elements.filesList.appendChild(row);
    }
  }

  let filesPending = false;
  let lastFiles = "";
  async function loadFiles() {
    if (filesPending) return;
    filesPending = true;
    try {
      const response = await fetch("/api/files", { cache: "no-store" });
      const body = await response.text();
      if (response.ok && body === lastFiles) {
        showFilesMessage("");
        return;
      }
      const data = JSON.parse(body);
      if (!response.ok) throw new Error(data?.error || "Could not read the download folder.");
      showFilesMessage("");
      if (data?.folder) elements.filesFolder.textContent = data.folder;
      renderFiles(Array.isArray(data?.files) ? data.files : []);
      lastFiles = body;
    } catch (error) {
      showFilesMessage(friendlyError(error));
    } finally {
      filesPending = false;
    }
  }

  function showLogMessage(text) {
    elements.logMsg.textContent = text || "";
    elements.logMsg.hidden = !text;
  }

  function formatClock(ms) {
    if (!ms) return "";
    try {
      return new Date(ms).toLocaleTimeString(undefined, { hour12: false });
    } catch {
      return "";
    }
  }

  function renderLog(entries) {
    elements.logList.replaceChildren();
    elements.logEmpty.hidden = entries.length > 0;
    for (const entry of entries) {
      const level = entry.level === "error" ? "error" : entry.level === "success" ? "success" : "info";
      const row = document.createElement("div");
      row.className = "log-row";

      const tag = document.createElement("span");
      tag.className = "log-tag";
      if (level === "error") tag.classList.add("is-error");
      tag.textContent = level === "error" ? "ERR" : level === "success" ? "OK" : "INFO";

      const main = document.createElement("div");
      main.className = "file-main";
      const msg = document.createElement("p");
      msg.className = "log-message";
      msg.textContent = entry.message || "";
      const time = document.createElement("p");
      time.className = "file-meta";
      time.textContent = formatClock(entry.ts);
      main.append(msg, time);

      row.append(tag, main);
      elements.logList.appendChild(row);
    }
  }

  let logPending = false;
  let lastLog = "";
  async function loadLog() {
    if (logPending) return;
    logPending = true;
    try {
      const response = await fetch("/api/logs", { cache: "no-store" });
      const body = await response.text();
      if (response.ok && body === lastLog) {
        showLogMessage("");
        return;
      }
      const data = JSON.parse(body);
      if (!response.ok) throw new Error(data?.error || "Could not read the log.");
      showLogMessage("");
      renderLog(Array.isArray(data?.entries) ? data.entries : []);
      lastLog = body;
    } catch (error) {
      showLogMessage(friendlyError(error));
    } finally {
      logPending = false;
    }
  }

  function watchVideoId(url) {
    try {
      return new URL(url).searchParams.get("v") || "";
    } catch {
      return "";
    }
  }

  async function extensionWatchUrl() {
    const response = await fetch("/api/watch", { cache: "no-store" });
    const data = await response.json();
    return response.ok && data?.active && typeof data.url === "string" ? data.url : "";
  }

  async function pollWatch() {
    if (state.watchPolling || document.hidden || state.view !== "download") return;
    state.watchPolling = true;
    try {
      const url = await fetchBrowserAddress().catch(() => "")
        || await extensionWatchUrl().catch(() => "");
      if (document.hidden || state.view !== "download") return;
      if (!url) {
        state.watchUrl = "";
        state.dismissedWatchUrl = "";
        elements.watchBanner.hidden = true;
        return;
      }
      if (url === state.watchUrl) return;
      state.watchUrl = url;
      if (state.dismissedWatchUrl && state.dismissedWatchUrl !== url) {
        state.dismissedWatchUrl = "";
      }
      const id = watchVideoId(url);
      if (id) {
        elements.watchThumb.src = `https://i.ytimg.com/vi/${encodeURIComponent(id)}/mqdefault.jpg`;
        elements.watchThumb.hidden = false;
      } else {
        elements.watchThumb.removeAttribute("src");
        elements.watchThumb.hidden = true;
      }
      elements.watchText.textContent = "You are on a YouTube video. Fetch it here to download it.";
      elements.watchBanner.hidden = url === state.dismissedWatchUrl;
    } finally {
      state.watchPolling = false;
    }
  }

  function useDetectedVideo(url) {
    state.dismissedWatchUrl = url;
    elements.watchBanner.hidden = true;
    elements.urlInput.value = url;
    elements.form.requestSubmit();
  }

  function fetchWatchedVideo() {
    if (state.browserFetching || state.checking || !state.watchUrl) return;
    useDetectedVideo(state.watchUrl);
  }

  let browserAddressRequestId = 0;
  let browserAddressPending = null;

  function fetchBrowserAddress() {
    if (!window.ipc?.postMessage) {
      return Promise.reject(new Error("Open the desktop app to read the browser address bar."));
    }
    if (browserAddressPending) return browserAddressPending;
    const id = ++browserAddressRequestId;
    browserAddressPending = new Promise((resolve, reject) => {
      const finish = (result) => {
        clearTimeout(timer);
        window.removeEventListener("browser-address-result", receive);
        if (result.url) resolve(result.url);
        else reject(new Error(result.error));
      };
      const receive = ({ detail }) => {
        if (detail?.id === id) finish(detail);
      };
      const timer = setTimeout(() => finish({ error: "Windows took too long to read the browser address bar." }), 4000);
      window.addEventListener("browser-address-result", receive);
      try {
        window.ipc.postMessage(`browser-address:${id}`);
      } catch {
        finish({ error: "Could not read the browser address bar from the desktop app." });
      }
    }).finally(() => { browserAddressPending = null; });
    return browserAddressPending;
  }

  async function fetchFromExtension() {
    const request = await postJson("/api/browser-fetch", {});
    const deadline = Date.now() + 3500;
    while (Date.now() < deadline) {
      await new Promise(resolve => setTimeout(resolve, 300));
      const response = await fetch("/api/browser-fetch", { cache: "no-store" });
      const result = await response.json();
      if (!response.ok || result?.error) break;
      if (result?.id === request.id && !result.pending) return result.url;
    }
    return "";
  }

  async function fetchFromBrowser() {
    if (state.checking || state.browserFetching) return;
    state.browserFetching = true;
    showError("");
    updateControls();
    let url = "";
    try {
      try {
        url = await fetchBrowserAddress();
      } catch (nativeError) {
        url = await fetchFromExtension().catch(() => "");
        if (!url) throw nativeError;
      }
    } catch (error) {
      showError(friendlyError(error));
    } finally {
      state.browserFetching = false;
      updateControls();
    }
    if (url) {
      useDetectedVideo(url);
    }
  }

  const pill = document.querySelector(".tab-indicator");
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  let tabBounce;

  function updateTabIndicator(animate = false) {
    const tab = pill.parentElement.querySelector(".tab-btn.is-active");
    const x = tab.offsetLeft;
    const width = tab.offsetWidth;
    // Read the current pose before interrupting a slide, even on a quick reversal.
    const style = getComputedStyle(pill);
    const fromX = parseFloat(style.left);
    const fromWidth = parseFloat(style.width);
    const fromHeight = new DOMMatrixReadOnly(style.transform === "none" ? undefined : style.transform).d;
    tabBounce?.cancel();
    pill.style.left = x + "px";
    pill.style.width = width + "px";
    if (!animate || reducedMotion.matches) return;

    const distance = Math.abs(x + width / 2 - fromX - fromWidth / 2);
    const stretch = Math.min(30, distance * 0.21);
    // The leading edge travels farther first. Keep the returning edge inside the rail.
    const frame = (offset, travel, extra, height, easing = "ease-in-out") => {
      const w = fromWidth + (width - fromWidth) * travel + extra;
      const left = fromX + (x - fromX) * travel - extra / 2;
      return { offset, left: left + "px", width: w + "px", transform: `scaleY(${height})`, easing };
    };
    tabBounce = pill.animate([
      frame(0, 0, 0, fromHeight, "cubic-bezier(.38, 0, .66, .52)"),
      frame(0.22, 0.33, stretch, 0.88, "cubic-bezier(.24, .55, .46, 1)"),
      frame(0.53, 1, -width * 0.075, 1.09),
      frame(0.76, 1, width * 0.026, 0.967),
      frame(1, 1, 0, 1),
    ], { duration: 365 + Math.min(90, distance * 0.4) });
  }

  function setView(view) {
    const active = view === "queue" || view === "files" || view === "log" ? view : "download";
    if (active === state.view) return;
    state.view = active;
    elements.downloadCard.hidden = active !== "download";
    elements.queueCard.hidden = active !== "queue";
    elements.filesCard.hidden = active !== "files";
    elements.logCard.hidden = active !== "log";
    elements.tabDownload.classList.toggle("is-active", active === "download");
    elements.tabQueue.classList.toggle("is-active", active === "queue");
    elements.tabFiles.classList.toggle("is-active", active === "files");
    elements.tabLog.classList.toggle("is-active", active === "log");
    elements.tabDownload.setAttribute("aria-selected", String(active === "download"));
    elements.tabQueue.setAttribute("aria-selected", String(active === "queue"));
    elements.tabFiles.setAttribute("aria-selected", String(active === "files"));
    elements.tabLog.setAttribute("aria-selected", String(active === "log"));
    updateTabIndicator(true);
    if (active === "queue") {
      showQueueMessage("");
      renderQueue();
    }
    if (active === "files") {
      showFilesMessage("");
      loadFiles();
    }
    if (active === "log") {
      showLogMessage("");
      loadLog();
    }
    if (active === "download") pollWatch();
    const card = active === "queue" ? elements.queueCard :
      active === "files" ? elements.filesCard :
      active === "log" ? elements.logCard : elements.downloadCard;
    const order = ["download", "queue", "files", "log"];
    card.style.setProperty("--view-offset", order.indexOf(active) > order.indexOf(previous) ? "30px" : "-30px");
    card.classList.remove("view-enter");
    void card.offsetWidth;
    card.classList.add("view-enter");
  }

  function applyScale() {
    const width = window.innerWidth || 920;
    const scale = Math.min(1.25, Math.max(0.5, width / 920));
    const root = document.documentElement.style;
    root.setProperty("--ui-scale", String(scale));
    root.setProperty("--win-height", `${window.innerHeight || 560}px`);
    root.zoom = String(scale);
    updateTabIndicator();
  }

  elements.themeBtn.addEventListener("click", toggleTheme);
  elements.pinBtn.disabled = !window.ipc?.postMessage;
  elements.pinBtn.addEventListener("click", () => window.ipc.postMessage("toggle-pin"));
  window.addEventListener("window-pin-changed", ({ detail: pinned }) => {
    elements.pinBtn.setAttribute("aria-pressed", String(pinned));
    elements.pinBtn.title = pinned ? "Unpin window" : "Pin window on top";
  });
  updateControls();
  restoreQueue();
  syncExtensionQueue();
  setInterval(syncExtensionQueue, 1000);
  elements.tabDownload.addEventListener("click", () => setView("download"));
  elements.tabQueue.addEventListener("click", () => setView("queue"));
  elements.tabFiles.addEventListener("click", () => setView("files"));
  elements.tabLog.addEventListener("click", () => setView("log"));
  elements.queueClearBtn.addEventListener("click", () => {
    for (const item of state.queue) {
      if (item.extension && ["done","failed","cancelled"].includes(item.status)) dismissed.add(item.id);
    }
    state.queue = state.queue.filter((item) => item.status !== "done" && item.status !== "failed" && item.status !== "cancelled");
    showQueueMessage("");
    renderQueue();
  });
  elements.queueList.addEventListener("click", (event) => {
    const btn = event.target.closest("button[data-queue-action]");
    if (!btn || btn.disabled) return;
    const item = state.queue.find((it) => it.id === btn.dataset.queueId);
    if (!item) return;
    const action = btn.dataset.queueAction;
    if (action === "remove") removeQueueItem(item);
    else if (action === "cancel") cancelQueueItem(item);
    else if (action === "reveal") revealQueueFile(item, btn);
  });
  elements.filesRefreshBtn.addEventListener("click", loadFiles);
  elements.logRefreshBtn.addEventListener("click", loadLog);
  function refreshVisibleView() {
    if (document.hidden) return;
    if (state.view === "files") loadFiles();
    else if (state.view === "log") loadLog();
  }
  setInterval(refreshVisibleView, 1500);
  // Scan the browser tab on a slow timer even when another window is active.
  setInterval(() => {
    if (!document.hidden && state.view === "download") pollWatch();
  }, 7000);
  document.addEventListener("visibilitychange", refreshVisibleView);
  window.addEventListener("focus", () => {
    if (state.view === "download") pollWatch();
  });
  refreshVisibleView();
  elements.formatMp4.addEventListener("click", () => setFormat("mp4"));
  elements.formatMp3.addEventListener("click", () => setFormat("mp3"));
  applyScale();
  window.addEventListener("resize", applyScale);
  initTheme();
  elements.form.addEventListener("submit", checkVideo);
  elements.pasteBtn.addEventListener("click", pasteFromClipboard);
  elements.qualitySelect.addEventListener("change", updateQualityInfo);
  elements.downloadBtn.addEventListener("click", startDownload);
  elements.cancelDownloadBtn.addEventListener("click", cancelDownload);
  elements.dismissCanceledBtn.addEventListener("click", () => {
    if (state.activeId) return;
    elements.progressPanel.hidden = true;
    elements.urlInput.focus();
  });
  elements.pauseDownloadBtn.addEventListener("click", () => togglePause(activeQueueItem()));
  elements.clearVideoBtn.addEventListener("click", clearVideo);
  elements.successCloseBtn.addEventListener("click", () => {
    elements.successPanel.hidden = true;
    byId("subtitle-msg").hidden = true;
  });
  elements.openFolderBtn.addEventListener("click", openFolder);
  elements.menuBtn.addEventListener("click", openSettings);
  elements.closeSettingsBtn.addEventListener("click", closeSettings);
  elements.browseBtn.addEventListener("click", browseFolder);
  elements.saveFolderBtn.addEventListener("click", saveFolder);
  elements.openFolderSettingsBtn.addEventListener("click", openFolder);
  elements.watchFetchBtn.addEventListener("click", fetchWatchedVideo);
  elements.browserFetchBtn.addEventListener("click", fetchFromBrowser);
  elements.askFolderSwitch.addEventListener("click", () =>
    toggleOption(elements.askFolderSwitch, "askWhereToSave", "Ask where to save")
  );
  elements.startupOptions.addEventListener("change", saveStartupMode);
  elements.traySwitch.addEventListener("click", () =>
    toggleOption(elements.traySwitch, "closeToTray", "Close to system tray")
  );
  elements.settingsModal.addEventListener("click", (event) => {
    if (event.target === elements.settingsModal) closeSettings();
  });
  elements.settingsModal.addEventListener("keydown", (event) => {
    if (event.key === "Escape") closeSettings();
  });
})();
