(() => {
  const { $, el, st, hasProject, shorten, ask, call, done, smallButton, parentOptions } = window.NFV_UI;
  const cats = () => st.snap.categories || [];
  const toId = (v) => (v === "" || v == null ? null : Number(v));

  function descendants(id) {
    const out = new Set([id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const c of cats()) {
        if (c.parentId != null && out.has(c.parentId) && !out.has(c.id)) { out.add(c.id); grew = true; }
      }
    }
    return out;
  }

  function depthOf(c) {
    let d = 0;
    for (let p = c.parentId; p != null; d++) p = cats().find((x) => x.id === p)?.parentId ?? null;
    return d;
  }

  // Depth-first order so children follow their parent.
  function ordered() {
    const all = cats(), out = [];
    const walk = (parent) => all.filter((c) => c.parentId === parent).forEach((c) => { out.push(c); walk(c.id); });
    walk(null);
    return out;
  }

  function render() {
    const box = $("cats");
    box.replaceChildren();
    if (!hasProject()) return void box.appendChild(el("p", "empty-note", "Buka atau buat proyek."));
    if (!cats().length) {
      box.appendChild(el("p", "empty-note", "Belum ada kategori. Kategori mengelompokkan kasus dan dokumen. Kode tematik tetap dikelola di daftar kode."));
    }
    for (const c of ordered()) {
      const wrap = el("div", "case");
      wrap.style.marginLeft = depthOf(c) * 12 + "px";
      wrap.append(el("div", "case-name", c.name), el("div", "case-meta", "Kasus: " + c.caseIds.length + ". Dokumen: " + c.documentIds.length + "."));
      if (c.description) wrap.appendChild(el("div", "case-meta", c.description));
      const tools = el("div", "tools");
      tools.append(
        smallButton("Anggota", "Atur anggota kategori " + c.name, () => members(c)),
        smallButton("Lihat", "Lihat isi kategori " + c.name, () => show(c)),
        smallButton("Ubah", "Ubah kategori " + c.name, () => edit(c)),
        smallButton("Pindah", "Pindahkan kategori " + c.name, () => move(c)),
        smallButton("Hapus", "Hapus kategori " + c.name, () => remove(c)),
      );
      wrap.appendChild(tools);
      box.appendChild(wrap);
    }
  }

  async function add() {
    const v = await ask({
      title: "Kategori baru",
      fields: [{ label: "Nama kategori" }, { label: "Deskripsi", type: "textarea" }, { label: "Induk", options: parentOptions(cats(), new Set(), "Tingkat atas"), value: "" }],
    });
    if (v) await done(await call("category_new", { name: v[0], description: v[1], parentId: toId(v[2]) }), "Kategori disimpan.");
  }

  async function edit(c) {
    const v = await ask({ title: "Ubah kategori", fields: [{ label: "Nama kategori", value: c.name }, { label: "Deskripsi", type: "textarea", value: c.description }] });
    if (v) await done(await call("category_update", { categoryId: c.id, name: v[0], description: v[1] }), "Kategori diubah.");
  }

  async function move(c) {
    const v = await ask({
      title: "Pindahkan kategori \"" + shorten(c.name) + "\"",
      text: "Subkategori ikut berpindah. Kategori tidak dapat dipindahkan ke dirinya sendiri atau ke subkategorinya.",
      fields: [{ label: "Induk baru", options: parentOptions(cats(), descendants(c.id), "Tingkat atas"), value: c.parentId == null ? "" : c.parentId }],
    });
    if (v) await done(await call("category_move", { categoryId: c.id, parentId: toId(v[0]) }), "Kategori dipindahkan.");
  }

  async function remove(c) {
    const kids = cats().filter((x) => x.parentId === c.id).length;
    const v = await ask({
      title: "Hapus kategori?",
      text: "Kategori \"" + shorten(c.name) + "\" dihapus bersama hubungannya dengan " + c.caseIds.length + " kasus dan " + c.documentIds.length + " dokumen. Kasus dan dokumen tetap ada. "
        + (kids ? kids + " subkategori naik satu tingkat. " : "") + "Backup proyek dibuat otomatis lebih dulu.",
      ok: "Hapus kategori", danger: true,
    });
    if (!v) return;
    const r = await call("category_delete", { categoryId: c.id });
    await done(r, r.ok ? "Kategori dihapus. Backup: " + r.v.backup : "");
  }

  // Sets which cases and documents belong to this category, one yes or no per object.
  async function members(c) {
    const yn = [{ value: "0", label: "Tidak" }, { value: "1", label: "Ya" }];
    const cases = st.snap.cases, docs = st.snap.documents;
    if (!cases.length && !docs.length) return void (await ask({ title: "Belum ada kasus atau dokumen", ok: "Tutup" }));
    const fields = [
      ...cases.map((x) => ({ label: "Kasus " + x.name, options: yn, value: c.caseIds.includes(x.id) ? "1" : "0" })),
      ...docs.map((x) => ({ label: "Dokumen " + x.name, options: yn, value: c.documentIds.includes(x.id) ? "1" : "0" })),
    ];
    const v = await ask({ title: "Anggota kategori \"" + shorten(c.name) + "\"", fields });
    if (!v) return;
    let ok = true;
    const apply = async (cmd, key, id, has, want, current) => {
      if (!ok || has === want) return;
      const ids = want ? [...current, c.id] : current.filter((x) => x !== c.id);
      ok = (await call(cmd, { [key]: id, categoryIds: ids })).ok;
    };
    for (let i = 0; i < cases.length; i++) {
      const cur = cats().filter((k) => k.caseIds.includes(cases[i].id)).map((k) => k.id);
      await apply("category_set_case", "caseId", cases[i].id, cur.includes(c.id), v[i] === "1", cur);
    }
    for (let i = 0; i < docs.length; i++) {
      const cur = cats().filter((k) => k.documentIds.includes(docs[i].id)).map((k) => k.id);
      await apply("category_set_document", "documentId", docs[i].id, cur.includes(c.id), v[cases.length + i] === "1", cur);
    }
    await done({ ok }, "Anggota kategori disimpan.");
  }

  async function show(c) {
    const r = await call("category_filter", { categoryId: c.id, includeDescendants: true });
    if (!r.ok) return;
    const names = (ids, list) => ids.map((id) => list.find((x) => x.id === id)?.name).filter(Boolean).join(", ") || "tidak ada";
    await ask({
      title: "Isi kategori \"" + shorten(c.name) + "\"",
      text: "Termasuk subkategori. Kasus: " + names(r.v.caseIds, st.snap.cases) + ". Dokumen: " + names(r.v.documentIds, st.snap.documents) + ".",
      ok: "Tutup",
    });
  }

  $("cat-new").addEventListener("click", add);
  window.NFV_CLASS = { render };
  render();
})();
