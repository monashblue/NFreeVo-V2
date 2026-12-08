(() => {
  const { invoke } = window.__TAURI__.core;
  const { save } = window.__TAURI__.dialog;
  const { $, el, st, goTo, snippetButton, shorten } = window.NFV_UI;
  const dlg = $("an-dlg");
  const TABS = ["matrix", "query", "tree", "fw", "bq", "cmp", "pat"];
  let shownWithChildren = false;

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

  function showTab(name) {
    for (const t of TABS) {
      $("tab-" + t).setAttribute("aria-selected", String(t === name));
      $("pane-" + t).hidden = t !== name;
    }
    fail("");
  }

  const codePath = (c) => {
    const names = [];
    for (let cur = c, guard = 0; cur && guard < 50; cur = st.snap.codes.find((x) => x.id === cur.parentId), guard++) names.unshift(cur.name);
    return names.join(" / ");
  };

  function fillSelect(select, options, keep) {
    select.replaceChildren();
    for (const o of options) {
      const opt = el("option", "", o.label);
      opt.value = o.value;
      select.appendChild(opt);
    }
    if (keep && options.some((o) => String(o.value) === keep)) select.value = keep;
  }

  function openDialog() {
    const codes = st.snap.codes.map((c) => ({ value: c.id, label: codePath(c) })).sort((a, b) => a.label.localeCompare(b.label));
    fillSelect($("q-a"), codes, $("q-a").value);
    fillSelect($("q-b"), codes, $("q-b").value);
    fillSelect($("t-doc"), [{ value: "", label: "Semua dokumen" }, ...st.snap.documents.map((d) => ({ value: d.id, label: d.name }))], $("t-doc").value);
    $("q-out").replaceChildren(el("p", "empty-note", codes.length ? "Pilih kode dan jenis query, lalu Jalankan." : "Belum ada kode. Buat kode dulu di panel kanan."));
    $("q-run").disabled = !codes.length;
    $("mx-out").replaceChildren(el("p", "empty-note", "Pilih Tampilkan untuk membuat matriks."));
    $("mx-xlsx").disabled = $("mx-csv").disabled = true;
    shownWithChildren = false;
    showTab("matrix");
    dlg.showModal();
  }

  // ---------- matrix ----------
  function cell(tag, text, cls) {
    const c = el(tag, cls || "", text);
    return c;
  }

  async function showMatrix() {
    const out = $("mx-out");
    out.replaceChildren(el("p", "empty-note", "Memuat..."));
    const include = $("mx-children").checked;
    const r = await run("matrix", { includeChildren: include });
    if (!r.ok) return void out.replaceChildren();
    const m = r.v;
    if (!m.rows.length || !m.documents.length) {
      out.replaceChildren(el("p", "empty-note", !m.rows.length ? "Belum ada kode." : "Belum ada dokumen."));
      return;
    }
    const table = el("table");
    const cap = el("caption", "sr", "Jumlah kutipan per kode dan dokumen");
    const head = el("tr");
    head.appendChild(Object.assign(cell("th", "Kode"), { scope: "col" }));
    for (const d of m.documents) head.appendChild(Object.assign(cell("th", d.name), { scope: "col" }));
    head.appendChild(Object.assign(cell("th", "Total"), { scope: "col" }));
    const thead = el("thead"); thead.appendChild(head);
    const tbody = el("tbody");
    for (const row of m.rows) {
      const tr = el("tr");
      tr.appendChild(Object.assign(cell("th", row.path), { scope: "row" }));
      for (const n of row.counts) tr.appendChild(cell("td", String(n), n === 0 ? "zero" : ""));
      tr.appendChild(cell("td", String(row.total), row.total === 0 ? "zero" : ""));
      tbody.appendChild(tr);
    }
    table.append(cap, thead, tbody);
    out.replaceChildren(table);
    shownWithChildren = include;
    $("mx-xlsx").disabled = $("mx-csv").disabled = false;
  }

  async function exportMatrix(format) {
    const path = await save({ defaultPath: "matriks." + format, filters: [{ name: format === "xlsx" ? "Excel" : "CSV", extensions: [format] }] });
    if (!path) return;
    const r = await run("export_matrix", { format, path, includeChildren: shownWithChildren });
    if (r.ok) $("mx-out").prepend(el("p", "hint", "Matriks disimpan."));
  }

  // ---------- query ----------
  async function runQuery() {
    const out = $("q-out");
    out.replaceChildren(el("p", "empty-note", "Memuat..."));
    const op = $("q-op").value;
    const r = await run("query_run", { op, codeA: Number($("q-a").value), codeB: Number($("q-b").value), distance: Number($("q-dist").value) || 0 });
    if (!r.ok) return void out.replaceChildren();
    const { hits, total } = r.v;
    if (!total) return void out.replaceChildren(el("p", "empty-note", "Tidak ada kutipan yang cocok."));
    const box = el("div");
    box.appendChild(el("p", "hint", total > hits.length ? "Menampilkan " + hits.length + " dari " + total + " hasil." : total + " hasil."));
    for (const h of hits) {
      box.appendChild(snippetButton(h.documentName, shorten(h.quote), () => { dlg.close(); goTo(h.documentId, h.start, h.end); }));
    }
    out.replaceChildren(box);
  }

  // ---------- word tree ----------
  function list(nodes) {
    const ul = el("ul");
    for (const n of nodes) {
      const li = el("li");
      li.append(document.createTextNode(n.word + " "), el("span", "n", "(" + n.count + ")"));
      if (n.children.length) li.appendChild(list(n.children));
      ul.appendChild(li);
    }
    return ul;
  }

  async function buildTree(e) {
    e.preventDefault();
    const out = $("t-out");
    const word = $("t-word").value.trim();
    if (!word) return void out.replaceChildren(el("p", "empty-note", "Ketik satu kata dulu."));
    out.replaceChildren(el("p", "empty-note", "Memuat..."));
    const doc = $("t-doc").value;
    const r = await run("word_tree", { word, documentId: doc === "" ? null : Number(doc) });
    if (!r.ok) return void out.replaceChildren();
    const t = r.v;
    if (!t.total) return void out.replaceChildren(el("p", "empty-note", "Kata \"" + t.word + "\" tidak ditemukan."));
    const cols = el("div", "tree-cols");
    const side = (title, nodes) => {
      const div = el("div");
      div.appendChild(el("h3", "", title));
      div.appendChild(nodes.length ? list(nodes) : el("p", "empty-note", "Tidak ada kata di sisi ini."));
      return div;
    };
    cols.append(side("Sebelum (dari yang terdekat)", t.before), side("Sesudah", t.after));
    out.replaceChildren(el("p", "hint", "Kata \"" + t.word + "\" muncul " + t.total + " kali."), cols);
  }

  $("btn-analysis").addEventListener("click", openDialog);
  $("an-close").addEventListener("click", () => dlg.close());
  for (const t of TABS) $("tab-" + t).addEventListener("click", () => showTab(t));
  $("mx-run").addEventListener("click", showMatrix);
  $("mx-xlsx").addEventListener("click", () => exportMatrix("xlsx"));
  $("mx-csv").addEventListener("click", () => exportMatrix("csv"));
  $("q-op").addEventListener("change", () => { $("q-dist-wrap").hidden = $("q-op").value !== "near"; });
  $("q-run").addEventListener("click", runQuery);
  $("t-form").addEventListener("submit", buildTree);
})();
