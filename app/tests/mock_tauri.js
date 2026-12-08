// Stand-in for window.__TAURI__ with the same rules as the Rust side, for UI tests only.
(() => {
  const db = {
    folders: [], documents: [{ id: 1, folderId: null, name: "wawancara", format: "txt" }],
    codes: [{ id: 1, parentId: null, name: "minuman", color: "#8B7BA8", description: "" },
            { id: 2, parentId: 1, name: "kopi", color: "#8B7BA8", description: "" }],
    // Two codes on the same range exercise overlap and multi-code rendering.
    codings: [{ id: 1, documentId: 1, codeId: 1, start: 0, end: 4 }, { id: 2, documentId: 1, codeId: 2, start: 0, end: 4 }],
    project: { title: "uji", researcher: "", description: "", createdAt: "2026-12-06 10:00:00", updatedAt: "2026-12-06 10:00:00", backups: 0, backupsKept: 20 }, notes: [], memos: [], cases: [], attributes: [], stopwords: [], text: "kopi pahit kopi manis", next: 10, calls: [], dialogs: { save: "C:/p/uji.qdaproj", open: null },
  };
  window.__db = db;
  const branch = (id) => { const out = [id]; for (let i = 0; i < out.length; i++) db.codes.filter((c) => c.parentId === out[i]).forEach((c) => out.push(c.id)); return out; };
  const snap = () => ({
    project: { ...db.project, cloud: !!window.__cloud }, stopwords: [...db.stopwords].sort(), memos: db.memos.map((m) => ({ ...m })),
    cases: db.cases.map((c) => ({ ...c, documentIds: db.documents.filter((d) => d.caseId === c.id).map((d) => d.id), values: c.values.map((v) => ({ ...v })) })),
    attributes: db.attributes.map((a) => ({ ...a })),
    ...(window.__upgraded ? { upgradedBackup: "C:/p/lama.qdaproj.9.bak" } : {}),
    folders: db.folders.map((f) => ({ ...f })), documents: db.documents.map((d) => ({ ...d })),
    codes: db.codes.map((c) => {
      const mine = db.codings.filter((g) => g.codeId === c.id);
      return { ...c, references: mine.length, documents: new Set(mine.map((g) => g.documentId)).size };
    }),
  });
  const h = {
    new_project: () => snap(), snapshot: () => snap(), references: () => [],
    document_view: () => ({ documentId: 1, content: db.text, annotations: db.notes.map((n) => ({ ...n })), codings: db.codings.map((g) => { const c = db.codes.find((x) => x.id === g.codeId) || {}; return { id: g.id, codeId: g.codeId, start: g.start, end: g.end, codeName: c.name, color: c.color, parentId: c.parentId }; }) }),
    project_update: ({ title, researcher, description }) => { if (!title.trim()) throw "Judul proyek wajib diisi."; Object.assign(db.project, { title: title.trim(), researcher, description }); return null; },
    note_new: ({ start, end, body }) => { if (!body.trim()) throw "Isi anotasi tidak boleh kosong."; db.notes.push({ id: ++db.next, start, end, body: body.trim() }); return db.next; },
    note_update: ({ annotationId, body }) => { db.notes.find((n) => n.id === annotationId).body = body; return null; },
    note_delete: ({ annotationId }) => { db.notes = db.notes.filter((n) => n.id !== annotationId); return { backup: "C:/p/uji.qdaproj.3.bak" }; },
    memo_new: ({ title, body, documentId, codeId }) => {
      if (!title.trim()) throw "Judul memo wajib diisi.";
      if (documentId != null && codeId != null) throw "Memo hanya boleh terkait satu dokumen atau satu kode, tidak keduanya.";
      db.memos.push({ id: ++db.next, title: title.trim(), body: body.trim(), documentId, codeId, updatedAt: "2026-12-06 10:00:00" }); return db.next;
    },
    memo_update: ({ memoId, title, body, documentId, codeId }) => { if (!title.trim()) throw "Judul memo wajib diisi."; Object.assign(db.memos.find((m) => m.id === memoId), { title: title.trim(), body: body.trim(), documentId, codeId }); return null; },
    memo_delete: ({ memoId }) => { db.memos = db.memos.filter((m) => m.id !== memoId); return { backup: "C:/p/uji.qdaproj.4.bak" }; },
    case_new: ({ name, description }) => {
      if (!name.trim()) throw "Nama kasus wajib diisi.";
      if (db.cases.some((c) => c.name.toLowerCase() === name.trim().toLowerCase())) throw "Sudah ada kasus dengan nama itu.";
      db.cases.push({ id: ++db.next, name: name.trim(), description, values: [] }); return db.next;
    },
    case_update: ({ caseId, name, description, values }) => {
      if (!name.trim()) throw "Nama kasus wajib diisi.";
      const c = db.cases.find((x) => x.id === caseId);
      Object.assign(c, { name: name.trim(), description });
      c.values = values.filter(([, v]) => v.trim()).map(([attributeId, v]) => ({ attributeId, value: v.trim() }));
      return null;
    },
    case_delete: ({ caseId }) => { db.documents.forEach((d) => { if (d.caseId === caseId) delete d.caseId; }); db.cases = db.cases.filter((c) => c.id !== caseId); return { backup: "C:/p/uji.qdaproj.5.bak" }; },
    case_assign: ({ documentId, caseId }) => { const d = db.documents.find((x) => x.id === documentId); if (caseId == null) delete d.caseId; else d.caseId = caseId; return null; },
    attribute_new: ({ name }) => { if (!name.trim()) throw "Nama atribut wajib diisi."; db.attributes.push({ id: ++db.next, name: name.trim() }); return db.next; },
    attribute_rename: ({ attributeId, name }) => { db.attributes.find((a) => a.id === attributeId).name = name.trim(); return null; },
    attribute_delete: ({ attributeId }) => { db.attributes = db.attributes.filter((a) => a.id !== attributeId); db.cases.forEach((c) => { c.values = c.values.filter((v) => v.attributeId !== attributeId); }); return { backup: "C:/p/uji.qdaproj.6.bak" }; },
    matrix: ({ includeChildren }) => ({
      documents: db.documents.map((d) => ({ id: d.id, name: d.name })),
      rows: db.codes.map((c) => {
        const ids = includeChildren ? branch(c.id) : [c.id];
        const counts = db.documents.map((d) => db.codings.filter((g) => g.documentId === d.id && ids.includes(g.codeId)).length);
        return { codeId: c.id, path: c.name, counts, total: counts.reduce((a, b) => a + b, 0) };
      }),
    }),
    framework: ({ request: r }) => {
      if (!r.codeIds.length) throw "Pilih minimal satu kode untuk kolom matriks.";
      const cols = r.codeIds.map((id) => db.codes.find((c) => c.id === id));
      const row = (caseId, name) => {
        const docs = db.documents.filter((d) => (caseId == null ? d.caseId == null : d.caseId === caseId));
        const seen = new Set();
        const cells = cols.map((c) => {
          const ids = r.includeChildren ? branch(c.id) : [c.id];
          const hits = db.codings.filter((g) => docs.some((d) => d.id === g.documentId) && ids.includes(g.codeId));
          hits.forEach((g) => seen.add(g.id));
          const hasSummary = caseId != null && Boolean((db.summaries || {})[caseId + ":" + c.id]);
          return { state: !docs.length ? "noDocuments" : hits.length ? "filled" : "empty", count: hits.length, hasSummary };
        });
        return { caseId: caseId ?? null, name, documents: docs.length, total: seen.size, cells };
      };
      const rows = db.cases.filter((c) => !r.caseIds || r.caseIds.includes(c.id)).map((c) => row(c.id, c.name));
      if (r.includeUnassigned && !r.caseIds && r.categoryId == null) rows.push(row(null, "(Tanpa kasus)"));
      return { columns: cols.map((c) => ({ codeId: c.id, path: c.name })), rows };
    },
    framework_cell: ({ caseId, codeId, includeChildren }) => {
      const c = db.codes.find((x) => x.id === codeId);
      if (!c) throw "Kode tidak ditemukan.";
      if (caseId != null && !db.cases.some((x) => x.id === caseId)) throw "Kasus tidak ditemukan.";
      const docs = db.documents.filter((d) => (caseId == null ? d.caseId == null : d.caseId === caseId));
      const ids = includeChildren ? branch(codeId) : [codeId];
      const excerpts = db.codings
        .filter((g) => docs.some((d) => d.id === g.documentId) && ids.includes(g.codeId))
        .map((g) => ({
          codingId: g.id, codeId: g.codeId, documentId: g.documentId,
          documentName: db.documents.find((d) => d.id === g.documentId).name,
          quote: db.text.slice(g.start, g.end), start: g.start, end: g.end,
        }));
      const summary = caseId == null ? null : ((db.summaries || {})[caseId + ":" + codeId] || null);
      return { state: !docs.length ? "noDocuments" : excerpts.length ? "filled" : "empty", summary, excerpts };
    },
    framework_summary_set: ({ caseId, codeId, body }) => {
      if (body.length > 5000) throw "Ringkasan terlalu panjang. Batasnya 5000 karakter.";
      db.summaries = db.summaries || {};
      if (body.trim()) db.summaries[caseId + ":" + codeId] = body.trim(); else delete db.summaries[caseId + ":" + codeId];
      return null;
    },
    export_framework: (a) => { (db.frameworkExports = db.frameworkExports || []).push(a); return null; },
    export_matrix: (a) => { (db.matrixExports = db.matrixExports || []).push(a); return null; },
    query_run: ({ op, codeA, codeB, distance }) => {
      if (![ "both", "near", "without" ].includes(op) || distance < 0) throw "Jenis query tidak dikenal.";
      const rng = (id) => db.codings.filter((g) => branch(id).includes(g.codeId));
      const a = rng(codeA), b = rng(codeB);
      const ov = (x, y) => x.start < y.end && y.start < x.end;
      const gap = (x, y) => (x.end <= y.start ? y.start - x.end : y.end <= x.start ? x.start - y.end : 0);
      const found = op === "both"
        ? a.flatMap((x) => b.filter((y) => ov(x, y)).map((y) => ({ ...x, start: Math.max(x.start, y.start), end: Math.min(x.end, y.end) })))
        : op === "near" ? a.filter((x) => b.some((y) => gap(x, y) <= distance)) : a.filter((x) => !b.some((y) => ov(x, y)));
      const hits = found.map((g) => ({ documentId: g.documentId, documentName: "wawancara", quote: db.text.slice(g.start, g.end), start: g.start, end: g.end }));
      return { hits, total: hits.length };
    },
    word_tree: ({ word }) => {
      const w = word.trim().toLowerCase();
      if (/\s/.test(w)) throw "Masukkan satu kata saja.";
      const toks = db.text.toLowerCase().split(/\s+/);
      const next = new Map();
      toks.forEach((t, i) => { if (t === w && toks[i + 1]) next.set(toks[i + 1], (next.get(toks[i + 1]) || 0) + 1); });
      return { word: w, total: toks.filter((t) => t === w).length, before: [], after: [...next].map(([x, count]) => ({ word: x, count, children: [] })) };
    },
    frequency: () => {
      const c = {};
      for (const w of db.text.split(/\s+/)) if (w.length > 1 && !db.stopwords.includes(w)) c[w] = (c[w] || 0) + 1;
      return Object.entries(c).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([word, count]) => ({ word, count }));
    },
    stopword_add: ({ text }) => { const w = text.toLowerCase().split(/[\s,;]+/).filter(Boolean); if (!w.length) throw "Tulis minimal satu kata."; const n = w.filter((x) => !db.stopwords.includes(x)); db.stopwords.push(...new Set(n)); return new Set(n).size; },
    stopword_remove: ({ word }) => { db.stopwords = db.stopwords.filter((x) => x !== word); return null; },
    folder_new: ({ name, parentId }) => { if (!name.trim()) throw "Nama folder wajib diisi."; db.folders.push({ id: ++db.next, parentId, name: name.trim() }); return db.next; },
    folder_rename: ({ folderId, name }) => { db.folders.find((f) => f.id === folderId).name = name; return null; },
    folder_move: ({ folderId, parentId }) => { db.folders.find((f) => f.id === folderId).parentId = parentId; return null; },
    folder_impact: ({ folderId }) => ({ name: db.folders.find((f) => f.id === folderId).name, documents: db.documents.filter((d) => d.folderId === folderId).length, subfolders: db.folders.filter((f) => f.parentId === folderId).length }),
    folder_delete: ({ folderId }) => { db.documents.forEach((d) => { if (d.folderId === folderId) d.folderId = null; }); db.folders = db.folders.filter((f) => f.id !== folderId); return { backup: "C:/p/uji.qdaproj.1.bak", moved: 0 }; },
    document_move: ({ documentId, folderId }) => { db.documents.find((d) => d.id === documentId).folderId = folderId; return null; },
    code_update: ({ codeId, name, color }) => { Object.assign(db.codes.find((c) => c.id === codeId), { name, color }); return null; },
    code_move: ({ codeId, parentId }) => { db.codes.find((c) => c.id === codeId).parentId = parentId; return null; },
    code_impact: ({ codeId }) => { const ids = branch(codeId), g = db.codings.filter((x) => ids.includes(x.codeId)); return { name: db.codes.find((c) => c.id === codeId).name, subcodes: ids.length - 1, references: g.length, documents: new Set(g.map((x) => x.documentId)).size }; },
    code_delete: ({ codeId }) => { const ids = branch(codeId); db.codes = db.codes.filter((c) => !ids.includes(c.id)); db.codings = db.codings.filter((g) => !ids.includes(g.codeId)); return { backup: "C:/p/uji.qdaproj.2.bak" }; },
    coding_context: ({ documentId, start, end, codeId }) => {
      if (end <= start || end > db.text.length) throw "Rentang kutipan tidak valid.";
      const path = (c) => { const n = []; for (let x = c; x; x = db.codes.find((y) => y.id === x.parentId)) n.unshift(x.name); return n.join(" / "); };
      const codes = db.codes.filter((c) => db.codings.some((g) => g.codeId === c.id && g.start < end && g.end > start))
        .map((c) => ({ id: c.id, name: c.name, path: path(c), color: c.color, focus: c.id === codeId }));
      return {
        documentId, documentName: "wawancara", sourceFormat: "txt", originalName: "wawancara.txt", folderPath: ["Wawancara 1"], caseName: null, start, end,
        before: db.text.slice(Math.max(0, start - 200), start), quote: db.text.slice(start, end), after: db.text.slice(end, end + 200),
        hasMoreBefore: start > 200, hasMoreAfter: end + 200 < db.text.length, quoteShortened: false, codes,
        annotations: db.notes.filter((n) => n.start < end && n.end > start).map((n) => ({ id: n.id, body: n.body, start: n.start, end: n.end })),
        memos: db.memos.filter((m) => m.documentId === documentId || (codeId != null && m.codeId === codeId)).map((m) => ({ id: m.id, title: m.title, linkedToDocument: m.documentId != null, linkedToCode: m.codeId != null })),
      };
    },
    history_list: ({ filter }) => {
      const f = filter || {};
      const lim = f.limit || 100;
      const rows = (db.events || []).filter((e) => (!f.objectType || e.objectType === f.objectType) && (!f.kind || e.kind === f.kind)
        && (!f.text || (e.label + " " + e.summary).toLowerCase().includes(f.text.toLowerCase())) && (f.beforeId == null || e.id < f.beforeId))
        .sort((a, b) => b.id - a.id);
      return { events: rows.slice(0, lim), hasMore: rows.length > lim };
    },
    export_file: (a) => { (db.exports = db.exports || []).push(a); return null; },
    export_csv: (a) => { (db.exports = db.exports || []).push(a); return null; },
  };
  window.__TAURI__ = {
    core: { invoke: async (cmd, args) => { db.calls.push(cmd); if (!h[cmd]) throw "tidak dikenal: " + cmd; return h[cmd](args || {}); } },
    dialog: { save: async () => db.dialogs.save, open: async () => db.dialogs.open },
  };
})();
