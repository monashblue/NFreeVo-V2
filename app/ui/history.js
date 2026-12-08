(() => {
  const { invoke } = window.__TAURI__.core;
  const { $, el, goTo, openDoc, showCode, loadContext, st } = window.NFV_UI;
  const dlg = $("hist-dlg");

  const KINDS = {
    "history.start": ["project", "Riwayat dimulai"],
    "code.create": ["code", "Kode dibuat"],
    "code.update": ["code", "Kode diubah"],
    "code.delete": ["code", "Kode dihapus"],
    "coding.add": ["coding", "Coding diberikan"],
    "coding.remove": ["coding", "Coding dilepas"],
    "coding.undo": ["coding", "Coding diurungkan"],
    "memo.create": ["memo", "Memo dibuat"],
    "memo.update": ["memo", "Memo diubah"],
    "memo.delete": ["memo", "Memo dihapus"],
    "annotation.create": ["annotation", "Anotasi dibuat"],
    "annotation.update": ["annotation", "Anotasi diubah"],
    "annotation.delete": ["annotation", "Anotasi dihapus"],
    "case.create": ["case", "Kasus dibuat"],
    "case.update": ["case", "Kasus diubah"],
    "case.delete": ["case", "Kasus dihapus"],
    "case.summary": ["case", "Ringkasan sel Framework Matrix"],
    "category.create": ["category", "Kategori dibuat"],
    "category.update": ["category", "Kategori diubah"],
    "category.delete": ["category", "Kategori dihapus"],
    "category.assign": ["category", "Kasus atau dokumen dimasukkan ke kategori"],
    "category.unassign": ["category", "Kasus atau dokumen dikeluarkan dari kategori"],
    "case.assign": ["case", "Dokumen dimasukkan ke kasus"],
    "case.unassign": ["case", "Dokumen dikeluarkan dari kasus"],
    "document.import": ["document", "Dokumen diimpor"],
    "document.rename": ["document", "Dokumen diganti nama"],
    "document.delete": ["document", "Dokumen dihapus"],
  };

  const page = { events: [], hasMore: false };

  function fail(text) {
    $("hist-msg").hidden = !text;
    $("hist-msg").textContent = text || "";
  }

  function fillKinds() {
    const type = $("hist-type").value;
    const select = $("hist-kind");
    select.replaceChildren(new Option("Semua aktivitas", ""));
    for (const [kind, [objectType, label]] of Object.entries(KINDS)) {
      if (!type || type === objectType) select.appendChild(new Option(label, kind));
    }
  }

  function filter(beforeId) {
    const f = { limit: 100 };
    if ($("hist-type").value) f.objectType = $("hist-type").value;
    if ($("hist-kind").value) f.kind = $("hist-kind").value;
    if ($("hist-text").value.trim()) f.text = $("hist-text").value.trim();
    if (beforeId != null) f.beforeId = beforeId;
    return f;
  }

  async function load(append) {
    fail("");
    const before = append && page.events.length ? page.events[page.events.length - 1].id : null;
    let result;
    try {
      result = await invoke("history_list", { filter: filter(before) });
    } catch (e) {
      return void fail(String(e));
    }
    page.events = append ? page.events.concat(result.events) : result.events;
    page.hasMore = result.hasMore;
    render();
  }

  function when(at) {
    const d = new Date(String(at).replace(" ", "T") + "Z");
    return Number.isNaN(d.getTime()) ? at : d.toLocaleString("id-ID");
  }

  function action(label, run) {
    const b = el("button", "", label);
    b.type = "button";
    b.addEventListener("click", run);
    return b;
  }

  function row(e) {
    const box = el("article", "hist-row");
    const head = el("div", "hist-head");
    const kind = KINDS[e.kind];
    head.append(el("span", "hist-kind", kind ? kind[1] : e.kind), el("span", "hist-label", e.label), el("span", "hist-time", when(e.at)));
    box.append(head, el("p", "hist-summary", e.summary));
    const actions = el("div", "hist-actions");
    if (e.documentExists && e.start != null) {
      actions.appendChild(action("Buka kutipan", () => {
        dlg.close();
        goTo(e.documentId, e.start, e.end);
        loadContext(e.documentId, e.start, e.end, e.codeExists ? e.codeId : null);
      }));
    } else if (e.documentExists) {
      actions.appendChild(action("Buka dokumen", () => { dlg.close(); openDoc(e.documentId); }));
    }
    if (e.codeExists) actions.appendChild(action("Buka kode", () => { dlg.close(); showCode(e.codeId); }));
    const gone = (e.documentId != null && !e.documentExists) || (e.codeId != null && !e.codeExists);
    if (gone) actions.appendChild(el("span", "hist-gone", "Objek terkait sudah dihapus."));
    if (actions.childNodes.length) box.appendChild(actions);
    return box;
  }

  function render() {
    const list = $("hist-list");
    list.replaceChildren();
    if (!page.events.length) list.appendChild(el("p", "empty-note", "Tidak ada aktivitas yang cocok."));
    for (const e of page.events) list.appendChild(row(e));
    $("hist-more").hidden = !page.hasMore;
  }

  async function open() {
    if (!st.snap) return;
    $("hist-type").value = "";
    $("hist-text").value = "";
    fillKinds();
    dlg.showModal();
    await load(false);
  }

  $("btn-history").addEventListener("click", open);
  $("hist-close").addEventListener("click", () => dlg.close());
  $("hist-type").addEventListener("change", () => { fillKinds(); load(false); });
  $("hist-kind").addEventListener("change", () => load(false));
  $("hist-form").addEventListener("submit", (ev) => { ev.preventDefault(); load(false); });
  $("hist-more").addEventListener("click", () => load(true));
})();
