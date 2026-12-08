// Real-app E2E and WebView2 benchmark for NFreeVo on Windows.
// Drives the compiled Tauri binary via WebView2 CDP with real Rust/SQLite commands
// (only dialog.open/dialog.save return automated paths instead of OS file pickers).
//
// Run:
//   node app/tests/e2e_tauri.mjs                   # self-contained E2E (250+ cases, upgrade, summary, export, keyboard)
//   node app/tests/e2e_tauri.mjs --bench <file>    # benchmark Framework Matrix in WebView2 on a copy of <file>

import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const defaultExe = path.join(root, "app/src-tauri/target/release/nfreevo-app.exe");
const appExe = process.env.NFREEVO_APP_EXE || defaultExe;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

if (!fs.existsSync(appExe)) {
  console.error(`Binary Tauri tidak ditemukan di ${appExe}. Jalankan 'cargo tauri build --no-bundle' di app/.`);
  process.exit(1);
}

class CDP {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.id = 0;
    this.pending = new Map();
    this.errors = [];
    this.ready = new Promise((res, rej) => {
      this.ws.onopen = res;
      this.ws.onerror = rej;
    });
    this.ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id) {
        const p = this.pending.get(msg.id);
        if (p) {
          this.pending.delete(msg.id);
          if (msg.error) p.rej(new Error(JSON.stringify(msg.error)));
          else p.res(msg.result);
        }
      } else if (msg.method === "Runtime.exceptionThrown") {
        this.errors.push(JSON.stringify(msg.params.exceptionDetails));
      } else if (msg.method === "Log.entryAdded" && msg.params?.entry?.level === "error") {
        this.errors.push(msg.params.entry.text);
      }
    };
  }
  send(method, params = {}) {
    const id = ++this.id;
    return new Promise((res, rej) => {
      this.pending.set(id, { res, rej });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression) {
    const r = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (r.exceptionDetails) {
      throw new Error("JS exception: " + JSON.stringify(r.exceptionDetails));
    }
    return r.result ? r.result.value : undefined;
  }
  close() {
    this.ws.close();
  }
}

async function launchAndConnect(port, openPath, savePath) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "nfreevo-wv2-"));
  const proc = spawn(appExe, [], {
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: userDataDir,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
    stdio: "ignore",
  });

  let page;
  for (let i = 0; i < 60; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json`);
      const list = await res.json();
      page = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl && t.url && t.url !== "about:blank");
      if (page) break;
    } catch {}
    await sleep(250);
  }
  if (!page) {
    proc.kill();
    throw new Error("WebView2 CDP target tidak muncul");
  }
  const cdp = new CDP(page.webSocketDebuggerUrl);
  await cdp.ready;
  await cdp.send("Page.enable");
  await cdp.send("Runtime.enable");
  await cdp.send("Log.enable");

  await cdp.send("Page.addScriptToEvaluateOnNewDocument", {
    source: `(() => {
      window.__e2eHooked = true;
      window.__e2eOpenPath = ${JSON.stringify(openPath)};
      window.__e2eSavePath = ${JSON.stringify(savePath)};
      let nfv;
      Object.defineProperty(window, "NFV", {
        configurable: true,
        get() { return nfv; },
        set(v) {
          nfv = v;
          if (window.__TAURI__ && window.__TAURI__.dialog) {
            window.__TAURI__.dialog.open = async () => window.__e2eOpenPath;
            window.__TAURI__.dialog.save = async () => window.__e2eSavePath;
          }
        }
      });
    })();`,
  });
  await cdp.send("Page.reload");
  for (let i = 0; i < 60; i++) {
    try {
      const ok = await cdp.eval("Boolean(window.__e2eHooked && window.NFV_UI && document.getElementById('btn-open'))");
      if (ok) break;
    } catch {}
    await sleep(200);
  }
  return {
    cdp,
    cleanup: async () => {
      try { cdp.close(); } catch {}
      try { proc.kill(); } catch {}
      await sleep(400);
      try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
    },
  };
}

async function waitFor(cdp, expr, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await cdp.eval(expr)) return;
    await sleep(100);
  }
  throw new Error("Timeout menunggu kondisi: " + expr);
}

async function measureFramework(cdp) {
  await cdp.eval("document.getElementById('btn-analysis').click(); document.getElementById('tab-fw').click();");
  const firstMs = await cdp.eval(`new Promise(res => {
    const t0 = performance.now();
    document.getElementById('fw-run').click();
    const iv = setInterval(() => {
      if (document.querySelectorAll('#fw-out tbody tr').length) {
        clearInterval(iv);
        requestAnimationFrame(() => requestAnimationFrame(() => res(performance.now() - t0)));
      }
    }, 5);
  })`);

  const metrics = await cdp.eval(`new Promise(res => {
    const box = document.getElementById('fw-out');
    const maxScroll = Math.max(0, box.scrollHeight - box.clientHeight);
    const runScroll = () => {
      const rows = document.querySelectorAll('#fw-out tbody tr[data-r]');
      const nodes = document.querySelectorAll('#fw-out *').length;
      const ariaRows = Number(document.querySelector('#fw-out table')?.getAttribute('aria-rowcount') || 1) - 1;
      const colCount = document.querySelectorAll('#fw-out thead th').length;
      res({ rowsDom: rows.length, totalRows: ariaRows, colCount, nodes, maxScroll });
    };
    if (maxScroll <= 0) return runScroll();
    const targets = Array.from({ length: 30 }, (_, k) => Math.floor(((k * 7919) % 1000) / 1000 * maxScroll));
    targets.push(maxScroll);
    const times = [];
    let i = 0;
    const next = () => {
      if (i >= targets.length) {
        const rows = document.querySelectorAll('#fw-out tbody tr[data-r]');
        const nodes = document.querySelectorAll('#fw-out *').length;
        const ariaRows = Number(document.querySelector('#fw-out table')?.getAttribute('aria-rowcount') || 1) - 1;
        const colCount = document.querySelectorAll('#fw-out thead th').length;
        const avg = times.reduce((a, b) => a + b, 0) / times.length;
        const max = Math.max(...times);
        return res({ rowsDom: rows.length, totalRows: ariaRows, colCount, nodes, maxScroll, scrollAvgMs: avg, scrollMaxMs: max });
      }
      const t0 = performance.now();
      box.scrollTop = targets[i++];
      requestAnimationFrame(() => requestAnimationFrame(() => { times.push(performance.now() - t0); next(); }));
    };
    next();
  })`);

  // Test keyboard navigation from row 0 to bottom row and back
  await cdp.eval(`(() => {
    const box = document.getElementById('fw-out');
    box.scrollTop = 0;
  })()`);
  await sleep(100);
  await cdp.eval("document.querySelector('#fw-out tbody tr[data-r=\"0\"] button[data-c], #fw-out tbody tr[data-r=\"0\"] th')?.focus()");
  const vk = { End: 35, Home: 36, PageUp: 33, PageDown: 34, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 };
  const sendKey = async (key, modifiers = 0) => {
    const windowsVirtualKeyCode = vk[key] || 0;
    await cdp.send("Input.dispatchKeyEvent", { type: "keyDown", key, code: key, windowsVirtualKeyCode, modifiers });
    await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key, code: key, windowsVirtualKeyCode, modifiers });
  };
  await sendKey("End", 2); // Ctrl+End -> last row
  const kbEndRow = await cdp.eval("Number(document.activeElement?.closest('tr[data-r]')?.dataset.r ?? -1)");
  const kbEndName = await cdp.eval("document.activeElement?.closest('tr[data-r]')?.querySelector('th')?.textContent || ''");
  await sendKey("Home", 2); // Ctrl+Home -> row 0
  const kbHomeRow = await cdp.eval("Number(document.activeElement?.closest('tr[data-r]')?.dataset.r ?? -1)");

  // Click a non-disabled cell in the currently visible rows
  await cdp.eval("document.querySelector('#fw-out tbody td button:not([disabled])')?.click()");
  await waitFor(cdp, "Boolean(document.querySelector('#fw-detail h3'))");
  const detailHeading = await cdp.eval("document.querySelector('#fw-detail h3').textContent");

  return { firstMs, ...metrics, kbEndRow, kbEndName, kbHomeRow, detailHeading };
}

const args = process.argv.slice(2);
if (args[0] === "--bench" && args[1]) {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "nfreevo-bench-"));
  const copyPath = path.join(tmpDir, path.basename(args[1]));
  const csvPath = path.join(tmpDir, "out.csv");
  fs.copyFileSync(args[1], copyPath);
  const { cdp, cleanup } = await launchAndConnect(9224, copyPath, csvPath);
  try {
    await cdp.eval("document.getElementById('btn-open').click(); true;");
    await waitFor(cdp, "!document.getElementById('btn-analysis').disabled", 30000);
    await cdp.eval("document.getElementById('btn-history').click()");
    await waitFor(cdp, "document.querySelectorAll('#hist-list .hist-row').length > 0");
    const histRows = await cdp.eval("document.querySelectorAll('#hist-list .hist-row').length");
    await cdp.eval("document.getElementById('hist-close').click()");
    const m = await measureFramework(cdp);
    console.log(JSON.stringify({ file: path.basename(args[1]), histRows, ...m, errors: cdp.errors }, null, 2));
    if (cdp.errors.length) process.exitCode = 1;
  } finally {
    await cleanup();
    try { fs.rmSync(tmpDir, { recursive: true, force: true }); } catch {}
  }
} else {
  // Self-contained real-app E2E test: create a project, seed 250 cases + document + codes via real Tauri commands,
  // test Riwayat, Framework Matrix windowing, keyboard navigation to row 250, framework_cell, summary save, and CSV export.
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "nfreevo-e2e-"));
  const projPath = path.join(tmpDir, "uji_e2e.qdaproj");
  const csvPath = path.join(tmpDir, "framework.csv");
  const { cdp, cleanup } = await launchAndConnect(9223, projPath, projPath);
  try {
    // 1. Create new project via real #btn-new
    await cdp.eval("document.getElementById('btn-new').click(); true;");
    await waitFor(cdp, "!document.getElementById('btn-analysis').disabled");

    // 2. Seed real SQLite data via real Tauri commands (no mocks!)
    const txtPath = path.join(tmpDir, "wawancara.txt");
    fs.writeFileSync(txtPath, "😀 kopi pahit dan teh manis untuk penelitian.", "utf8");
    await cdp.eval(`(async () => {
      const inv = window.__TAURI__.core.invoke;
      const docId = await inv('import_file', { path: ${JSON.stringify(txtPath)} });
      const parentId = await inv('new_code', { name: 'minuman', parentId: null });
      const childId = await inv('new_code', { name: 'kopi', parentId });
      await inv('code_selection', { documentId: docId, codeId: childId, start: 3, end: 7 });
      let firstCaseId = null;
      for (let i = 1; i <= 250; i++) {
        const cid = await inv('case_new', { name: 'Kasus ' + String(i).padStart(3, '0'), description: '' });
        if (i === 1) firstCaseId = cid;
      }
      await inv('case_assign', { documentId: docId, caseId: firstCaseId });
      return true;
    })()`);

    // Reopen the project via real #btn-open to verify persistence and reload UI snapshot
    await cdp.eval("document.getElementById('btn-open').click(); true;");
    await waitFor(cdp, "document.querySelectorAll('#codes .item').length === 2");

    // 3. Check Riwayat modal
    await cdp.eval("document.getElementById('btn-history').click()");
    await waitFor(cdp, "document.querySelectorAll('#hist-list .hist-row').length > 0");
    const histCount = await cdp.eval("document.querySelectorAll('#hist-list .hist-row').length");
    await cdp.eval("document.getElementById('hist-close').click()");

    // 4. Open Framework Matrix (250 cases -> windowed), enable includeChildren, run
    await cdp.eval("document.getElementById('btn-analysis').click(); document.getElementById('tab-fw').click();");
    await cdp.eval("document.getElementById('fw-children').checked = true;");
    const res = await measureFramework(cdp);

    if (res.totalRows !== 251) throw new Error(`Expected 251 rows (250 + unassigned), got ${res.totalRows}`);
    if (res.rowsDom >= 200) throw new Error(`Expected windowed DOM rows < 200, got ${res.rowsDom}`);
    if (res.kbEndRow !== 250) throw new Error(`Ctrl+End failed to reach row 250, reached ${res.kbEndRow}`);
    if (res.kbHomeRow !== 0) throw new Error(`Ctrl+Home failed to return to row 0, reached ${res.kbHomeRow}`);
    if (!res.detailHeading.includes("1 kutipan")) throw new Error(`Unexpected cell detail: ${res.detailHeading}`);

    // 5. Save summary on row 0, col 0 via real UI
    await cdp.eval(`(() => {
      const area = document.querySelector('#fw-detail textarea');
      area.value = 'Ringkasan nyata WebView2';
      document.querySelector('#fw-detail button.primary').click();
    })()`);
    await waitFor(cdp, "document.querySelector('#fw-detail .hint')?.textContent.includes('disimpan')");

    // 6. Export CSV via real #fw-csv
    await cdp.eval(`window.__e2eSavePath = ${JSON.stringify(csvPath)}; document.getElementById('fw-csv').click();`);
    await waitFor(cdp, "document.querySelector('#fw-out .hint')?.textContent.includes('Matriks disimpan')");
    const csvText = fs.readFileSync(csvPath, "utf8");
    if (!csvText.includes("kopi [wawancara, karakter 2-6]") || !csvText.includes("[Ringkasan] Ringkasan nyata WebView2")) {
      throw new Error("Isi ekspor CSV tidak sesuai: " + csvText.slice(0, 300));
    }

    if (cdp.errors.length) throw new Error("Console/runtime errors: " + cdp.errors.join("; "));
    console.log("Real-app WebView2 E2E lulus:", JSON.stringify({ histCount, ...res }));
  } finally {
    await cleanup();
    try { fs.rmSync(tmpDir, { recursive: true, force: true }); } catch {}
  }
}
