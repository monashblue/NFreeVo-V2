# Run: python app/tests/ui_test.py  (needs playwright and chromium)
import pathlib, sys
from playwright.sync_api import sync_playwright, expect

ui = pathlib.Path(__file__).resolve().parent.parent / "ui"
mock = (pathlib.Path(__file__).parent / "mock_tauri.js").read_text()
errors = []

def run(scheme):
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_page(viewport={"width": 1200, "height": 760}, color_scheme=scheme)
        pg.on("console", lambda m: m.type == "error" and errors.append(m.text))
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.add_init_script(mock)
        pg.goto((ui / "index.html").as_uri())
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
        pg.get_by_role("button", name="kopi").click()
        pg.locator("#cd-edit").click()
        pg.get_by_label("Nama kode", exact=True).fill("kopi hitam")
        pg.get_by_label("Warna").fill("#cc3300")
        pg.get_by_role("button", name="Simpan").click()
        sw = pg.locator("#codes .item", has_text="kopi hitam").locator(".swatch")
        assert sw.evaluate("e => getComputedStyle(e).backgroundColor") == "rgb(204, 51, 0)"

        # move excludes self; delete the parent shows branch totals, cancel changes nothing
        pg.get_by_role("button", name="minuman").click()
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


        pg.screenshot(path=f"/tmp/ui_{scheme}.png")
        b.close()

for s in ("light", "dark"):
    run(s)
if errors:
    print("KONSOL ERROR:", errors); sys.exit(1)
print("UI test lulus (light dan dark), tanpa error konsol")
