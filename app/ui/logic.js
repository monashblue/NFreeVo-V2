// Pure helpers, no DOM. Offsets are UTF-16, as JavaScript reports them.
(function (root) {
  // Splits [0, length) at every coding boundary: [{start, end, codeIds}].
  function segments(length, codings) {
    const cuts = new Set([0, length]);
    for (const c of codings) {
      cuts.add(Math.max(0, Math.min(length, c.start)));
      cuts.add(Math.max(0, Math.min(length, c.end)));
    }
    const points = [...cuts].sort((a, b) => a - b);
    const out = [];
    for (let i = 0; i < points.length - 1; i++) {
      const start = points[i], end = points[i + 1];
      const codeIds = [];
      for (const c of codings) {
        if (c.start < end && c.end > start && !codeIds.includes(c.codeId)) codeIds.push(c.codeId);
      }
      out.push({ start, end, codeIds });
    }
    return out;
  }

  // Parents before children, each with its depth. Orphans and loops are listed at depth 0.
  function orderTree(items) {
    const byParent = new Map();
    const ids = new Set(items.map((i) => i.id));
    for (const it of items) {
      const key = it.parentId != null && ids.has(it.parentId) ? it.parentId : null;
      if (!byParent.has(key)) byParent.set(key, []);
      byParent.get(key).push(it);
    }
    const out = [], seen = new Set();
    const walk = (key, depth) => {
      for (const it of byParent.get(key) || []) {
        if (seen.has(it.id)) continue;
        seen.add(it.id);
        out.push({ ...it, depth });
        walk(it.id, depth + 1);
      }
    };
    walk(null, 0);
    for (const it of items) if (!seen.has(it.id)) out.push({ ...it, depth: 0 });
    return out;
  }

  // Ids of `id` and everything below it. Safe on loops.
  function descendantIds(items, id) {
    const out = new Set([id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const it of items) {
        if (it.parentId != null && out.has(it.parentId) && !out.has(it.id)) { out.add(it.id); grew = true; }
      }
    }
    return out;
  }

  // Finds which text node holds `offset`, given the node lengths in order.
  function locate(lengths, offset) {
    let rest = offset;
    for (let i = 0; i < lengths.length; i++) {
      if (rest <= lengths[i]) return { index: i, offset: rest };
      rest -= lengths[i];
    }
    return null;
  }

  // Memo link as one select value: "" (none), "d:12" (document) or "c:5" (code).
  const memoValue = (m) => (m.documentId != null ? "d:" + m.documentId : m.codeId != null ? "c:" + m.codeId : "");
  function memoTarget(value) {
    const m = /^([dc]):(\d+)$/.exec(value);
    if (!m) return { documentId: null, codeId: null };
    return m[1] === "d" ? { documentId: Number(m[2]), codeId: null } : { documentId: null, codeId: Number(m[2]) };
  }

  const api = { segments, orderTree, locate, descendantIds, memoValue, memoTarget };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.NFV = api;
})(typeof window !== "undefined" ? window : globalThis);
