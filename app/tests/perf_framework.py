# Mengukur render Framework Matrix pada matriks besar dengan CPU diperlambat lewat CDP.
# WebView2 berbasis mesin Chromium, jadi ini pendekatan dan bukan pengganti uji di Windows.
# Run: python app/tests/perf_framework.py [kasus=1000] [kode=60]
import json, os, pathlib, sys
from playwright.sync_api import sync_playwright, expect

ui = pathlib.Path(__file__).resolve().parent.parent / "ui"
mock = (pathlib.Path(__file__).parent / "mock_tauri.js").read_text()
CASES = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
CODES = int(sys.argv[2]) if len(sys.argv) > 2 else 60

QUOTE = ("Saya merasa informasi tentang kesehatan reproduksi sulit dicari di sekolah dan di rumah 😀 "
         "sehingga saya bertanya kepada teman sebaya. ") * 2  # sekitar 200 karakter

def payload():
    cols = [{"codeId": 1000 + c, "path": f"Tema {c} / Sub kode {c}"} for c in range(CODES)]
    rows = []
    for r in range(CASES):
        cells = []
        total = 0
        for c in range(CODES):
            k = (r + c) % 4  # 0 sampai 3 kutipan, rata-rata 1,5
            total += k
            cells.append({"state": "filled" if k else "empty", "count": k, "hasSummary": (r * c) % 17 == 0})
        rows.append({"caseId": r + 1, "name": f"Informan {r + 1}", "documents": 2, "total": total, "cells": cells})
    rows.append({"caseId": None, "name": "(Tanpa kasus)", "documents": 0, "total": 0, "cells": [{"state": "noDocuments", "count": 0, "hasSummary": False} for _ in cols]})
    return {"columns": cols, "rows": rows}

def cell_detail(case_id, code_id):
    if case_id is None:
        return {"state": "noDocuments", "summary": None, "excerpts": []}
    r = case_id - 1
    c = code_id - 1000
    k = (r + c) % 4
    ex = [{"codingId": r * CODES + c * 10 + i + 1, "codeId": code_id, "documentId": r + 1,
           "documentName": f"Wawancara {r + 1}", "quote": QUOTE, "start": 10, "end": 10 + len(QUOTE)} for i in range(k)]
    return {"state": "filled" if ex else "empty", "summary": "ringkasan" if (r * c) % 17 == 0 else None, "excerpts": ex}

def page_html(data_json):
    html = (ui / "index.html").read_text(encoding="utf-8")
    html = html.replace('<link rel="stylesheet" href="style.css">', "<style>" + (ui / "style.css").read_text(encoding="utf-8") + "</style>")
    # invoke diganti sebelum framework.js memuatnya, supaya waktu mock tidak ikut terhitung
    sample_cell = json.dumps(cell_detail(CASES, 1000))
    hook = ("<script>" + mock + "</script><script>(() => { const core = window.__TAURI__.core, real = core.invoke; "
            "const data = JSON.parse(" + json.dumps(data_json) + "); "
            "const cellSample = " + sample_cell + "; "
            "core.invoke = async (cmd, a) => cmd === 'framework' ? data : cmd === 'framework_cell' ? { ...cellSample, excerpts: cellSample.excerpts.map(e => ({ ...e, documentName: 'Wawancara ' + (a.caseId || 0) })) } : real(cmd, a); })();</script>")
    html = html.replace("<body>", "<body>" + hook, 1)
    for s in ("logic.js", "app.js", "analysis.js", "history.js", "framework.js"):
        html = html.replace(f'<script src="{s}"></script>', "<script>" + (ui / s).read_text(encoding="utf-8") + "</script>")
    return html

data = payload()
raw = json.dumps(data)
print(f"Matriks {CASES} kasus x {CODES} kode, payload JSON {len(raw) / 1e6:.1f} MB")

with sync_playwright() as p:
    path = os.environ.get("NFREEVO_CHROMIUM_PATH")
    b = p.chromium.launch(executable_path=path) if path else p.chromium.launch()
    for rate in (1, 4, 6):
        pg = b.new_page(viewport={"width": 1200, "height": 760})
        errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        cdp = pg.context.new_cdp_session(pg)
        cdp.send("Emulation.setCPUThrottlingRate", {"rate": rate})
        pg.set_content(page_html(raw))
        pg.get_by_role("button", name="Proyek baru").click()
        pg.evaluate(f"() => {{ const d = window.__db; for (let c = 0; c < {CODES}; c++) d.codes.push({{ id: 1000 + c, parentId: null, name: 'Tema ' + c, color: '#336699', description: '' }}); }}")
        pg.locator("#btn-analysis").click()
        pg.locator("#tab-fw").click()
        t = pg.evaluate("""() => new Promise(res => {
            const t0 = performance.now();
            document.getElementById('fw-run').click();
            const iv = setInterval(() => {
                if (document.querySelectorAll('#fw-out tbody tr').length) {
                    clearInterval(iv);
                    requestAnimationFrame(() => requestAnimationFrame(() => res(performance.now() - t0)));
                }
            }, 5);
        })""")
        rows0 = pg.locator("#fw-out tbody tr[data-r]").count()
        # lompat ke 30 posisi acak dan ke dasar tabel, ukur waktu sampai baris yang benar tampil
        scroll = pg.evaluate("""() => new Promise(res => {
            const box = document.getElementById('fw-out'); const times = []; let i = 0;
            const targets = Array.from({ length: 30 }, (_, k) => Math.floor(((k * 7919) % 1000) / 1000 * (box.scrollHeight - box.clientHeight)));
            targets.push(box.scrollHeight);
            const next = () => {
                if (i >= targets.length) return res(times);
                const t0 = performance.now(); box.scrollTop = targets[i++];
                requestAnimationFrame(() => requestAnimationFrame(() => { times.push(performance.now() - t0); next(); }));
            };
            next();
        })""")
        rows_now = pg.locator("#fw-out tbody tr[data-r]")
        assert rows_now.last.locator("th").inner_text() == "(Tanpa kasus)", "dasar tabel tidak tercapai"
        last = rows_now.nth(rows_now.count() - 2)  # baris (Tanpa kasus) tidak punya tombol
        last_name = last.locator("th").inner_text()
        # klik sel di baris terakhir yang tampil harus membuka rincian untuk baris itu
        last.locator("td button:not([disabled])").first.click()
        expect(pg.locator("#fw-detail h3")).to_contain_text(last_name)
        detail = pg.locator("#fw-detail h3").inner_text()
        ok = last_name in detail
        nodes = pg.evaluate("document.querySelectorAll('#fw-out *').length")
        mx, avg = max(scroll), sum(scroll) / len(scroll)
        print(f"CPU {rate}x: tabel pertama {t:6.0f} ms | lompat gulir rata-rata {avg:5.0f} ms, terlama {mx:5.0f} ms | {nodes} node DOM | baris dasar '{last_name}' | klik cocok: {ok} | galat: {errs or 'tidak ada'}")
        pg.close()
    b.close()
