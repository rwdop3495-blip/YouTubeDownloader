import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

for (const folder of ["extension", "extension-firefox"]) {
  const source = fs.readFileSync(folder + "/background.js", "utf8");
  let listener;
  const requests = [];
  const api = {
    runtime: {
      getURL: () => "moz-extension://test/",
      onInstalled: { addListener() {} },
      onMessage: { addListener(fn) { listener = fn; } },
    },
    storage: { local: {
      async get() {
        return { queue: [
          { id: "old", status: "running", jobId: "missing-after-restart" },
          { id: "next", status: "waiting", url: "https://www.youtube.com/watch?v=example1234", format: "mp4" },
        ] };
      },
      async set() {},
    } },
  };
  const context = vm.createContext({
    chrome: api, browser: api, performance, URL, AbortController,
    setTimeout, clearTimeout, setInterval() {},
    async fetch(url) {
      const path = new URL(url).pathname;
      requests.push(path);
      const data = path === "/api/info" ? { title: "Example", options: [{ id: "q1" }] } :
        path === "/api/download" ? { jobId: "new-job" } :
        path.startsWith("/api/jobs/") ? { error: "Download not found." } : null;
      return new Response(JSON.stringify(data), { status: path.startsWith("/api/jobs/") ? 404 : 200 });
    },
  });
  vm.runInContext(source, context);
  const reply = await new Promise(resolve => listener({ type: "queue" }, {}, resolve));
  await new Promise(resolve => setTimeout(resolve, 20));
  assert.equal(reply.items[0].status, "failed", "A lost job must release the queue");
  assert.match(reply.items[0].error, /restarted/);
  assert.equal(reply.items[1].status, "running", "The next queued download must start");
  assert.equal(reply.items[1].jobId, "new-job");
  assert.ok(requests.includes("/api/extension-queue"));
  assert.equal(requests.filter(path => path === "/api/download").length, 1);

  const content = fs.readFileSync(folder + "/content.js", "utf8");
  const helpers = content.slice(content.indexOf("  function sendMessage"), content.indexOf("  const BOX_CLASS"));
  for (const mode of ["promise", "callback", "disconnected", "timeout"]) {
    let expire;
    const runtime = {
      sendMessage(_message, callback) {
        if (mode === "disconnected") throw new Error("Extension context invalidated");
        if (mode === "timeout") return new Promise(() => {});
        if (mode === "callback") callback({ ok: true });
        else return Promise.resolve({ ok: true });
      },
    };
    const context = vm.createContext({
      ...(mode === "callback" ? { chrome: { runtime } } : { browser: { runtime } }),
      setTimeout(fn) { expire = fn; return 1; },
      clearTimeout() {},
    });
    vm.runInContext(helpers, context);
    const request = vm.runInContext('sendMessage({ type: "enqueue" })', context);
    if (mode === "timeout") {
      expire();
      await assert.rejects(request, /did not respond/);
    } else if (mode === "disconnected") {
      await assert.rejects(request, /invalidated/);
    } else {
      assert.equal((await request).ok, true);
    }
  }

  // A previous extension instance can leave its DOM behind after a reload.
  const buttonSetup = content.slice(content.indexOf("  function ensureButtons()"), content.indexOf("  function setBusy"));
  const oldBox = { dataset: { ytdlInstance: "previous-instance" } };
  let inserted, cleared = 0;
  const anchor = {
    querySelector() { return inserted || oldBox; },
    appendChild(box) { inserted = box; },
  };
  const dom = vm.createContext({
    BOX_CLASS: "ytdl-ext", INSTANCE_ID: "new-instance", panelOpen: false,
    isVideoPage() { return true; }, findAnchor() { return anchor; },
    removeBoxes() { cleared++; }, buildQueueWidget() {},
    document: { createElement() { return { dataset: {}, appendChild() {}, addEventListener() {} }; } },
  });
  vm.runInContext(buttonSetup, dom);
  vm.runInContext("ensureButtons(); ensureButtons();", dom);
  assert.equal(cleared, 1, "Only the stale buttons should be replaced");
  assert.equal(inserted.dataset.ytdlInstance, "new-instance");
  console.log(folder + " passed queue restart recovery, messaging, timeout, and stale-button checks");
}
