(() => {
  const { invoke } = window.__TAURI__.core;
  const { open, save } = window.__TAURI__.dialog;
  const L = window.NFV;
  const $ = (id) => document.getElementById(id);
  const reader = $("reader");
  const readerShell = $("reader-shell");
  const stripeGutter = $("stripe-gutter");
  let stripeResizeObserver = null;

  const st = { snap: null, docId: null, folderId: null, freq: null, cloudDismissed: false, view: null, codeId: null, sel: null, refs: [], hits: null, busy: false, ctx: null, ctxArgs: null };

  function say(text, isError) {
    const el = $("msg");
    el.hidden = !text;
    el.textContent = text || "";
    el.className = isError ? "msg error" : "msg";
    el.setAttribute("role", isError ? "alert" : "status");
  }

  async function call(cmd, args) {
    try {
      return { ok: true, v: await invoke(cmd, args) };
    } catch (e) {
      say(String(e), true);
      return { ok: false, v: null };
    }
  }

  const codeById = (id) => (st.snap ? st.snap.codes.find((c) => c.id === id) : undefined);
  const hasProject = () => !!st.snap;

  // ---------- rendering ----------
  function el(tag, cls, text) {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    return n;
  }

  function renderHeader() {
    $("project-title").textContent = hasProject() ? st.snap.project.title : "Belum ada proyek";
    for (const id of ["btn-import", "search-q", "search-go", "code-name", "code-add", "code-sub", "stop-q", "stop-add", "btn-props", "memo-new", "case-new", "attr-new", "cat-new", "btn-analysis", "btn-history"]) {
      $(id).disabled = !hasProject();
    }
    $("cloud-warn").hidden = !(hasProject() && st.snap.project.cloud && !st.cloudDismissed);
    $("btn-props").title = hasProject() ? "" : "Buka atau buat proyek dulu";
    $("btn-import").title = hasProject() ? "" : "Buka atau buat proyek dulu";
  }

  function docButton(d) {
    const b = el("button", "item");
    b.type = "button";
    b.appendChild(el("span", "name", d.name));
    b.appendChild(el("span", "count", d.format));
    if (d.id === st.docId) b.setAttribute("aria-current", "true");
    b.addEventListener("click", () => openDoc(d.id));
    return b;
  }

  function renderDocs() {
    const box = $("docs");
    box.replaceChildren();
    if (!hasProject()) return void box.appendChild(el("p", "empty-note", "Buka atau buat proyek."));
    const { documents, folders } = st.snap;
    if (!documents.length && !folders.length) return void box.appendChild(el("p", "empty-note", "Belum ada dokumen. Pakai Impor TXT/DOCX/PDF."));
    for (const d of documents.filter((x) => x.folderId == null)) box.appendChild(docButton(d));
    for (const f of L.orderTree(folders)) {
      const inside = documents.filter((x) => x.folderId === f.id);
      const b = el("button", "item folder");
      b.type = "button";
      b.style.paddingLeft = 8 + f.depth * 12 + "px";
      b.append(el("span", "name", f.name), el("span", "count", String(inside.length)));
      b.setAttribute("aria-label", "Folder " + f.name + ", " + inside.length + " dokumen");
      b.setAttribute("aria-pressed", String(f.id === st.folderId));
      b.addEventListener("click", () => selectFolder(f.id));
      box.appendChild(b);
      for (const d of inside) {
        const db = docButton(d);
        db.style.paddingLeft = 20 + f.depth * 12 + "px";
        box.appendChild(db);
      }
    }
  }

  function renderCodes() {
    const box = $("codes");
    box.replaceChildren();
    if (!hasProject()) return;
    if (!st.snap.codes.length) {
      return void box.appendChild(el("p", "empty-note", "Belum ada kode. Tulis nama di atas, atau blok teks lalu pilih Kode in vivo."));
    }
    for (const c of L.orderTree(st.snap.codes)) {
      const b = el("button", "item");
      b.type = "button";
      b.style.paddingLeft = 8 + c.depth * 16 + "px";
      const sw = el("span", "swatch");
      sw.style.background = c.color;
      b.append(sw, el("span", "name", c.name), el("span", "count", String(c.references)));
      b.title = c.name + ": " + c.references + " kutipan di " + c.documents + " dokumen";
      b.setAttribute("aria-pressed", String(c.id === st.codeId));
      b.addEventListener("click", () => selectCode(c.id));
      box.appendChild(b);
    }
  }

  function snippetButton(title, body, onClick) {
    const b = el("button", "hit");
    b.type = "button";
    b.append(el("span", "where", title), document.createTextNode(body));
    b.addEventListener("click", onClick);
    return b;
  }

  function renderRefs() {
    const box = $("refs");
    box.replaceChildren();
    if (st.codeId == null) return void box.appendChild(el("p", "empty-note", "Pilih kode untuk melihat kutipannya."));
    if (!st.refs.length) return void box.appendChild(el("p", "empty-note", "Kode ini belum dipakai."));
    for (const r of st.refs) {
      box.appendChild(snippetButton(r.documentName, r.quote, () => {
        goTo(r.documentId, r.start, r.end);
        loadContext(r.documentId, r.start, r.end, st.codeId);
      }));
    }
  }

  // ---------- quote context ----------
  async function loadContext(documentId, start, end, codeId) {
    st.ctxArgs = { documentId, start, end, codeId: codeId == null ? null : codeId };
    const r = await call("coding_context", st.ctxArgs);
    st.ctx = r.ok ? r.v : null;
    if (!r.ok) st.ctxArgs = null;
    renderContext();
  }

  // Runs after every data change. A quote whose document is gone just clears the panel.
  async function refreshContext() {
    if (!st.ctxArgs) return;
    try {
      st.ctx = await invoke("coding_context", st.ctxArgs);
    } catch (_) {
      st.ctx = null;
      st.ctxArgs = null;
    }
  }

  function renderContext() {
    const box = $("ctx");
    box.replaceChildren();
    const c = st.ctx;
    if (!c) return void box.appendChild(el("p", "empty-note", "Pilih kutipan untuk melihat konteksnya."));
    const where = c.folderPath.concat([c.documentName]).join(" / ");
    box.appendChild(el("p", "ctx-source", "Sumber: " + where + " (" + c.sourceFormat.toUpperCase() + ", berkas " + c.originalName + ")"));
    if (c.caseName) box.appendChild(el("p", "ctx-source", "Kasus: " + c.caseName));
    const text = el("p", "ctx-text");
    text.append(
      el("span", "ctx-around", (c.hasMoreBefore ? "... " : "") + c.before),
      el("mark", "ctx-quote", c.quote),
      el("span", "ctx-around", c.after + (c.hasMoreAfter ? " ..." : "")),
    );
    box.appendChild(text);
    if (c.quoteShortened) box.appendChild(el("p", "empty-note", "Kutipan panjang, hanya awalnya yang ditampilkan."));
    const show = el("button", "", "Tampilkan di dokumen");
    show.type = "button";
    show.addEventListener("click", () => goTo(c.documentId, c.start, c.end));
    box.appendChild(show);

    box.appendChild(el("h3", "", "Kode pada rentang ini"));
    for (const k of c.codes) {
      const b = el("button", "item");
      b.type = "button";
      if (k.focus) b.setAttribute("aria-current", "true");
      const sw = el("span", "swatch");
      sw.style.background = k.color;
      b.append(sw, el("span", "name", k.path));
      b.addEventListener("click", () => showCode(k.id));
      box.appendChild(b);
    }
    if (!c.codes.length) box.appendChild(el("p", "empty-note", "Tidak ada kode pada rentang ini."));

    box.appendChild(el("h3", "", "Anotasi pada rentang ini"));
    for (const a of c.annotations) box.appendChild(snippetButton("Anotasi", a.body, () => goTo(c.documentId, a.start, a.end)));
    if (!c.annotations.length) box.appendChild(el("p", "empty-note", "Tidak ada anotasi."));

    box.appendChild(el("h3", "", "Memo terkait"));
    for (const m of c.memos) box.appendChild(el("p", "ctx-memo", m.title + (m.linkedToCode ? " (memo kode)" : " (memo dokumen)")));
    if (!c.memos.length) box.appendChild(el("p", "empty-note", "Tidak ada memo terkait."));
  }

  function renderHits() {
    const box = $("hits");
    box.replaceChildren();
    if (st.hits == null) return;
    if (!st.hits.length) return void box.appendChild(el("p", "empty-note", "Tidak ada hasil."));
    for (const h of st.hits) {
      box.appendChild(snippetButton(h.documentName, h.context, () => goTo(h.documentId, h.start, h.end)));
    }
  }

  function renderStripeControls() {
    const box = $("stripe-controls");
    box.replaceChildren();
    box.hidden = st.docId == null || !st.view;
    if (box.hidden) return;
    const used = new Set(st.view.codings.map((c) => c.codeId));
    const codes = L.orderTree(st.snap ? st.snap.codes : []).filter((c) => used.has(c.id));
    const all = smallButton("Semua kode", "Tampilkan semua Coding Stripes", () => {
      if (st.codeId == null) return;
      st.codeId = null;
      refreshRefs().then(() => { renderCodes(); renderRefs(); renderStripeControls(); renderStripeGeometry(); });
    });
    all.setAttribute("aria-pressed", String(st.codeId == null));
    box.appendChild(all);
    for (const c of codes) {
      const b = smallButton(c.name, "Filter Coding Stripes: " + c.name, () => selectCode(c.id));
      b.setAttribute("aria-pressed", String(st.codeId === c.id));
      b.style.paddingLeft = (9 + c.depth * 10) + "px";
      const sw = el("span", "swatch");
      sw.style.backgroundColor = c.color;
      b.prepend(sw);
      box.appendChild(b);
    }
    if (!codes.length) box.appendChild(el("span", "empty-note", "Belum ada coding pada dokumen ini."));
  }

  function readerTextNodes() {
    const nodes = [];
    const walker = document.createTreeWalker(reader, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) nodes.push(walker.currentNode);
    return nodes;
  }

  function rangeForOffsets(nodes, locate, start, end) {
    const a = locate(start), b = locate(end);
    if (!a || !b || !nodes.length) return null;
    const range = document.createRange();
    range.setStart(nodes[a.index], a.offset);
    range.setEnd(nodes[b.index], b.offset);
    return range;
  }

  function renderStripeGeometry() {
    stripeGutter.replaceChildren();
    if (st.docId == null || !st.view || !st.view.content.length) {
      readerShell.style.setProperty("--stripe-width", "48px");
      stripeGutter.style.width = "auto";
      return;
    }
    const codings = st.view.codings.filter((c) => st.codeId == null || c.codeId === st.codeId);
    if (!codings.length) {
      readerShell.style.setProperty("--stripe-width", "48px");
      stripeGutter.style.width = "auto";
      const message = st.view.codings.length ? "Tidak ada stripe untuk kode ini." : "Belum ada coding.";
      stripeGutter.appendChild(el("div", "stripe-empty", message));
      return;
    }

    const ordered = L.orderTree(st.snap ? st.snap.codes : []);
    const ids = L.stripeCodeIds(codings, ordered.map((c) => c.id));
    const lane = new Map(ids.map((id, i) => [id, i]));
    const width = Math.max(48, 10 + ids.length * 6);
    readerShell.style.setProperty("--stripe-width", width + "px");
    stripeGutter.style.width = width + "px";
    const nodes = readerTextNodes();
    const locate = L.createLocator(nodes.map((n) => n.data.length));
    const gutterTop = stripeGutter.getBoundingClientRect().top;

    for (const coding of codings) {
      const range = rangeForOffsets(nodes, locate, coding.start, coding.end);
      if (!range) continue;
      const rects = [...range.getClientRects()];
      const x = 5 + (lane.get(coding.codeId) || 0) * 6;
      const quote = st.view.content.slice(coding.start, coding.end).replace(/\s+/g, " ").slice(0, 100);
      for (const rect of rects) {
        if (rect.width <= 0 || rect.height <= 0) continue;
        const stripe = el("button", "stripe-segment");
        stripe.type = "button";
        stripe.style.left = x + "px";
        stripe.style.top = Math.max(0, rect.top - gutterTop) + "px";
        stripe.style.height = Math.max(3, rect.height) + "px";
        stripe.style.backgroundColor = coding.color || "#8B7BA8";
        stripe.title = (coding.codeName || (codeById(coding.codeId) || {}).name || "Kode") + ": " + quote;
        stripe.setAttribute("aria-label", "Buka kutipan kode " + (coding.codeName || "") + ": " + quote);
        stripe.addEventListener("click", () => focusStripe(coding.codeId, coding.start, coding.end));
        stripeGutter.appendChild(stripe);
      }
    }
  }

  async function focusStripe(codeId, start, end) {
    st.codeId = codeId;
    await refreshRefs();
    renderCodes(); renderRefs(); renderStripeControls(); renderStripeGeometry();
    goTo(st.docId, start, end);
    loadContext(st.docId, start, end, codeId);
  }

  function renderReader() {
    reader.replaceChildren();
    stripeGutter.replaceChildren();
    st.sel = null;
    if (st.docId == null || !st.view) {
      reader.className = "reader empty";
      reader.textContent = hasProject()
        ? "Pilih dokumen di kiri, atau impor berkas TXT."
        : "Buat proyek baru atau buka proyek yang ada untuk mulai.";
      renderStripeControls();
      return;
    }
    reader.className = "reader";
    const text = st.view.content;
    const codeMeta = new Map((st.snap ? st.snap.codes : []).map((c) => [c.id, c]));
    for (const c of st.view.codings) {
      if (!codeMeta.has(c.codeId)) codeMeta.set(c.codeId, { id: c.codeId, name: c.codeName, color: c.color });
    }
    for (const seg of L.segments(text.length, st.view.codings)) {
      const piece = text.slice(seg.start, seg.end);
      if (!seg.codeIds.length) {
        reader.appendChild(document.createTextNode(piece));
        continue;
      }
      const m = el("mark", seg.codeIds.length > 1 ? "multi" : "");
      m.textContent = piece;
      const first = codeMeta.get(seg.codeIds[0]);
      if (first) m.style.setProperty("--c", first.color);
      m.title = seg.codeIds.map((id) => (codeMeta.get(id) || { name: "?" }).name).join(", ");
      reader.appendChild(m);
    }
    renderStripeControls();
    renderStripeGeometry();
  }

  function renderActions() {
    const sel = !!st.sel && st.docId != null;
    const code = st.codeId != null;
    $("act-code").disabled = !(sel && code);
    $("act-vivo").disabled = !sel;
    $("act-note").disabled = !sel;
    $("act-uncode").disabled = !(sel && code);
    $("act-undo").disabled = !hasProject();
    $("bar-hint").textContent = !hasProject() ? ""
      : st.docId == null ? "Pilih dokumen."
      : !sel ? "Blok teks untuk memberi kode."
      : !code ? "Pilih kode di kanan, atau pakai Kode in vivo (Ctrl+Shift+E)."
      : "Teks terblok siap diberi kode: " + codeById(st.codeId).name + ".";
  }

  function renderTools() {
    const folder = st.folderId != null, code = st.codeId != null;
    const off = (id, disabled, why) => {
      $(id).disabled = disabled;
      $(id).title = disabled ? why : "";
    };
    off("fo-new", !hasProject(), "Buka atau buat proyek dulu");
    for (const id of ["fo-rename", "fo-move", "fo-del"]) off(id, !folder, "Pilih folder dulu");
    off("doc-move", st.docId == null || !hasProject() || !st.snap.folders.length, "Buka dokumen, dan buat folder dulu");
    off("doc-case", st.docId == null || !hasProject() || !st.snap.cases.length, "Buka dokumen, dan buat kasus dulu");
    for (const id of ["cd-edit", "cd-move", "cd-del"]) off(id, !code, "Pilih kode dulu");
    for (const id of ["ex-codes", "ex-refs"]) off(id, !hasProject(), "Buka atau buat proyek dulu");
  }

  const shorten = (t) => { const a = [...t]; return a.length > 60 ? a.slice(0, 60).join("") + "..." : t; };

  function smallButton(label, aria, onClick) {
    const b = el("button", "", label);
    b.type = "button";
    b.setAttribute("aria-label", aria);
    b.addEventListener("click", onClick);
    return b;
  }

  function renderNotes() {
    const box = $("notes");
    box.replaceChildren();
    if (!st.view) return void box.appendChild(el("p", "empty-note", "Buka dokumen untuk melihat anotasinya."));
    const notes = st.view.annotations;
    if (!notes.length) return void box.appendChild(el("p", "empty-note", "Belum ada anotasi. Blok teks, lalu pilih Beri anotasi."));
    for (const n of notes) {
      const quote = shorten(st.view.content.slice(n.start, n.end));
      const wrap = el("div", "note");
      const tools = el("div", "tools");
      tools.append(
        smallButton("Ubah", "Ubah anotasi pada \"" + quote + "\"", () => editNote(n)),
        smallButton("Hapus", "Hapus anotasi pada \"" + quote + "\"", () => deleteNote(n)),
      );
      wrap.append(snippetButton(quote, n.body, () => goTo(st.docId, n.start, n.end)), tools);
      box.appendChild(wrap);
    }
  }

  function memoLabel(m) {
    if (m.documentId != null) {
      const d = st.snap.documents.find((x) => x.id === m.documentId);
      return "Dokumen: " + (d ? d.name : "tidak ditemukan");
    }
    if (m.codeId != null) {
      const c = codeById(m.codeId);
      return "Kode: " + (c ? c.name : "tidak ditemukan");
    }
    return "Tanpa kaitan";
  }

  function renderMemos() {
    const box = $("memos");
    box.replaceChildren();
    if (!hasProject()) return void box.appendChild(el("p", "empty-note", "Buka atau buat proyek."));
    if (!st.snap.memos.length) return void box.appendChild(el("p", "empty-note", "Belum ada memo. Pilih Memo baru."));
    for (const m of st.snap.memos) {
      const wrap = el("div", "memo");
      const tools = el("div", "tools");
      tools.append(
        smallButton("Ubah", "Ubah memo " + m.title, () => editMemo(m)),
        smallButton("Hapus", "Hapus memo " + m.title, () => deleteMemo(m)),
      );
      wrap.append(el("div", "memo-title", m.title), el("div", "memo-meta", memoLabel(m)));
      if (m.body) wrap.appendChild(el("p", "memo-body", m.body));
      wrap.appendChild(tools);
      box.appendChild(wrap);
    }
  }

  const caseOfDoc = (docId) => st.snap.cases.find((c) => c.documentIds.includes(docId));

  function renderCases() {
    const box = $("cases"), attrs = $("attrs");
    box.replaceChildren();
    attrs.replaceChildren();
    if (!hasProject()) {
      box.appendChild(el("p", "empty-note", "Buka atau buat proyek."));
      return;
    }
    if (!st.snap.cases.length) box.appendChild(el("p", "empty-note", "Belum ada kasus. Kasus adalah satuan analisis, misalnya satu partisipan."));
    for (const c of st.snap.cases) {
      const wrap = el("div", "case");
      const docs = c.documentIds.map((id) => st.snap.documents.find((d) => d.id === id)).filter(Boolean).map((d) => d.name);
      const values = c.values.map((v) => {
        const a = st.snap.attributes.find((x) => x.id === v.attributeId);
        return a ? a.name + ": " + v.value : null;
      }).filter(Boolean);
      wrap.append(el("div", "case-name", c.name), el("div", "case-meta", docs.length ? "Dokumen: " + docs.join(", ") : "Belum ada dokumen"));
      if (values.length) wrap.appendChild(el("div", "case-meta", values.join(". ")));
      const tools = el("div", "tools");
      tools.append(
        smallButton("Ubah", "Ubah kasus " + c.name, () => editCase(c)),
        smallButton("Hapus", "Hapus kasus " + c.name, () => deleteCase(c)),
      );
      wrap.appendChild(tools);
      box.appendChild(wrap);
    }
    if (!st.snap.attributes.length) attrs.appendChild(el("p", "empty-note", "Belum ada atribut. Atribut dipakai untuk mencatat data kasus, misalnya usia atau jurusan."));
    for (const a of st.snap.attributes) {
      const wrap = el("div", "attr");
      const tools = el("div", "tools");
      tools.append(
        smallButton("Ubah nama", "Ubah nama atribut " + a.name, () => renameAttribute(a)),
        smallButton("Hapus", "Hapus atribut " + a.name, () => deleteAttribute(a)),
      );
      wrap.append(el("div", "attr-name", a.name), tools);
      attrs.appendChild(wrap);
    }
  }

  function renderFreq() {
    const box = $("freq-body"), stops = $("stops");
    box.replaceChildren();
    stops.replaceChildren();
    if (!hasProject()) return void box.appendChild(el("p", "empty-note", "Buka atau buat proyek."));
    if (st.docId == null) box.appendChild(el("p", "empty-note", "Buka dokumen untuk melihat frekuensi katanya."));
    else if (st.freq == null) box.appendChild(el("p", "empty-note", "Memuat..."));
    else if (!st.freq.length) box.appendChild(el("p", "empty-note", "Tidak ada kata yang dihitung. Semua kata terlalu pendek atau diabaikan."));
    else {
      for (const w of st.freq) {
        const row = el("div", "freq-row");
        const find = el("button", "item");
        find.type = "button";
        find.title = "Cari kata ini";
        find.append(el("span", "name", w.word), el("span", "count", String(w.count)));
        find.addEventListener("click", () => { $("search-q").value = w.word; doSearch(w.word); });
        row.append(find, smallButton("Abaikan", "Abaikan kata " + w.word, () => addStopwords(w.word)));
        box.appendChild(row);
      }
    }
    if (!st.snap.stopwords.length) return void stops.appendChild(el("p", "empty-note", "Belum ada stopword kustom."));
    for (const w of st.snap.stopwords) {
      const b = smallButton(w + " \u00D7", "Hapus stopword " + w, () => removeStopword(w));
      b.className = "chip";
      stops.appendChild(b);
    }
  }

  function renderAll() {
    renderHeader(); renderTools(); renderDocs(); renderCodes(); renderRefs(); renderHits(); renderReader(); renderActions();
    renderNotes(); renderMemos(); renderCases(); renderFreq(); renderContext();
    if (window.NFV_CLASS) window.NFV_CLASS.render();
  }

  // ---------- selection ----------
  // Offset of the current selection inside the reader, in UTF-16 units.
  // Returns undefined when the selection is elsewhere, null when it is empty.
  function selectionOffsets() {
    const s = window.getSelection();
    if (!s || s.rangeCount === 0) return undefined;
    const r = s.getRangeAt(0);
    if (!reader.contains(r.commonAncestorContainer)) return undefined;
    if (r.collapsed) return null;
    const pre = document.createRange();
    pre.selectNodeContents(reader);
    pre.setEnd(r.startContainer, r.startOffset);
    const start = pre.toString().length;
    return { start, end: start + r.toString().length };
  }

  document.addEventListener("selectionchange", () => {
    if (st.docId == null) return;
    const o = selectionOffsets();
    if (o === undefined) return;
    st.sel = o;
    renderActions();
  });

  function goTo(docId, start, end) {
    const finish = () => {
      const nodes = [];
      const walker = document.createTreeWalker(reader, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) nodes.push(walker.currentNode);
      const locate = L.createLocator(nodes.map((n) => n.data.length));
      const a = locate(start);
      const b = locate(end);
      if (!a || !b) return;
      const range = document.createRange();
      range.setStart(nodes[a.index], a.offset);
      range.setEnd(nodes[b.index], b.offset);
      const s = window.getSelection();
      s.removeAllRanges();
      s.addRange(range);
      nodes[a.index].parentElement.scrollIntoView({ block: "center" });
    };
    if (docId === st.docId) return finish();
    return openDoc(docId).then(finish);
  }

  // ---------- actions ----------
  async function refreshSnapshot() {
    const r = await call("snapshot");
    if (r.ok) st.snap = r.v;
    return r.ok;
  }

  async function refreshView() {
    if (st.docId == null) return;
    const r = await call("document_view", { documentId: st.docId });
    if (r.ok) st.view = r.v;
  }

  async function refreshRefs() {
    st.refs = [];
    if (st.codeId == null) return;
    const r = await call("references", { codeId: st.codeId });
    if (r.ok) st.refs = r.v;
  }

  async function afterChange() {
    await refreshSnapshot();
    if (st.codeId != null && !codeById(st.codeId)) st.codeId = null;
    if (st.folderId != null && !st.snap.folders.some((f) => f.id === st.folderId)) st.folderId = null;
    await refreshView();
    await refreshRefs();
    await refreshContext();
    renderAll();
    await loadFreq();
  }

  async function loadFreq() {
    const id = st.docId;
    if (id == null || !$("freq").open) return;
    const r = await call("frequency", { documentId: id });
    if (!r.ok || id !== st.docId) return;
    st.freq = r.v;
    renderFreq();
  }

  async function openDoc(id) {
    st.docId = id;
    st.freq = null;
    st.view = null;
    reader.className = "reader empty";
    reader.textContent = "Memuat dokumen...";
    await refreshView();
    renderAll();
    await loadFreq();
  }

  async function selectCode(id) {
    st.codeId = st.codeId === id ? null : id;
    await refreshRefs();
    renderCodes(); renderRefs(); renderActions(); renderTools();
    renderStripeControls(); renderStripeGeometry();
  }

  async function showCode(id) {
    if (st.codeId !== id) await selectCode(id);
  }

  function selectFolder(id) {
    st.folderId = st.folderId === id ? null : id;
    renderDocs(); renderTools();
  }

  function startProject(snap) {
    st.snap = snap; st.docId = null; st.folderId = null; st.freq = null; st.cloudDismissed = false; st.view = null; st.codeId = null; st.refs = []; st.hits = null;
    say(snap.upgradedBackup ? "Proyek lama diperbarui ke format baru. Salinan sebelum pembaruan: " + snap.upgradedBackup : "");
    renderAll();
  }

  async function newProject() {
    const path = await save({
      title: "Proyek baru",
      defaultPath: "Proyek baru.qdaproj",
      filters: [{ name: "Proyek NFreeVo", extensions: ["qdaproj"] }],
    });
    if (!path) return;
    const title = path.split(/[\\/]/).pop().replace(/\.qdaproj$/i, "");
    const r = await call("new_project", { path, title });
    if (r.ok) startProject(r.v);
  }

  async function openProject() {
    const path = await open({ multiple: false, filters: [{ name: "Proyek NFreeVo", extensions: ["qdaproj"] }] });
    if (!path) return;
    const r = await call("open_project", { path });
    if (r.ok) startProject(r.v);
  }

  async function importFile() {
    const path = await open({ multiple: false, filters: [{ name: "Dokumen", extensions: ["txt", "docx", "pdf"] }] });
    if (!path) return;
    const r = await call("import_file", { path });
    if (!r.ok) return;
    say("Dokumen diimpor.");
    await refreshSnapshot();
    await openDoc(r.v);
  }

  async function exportCsv(kind) {
    const path = await save({
      defaultPath: kind === "codebook" ? "codebook.csv" : "kutipan.csv",
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!path) return;
    const r = await call("export_csv", { kind, path, codeId: kind === "references" ? st.codeId : null });
    if (r.ok) say("Berkas CSV disimpan.");
  }

  const EXPORTS = {
    xlsx: { codebook: "codebook.xlsx", references: "kutipan.xlsx", name: "Excel", done: "Berkas XLSX disimpan." },
    docx: { references: "laporan-kutipan.docx", name: "Word", done: "Laporan DOCX disimpan." },
  };

  async function exportFile(kind, format) {
    const x = EXPORTS[format];
    const path = await save({ defaultPath: x[kind], filters: [{ name: x.name, extensions: [format] }] });
    if (!path) return;
    const r = await call("export_file", { kind, format, path, codeId: kind === "references" ? st.codeId : null });
    if (r.ok) say(x.done);
  }

  async function withSelection(fn) {
    if (st.busy || !st.sel || st.docId == null) return;
    st.busy = true;
    try { await fn(st.sel); } finally { st.busy = false; }
  }

  const codeSelection = () => withSelection(async (s) => {
    if (st.codeId == null) return;
    const r = await call("code_selection", { documentId: st.docId, codeId: st.codeId, start: s.start, end: s.end });
    if (r.ok) { say(""); await afterChange(); }
  });

  const uncodeSelection = () => withSelection(async (s) => {
    if (st.codeId == null) return;
    const r = await call("uncode_selection", { documentId: st.docId, codeId: st.codeId, start: s.start, end: s.end });
    if (r.ok) { say(""); await afterChange(); }
  });

  const inVivo = () => withSelection(async (s) => {
    const r = await call("in_vivo", { documentId: st.docId, start: s.start, end: s.end });
    if (!r.ok) return;
    st.codeId = r.v.codeId;
    say(r.v.created ? "Kode baru dibuat dari teks terpilih." : "Memakai kode yang sudah ada.");
    await afterChange();
  });

  async function undo() {
    if (!hasProject()) return;
    const r = await call("undo_coding");
    if (!r.ok) return;
    if (!r.v) return void say("Tidak ada yang bisa diurungkan.");
    say("Diurungkan: " + r.v.label + ".");
    await afterChange();
  }

  async function addCode(e) {
    e.preventDefault();
    const name = $("code-name").value.trim();
    if (!name) return void say("Nama kode tidak boleh kosong.", true);
    const parentId = $("code-sub").checked && st.codeId != null ? st.codeId : null;
    const r = await call("new_code", { name, parentId });
    if (!r.ok) return;
    $("code-name").value = "";
    st.codeId = r.v;
    say("");
    await afterChange();
  }

  const runSearch = (e) => { e.preventDefault(); return doSearch($("search-q").value); };

  async function doSearch(query) {
    if (!query.trim()) { st.hits = null; return void renderHits(); }
    const r = await call("search", { query });
    if (r.ok) { st.hits = r.v; say(""); renderHits(); }
  }

  // ---------- dialog ----------
  // Resolves to the field values in order, or null when cancelled. WebView2 has no window.prompt.
  function ask({ title, text, fields = [], ok = "Simpan", danger = false }) {
    const dlg = $("dlg"), form = $("dlg-form");
    $("dlg-title").textContent = title;
    $("dlg-text").textContent = text || "";
    $("dlg-ok").textContent = ok;
    $("dlg-ok").className = danger ? "danger" : "primary";
    $("dlg-fields").replaceChildren();
    const inputs = fields.map((f, i) => {
      const id = "dlg-f" + i;
      let input;
      if (f.options) {
        input = el("select");
        for (const o of f.options) {
          const op = el("option", "", o.label);
          op.value = String(o.value);
          input.appendChild(op);
        }
        input.value = String(f.value);
      } else if (f.type === "textarea") {
        input = el("textarea");
        input.rows = 4;
        input.value = f.value == null ? "" : f.value;
      } else {
        input = el("input");
        input.type = f.type || "text";
        input.value = f.value == null ? "" : f.value;
      }
      input.id = id;
      const label = el("label", "", f.label);
      label.htmlFor = id;
      const wrap = el("div", "field");
      wrap.append(label, input);
      $("dlg-fields").appendChild(wrap);
      return input;
    });
    return new Promise((resolve) => {
      let result = null;
      const onSubmit = (e) => { e.preventDefault(); result = inputs.map((i) => i.value); dlg.close(); };
      const onClose = () => {
        form.removeEventListener("submit", onSubmit);
        dlg.removeEventListener("close", onClose);
        resolve(result);
      };
      form.addEventListener("submit", onSubmit);
      dlg.addEventListener("close", onClose);
      $("dlg-cancel").onclick = () => dlg.close();
      dlg.showModal();
      (danger ? $("dlg-cancel") : inputs[0] || $("dlg-ok")).focus();
    });
  }

  // ---------- folders and codes ----------
  const parentOf = (v) => (v === "" ? null : Number(v));
  const folderById = (id) => st.snap.folders.find((f) => f.id === id);

  function parentOptions(items, excluded, rootLabel) {
    const tree = L.orderTree(items).filter((i) => !excluded.has(i.id));
    return [{ value: "", label: rootLabel }, ...tree.map((i) => ({ value: i.id, label: "\u00A0\u00A0".repeat(i.depth) + i.name }))];
  }

  async function done(r, message) {
    if (!r.ok) return;
    say(message);
    await afterChange();
  }

  async function newFolder() {
    const v = await ask({
      title: "Folder baru",
      fields: [
        { label: "Nama folder" },
        { label: "Letakkan di", options: parentOptions(st.snap.folders, new Set(), "Akar proyek"), value: st.folderId == null ? "" : st.folderId },
      ],
    });
    if (v) await done(await call("folder_new", { name: v[0], parentId: parentOf(v[1]) }), "Folder dibuat.");
  }

  async function renameFolder() {
    const f = folderById(st.folderId);
    const v = await ask({ title: "Ubah nama folder", fields: [{ label: "Nama folder", value: f.name }] });
    if (v) await done(await call("folder_rename", { folderId: f.id, name: v[0] }), "Nama folder diubah.");
  }

  async function moveFolder() {
    const f = folderById(st.folderId);
    const v = await ask({
      title: "Pindah folder",
      fields: [{ label: "Pindahkan ke", options: parentOptions(st.snap.folders, L.descendantIds(st.snap.folders, f.id), "Akar proyek"), value: f.parentId == null ? "" : f.parentId }],
    });
    if (v) await done(await call("folder_move", { folderId: f.id, parentId: parentOf(v[0]) }), "Folder dipindah.");
  }

  async function deleteFolder() {
    const i = await call("folder_impact", { folderId: st.folderId });
    if (!i.ok) return;
    if (i.v.subfolders) return void say("Folder \"" + i.v.name + "\" masih punya " + i.v.subfolders + " subfolder. Pindahkan atau hapus subfolder dulu.", true);
    const v = await ask({
      title: "Hapus folder \"" + i.v.name + "\"?",
      text: i.v.documents + " dokumen di dalamnya dipindah ke akar proyek. Tidak ada dokumen atau kutipan yang terhapus. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus folder", danger: true,
    });
    if (!v) return;
    const r = await call("folder_delete", { folderId: st.folderId });
    await done(r, r.ok ? "Folder dihapus. Backup: " + r.v.backup : "");
  }

  async function moveDoc() {
    const d = st.snap.documents.find((x) => x.id === st.docId);
    const v = await ask({
      title: "Pindahkan dokumen \"" + d.name + "\"",
      fields: [{ label: "Ke folder", options: parentOptions(st.snap.folders, new Set(), "Akar proyek"), value: d.folderId == null ? "" : d.folderId }],
    });
    if (v) await done(await call("document_move", { documentId: d.id, folderId: parentOf(v[0]) }), "Dokumen dipindah.");
  }

  async function editCode() {
    const c = codeById(st.codeId);
    const v = await ask({ title: "Ubah kode", fields: [{ label: "Nama kode", value: c.name }, { label: "Warna", type: "color", value: c.color }] });
    if (v) await done(await call("code_update", { codeId: c.id, name: v[0], color: v[1] }), "Kode diubah.");
  }

  async function moveCode() {
    const c = codeById(st.codeId);
    const v = await ask({
      title: "Pindah kode \"" + c.name + "\"",
      fields: [{ label: "Jadikan sub-kode dari", options: parentOptions(st.snap.codes, L.descendantIds(st.snap.codes, c.id), "Tingkat atas"), value: c.parentId == null ? "" : c.parentId }],
    });
    if (v) await done(await call("code_move", { codeId: c.id, parentId: parentOf(v[0]) }), "Kode dipindah.");
  }

  async function deleteCode() {
    const i = await call("code_impact", { codeId: st.codeId });
    if (!i.ok) return;
    const sub = i.v.subcodes ? " Sub-kode ikut terhapus (" + i.v.subcodes + "), dan angka kutipan di atas sudah menghitung sub-kode itu." : "";
    const v = await ask({
      title: "Hapus kode \"" + i.v.name + "\"?",
      text: "Dipakai di " + i.v.references + " kutipan pada " + i.v.documents + " dokumen." + sub + " Teks dokumen tidak berubah, hanya pemberian kodenya yang hilang. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus kode", danger: true,
    });
    if (!v) return;
    const r = await call("code_delete", { codeId: st.codeId });
    await done(r, r.ok ? "Kode dihapus. Backup: " + r.v.backup : "");
  }

  // ---------- notes and stopwords ----------
  async function addNote() {
    const s = st.sel, docId = st.docId;
    if (!s || docId == null) return;
    const v = await ask({ title: "Beri anotasi", text: "Pada teks: \"" + shorten(st.view.content.slice(s.start, s.end)) + "\"", fields: [{ label: "Isi anotasi", type: "textarea" }] });
    if (v) await done(await call("note_new", { documentId: docId, start: s.start, end: s.end, body: v[0] }), "Anotasi disimpan.");
  }

  async function editNote(n) {
    const v = await ask({ title: "Ubah anotasi", fields: [{ label: "Isi anotasi", type: "textarea", value: n.body }] });
    if (v) await done(await call("note_update", { annotationId: n.id, body: v[0] }), "Anotasi diubah.");
  }

  async function deleteNote(n) {
    const v = await ask({
      title: "Hapus anotasi?",
      text: "Isi anotasi \"" + shorten(n.body) + "\" akan terhapus. Teks dokumen tidak berubah. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus anotasi", danger: true,
    });
    if (!v) return;
    const r = await call("note_delete", { annotationId: n.id });
    await done(r, r.ok ? "Anotasi dihapus. Backup: " + r.v.backup : "");
  }

  function memoFields(m) {
    const targets = [{ value: "", label: "Tanpa kaitan" }];
    for (const d of st.snap.documents) targets.push({ value: "d:" + d.id, label: "Dokumen: " + d.name });
    for (const c of L.orderTree(st.snap.codes)) targets.push({ value: "c:" + c.id, label: "Kode: " + c.name });
    return [
      { label: "Judul memo", value: m.title },
      { label: "Isi memo", type: "textarea", value: m.body },
      { label: "Terkait dengan", options: targets, value: L.memoValue(m) },
    ];
  }

  async function addMemo() {
    const v = await ask({ title: "Memo baru", fields: memoFields({ title: "", body: "", documentId: st.docId, codeId: null }) });
    if (v) await done(await call("memo_new", { title: v[0], body: v[1], ...L.memoTarget(v[2]) }), "Memo disimpan.");
  }

  async function editMemo(m) {
    const v = await ask({ title: "Ubah memo", fields: memoFields(m) });
    if (v) await done(await call("memo_update", { memoId: m.id, title: v[0], body: v[1], ...L.memoTarget(v[2]) }), "Memo diubah.");
  }

  async function deleteMemo(m) {
    const v = await ask({
      title: "Hapus memo?",
      text: "Memo \"" + shorten(m.title) + "\" akan terhapus. Dokumen dan kode tidak berubah. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus memo", danger: true,
    });
    if (!v) return;
    const r = await call("memo_delete", { memoId: m.id });
    await done(r, r.ok ? "Memo dihapus. Backup: " + r.v.backup : "");
  }

  async function addCase() {
    const v = await ask({ title: "Kasus baru", fields: [{ label: "Nama kasus" }, { label: "Deskripsi", type: "textarea" }] });
    if (v) await done(await call("case_new", { name: v[0], description: v[1] }), "Kasus disimpan.");
  }

  async function editCase(c) {
    const have = new Map(c.values.map((x) => [x.attributeId, x.value]));
    const fields = [{ label: "Nama kasus", value: c.name }, { label: "Deskripsi", type: "textarea", value: c.description }];
    for (const a of st.snap.attributes) fields.push({ label: "Atribut " + a.name, value: have.get(a.id) || "" });
    const v = await ask({ title: "Ubah kasus", text: st.snap.attributes.length ? "Kosongkan nilai atribut untuk menghapusnya." : "", fields });
    if (!v) return;
    const values = st.snap.attributes.map((a, i) => [a.id, v[2 + i]]);
    await done(await call("case_update", { caseId: c.id, name: v[0], description: v[1], values }), "Kasus diubah.");
  }

  async function deleteCase(c) {
    const v = await ask({
      title: "Hapus kasus?",
      text: "Kasus \"" + shorten(c.name) + "\" dan nilai atributnya akan terhapus. Dokumen dan kode tidak berubah. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus kasus", danger: true,
    });
    if (!v) return;
    const r = await call("case_delete", { caseId: c.id });
    await done(r, r.ok ? "Kasus dihapus. Backup: " + r.v.backup : "");
  }

  async function assignCase() {
    const d = st.snap.documents.find((x) => x.id === st.docId);
    const current = caseOfDoc(d.id);
    const options = [{ value: "", label: "Tanpa kasus" }, ...st.snap.cases.map((c) => ({ value: c.id, label: c.name }))];
    const v = await ask({ title: "Kasus untuk dokumen \"" + d.name + "\"", fields: [{ label: "Kasus", options, value: current ? current.id : "" }] });
    if (v) await done(await call("case_assign", { documentId: d.id, caseId: parentOf(v[0]) }), "Kasus dokumen disimpan.");
  }

  async function addAttribute() {
    const v = await ask({ title: "Atribut baru", fields: [{ label: "Nama atribut" }] });
    if (v) await done(await call("attribute_new", { name: v[0] }), "Atribut disimpan.");
  }

  async function renameAttribute(a) {
    const v = await ask({ title: "Ubah nama atribut", fields: [{ label: "Nama atribut", value: a.name }] });
    if (v) await done(await call("attribute_rename", { attributeId: a.id, name: v[0] }), "Atribut diubah.");
  }

  async function deleteAttribute(a) {
    const v = await ask({
      title: "Hapus atribut?",
      text: "Atribut \"" + shorten(a.name) + "\" dan nilainya pada semua kasus akan terhapus. Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus atribut", danger: true,
    });
    if (!v) return;
    const r = await call("attribute_delete", { attributeId: a.id });
    await done(r, r.ok ? "Atribut dihapus. Backup: " + r.v.backup : "");
  }

  async function addStopwords(text) {
    const r = await call("stopword_add", { text });
    if (!r.ok) return false;
    await done(r, r.v ? r.v + " stopword ditambah." : "Semua kata itu sudah ada di daftar.");
    return true;
  }

  const removeStopword = async (word) => done(await call("stopword_remove", { word }), "Stopword dihapus.");

  async function submitStopwords(e) {
    e.preventDefault();
    const text = $("stop-q").value;
    if (!text.trim()) return void say("Tulis minimal satu kata.", true);
    if (await addStopwords(text)) $("stop-q").value = "";
  }

  async function editProps() {
    const p = st.snap.project;
    const v = await ask({
      title: "Properti proyek",
      text: "Dibuat " + p.createdAt + ", diubah " + p.updatedAt + " (UTC). Backup tersimpan: " + p.backups + ", paling banyak " + p.backupsKept + " yang terbaru, di folder yang sama dengan proyek.",
      fields: [
        { label: "Judul proyek", value: p.title },
        { label: "Peneliti", value: p.researcher },
        { label: "Deskripsi", type: "textarea", value: p.description },
      ],
    });
    if (v) await done(await call("project_update", { title: v[0], researcher: v[1], description: v[2] }), "Properti disimpan.");
  }

  // ---------- wiring ----------
  $("btn-new").addEventListener("click", newProject);
  $("btn-open").addEventListener("click", openProject);
  $("btn-import").addEventListener("click", importFile);
  $("ex-codes").addEventListener("click", () => exportCsv("codebook"));
  $("ex-refs").addEventListener("click", () => exportCsv("references"));
  $("ex-codes-x").addEventListener("click", () => exportFile("codebook", "xlsx"));
  $("ex-refs-x").addEventListener("click", () => exportFile("references", "xlsx"));
  $("ex-report").addEventListener("click", () => exportFile("references", "docx"));
  $("act-code").addEventListener("click", codeSelection);
  $("act-vivo").addEventListener("click", inVivo);
  $("act-uncode").addEventListener("click", uncodeSelection);
  $("act-undo").addEventListener("click", undo);
  $("code-form").addEventListener("submit", addCode);
  $("act-note").addEventListener("click", addNote);
  $("memo-new").addEventListener("click", addMemo);
  $("case-new").addEventListener("click", addCase);
  $("attr-new").addEventListener("click", addAttribute);
  $("btn-props").addEventListener("click", editProps);
  $("cloud-close").addEventListener("click", () => { st.cloudDismissed = true; renderHeader(); });
  $("stop-form").addEventListener("submit", submitStopwords);
  $("freq").addEventListener("toggle", loadFreq);
  const wire = { "fo-new": newFolder, "fo-rename": renameFolder, "fo-move": moveFolder, "fo-del": deleteFolder, "doc-move": moveDoc, "doc-case": assignCase, "cd-edit": editCode, "cd-move": moveCode, "cd-del": deleteCode };
  for (const [id, fn] of Object.entries(wire)) $(id).addEventListener("click", fn);
  $("search-form").addEventListener("submit", runSearch);

  if (typeof ResizeObserver !== "undefined") {
    stripeResizeObserver = new ResizeObserver(() => renderStripeGeometry());
    stripeResizeObserver.observe(reader);
    stripeResizeObserver.observe(readerShell);
  } else {
    window.addEventListener("resize", renderStripeGeometry, { passive: true });
  }
  document.addEventListener("contextmenu", (e) => e.preventDefault());

  document.addEventListener("keydown", (e) => {
    const devtoolsKey = e.key === "F12" || (e.ctrlKey && e.shiftKey && ["i", "j", "c"].includes(e.key.toLowerCase()));
    if (devtoolsKey) { e.preventDefault(); return; }
    const typing = /^(INPUT|TEXTAREA)$/.test(document.activeElement && document.activeElement.tagName);
    if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "e") { e.preventDefault(); inVivo(); }
    else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "z" && !typing) { e.preventDefault(); undo(); }
  });

  window.NFV_UI = { $, el, st, goTo, snippetButton, shorten, hasProject, openDoc, showCode, loadContext, ask, call, done, smallButton, parentOptions };
  renderAll();
})();
