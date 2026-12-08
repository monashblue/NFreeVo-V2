(() => {
  const { invoke } = window.__TAURI__.core;
  const { save } = window.__TAURI__.dialog;
  const { $, el, st, goTo, snippetButton, shorten } = window.NFV_UI;
  const known = { codes: new Set(), cases: new Set() };
  let shown = null; // the request behind the table on screen, so an export matches it

  const fail = (text) => {
    $("an-msg").hidden = !text;
    $("an-msg").textContent = text || "";
  };

  function pathOf(list, item) {
    const names = [];
    for (let cur = item, guard = 0; cur && guard < 50; cur = list.find((x) => x.id === cur.parentId), guard++) names.unshift(cur.name);
    return names.join(" / ");
  }

  // Rebuilds a checklist. Items seen before keep their state; the first time, everything is on for codes.
  function fillChecklist(box, items, labelOf, seen, onByDefault) {
    const before = new Map([...box.querySelectorAll("input")].map((i) => [Number(i.value), i.checked]));
    box.replaceChildren();
    for (const it of items) {
      const label = el("label");
      const cb = el("input");
      cb.type = "checkbox";
      cb.value = it.id;
      cb.checked = before.has(it.id) ? before.get(it.id) : !seen.has(it.id) && onByDefault;
      label.append(cb, document.createTextNode(labelOf(it)));
      box.appendChild(label);
      seen.add(it.id);
    }
    if (!items.length) box.appendChild(el("p", "empty-note", "Belum ada."));
  }

  function clearOut(node) {
    const box = $("fw-out");
    box.onscroll = null;
    box.onkeydown = null;
    box.removeAttribute("tabindex");
    if (node) box.replaceChildren(node);
    else box.replaceChildren();
  }

  function open() {
    const codes = [...st.snap.codes].sort((a, b) => pathOf(st.snap.codes, a).localeCompare(pathOf(st.snap.codes, b)));
    fillChecklist($("fw-codes"), codes, (c) => pathOf(st.snap.codes, c), known.codes, true);
    fillChecklist($("fw-cases"), st.snap.cases || [], (c) => c.name, known.cases, false);
    const cats = st.snap.categories || [];
    const sel = $("fw-cat");
    const keep = sel.value;
    sel.replaceChildren();
    const all = el("option", "", "Semua kasus");
    all.value = "";
    sel.appendChild(all);
    for (const c of [...cats].sort((a, b) => pathOf(cats, a).localeCompare(pathOf(cats, b)))) {
      const o = el("option", "", pathOf(cats, c));
      o.value = c.id;
      sel.appendChild(o);
    }
    if ([...sel.options].some((o) => o.value === keep)) sel.value = keep;
    clearOut(el("p", "empty-note", "Pilih kode dan kasus, lalu Tampilkan."));
    $("fw-detail").replaceChildren();
    $("fw-xlsx").disabled = $("fw-csv").disabled = true;
    shown = null;
  }

  const checked = (boxId) => [...$(boxId).querySelectorAll("input:checked")].map((i) => Number(i.value));

  function request() {
    const caseIds = checked("fw-cases");
    return {
      codeIds: checked("fw-codes"),
      includeChildren: $("fw-children").checked,
      caseIds: caseIds.length ? caseIds : null,
      categoryId: $("fw-cat").value === "" ? null : Number($("fw-cat").value),
      includeUnassigned: $("fw-unassigned").checked,
      sort: $("fw-sort").value,
    };
  }

  let detailSeq = 0;

  async function showDetail(r, colIndex, row, col, cell, button) {
    const seq = ++detailSeq;
    for (const b of $("fw-out").querySelectorAll("td button[aria-pressed]")) b.setAttribute("aria-pressed", "false");
    button.setAttribute("aria-pressed", "true");
    fail("");
    $("fw-detail").replaceChildren(el("p", "empty-note", "Memuat kutipan..."));
    let detail;
    try {
      detail = await invoke("framework_cell", {
        caseId: row.caseId,
        codeId: col.codeId,
        includeChildren: !!(shown && shown.includeChildren),
      });
    } catch (e) {
      if (seq !== detailSeq) return;
      $("fw-detail").replaceChildren();
      fail(String(e));
      return;
    }
    if (seq !== detailSeq) return;
    const box = el("div");
    box.appendChild(el("h3", "", row.name + " / " + col.path + ": " + detail.excerpts.length + " kutipan"));
    if (row.caseId != null) {
      const area = el("textarea");
      area.value = detail.summary || "";
      area.maxLength = 5000;
      area.setAttribute("aria-label", "Ringkasan sel");
      area.placeholder = "Ringkasan Anda untuk sel ini. Kutipan di bawah tetap tersimpan apa adanya.";
      const saveBtn = el("button", "primary", "Simpan ringkasan");
      saveBtn.type = "button";
      const status = el("span", "hint");
      saveBtn.addEventListener("click", async () => {
        status.textContent = "";
        fail("");
        try {
          await invoke("framework_summary_set", { caseId: row.caseId, codeId: col.codeId, body: area.value });
          cell.hasSummary = !!area.value.trim();
          const liveBtn = $("fw-out").querySelector(`tr[data-r="${r}"] button[data-c="${colIndex}"]`) || button;
          liveBtn.classList.toggle("has-sum", cell.hasSummary);
          liveBtn.title = cell.hasSummary ? "Ada ringkasan" : cell.state === "empty" ? "Ada dokumen, tidak ada kutipan" : "Lihat kutipan";
          status.textContent = cell.hasSummary ? "Ringkasan disimpan." : "Ringkasan dihapus.";
        } catch (e) {
          fail(String(e));
        }
      });
      const tools = el("div", "sum-tools");
      tools.append(saveBtn, status);
      box.append(area, tools);
    }
    if (!detail.excerpts.length) box.appendChild(el("p", "empty-note", "Belum ada kutipan di sel ini."));
    for (const e of detail.excerpts) {
      box.appendChild(snippetButton(e.documentName, shorten(e.quote), () => { $("an-dlg").close(); goTo(e.documentId, e.start, e.end); }));
    }
    $("fw-detail").replaceChildren(box);
  }

  // Up to WINDOW_AT rows are built in full. Larger matrices keep only the rows near the viewport
  // in the DOM, with spacer rows standing in for the rest, so the cost does not grow with the matrix.
  const WINDOW_AT = 200;
  const BUFFER = 12; // extra rows above and below the viewport
  let pressed = null; // { r, c } of the cell whose detail is open, kept across repaints

  // One click listener on the table body serves every cell. The row and column come from data attributes.
  function rowOf(row, r) {
    const tr = el("tr");
    tr.dataset.r = r;
    tr.setAttribute("aria-rowindex", String(r + 2));
    const th = Object.assign(el("th", "", row.name), { scope: "row", tabIndex: -1 });
    th.title = row.name;
    tr.appendChild(th);
    tr.appendChild(el("td", "num", String(row.documents)));
    row.cells.forEach((cell, i) => {
      if (cell.state === "noDocuments") {
        const td = el("td", "na", "tanpa dok.");
        td.title = "Kasus ini belum punya dokumen";
        return void tr.appendChild(td);
      }
      const td = el("td", "num");
      const b = el("button", "", String(cell.count));
      b.type = "button";
      b.dataset.c = i;
      b.disabled = cell.state === "empty" && row.caseId == null;
      if (cell.hasSummary) b.className = "has-sum";
      b.setAttribute("aria-pressed", pressed && pressed.r === r && pressed.c === i ? "true" : "false");
      b.title = cell.hasSummary ? "Ada ringkasan" : cell.state === "empty" ? "Ada dokumen, tidak ada kutipan" : "Lihat kutipan";
      td.appendChild(b);
      tr.appendChild(td);
    });
    tr.appendChild(el("td", "num", String(row.total)));
    return tr;
  }

  function spacer(height, span) {
    const tr = el("tr", "spacer");
    tr.setAttribute("aria-hidden", "true");
    const td = el("td");
    td.colSpan = span;
    td.style.height = height + "px";
    tr.appendChild(td);
    return tr;
  }

  function render(m) {
    pressed = null;
    const n = m.rows.length;
    const table = el("table");
    table.setAttribute("aria-rowcount", String(n + 1));
    table.appendChild(el("caption", "sr", "Framework Matrix: kasus pada baris, kode pada kolom"));
    const head = el("tr");
    for (const h of ["Kasus", "Dok."]) head.appendChild(Object.assign(el("th", "", h), { scope: "col" }));
    for (const c of m.columns) {
      const th = Object.assign(el("th", "", c.path), { scope: "col" });
      th.title = c.path;
      head.appendChild(th);
    }
    head.appendChild(Object.assign(el("th", "", "Total"), { scope: "col" }));
    const thead = el("thead");
    thead.appendChild(head);
    const tbody = el("tbody");
    const box = $("fw-out");
    box.tabIndex = 0;
    box.setAttribute("aria-label", "Tabel Framework Matrix");
    box.onscroll = null;
    box.onkeydown = null;
    tbody.addEventListener("click", (ev) => {
      const b = ev.target.closest("button[data-c]");
      if (!b || b.disabled) return;
      const r = Number(b.closest("tr").dataset.r);
      const col = Number(b.dataset.c);
      pressed = { r, c: col };
      showDetail(r, col, m.rows[r], m.columns[col], m.rows[r].cells[col], b);
    });
    table.append(thead, tbody);

    let active = null; // { r, c } (-1 for row header)
    let preferredCol = 0;
    tbody.addEventListener("focusin", (ev) => {
      const tr = ev.target.closest("tr[data-r]");
      if (!tr) return;
      const r = Number(tr.dataset.r);
      const c = ev.target.dataset && ev.target.dataset.c != null ? Number(ev.target.dataset.c) : -1;
      active = { r, c };
      if (c >= 0) preferredCol = c;
    });

    let rowH = 1;
    let from = -1;
    let to = -1;
    let paint = () => {};

    if (n <= WINDOW_AT) {
      for (let r = 0; r < n; r++) tbody.appendChild(rowOf(m.rows[r], r));
      box.replaceChildren(table);
      rowH = Math.max(1, tbody.firstChild.getBoundingClientRect().height);
    } else {
      // Windowed. Rows have one fixed height (see .fw-out in style.css), measured once from the first row.
      const span = m.columns.length + 3;
      tbody.appendChild(rowOf(m.rows[0], 0));
      box.replaceChildren(table);
      rowH = Math.max(1, tbody.firstChild.getBoundingClientRect().height);
      paint = (ensureRow) => {
        const top = Math.max(0, box.scrollTop - thead.offsetHeight);
        let first = Math.max(0, Math.floor(top / rowH) - BUFFER);
        let last = Math.min(n, Math.ceil((top + box.clientHeight) / rowH) + BUFFER);
        if (ensureRow != null) {
          first = Math.min(first, ensureRow);
          last = Math.max(last, ensureRow + 1);
        }
        if (first === from && last === to) return;
        const keepFocus = tbody.contains(document.activeElement) ? active : null;
        from = first;
        to = last;
        const part = document.createDocumentFragment();
        if (first > 0) part.appendChild(spacer(first * rowH, span));
        for (let r = first; r < last; r++) part.appendChild(rowOf(m.rows[r], r));
        if (last < n) part.appendChild(spacer((n - last) * rowH, span));
        tbody.replaceChildren(part);
        if (keepFocus && keepFocus.r >= first && keepFocus.r < last) {
          const tr = tbody.querySelector('tr[data-r="' + keepFocus.r + '"]');
          const elFocus = tr && (keepFocus.c >= 0 ? tr.querySelector('button[data-c="' + keepFocus.c + '"]') : tr.querySelector("th[scope=row]"));
          if (elFocus) elFocus.focus({ preventScroll: true });
        }
      };
      let queued = false;
      box.onscroll = () => {
        if (queued) return;
        queued = true;
        requestAnimationFrame(() => { queued = false; paint(); });
      };
      paint();
    }

    const ensureRowVisible = (r) => {
      const maxScroll = Math.max(0, box.scrollHeight - box.clientHeight);
      const headerHeight = thead.offsetHeight;
      const rowTop = headerHeight + r * rowH;
      const rowBottom = rowTop + rowH;
      if (r === 0) box.scrollTop = 0;
      else if (rowTop < box.scrollTop) box.scrollTop = Math.max(0, rowTop - headerHeight);
      else if (rowBottom > box.scrollTop + box.clientHeight) box.scrollTop = Math.min(maxScroll, rowBottom - box.clientHeight);
      else if (n > WINDOW_AT && (r < from || r >= to)) box.scrollTop = Math.min(maxScroll, Math.max(0, rowTop - headerHeight));
      paint(r);
    };

    const ensureColVisible = (target) => {
      const boxRect = box.getBoundingClientRect();
      const rect = target.getBoundingClientRect();
      const headW = thead.querySelector("th")?.getBoundingClientRect().width || 0;
      if (rect.left < boxRect.left + headW) box.scrollLeft = Math.max(0, box.scrollLeft - (boxRect.left + headW - rect.left) - 8);
      else if (rect.right > boxRect.right) box.scrollLeft += rect.right - boxRect.right + 8;
    };

    const focusCell = (r, colHint, mode) => {
      const rowIdx = Math.max(0, Math.min(n - 1, r));
      ensureRowVisible(rowIdx);
      const tr = tbody.querySelector('tr[data-r="' + rowIdx + '"]');
      if (!tr) return;
      const btns = [...tr.querySelectorAll("button[data-c]:not([disabled])")];
      let target = null;
      if (colHint === -1 && mode !== "first" && mode !== "last") {
        target = tr.querySelector("th[scope=row]");
      } else {
        const exact = colHint >= 0 ? tr.querySelector('button[data-c="' + colHint + '"]:not([disabled])') : null;
        if (exact) target = exact;
        else if (mode === "last" && btns.length) target = btns[btns.length - 1];
        else if (mode === "first" && btns.length) target = btns[0];
        else if (btns.length) target = btns.reduce((a, b) => Math.abs(Number(b.dataset.c) - colHint) < Math.abs(Number(a.dataset.c) - colHint) ? b : a);
        else target = tr.querySelector("th[scope=row]");
      }
      if (!target) return;
      ensureColVisible(target);
      target.focus({ preventScroll: true });
      active = { r: rowIdx, c: target.dataset && target.dataset.c != null ? Number(target.dataset.c) : -1 };
    };

    box.onkeydown = (ev) => {
      if (ev.target !== box && !tbody.contains(ev.target)) return;
      const pageStep = Math.max(1, Math.floor((box.clientHeight - thead.offsetHeight) / rowH) - 1);
      const tr = ev.target === box ? null : ev.target.closest("tr[data-r]");
      const curR = tr ? Number(tr.dataset.r) : 0;
      const curC = tr && ev.target.dataset && ev.target.dataset.c != null ? Number(ev.target.dataset.c) : -1;
      if (curC >= 0) preferredCol = curC;

      switch (ev.key) {
        case "ArrowDown":
          ev.preventDefault();
          focusCell(ev.target === box ? 0 : curR + 1, preferredCol);
          break;
        case "ArrowUp":
          ev.preventDefault();
          focusCell(ev.target === box ? 0 : curR - 1, preferredCol);
          break;
        case "PageDown":
          ev.preventDefault();
          focusCell(ev.target === box ? 0 : curR + pageStep, preferredCol);
          break;
        case "PageUp":
          ev.preventDefault();
          focusCell(ev.target === box ? 0 : curR - pageStep, preferredCol);
          break;
        case "Home":
          ev.preventDefault();
          if (ev.ctrlKey) { preferredCol = 0; focusCell(0, 0, "first"); }
          else focusCell(curR, 0, "first");
          break;
        case "End":
          ev.preventDefault();
          if (ev.ctrlKey) focusCell(n - 1, preferredCol, "last");
          else focusCell(curR, m.columns.length - 1, "last");
          break;
        case "ArrowRight": {
          ev.preventDefault();
          if (!tr) return void focusCell(0, 0, "first");
          const next = [...tr.querySelectorAll("button[data-c]:not([disabled])")].find((b) => Number(b.dataset.c) > curC);
          if (next) { preferredCol = Number(next.dataset.c); focusCell(curR, preferredCol); }
          break;
        }
        case "ArrowLeft": {
          ev.preventDefault();
          if (!tr) return void focusCell(0, -1);
          const prev = [...tr.querySelectorAll("button[data-c]:not([disabled])")].filter((b) => Number(b.dataset.c) < curC).pop();
          if (prev) { preferredCol = Number(prev.dataset.c); focusCell(curR, preferredCol); }
          else focusCell(curR, -1);
          break;
        }
      }
    };
  }

  async function run() {
    detailSeq++;
    fail("");
    $("fw-detail").replaceChildren();
    const req = request();
    clearOut(el("p", "empty-note", "Memuat..."));
    try {
      const m = await invoke("framework", { request: req });
      shown = req;
      if (!m.rows.length) clearOut(el("p", "empty-note", "Tidak ada kasus yang cocok dengan filter ini."));
      else render(m);
      $("fw-xlsx").disabled = $("fw-csv").disabled = !m.rows.length;
    } catch (e) {
      clearOut();
      fail(String(e));
    }
  }

  async function exportAs(format) {
    if (!shown) return;
    const path = await save({ defaultPath: "framework-matrix." + format, filters: [{ name: format === "xlsx" ? "Excel" : "CSV", extensions: [format] }] });
    if (!path) return;
    fail("");
    try {
      await invoke("export_framework", { format, path, request: shown });
      $("fw-out").prepend(el("p", "hint", "Matriks disimpan."));
    } catch (e) {
      fail(String(e));
    }
  }

  $("btn-analysis").addEventListener("click", open);
  $("fw-run").addEventListener("click", run);
  $("fw-xlsx").addEventListener("click", () => exportAs("xlsx"));
  $("fw-csv").addEventListener("click", () => exportAs("csv"));
})();
