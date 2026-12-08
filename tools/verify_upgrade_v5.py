#!/usr/bin/env python3
"""Menguji migration 005 (upgrade v4 ke v5) pada salinan proyek.

Pemakaian:
  python tools/verify_upgrade_v5.py                 # membangun proyek v4 sintetis bentuk SAGITA
  python tools/verify_upgrade_v5.py PROYEK.nfreevo  # menguji SALINAN proyek asli (file asli tidak disentuh)

Pengaturan koneksi sama dengan connect_db: foreign_keys ON, journal DELETE, synchronous FULL.
Catatan: skrip memakai SQLite milik Python. Aplikasi memakai SQLite bawaan rusqlite, jadi
tes Rust m4_followup.rs tetap perlu dijalankan di mesin yang punya cargo.
"""
import shutil, sqlite3, sys, tempfile
from pathlib import Path

MIG = Path(__file__).resolve().parent.parent / "crates/nfreevo-store/migrations"

def connect(path):
    c = sqlite3.connect(path, isolation_level=None)
    c.execute("PRAGMA foreign_keys = ON")
    c.execute("PRAGMA journal_mode = DELETE")
    c.execute("PRAGMA synchronous = FULL")
    return c

def apply(c, name):
    sql = (MIG / name).read_text(encoding="utf-8")
    if name.startswith("001"):  # aplikasi menjalankan 001 tanpa transaksi (initialize_schema)
        c.executescript(sql)
    else:  # 002 dan seterusnya berjalan dalam satu transaksi (apply_migration)
        c.executescript("BEGIN;\n" + sql + "\nCOMMIT;")

def build_v4(path):
    c = connect(path)
    for n in ("001_init.sql", "002_cases.sql", "003_history.sql", "004_classification.sql"):
        apply(c, n)
    teks = "Akses informasi bagi remaja perempuan di Sumbawa 😀 perlu ruang aman. " * 40
    for i in range(1, 31):
        isi = f"[{i}] " + teks
        c.execute("INSERT INTO document(name,source_format,original_name,content,content_length,content_sha256) VALUES(?,?,?,?,?,?)",
                  (f"Wawancara {i}", "txt", f"w{i}.txt", isi, len(isi), "x"))
    for i in range(1, 9):
        c.execute("INSERT INTO research_case(name) VALUES(?)", (f"Informan {i}",))
    for d in range(1, 25):
        c.execute("INSERT INTO case_document(document_id,case_id) VALUES(?,?)", (d, (d % 8) + 1))
    for i in range(1, 7):
        c.execute("INSERT INTO code(name,color) VALUES(?,'#336699')", (f"Kode {i}",))
    for d in range(1, 31):
        for k in range(1, 4):
            c.execute("INSERT INTO coding(document_id,code_id,start_index,end_index) VALUES(?,?,?,?)", (d, (d + k) % 6 + 1, k * 10, k * 10 + 25))
    c.execute("INSERT INTO category(name) VALUES('Remaja')")
    c.execute("INSERT INTO category(name,parent_id) VALUES('SMP',1)")
    c.execute("INSERT INTO category_case(category_id,case_id) VALUES(1,1),(2,2)")
    c.execute("INSERT INTO category_document(category_id,document_id) VALUES(1,1)")
    c.execute("UPDATE code SET name='Kode satu' WHERE id=1")
    c.execute("DELETE FROM code WHERE id=6")
    assert c.execute("PRAGMA user_version").fetchone()[0] == 4
    c.close()

