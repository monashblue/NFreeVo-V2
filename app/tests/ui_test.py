# Run: python app/tests/ui_test.py  (needs playwright and chromium)
import os, pathlib, sys
from playwright.sync_api import sync_playwright, expect

ui = pathlib.Path(__file__).resolve().parent.parent / "ui"
mock = (pathlib.Path(__file__).parent / "mock_tauri.js").read_text()

def page_html():
    html = (ui / "index.html").read_text(encoding="utf-8")
    html = html.replace('<link rel="stylesheet" href="style.css">', "<style>" + (ui / "style.css").read_text(encoding="utf-8") + "</style>")
    html = html.replace("<body>", "<body><script>" + mock + "</script>", 1)
    for script in ("logic.js", "app.js", "analysis.js", "history.js", "framework.js"):
        source = (ui / script).read_text(encoding="utf-8")
        html = html.replace(f'<script src="{script}"></script>', "<script>" + source + "</script>")
    return html

errors = []

def run(scheme):
    with sync_playwright() as p:
        browser_path = os.environ.get("NFREEVO_CHROMIUM_PATH")
        b = p.chromium.launch(executable_path=browser_path) if browser_path else p.chromium.launch()
        pg = b.new_page(viewport={"width": 1200, "height": 760}, color_scheme=scheme)
        pg.on("console", lambda m: m.type == "error" and errors.append(m.text))
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.set_content(page_html())
        # one light theme whatever the system prefers, with the brand colours
        assert pg.evaluate("getComputedStyle(document.body).backgroundColor") == "rgb(244, 247, 251)"
        assert pg.evaluate("getComputedStyle(document.querySelector('.top')).backgroundColor") == "rgb(20, 73, 127)"
        assert pg.evaluate("getComputedStyle(document.querySelector('.top')).borderBottomColor") == "rgb(255, 203, 5)"
        assert pg.evaluate("getComputedStyle(document.getElementById('btn-new')).color") == "rgb(31, 36, 48)"
        # the browser context menu and the devtools shortcuts are blocked
        assert pg.evaluate("!document.dispatchEvent(new MouseEvent('contextmenu', { cancelable: true, bubbles: true }))")
        assert pg.evaluate("!document.dispatchEvent(new KeyboardEvent('keydown', { key: 'F12', cancelable: true, bubbles: true }))")
        assert pg.evaluate("!document.dispatchEvent(new KeyboardEvent('keydown', { key: 'I', ctrlKey: true, shiftKey: true, cancelable: true, bubbles: true }))")
        expect(pg.locator("#btn-props")).to_be_disabled()
        expect(pg.locator("#btn-analysis")).to_be_disabled()
        pg.get_by_role("button", name="Proyek baru").click()
        expect(pg.locator("#btn-props")).to_be_enabled()
        expect(pg.locator("#btn-analysis")).to_be_enabled()
        expect(pg.locator("#cloud-warn")).to_be_hidden()
        dlg = pg.locator("#dlg")
        calls = lambda: pg.evaluate("window.__db.calls")

        # folder tools are off until a folder is selected
        expect(pg.locator("#fo-new")).to_be_enabled()
        expect(pg.locator("#fo-del")).to_be_disabled()
        expect(pg.locator("#cd-del")).to_be_disabled()

        # CSV export: the save path comes from the dialog
        pg.locator("#ex-codes").click()
        expect(pg.locator("#msg")).to_contain_text("CSV disimpan")
        assert pg.evaluate("window.__db.exports[0].kind") == "codebook"

        # XLSX and DOCX exports reach the same save dialog with their own kind and format
        pg.locator("#ex-codes-x").click()
        expect(pg.locator("#msg")).to_contain_text("XLSX disimpan")
        pg.locator("#ex-refs-x").click()
        pg.locator("#ex-report").click()
        expect(pg.locator("#msg")).to_contain_text("Laporan DOCX disimpan")
        assert pg.evaluate("window.__db.exports.slice(1).map(e => e.kind + '.' + e.format)") == ["codebook.xlsx", "references.xlsx", "references.docx"]
        pg.evaluate("window.__db.dialogs.save = null")
        n = len(calls())
        pg.locator("#ex-report").click()
        assert len(calls()) == n
        pg.evaluate("window.__db.dialogs.save = 'C:/p/uji.qdaproj'")

        # new folder appears even though it is empty
        pg.locator("#fo-new").click()
        pg.get_by_label("Nama folder", exact=True).fill("data")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.get_by_role("button", name="Folder data, 0 dokumen")).to_be_visible()

        # open the document, move it into the folder
        pg.get_by_role("button", name="wawancara").click()
        expect(pg.locator("#stripe-controls")).to_be_visible()
        expect(pg.locator("#reader mark.multi")).to_have_count(1)
        expect(pg.locator("#stripe-gutter .stripe-segment")).to_have_count(2)
        lane_lefts = pg.locator("#stripe-gutter .stripe-segment").evaluate_all("els => els.map(e => parseFloat(e.style.left))")
        assert lane_lefts[0] < lane_lefts[1], lane_lefts
        before_stripes = pg.evaluate("window.__db.codings.map(c => ({ ...c }))")
        pg.locator("#stripe-gutter .stripe-segment").first.click()
        assert pg.evaluate("getSelection().toString()") == "kopi"
        assert pg.evaluate("window.__db.codings") == before_stripes, "stripe navigation must not mutate coding data"
        pg.get_by_role("button", name="Tampilkan semua Coding Stripes").click()
        expect(pg.locator("#stripe-gutter .stripe-segment")).to_have_count(2)
        pg.get_by_role("button", name="Filter Coding Stripes: kopi").click()
        expect(pg.locator("#stripe-gutter .stripe-segment")).to_have_count(1)
        pg.get_by_role("button", name="Tampilkan semua Coding Stripes").click()
        expect(pg.locator("#stripe-gutter .stripe-segment")).to_have_count(2)
        pg.locator("#doc-move").click()
        pg.get_by_label("Ke folder").select_option(label="data")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.get_by_role("button", name="Folder data, 1 dokumen")).to_be_visible()

        # subfolder, then deleting the parent is refused with no dialog
        pg.get_by_role("button", name="Folder data, 1 dokumen").click()
        pg.locator("#fo-new").click()
        pg.get_by_label("Nama folder", exact=True).fill("tahap 1")
        assert pg.get_by_label("Letakkan di").input_value() != "", "parent defaults to selected folder"
        pg.get_by_role("button", name="Simpan").click()
        pg.locator("#fo-del").click()
        assert not dlg.is_visible()
        expect(pg.locator("#msg")).to_contain_text("subfolder")
        assert pg.locator("#msg").get_attribute("role") == "alert"

        # move dialog excludes the folder itself and its children
        pg.locator("#fo-move").click()
        opts = pg.get_by_label("Pindahkan ke").locator("option").all_inner_texts()
        assert [o.strip() for o in opts] == ["Akar proyek"], opts
        pg.keyboard.press("Escape")
        assert not dlg.is_visible()
        assert "folder_move" not in calls()

        # delete the empty subfolder: impact first, Cancel has focus, backup path is shown
        pg.get_by_role("button", name="Folder tahap 1, 0 dokumen").click()
        pg.locator("#fo-del").click()
        expect(dlg).to_contain_text("0 dokumen di dalamnya")
        expect(pg.locator("#dlg-cancel")).to_be_focused()
        pg.get_by_role("button", name="Hapus folder", exact=True).last.click()
        expect(pg.locator("#msg")).to_contain_text("Backup:")
        assert "folder_impact" in calls()
        expect(pg.get_by_role("button", name="Folder tahap 1, 0 dokumen")).to_have_count(0)

        # edit a code: name and color
        pg.locator("#codes .item", has_text="kopi").click()
        pg.locator("#cd-edit").click()
        pg.get_by_label("Nama kode", exact=True).fill("kopi hitam")
        pg.get_by_label("Warna").fill("#cc3300")
        pg.get_by_role("button", name="Simpan").click()
        sw = pg.locator("#codes .item", has_text="kopi hitam").locator(".swatch")
        assert sw.evaluate("e => getComputedStyle(e).backgroundColor") == "rgb(204, 51, 0)"
        assert pg.locator("#stripe-gutter .stripe-segment").first.evaluate("e => getComputedStyle(e).backgroundColor") == "rgb(204, 51, 0)"

        # move excludes self; delete the parent shows branch totals, cancel changes nothing
        pg.locator("#codes .item", has_text="minuman").click()
        pg.locator("#cd-move").click()
        opts = [o.strip() for o in pg.get_by_label("Jadikan sub-kode dari").locator("option").all_inner_texts()]
        assert opts == ["Tingkat atas"], opts
        pg.get_by_role("button", name="Batal").click()
        pg.locator("#cd-del").click()
        expect(dlg).to_contain_text("2 kutipan pada 1 dokumen")
        expect(dlg).to_contain_text("Sub-kode ikut terhapus (1)")
        pg.get_by_role("button", name="Batal").click()
        assert pg.evaluate("window.__db.codes.length") == 2 and "code_delete" not in calls()

        # confirm: both codes gone, selection cleared, tools disabled again, marks removed
        pg.locator("#cd-del").click()
        pg.get_by_role("button", name="Hapus kode").click()
        expect(pg.locator("#msg")).to_contain_text("Backup:")
        assert pg.evaluate("window.__db.codes.length") == 0
        expect(pg.locator("#cd-del")).to_be_disabled()
        assert pg.locator("#reader mark").count() == 0

        # annotation: select "pahit" in the reader, add, edit, cancel delete, delete
        expect(pg.locator("#act-note")).to_be_disabled()
        pg.evaluate("""() => { const t = document.getElementById('reader').firstChild;
          const r = document.createRange(); r.setStart(t, 5); r.setEnd(t, 10);
          const s = getSelection(); s.removeAllRanges(); s.addRange(r); }""")
        expect(pg.locator("#act-note")).to_be_enabled()
        pg.locator("#act-note").click()
        expect(dlg).to_contain_text('"pahit"')
        pg.get_by_label("Isi anotasi").fill("Perlu ditelusuri")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#notes")).to_contain_text("Perlu ditelusuri")
        pg.get_by_role("button", name='Ubah anotasi pada "pahit"').click()
        pg.get_by_label("Isi anotasi").fill("Sudah ditelusuri")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#notes")).to_contain_text("Sudah ditelusuri")
        pg.get_by_role("button", name='Hapus anotasi pada "pahit"').click()
        expect(pg.locator("#dlg-cancel")).to_be_focused()
        pg.get_by_role("button", name="Batal").click()
        assert pg.evaluate("window.__db.notes.length") == 1
        pg.get_by_role("button", name='Hapus anotasi pada "pahit"').click()
        pg.get_by_role("button", name="Hapus anotasi", exact=True).last.click()
        expect(pg.locator("#msg")).to_contain_text("Backup:")
        expect(pg.locator("#notes")).to_contain_text("Belum ada anotasi")

        # memo: starts empty, links to the open document by default, edits, validates, deletes after confirm
        expect(pg.locator("#memos")).to_contain_text("Belum ada memo")
        pg.locator("#memo-new").click()
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#msg")).to_contain_text("Judul memo wajib diisi")
        pg.locator("#memo-new").click()
        pg.get_by_label("Judul memo").fill("Tema awal")
        pg.get_by_label("Isi memo").fill("Kopi muncul di dua wawancara.")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#memos")).to_contain_text("Tema awal")
        expect(pg.locator("#memos")).to_contain_text("Dokumen: wawancara")
        pg.get_by_role("button", name="Ubah memo Tema awal").click()
        expect(pg.get_by_label("Terkait dengan")).to_have_value("d:1")
        pg.get_by_label("Judul memo").fill("Tema akhir")
        pg.get_by_label("Terkait dengan").select_option("")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#memos")).to_contain_text("Tanpa kaitan")
        pg.get_by_role("button", name="Hapus memo Tema akhir").click()
        assert pg.evaluate("getComputedStyle(document.getElementById('dlg-ok')).backgroundColor") == "rgb(230, 40, 43)"
        assert pg.evaluate("getComputedStyle(document.querySelector('button[aria-label^=\"Hapus memo\"]')).borderTopColor") == "rgb(230, 40, 43)"
        pg.get_by_role("button", name="Batal").click()
        assert pg.evaluate("window.__db.memos.length") == 1
        pg.get_by_role("button", name="Hapus memo Tema akhir").click()
        pg.get_by_role("button", name="Hapus memo", exact=True).last.click()
        expect(pg.locator("#memos")).to_contain_text("Belum ada memo")

        # cases and attributes: empty states, create, assign the open document, edit values, confirm deletes
        pg.locator("#cases-panel summary").click()
        expect(pg.locator("#cases")).to_contain_text("Belum ada kasus")
        expect(pg.locator("#attrs")).to_contain_text("Belum ada atribut")
        expect(pg.locator("#doc-case")).to_be_disabled()
        pg.locator("#attr-new").click()
        dlg.get_by_label("Nama atribut").fill("Jurusan")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#attrs")).to_contain_text("Jurusan")
        pg.locator("#case-new").click()
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#msg")).to_contain_text("Nama kasus wajib diisi")
        pg.locator("#case-new").click()
        dlg.get_by_label("Nama kasus").fill("Partisipan 1")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#cases")).to_contain_text("Belum ada dokumen")
        pg.locator("#case-new").click()
        dlg.get_by_label("Nama kasus").fill("partisipan 1")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#msg")).to_contain_text("Sudah ada kasus dengan nama itu")
        expect(pg.locator("#doc-case")).to_be_enabled()
        pg.locator("#doc-case").click()
        dlg.get_by_label("Kasus", exact=True).select_option(label="Partisipan 1")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#cases")).to_contain_text("Dokumen: wawancara")
        pg.get_by_role("button", name="Ubah kasus Partisipan 1").click()
        dlg.get_by_label("Atribut Jurusan").fill("Ilmu Perpustakaan")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#cases")).to_contain_text("Jurusan: Ilmu Perpustakaan")
        pg.get_by_role("button", name="Ubah kasus Partisipan 1").click()
        dlg.get_by_label("Atribut Jurusan").fill("")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#cases")).not_to_contain_text("Jurusan:")
        pg.get_by_role("button", name="Hapus atribut Jurusan").click()
        pg.get_by_role("button", name="Batal").click()
        expect(pg.locator("#attrs")).to_contain_text("Jurusan")
        pg.get_by_role("button", name="Hapus atribut Jurusan").click()
        pg.get_by_role("button", name="Hapus atribut", exact=True).last.click()
        expect(pg.locator("#attrs")).to_contain_text("Belum ada atribut")
        pg.get_by_role("button", name="Hapus kasus Partisipan 1").click()
        pg.get_by_role("button", name="Hapus kasus", exact=True).last.click()
        expect(pg.locator("#cases")).to_contain_text("Belum ada kasus")
        assert pg.evaluate("window.__db.documents.length") == 1

        # word frequency: closed panel makes no call; opening loads; ignore a word; chip removes it
        assert "frequency" not in calls()
        pg.locator("#freq summary").click()
        expect(pg.locator("#freq-body")).to_contain_text("kopi")
        expect(pg.locator("#freq-body .freq-row").first).to_contain_text("2")
        pg.get_by_role("button", name="Abaikan kata kopi").click()
        expect(pg.locator("#freq-body")).not_to_contain_text("kopi")
        expect(pg.get_by_role("button", name="Hapus stopword kopi")).to_be_visible()
        pg.get_by_label("Stopword baru").fill("Pahit, manis")
        pg.locator("#stop-add").click()
        expect(pg.locator("#freq-body")).to_contain_text("Tidak ada kata yang dihitung")
        pg.get_by_role("button", name="Hapus stopword kopi").click()
        expect(pg.locator("#freq-body")).to_contain_text("kopi")
        pg.get_by_label("Stopword baru").fill("   ")
        pg.locator("#stop-add").click()
        expect(pg.locator("#msg")).to_contain_text("minimal satu kata")

        # project properties: dialog shows backup count, a new title reaches the header
        pg.locator("#btn-props").click()
        expect(dlg).to_contain_text("Backup tersimpan: 0, paling banyak 20")
        pg.get_by_label("Judul proyek").fill("Literasi digital")
        pg.get_by_label("Deskripsi").fill("Wawancara 2026")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#project-title")).to_have_text("Literasi digital")
        pg.locator("#btn-props").click()
        pg.get_by_label("Judul proyek").fill(" ")
        pg.get_by_role("button", name="Simpan").click()
        expect(pg.locator("#msg")).to_contain_text("Judul proyek wajib diisi")

        # an upgraded older project says so once, with the backup path
        pg.evaluate("window.__upgraded = true")
        pg.get_by_role("button", name="Proyek baru").click()
        expect(pg.locator("#msg")).to_contain_text("Proyek lama diperbarui")
        expect(pg.locator("#msg")).to_contain_text("lama.qdaproj.9.bak")
        pg.evaluate("window.__upgraded = false")

        # cloud warning shows on open, can be closed, and returns for the next project
        pg.evaluate("window.__cloud = true")
        pg.get_by_role("button", name="Proyek baru").click()
        expect(pg.locator("#cloud-warn")).to_be_visible()
        pg.get_by_role("button", name="Tutup").click()
        expect(pg.locator("#cloud-warn")).to_be_hidden()
        pg.get_by_role("button", name="Proyek baru").click()
        expect(pg.locator("#cloud-warn")).to_be_visible()

        # analysis dialog: seed two codes with codings, reload them through a snapshot
        pg.evaluate("""() => { const d = window.__db;
          d.codes = [{ id: 101, parentId: null, name: "minuman", color: "#8B7BA8", description: "" }, { id: 102, parentId: 101, name: "kopi", color: "#8B7BA8", description: "" }];
          d.codings = [{ id: 201, documentId: 1, codeId: 101, start: 0, end: 4 }, { id: 202, documentId: 1, codeId: 102, start: 5, end: 10 }]; }""")
        pg.get_by_role("button", name="Proyek baru").click()
        an = pg.locator("#an-dlg")
        pg.locator("#btn-analysis").click()
        expect(an).to_be_visible()
        expect(pg.locator("#mx-xlsx")).to_be_disabled()
        expect(pg.locator("#mx-out")).to_contain_text("Pilih Tampilkan")
        pg.locator("#mx-run").click()
        expect(pg.locator("#mx-out th", has_text="wawancara")).to_be_visible()
        expect(pg.locator("#mx-xlsx")).to_be_enabled()
        pg.locator("#mx-xlsx").click()
        assert pg.evaluate("window.__db.matrixExports.map(e => e.format + ':' + e.includeChildren)") == ["xlsx:false"]
        pg.locator("#mx-children").check()
        pg.locator("#mx-run").click()
        parent_total = pg.evaluate('''() => { const d = window.__db, ids = [101]; for (let i = 0; i < ids.length; i++) d.codes.filter(c => c.parentId === ids[i]).forEach(c => ids.push(c.id)); return String(d.codings.filter(g => ids.includes(g.codeId)).length); }''')
        expect(pg.locator("#mx-out tbody tr").first.locator("td").last).to_have_text(parent_total)
        pg.locator("#mx-csv").click()
        assert pg.evaluate("window.__db.matrixExports.map(e => e.format + ':' + e.includeChildren)")[1] == "csv:true"

        # Framework Matrix: cases x codes, cell states, source detail, export of the request on screen
        pg.evaluate("""() => { const d = window.__db; d.cases.push({ id: 301, name: 'Ada', description: '', values: [] }, { id: 302, name: 'Budi', description: '', values: [] }); d.documents[0].caseId = 301; }""")
        pg.locator("#tab-fw").click()
        expect(pg.locator("#fw-out")).to_contain_text("Pilih kode")
        expect(pg.locator("#fw-xlsx")).to_be_disabled()
        pg.locator("#fw-run").click()
        expect(pg.locator("#fw-out th", has_text="minuman")).to_be_visible()
        expect(pg.locator("#fw-out tbody tr")).to_have_count(3)
        expect(pg.locator("#fw-out tbody tr", has_text="Budi")).to_contain_text("tanpa dok.")
        first = pg.locator("#fw-out tbody tr").first
        expect(first.locator("th")).to_have_text("Ada")
        first.locator("td button").first.click()
        expect(pg.locator("#fw-detail")).to_contain_text("Ada / minuman: 1 kutipan")
        expect(pg.locator("#fw-detail .hit")).to_have_count(1)
        first.locator("td button").first.click()
        pg.locator("#fw-detail textarea").fill("Ada menyebut minuman.")
        pg.get_by_role("button", name="Simpan ringkasan").click()
        expect(pg.locator("#fw-detail")).to_contain_text("Ringkasan disimpan.")
        assert pg.evaluate("window.__db.summaries['301:101']") == "Ada menyebut minuman."
        expect(first.locator("td button.has-sum")).to_have_count(1)
        pg.locator("#fw-run").click()
        expect(pg.locator("#fw-out tbody tr").first.locator("td button.has-sum")).to_have_count(1)
        pg.locator("#fw-out tbody tr").first.locator("td button").nth(1).click()
        pg.locator("#fw-detail textarea").evaluate("e => { e.removeAttribute('maxlength'); }")
        pg.locator("#fw-detail textarea").fill("x" * 5001)
        pg.get_by_role("button", name="Simpan ringkasan").click()
        expect(pg.locator("#an-msg")).to_contain_text("terlalu panjang")
        pg.locator("#fw-run").click()
        pg.locator("#fw-xlsx").click()
        assert pg.evaluate("window.__db.frameworkExports.map(e => e.format + ':' + e.request.codeIds.join('+'))") == ["xlsx:101+102"]
        for box in pg.locator("#fw-codes input").all():
            box.uncheck()
        pg.locator("#fw-run").click()
        expect(pg.locator("#an-msg")).to_contain_text("Pilih minimal satu kode")
        pg.locator("#fw-codes input").first.check()
        pg.locator("#fw-unassigned").uncheck()
        pg.locator("#fw-run").click()
        expect(pg.locator("#fw-out tbody tr")).to_have_count(2)

        # Windowed Framework Matrix (>200 rows): keyboard navigation reaches rows beyond the initial window
        pg.evaluate("""() => { const d = window.__db; for (let i = 1; i <= 250; i++) d.cases.push({ id: 400 + i, name: 'Kasus ' + String(i).padStart(3, '0'), description: '', values: [] }); }""")
        pg.locator("#fw-unassigned").check()
        pg.locator("#fw-run").click()
        expect(pg.locator("#fw-out table")).to_have_attribute("aria-rowcount", "254")
        assert pg.locator("#fw-out tbody tr[data-r]").count() < 100
        pg.locator("#fw-out tbody tr[data-r='0'] button[data-c='0']").focus()
        pg.keyboard.press("PageDown")
        pg.keyboard.press("ArrowDown")
        r_mid = pg.evaluate("Number(document.activeElement.closest('tr').dataset.r)")
        assert r_mid > 1, r_mid
        pg.keyboard.press("Control+End")
        r_end = pg.evaluate("Number(document.activeElement.closest('tr').dataset.r)")
        assert r_end == 252, r_end
        pg.keyboard.press("ArrowUp")
        r_prev = pg.evaluate("Number(document.activeElement.closest('tr').dataset.r)")
        assert r_prev == 251, r_prev
        pg.keyboard.press("Control+Home")
        r_home = pg.evaluate("Number(document.activeElement.closest('tr').dataset.r)")
        assert r_home == 0, r_home

        pg.evaluate("() => { const d = window.__db; d.cases = d.cases.filter(c => c.id < 301); delete d.documents[0].caseId; d.summaries = {}; }")

        pg.locator("#tab-query").click()
        expect(pg.locator("#pane-query")).to_be_visible()
        expect(pg.locator("#pane-matrix")).to_be_hidden()
        expect(pg.locator("#q-dist-wrap")).to_be_hidden()
        pg.locator("#q-op").select_option("near")
        expect(pg.locator("#q-dist-wrap")).to_be_visible()
        cid = pg.evaluate("window.__db.codings[0] && window.__db.codings[0].codeId")
        assert cid is not None
        pg.locator("#q-a").select_option(str(cid))
        pg.locator("#q-b").select_option(str(cid))
        pg.locator("#q-run").click()
        expect(pg.locator("#q-out .hit").first).to_be_visible()
        pg.locator("#q-op").select_option("without")
        pg.locator("#q-run").click()
        expect(pg.locator("#q-out")).to_contain_text("Tidak ada kutipan yang cocok")
        pg.locator("#q-op").select_option("near")
        pg.locator("#q-run").click()
        pg.locator("#q-out .hit").first.click()
        expect(an).to_be_hidden()

        pg.locator("#btn-analysis").click()
        pg.locator("#tab-tree").click()
        pg.locator("#t-form button[type=submit]").click()
        expect(pg.locator("#t-out")).to_contain_text("Ketik satu kata dulu")
        pg.locator("#t-word").fill("kopi pahit")
        pg.locator("#t-form button[type=submit]").click()
        expect(pg.locator("#an-msg")).to_contain_text("Masukkan satu kata saja")
        pg.locator("#t-word").fill("kopi")
        pg.locator("#t-form button[type=submit]").click()
        expect(pg.locator("#an-msg")).to_be_hidden()
        expect(pg.locator("#t-out")).to_contain_text("muncul 2 kali")
        expect(pg.locator("#t-out")).to_contain_text("pahit")
        pg.locator("#t-word").fill("zzz")
        pg.locator("#t-form button[type=submit]").click()
        expect(pg.locator("#t-out")).to_contain_text("tidak ditemukan")
        pg.locator("#an-close").click()
        expect(an).to_be_hidden()

        # Coding Stripes: Unicode, overlapping codes, long multiline ranges, resize and empty state.
        pg.evaluate("""() => {
          const d = window.__db;
          d.text = "😀Cafe\u0301 — 咖啡\\n" + Array.from({length: 60}, (_, i) => `baris ${i + 1}: catatan penelitian dan konteks`).join("\\n");
          const a = d.text.indexOf("Cafe\u0301"), b = a + "Cafe\u0301".length;
          const c = d.text.indexOf("咖啡");
          d.codes = [
            { id: 101, parentId: null, name: "Tema", color: "#8B7BA8", description: "" },
            { id: 102, parentId: 101, name: "Subtema", color: "#8B7BA8", description: "" },
            { id: 103, parentId: null, name: "Tanpa warna", color: "", description: "" }
          ];
          const noColorStart = d.text.indexOf("baris 10");
          d.codings = [
            { id: 201, documentId: 1, codeId: 101, start: a, end: b },
            { id: 202, documentId: 1, codeId: 102, start: a, end: b },
            { id: 203, documentId: 1, codeId: 102, start: c, end: d.text.length },
            { id: 204, documentId: 1, codeId: 103, start: noColorStart, end: noColorStart + 7 }
          ];
        }""")
        pg.get_by_role("button", name="Proyek baru").click()
        pg.get_by_role("button", name="wawancara").click()
        expect(pg.locator("#reader mark.multi")).to_have_count(2)
        assert pg.locator("#stripe-gutter .stripe-segment").count() >= 4
        no_color_stripe = pg.locator('#stripe-gutter .stripe-segment[aria-label^="Buka kutipan kode Tanpa warna"]')
        assert no_color_stripe.first.evaluate("e => getComputedStyle(e).backgroundColor") == "rgb(139, 123, 168)"
        stripe_positions = pg.locator("#stripe-gutter .stripe-segment").evaluate_all("els => els.map(e => [parseFloat(e.style.top), parseFloat(e.style.height)])")
        assert all(top >= 0 and height > 0 for top, height in stripe_positions), stripe_positions[:5]
        first_stripe = pg.locator("#stripe-gutter .stripe-segment").first
        first_stripe.click()
        assert pg.evaluate("getSelection().toString()") == "Cafe\u0301"
        pg.get_by_role("button", name="Tampilkan semua Coding Stripes").click()
        pg.set_viewport_size({"width": 980, "height": 760})
        pg.wait_for_timeout(100)
        assert pg.locator("#stripe-gutter .stripe-segment").count() >= 4
        alignment_error = pg.evaluate("""() => {
          const d = window.__db, r = document.getElementById('reader');
          const nodes = [], w = document.createTreeWalker(r, NodeFilter.SHOW_TEXT);
          while (w.nextNode()) nodes.push(w.currentNode);
          const lengths = nodes.map(n => n.data.length);
          const a = NFV.locate(lengths, d.codings[0].start), b = NFV.locate(lengths, d.codings[0].end);
          const range = document.createRange(); range.setStart(nodes[a.index], a.offset); range.setEnd(nodes[b.index], b.offset);
          const textRect = range.getClientRects()[0], stripeRect = document.querySelector('#stripe-gutter .stripe-segment').getBoundingClientRect();
          return Math.abs(textRect.top - stripeRect.top);
        }""")
        assert alignment_error <= 2, alignment_error
        # M2: klik stripe memuat konteks kutipan tanpa mengubah coding
        coding_before = pg.evaluate("JSON.stringify(window.__db.codings)")
        pg.locator("#stripe-gutter .stripe-segment").first.click()
        first_quote = pg.evaluate("(() => { const g = window.__db.codings[0]; return window.__db.text.slice(g.start, g.end); })()")
        expect(pg.locator("#ctx .ctx-quote")).to_have_text(first_quote)
        expect(pg.locator("#ctx")).to_contain_text("Sumber: Wawancara 1 / wawancara")
        expect(pg.locator("#ctx")).to_contain_text("Kode pada rentang ini")
        assert pg.evaluate("JSON.stringify(window.__db.codings)") == coding_before
        pg.evaluate("(() => { const g = window.__db.codings[0]; window.__db.notes.push({ id: 900, start: g.start, end: g.end, body: 'catatan konteks' }); })()")
        pg.locator("#stripe-gutter .stripe-segment").first.click()
        expect(pg.locator("#ctx")).to_contain_text("catatan konteks")

        # M2: riwayat penelitian
        pg.evaluate("""() => { window.__db.events = [
          { id: 1, at: '2026-12-07 08:00:00.000', kind: 'history.start', objectType: 'project', objectId: null, label: '', summary: 'Pencatatan riwayat dimulai.', documentId: null, codeId: null, start: null, end: null, documentExists: false, codeExists: false },
          { id: 2, at: '2026-12-07 08:05:00.000', kind: 'coding.add', objectType: 'coding', objectId: null, label: 'kopi', summary: 'Kode kopi diberikan.', documentId: 1, codeId: 1, start: window.__db.codings[0].start, end: window.__db.codings[0].end, documentExists: true, codeExists: true },
          { id: 3, at: '2026-12-07 08:06:00.000', kind: 'code.delete', objectType: 'code', objectId: 9, label: 'lama', summary: 'Kode dihapus.', documentId: null, codeId: 9, start: null, end: null, documentExists: false, codeExists: false },
        ]; }""")
        hist = pg.locator("#hist-dlg")
        pg.locator("#btn-history").click()
        expect(hist).to_be_visible()
        expect(pg.locator("#hist-list .hist-row")).to_have_count(3)
        expect(pg.locator("#hist-list .hist-row").first).to_contain_text("Kode dihapus")
        expect(pg.locator("#hist-list .hist-row").first).to_contain_text("sudah dihapus")
        expect(pg.locator("#hist-list .hist-row").first.get_by_role("button")).to_have_count(0)
        pg.locator("#hist-type").select_option("coding")
        expect(pg.locator("#hist-list .hist-row")).to_have_count(1)
        expect(pg.locator("#hist-kind option")).to_have_count(4)
        pg.locator("#hist-text").fill("tidak ada")
        pg.locator("#hist-form button[type=submit]").click()
        expect(pg.locator("#hist-list")).to_contain_text("Tidak ada aktivitas yang cocok")
        pg.locator("#hist-text").fill("")
        pg.locator("#hist-form button[type=submit]").click()
        pg.locator("#hist-list").get_by_role("button", name="Buka kutipan").click()
        expect(hist).to_be_hidden()
        expect(pg.locator("#ctx .ctx-quote")).to_have_text(first_quote)
        assert pg.evaluate("window.getSelection().toString()") == first_quote
        pg.evaluate("window.__db.codings = []")
        pg.get_by_role("button", name="wawancara").click()
        expect(pg.locator("#stripe-gutter")).to_contain_text("Belum ada coding")
        expect(pg.locator("#stripe-gutter .stripe-segment")).to_have_count(0)

        pg.screenshot(path=f"/tmp/ui_{scheme}.png")
        b.close()

for s in ("light", "dark"):
    run(s)
if errors:
    print("KONSOL ERROR:", errors); sys.exit(1)
print("UI test lulus (light dan dark), tanpa error konsol")
