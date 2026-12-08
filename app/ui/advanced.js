// M5: query lanjutan (pembangun + query tersimpan), perbandingan, pola kode. Panes are built here.
(() => {
  const { invoke } = window.__TAURI__.core;
  const { $, el, st, goTo, snippetButton, shorten } = window.NFV_UI;
  const { chainToExpr, exprToChain } = window.NFV;
  const OPS = [
    ["and", "DAN (teks yang beririsan)"],
    ["or", "ATAU (gabungan teks)"],
    ["not", "KECUALI (tanpa irisan)"],
    ["near", "DEKAT (jarak maksimal)"],
  ];
  let steps = [{ code: null }];
  let editingId = null;

  function fail(text) {
    $("an-msg").hidden = !text;
    $("an-msg").textContent = text || "";
  }

  async function run(cmd, args) {
    fail("");
    try {
      return { ok: true, v: await invoke(cmd, args) };
    } catch (e) {
      fail(String(e));
      return { ok: false, v: null };
    }
  }

  const codePath = (c) => {
    const names = [];
    for (let cur = c, guard = 0; cur && guard < 50; cur = st.snap.codes.find((x) => x.id === cur.parentId), guard++) names.unshift(cur.name);
    return names.join(" / ");
  };
  const codeOptions = () => st.snap.codes.map((c) => ({ value: c.id, label: codePath(c) })).sort((a, b) => a.label.localeCompare(b.label));

  function sel(options, value, onChange) {
    const s = el("select");
    for (const o of options) {
      const opt = el("option", "", o.label);
      opt.value = o.value;
      s.appendChild(opt);
    }
    if (value != null && options.some((o) => String(o.value) === String(value))) s.value = String(value);
    if (onChange) s.addEventListener("change", () => onChange(s.value));
    return s;
  }

  function field(text, control, id) {
    const l = el("label", "", text + " ");
    if (id) l.id = id;
    l.appendChild(control);
    return l;
  }

  function button(text, onClick, primary) {
    const b = el("button", primary ? "primary" : "", text);
    b.type = "button";
    b.addEventListener("click", onClick);
    return b;
  }

  function codePicker(codes) {
    const box = el("div", "codepick");
    box.setAttribute("role", "group");
    for (const c of codes) {
      const l = el("label", "inline");
      const cb = el("input");
      cb.type = "checkbox";
      cb.value = c.value;
      l.append(cb, document.createTextNode(" " + c.label));
      box.appendChild(l);
    }
    box.ids = () => [...box.querySelectorAll("input:checked")].map((i) => Number(i.value));
    return box;
  }

  // Scope: optional attribute filter on cases and optional single document.
  function scopeBox() {
    const attrs = st.snap.attributes;
    const attr = sel([{ value: "", label: "Semua kasus" }, ...attrs.map((a) => ({ value: a.id, label: a.name }))]);
    const val = sel([{ value: "", label: "(pilih nilai)" }]);
    const doc = sel([{ value: "", label: "Semua dokumen" }, ...st.snap.documents.map((d) => ({ value: d.id, label: d.name }))]);
    const fill = (keep) => {
      const seen = new Map();
      for (const c of st.snap.cases) for (const v of c.values) {
        const t = String(v.value).trim();
        if (String(v.attributeId) === attr.value && t && !seen.has(t.toLowerCase())) seen.set(t.toLowerCase(), t);
      }
      val.replaceChildren();
      for (const t of [{ value: "", label: "(pilih nilai)" }, ...[...seen.values()].sort().map((x) => ({ value: x, label: x }))]) {
        const o = el("option", "", t.label);
        o.value = t.value;
        val.appendChild(o);
      }
      val.disabled = !attr.value;
      if (keep) val.value = keep;
    };
    attr.addEventListener("change", () => fill());
    fill();
    const node = el("div", "qform");
    node.append(field("Filter atribut kasus", attr), field("Nilai", val), field("Dokumen", doc));
    node.get = () => {
      const scope = {};
      if (attr.value && val.value) scope.attribute = { id: Number(attr.value), value: val.value };
      if (doc.value) scope.documentIds = [Number(doc.value)];
      return Object.keys(scope).length ? scope : null;
    };
    node.valid = () => !attr.value || !!val.value;
    node.set = (scope) => {
      attr.value = scope && scope.attribute ? String(scope.attribute.id) : "";
      fill(scope && scope.attribute ? scope.attribute.value : "");
      doc.value = scope && scope.documentIds && scope.documentIds.length === 1 ? String(scope.documentIds[0]) : "";
    };
    return node;
  }

  function showHits(out, v, lead) {
    const box = el("div");
    if (lead) box.appendChild(el("p", "hint", lead));
    if (!v.total) {
      box.appendChild(el("p", "empty-note", "Tidak ada kutipan yang cocok."));
    } else {
      box.appendChild(el("p", "hint", v.total > v.hits.length ? "Menampilkan " + v.hits.length + " dari " + v.total + " hasil." : v.total + " hasil."));
      for (const h of v.hits) box.appendChild(snippetButton(h.documentName, shorten(h.quote), () => { $("an-dlg").close(); goTo(h.documentId, h.start, h.end); }));
    }
    out.replaceChildren(box);
  }

  // ---------- query lanjutan ----------
  let bq = null;

  function drawSteps() {
    const box = bq.steps;
    box.replaceChildren();
    const codes = [{ value: "", label: "(pilih kode)" }, ...codeOptions()];
    steps.forEach((s, i) => {
      const row = el("div", "step-row");
      if (i > 0) {
        row.appendChild(field("Operasi", sel(OPS.map(([value, label]) => ({ value, label })), s.op, (v) => { s.op = v; drawSteps(); })));
      }
      row.appendChild(field(i === 0 ? "Kode awal" : "Kode", sel(codes, s.code, (v) => { s.code = v === "" ? null : Number(v); })));
      if (i > 0 && s.op === "near") {
        const d = el("input");
        d.type = "number"; d.min = "0"; d.max = "100000"; d.value = String(s.distance);
        d.addEventListener("input", () => { s.distance = Number(d.value) || 0; });
        row.appendChild(field("Jarak maksimal (karakter)", d));
      }
      if (i > 0) row.appendChild(button("Hapus langkah", () => { steps.splice(i, 1); drawSteps(); }));
      box.appendChild(row);
    });
  }

  function definition() {
    if (steps.some((s) => s.code == null)) return fail("Pilih kode di setiap langkah."), null;
    if (!bq.scope.valid()) return fail("Pilih nilai untuk filter atribut."), null;
    return { expr: chainToExpr(steps), scope: bq.scope.get() };
  }

  async function runBuilder() {
    const def = definition();
    if (!def) return;
    bq.out.replaceChildren(el("p", "empty-note", "Memuat..."));
    const r = await run("expression_run", { request: def });
    if (!r.ok) return void bq.out.replaceChildren();
    showHits(bq.out, r.v, "Query: " + r.v.summary + (def.scope ? " (dengan filter)" : ""));
  }

  async function saveBuilder(asNew) {
    const def = definition();
    if (!def) return;
    const r = await run("saved_query_save", { queryId: asNew ? null : editingId, name: bq.name.value, description: bq.desc.value, definition: def });
    if (!r.ok) return;
    editingId = r.v;
    bq.saveNew.hidden = false;
    bq.save.textContent = "Simpan perubahan";
    await drawSaved();
  }

  function resetBuilder() {
    steps = [{ code: null }];
    editingId = null;
    bq.name.value = bq.desc.value = "";
    bq.save.textContent = "Simpan query";
    bq.saveNew.hidden = true;
    bq.scope.set(null);
    drawSteps();
    bq.out.replaceChildren();
  }

  async function drawSaved() {
    const r = await run("saved_query_list", {});
    if (!r.ok) return;
    const box = bq.saved;
    box.replaceChildren(el("h3", "", "Query tersimpan"));
    if (!r.v.length) return void box.appendChild(el("p", "empty-note", "Belum ada query tersimpan. Hasil tidak disimpan, hanya definisinya. Query dijalankan ulang terhadap data terbaru."));
    for (const q of r.v) {
      const item = el("div", "saved-q");
      item.appendChild(el("strong", "", q.name));
      if (q.description) item.appendChild(el("p", "hint", q.description));
      if (q.unreadable) item.appendChild(el("p", "msg error", "Definisi query ini tidak terbaca."));
      else if (q.missingCodes.length) item.appendChild(el("p", "msg error", "Memakai kode yang sudah dihapus (id " + q.missingCodes.join(", ") + "). Muat, ganti kodenya, lalu simpan ulang."));
      const tools = el("div", "tools");
      tools.append(
        button("Jalankan", async () => {
          bq.out.replaceChildren(el("p", "empty-note", "Memuat..."));
          const x = await run("saved_query_run", { queryId: q.id });
          if (!x.ok) {
            bq.out.replaceChildren();
            const msg = $("an-msg").textContent;
            await drawSaved();
            return void fail(msg);
          }
          showHits(bq.out, x.v, "Query \"" + q.name + "\": " + x.v.summary);
        }),
        button("Muat ke pembangun", () => {
          const chain = q.unreadable ? null : exprToChain(q.definition.expr);
          if (!chain) return fail("Query ini tidak bisa ditampilkan di pembangun, hanya dijalankan.");
          const known = new Set(st.snap.codes.map((c) => c.id));
          steps = chain.map((s) => ({ ...s, code: known.has(s.code) ? s.code : null }));
          editingId = q.id;
          bq.name.value = q.name;
          bq.desc.value = q.description;
          bq.scope.set(q.definition.scope);
          bq.save.textContent = "Simpan perubahan";
          bq.saveNew.hidden = false;
          fail("");
          drawSteps();
        }),
        button("Hapus", async () => {
          if (!window.confirm("Hapus query \"" + q.name + "\"? Data coding tidak berubah.")) return;
          const x = await run("saved_query_delete", { queryId: q.id });
          if (!x.ok) return;
          if (editingId === q.id) resetBuilder();
          await drawSaved();
        }),
      );
      item.appendChild(tools);
      box.appendChild(item);
    }
  }

  async function renderBuilder() {
    const pane = $("pane-bq");
    pane.replaceChildren();
    if (!st.snap.codes.length) return void pane.appendChild(el("p", "empty-note", "Belum ada kode. Buat kode dulu di panel kanan."));
    const known = new Set(st.snap.codes.map((c) => c.id));
    steps = steps.map((s) => ({ ...s, code: known.has(s.code) ? s.code : null }));
    bq = { steps: el("div"), out: el("div", "an-out"), saved: el("div"), scope: scopeBox() };
    bq.name = el("input"); bq.name.maxLength = 120;
    bq.desc = el("input"); bq.desc.maxLength = 2000;
    bq.save = button("Simpan query", () => saveBuilder(false));
    bq.saveNew = button("Simpan sebagai baru", () => saveBuilder(true));
    bq.saveNew.hidden = editingId == null;
    if (editingId != null) bq.save.textContent = "Simpan perubahan";
    const hint = el("p", "hint", "Langkah dihitung dari atas ke bawah: ((kode awal OP kode 2) OP kode 3). Sub-kode ikut dihitung. Operasi bekerja di dalam satu dokumen dan tidak menyambung teks antar dokumen. DAN memberi teks yang dikode kedua kode, ATAU memberi teks yang dikode salah satunya, KECUALI memberi kutipan kiri yang tidak beririsan dengan kanan, DEKAT memberi kutipan kiri yang jaraknya dari kanan tidak melebihi batas.");
    const tools = el("div", "tools");
    tools.append(button("Tambah langkah", () => { if (steps.length < 8) { steps.push({ op: "and", code: null, distance: 100 }); drawSteps(); } }), button("Jalankan", runBuilder, true), button("Kosongkan", resetBuilder));
    const saveRow = el("div", "qform");
    saveRow.append(field("Nama query", bq.name), field("Deskripsi", bq.desc), bq.save, bq.saveNew);
    pane.append(hint, bq.scope, bq.steps, tools, bq.out, saveRow, bq.saved);
    drawSteps();
    await drawSaved();
  }

  // ---------- perbandingan ----------
  function renderCompare() {
    const pane = $("pane-cmp");
    pane.replaceChildren();
    if (!st.snap.codes.length) return void pane.appendChild(el("p", "empty-note", "Belum ada kode. Buat kode dulu di panel kanan."));
    const by = sel([{ value: "case", label: "Kasus" }, { value: "document", label: "Dokumen" }, { value: "attribute", label: "Nilai atribut kasus" }]);
    const attr = sel(st.snap.attributes.map((a) => ({ value: a.id, label: a.name })));
    attr.disabled = true;
    by.addEventListener("change", () => { attr.disabled = by.value !== "attribute"; });
    const picker = codePicker(codeOptions());
    const kids = el("input"); kids.type = "checkbox";
    const scope = scopeBox();
    const out = el("div", "an-out");
    const detail = el("div", "an-out");
    detail.setAttribute("aria-live", "polite");
    const go = async () => {
      const ids = picker.ids();
      if (!ids.length) return fail("Pilih minimal satu kode.");
      if (by.value === "attribute" && !attr.value) return fail("Belum ada atribut kasus. Buat atribut di panel Kasus.");
      if (!scope.valid()) return fail("Pilih nilai untuk filter atribut.");
      detail.replaceChildren();
      out.replaceChildren(el("p", "empty-note", "Memuat..."));
      const r = await run("compare_run", { request: { by: by.value, attributeId: attr.value ? Number(attr.value) : null, codeIds: ids, includeChildren: kids.checked, scope: scope.get() } });
      if (!r.ok) return void out.replaceChildren();
      const { codes, groups, note } = r.v;
      if (!groups.length) return void out.replaceChildren(el("p", "empty-note", "Tidak ada kelompok yang cocok dengan filter."));
      const table = el("table");
      table.appendChild(el("caption", "sr", "Rujukan coding per kelompok dan kode"));
      const head = el("tr");
      head.appendChild(Object.assign(el("th", "", "Kelompok"), { scope: "col" }));
      for (const c of codes) head.appendChild(Object.assign(el("th", "", c.path), { scope: "col" }));
      const thead = el("thead"); thead.appendChild(head);
      const tbody = el("tbody");
      for (const g of groups) {
        const tr = el("tr");
        tr.appendChild(Object.assign(el("th", "", g.label + (by.value === "attribute" ? " (" + g.caseTotal + " kasus)" : "")), { scope: "row" }));
        g.cells.forEach((cell, i) => {
          const td = el("td", cell.references ? "" : "zero");
          if (!cell.references) td.textContent = "0";
          else {
            const text = by.value === "attribute" ? cell.references + " rujukan, " + cell.cases + " dari " + g.caseTotal + " kasus" : String(cell.references);
            const b = button(text, async () => {
              const x = await run("compare_excerpts", { request: { documentIds: g.documentIds, codeId: codes[i].id, includeChildren: kids.checked } });
              if (x.ok) showHits(detail, x.v, "Kutipan: " + g.label + " / " + codes[i].path);
            });
            b.title = "Lihat kutipan";
            td.appendChild(b);
          }
          tr.appendChild(td);
        });
        tbody.appendChild(tr);
      }
      table.append(thead, tbody);
      out.replaceChildren(el("p", "hint", note), table);
    };
    const form = el("div", "qform");
    const kidsLabel = el("label", "inline"); kidsLabel.append(kids, document.createTextNode(" Sertakan sub-kode"));
    form.append(field("Bandingkan menurut", by), field("Atribut", attr), field("Kode", picker), kidsLabel, button("Tampilkan", go, true));
    pane.append(form, scope, out, detail);
  }

  // ---------- pola kode ----------
  function renderPattern() {
    const pane = $("pane-pat");
    pane.replaceChildren();
    if (st.snap.codes.length < 2) return void pane.appendChild(el("p", "empty-note", "Butuh minimal dua kode."));
    const picker = codePicker(codeOptions());
    const kids = el("input"); kids.type = "checkbox";
    const scope = scopeBox();
    const out = el("div", "an-out");
    const detail = el("div", "an-out");
    detail.setAttribute("aria-live", "polite");
    const go = async () => {
      const ids = picker.ids();
      if (ids.length < 2) return fail("Pilih minimal dua kode.");
      if (!scope.valid()) return fail("Pilih nilai untuk filter atribut.");
      detail.replaceChildren();
      out.replaceChildren(el("p", "empty-note", "Memuat..."));
      const r = await run("pattern_run", { request: { codeIds: ids, includeChildren: kids.checked, scope: scope.get() } });
      if (!r.ok) return void out.replaceChildren();
      const { codes, pairs, totalDocuments, note } = r.v;
      const path = (id) => codes.find((c) => c.id === id).path;
      const t1 = el("table");
      const h1 = el("tr");
      for (const t of ["Kode", "Dokumen", "Rujukan"]) h1.appendChild(Object.assign(el("th", "", t), { scope: "col" }));
      const th1 = el("thead"); th1.appendChild(h1);
      const b1 = el("tbody");
      const chartCodes = [...codes].sort((a, b) => (Number(b.references) || 0) - (Number(a.references) || 0) || String(a.path).localeCompare(String(b.path)));
      for (const c of chartCodes) {
        const tr = el("tr");
        tr.append(Object.assign(el("th", "", c.path), { scope: "row" }), el("td", "", String(c.documents)), el("td", "", String(c.references)));
        b1.appendChild(tr);
      }
      t1.append(th1, b1);
      const chart = el("section", "viz-chart");
      chart.setAttribute("aria-labelledby", "pat-viz-title");
      const chartTitle = el("h3", "", "Distribusi rujukan per kode");
      chartTitle.id = "pat-viz-title";
      chart.appendChild(chartTitle);
      const maxReferences = Math.max(1, ...codes.map((c) => Number(c.references) || 0));
      const bars = el("div", "viz-bars");
      for (const c of chartCodes) {
        const row = el("div", "viz-row");
        const label = el("span", "viz-label", c.path);
        const track = el("div", "viz-track");
        track.setAttribute("aria-hidden", "true");
        const fill = el("span", "viz-fill");
        fill.style.width = (Math.max(0, Number(c.references) || 0) / maxReferences * 100) + "%";
        track.appendChild(fill);
        const action = button(String(c.references), async () => {
          const x = await run("expression_run", { request: { expr: { t: "code", id: c.id }, scope: scope.get(), includeChildren: kids.checked } });
          if (x.ok) showHits(detail, x.v, "Kutipan kode: " + c.path);
        });
        action.className = "viz-value";
        action.setAttribute("aria-label", "Lihat " + c.references + " rujukan untuk " + c.path);
        row.append(label, track, action);
        bars.appendChild(row);
      }
      chart.appendChild(bars);
      const parts = [el("p", "hint", note + " Dokumen dalam cakupan: " + totalDocuments + "."), chart, t1];
      if (!pairs.length) parts.push(el("p", "empty-note", "Tidak ada pasangan kode yang muncul di dokumen yang sama."));
      else {
        const t2 = el("table");
        const h2 = el("tr");
        for (const t of ["Kode A", "Kode B", "Dokumen bersama", "Teks beririsan", ""]) h2.appendChild(Object.assign(el("th", "", t), { scope: "col" }));
        const th2 = el("thead"); th2.appendChild(h2);
        const b2 = el("tbody");
        for (const p of pairs) {
          const tr = el("tr");
          const td = el("td");
          td.appendChild(button("Lihat kutipan", async () => {
            const x = await run("expression_run", { request: { expr: { t: "and", a: { t: "code", id: p.a }, b: { t: "code", id: p.b } }, scope: scope.get() } });
            if (x.ok) showHits(detail, x.v, "Query: " + x.v.summary);
          }));
          tr.append(Object.assign(el("th", "", path(p.a)), { scope: "row" }), el("td", "", path(p.b)), el("td", "", String(p.documents)), el("td", "", String(p.overlaps)), td);
          b2.appendChild(tr);
        }
        t2.append(th2, b2);
        parts.push(t2);
      }
      out.replaceChildren(...parts);
    };
    const form = el("div", "qform");
    const kidsLabel = el("label", "inline"); kidsLabel.append(kids, document.createTextNode(" Sertakan sub-kode"));
    form.append(field("Kode yang dibandingkan", picker), kidsLabel, button("Hitung", go, true));
    pane.append(form, scope, out, detail);
  }

  $("btn-analysis").addEventListener("click", () => {
    renderBuilder();
    renderCompare();
    renderPattern();
  });
})();