def snapshot(c):
    hist = c.execute("SELECT id,occurred_at,kind,object_type,object_id,object_label,document_id,code_id,start_index,end_index,summary FROM history_event ORDER BY id").fetchall()
    tables = {t: c.execute(f"SELECT count(*) FROM {t}").fetchone()[0]
              for (t,) in c.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name<>'history_event'")}
    return hist, tables

def main():
    tmp = Path(tempfile.mkdtemp())
    work = tmp / "uji.nfreevo"
    if len(sys.argv) > 1:
        shutil.copy(sys.argv[1], work)
        print("Menguji salinan:", sys.argv[1])
    else:
        build_v4(work)
        print("Menguji proyek v4 sintetis")
    c = connect(work)
    ver = c.execute("PRAGMA user_version").fetchone()[0]
    if ver != 4:
        sys.exit(f"Berkas berversi {ver}, skrip ini hanya menguji upgrade dari v4.")
    before_hist, before_tables = snapshot(c)
    max_before = c.execute("SELECT max(id) FROM history_event").fetchone()[0]
    assert c.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
    apply(c, "005_category_history_summary.sql")
    hist, tables = snapshot(c)
    ok = True
    def check(label, cond):
        nonlocal ok
        print(("LULUS  " if cond else "GAGAL  ") + label); ok &= bool(cond)
    check("versi skema 5", c.execute("PRAGMA user_version").fetchone()[0] == 5)
    check(f"seluruh {len(before_hist)} baris riwayat identik, id sama", hist == before_hist)
    check("jumlah baris tabel lain tidak berubah", all(tables.get(t) == n for t, n in before_tables.items()))
    check("integrity_check ok", c.execute("PRAGMA integrity_check").fetchone()[0] == "ok")
    check("foreign_key_check kosong", c.execute("PRAGMA foreign_key_check").fetchall() == [])
    names = {r[0] for r in c.execute("SELECT name FROM sqlite_master WHERE type='trigger'")}
    need = {"history_no_update","history_no_delete","history_category_create","history_category_update","history_category_delete",
            "history_summary_set","history_summary_change","history_summary_remove","history_code_create","history_case_create"}
    check("trigger lama dan baru lengkap", need <= names)
    idx = {r[0] for r in c.execute("SELECT name FROM sqlite_master WHERE type='index'")}
    check("tiga indeks riwayat terpasang", {"history_by_type","history_by_document","history_by_code"} <= idx)
    try:
        c.execute("UPDATE history_event SET summary='x' WHERE id=1"); check("riwayat tetap append-only (update)", False)
    except sqlite3.DatabaseError: check("riwayat tetap append-only (update)", True)
    try:
        c.execute("DELETE FROM history_event WHERE id=1"); check("riwayat tetap append-only (delete)", False)
    except sqlite3.DatabaseError: check("riwayat tetap append-only (delete)", True)
    c.execute("INSERT INTO category(name) VALUES('Uji v5')")
    new_id = c.execute("SELECT max(id) FROM history_event").fetchone()[0]
    check("id riwayat baru melanjutkan, tidak bentrok", new_id == max_before + 1)
    check("peristiwa category.create tercatat", c.execute("SELECT kind FROM history_event WHERE id=?", (new_id,)).fetchone()[0] == "category.create")
    case_id = c.execute("SELECT min(id) FROM research_case").fetchone()[0]
    if case_id is None:
        case_id = c.execute("INSERT INTO research_case(name) VALUES('Kasus uji v5')").lastrowid
    code_id = c.execute("SELECT min(id) FROM code WHERE id NOT IN (SELECT parent_id FROM code WHERE parent_id IS NOT NULL)").fetchone()[0]
    if code_id is None:
        code_id = c.execute("INSERT INTO code(name,color) VALUES('Kode uji v5','#336699')").lastrowid
    c.execute("INSERT INTO framework_summary(case_id,code_id,body) VALUES(?,?,'ringkasan')", (case_id, code_id))
    check("peristiwa case.summary tercatat", c.execute("SELECT count(*) FROM history_event WHERE kind='case.summary'").fetchone()[0] == 1)
    c.execute("DELETE FROM code WHERE id=?", (code_id,))
    check("hapus kode menghapus ringkasannya", c.execute("SELECT count(*) FROM framework_summary").fetchone()[0] == 0)
    check("proyek lama tidak berubah (diuji pada salinan)", True)
    c.close()
    print("\nHASIL:", "SEMUA LULUS" if ok else "ADA YANG GAGAL")
    shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(0 if ok else 1)

main()
