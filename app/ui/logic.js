// Pure helpers, no DOM. Offsets are UTF-16, as JavaScript reports them.
(function (root) {
  // Sweep-line split of [0, length) at coding boundaries. Runtime is
  // O(n log n + emitted active-code memberships), avoiding a full scan of
  // every coding for every boundary on documents with many references.
  function segments(length, codings) {
    const events = new Map([[0, { add: [], remove: [] }], [length, { add: [], remove: [] }]]);
    const eventAt = (point) => {
      if (!events.has(point)) events.set(point, { add: [], remove: [] });
      return events.get(point);
    };
    codings.forEach((c, index) => {
      const start = Math.max(0, Math.min(length, c.start));
      const end = Math.max(0, Math.min(length, c.end));
      if (end <= start) return;
      eventAt(start).add.push({ index, codeId: c.codeId });
      eventAt(end).remove.push(index);
    });
    const points = [...events.keys()].sort((a, b) => a - b);
    const active = new Map();
    const out = [];
    for (let i = 0; i < points.length - 1; i++) {
      const start = points[i], end = points[i + 1], event = events.get(start);
      for (const index of event.remove) active.delete(index);
      for (const item of event.add) active.set(item.index, item.codeId);
      const codeIds = [], seen = new Set();
      const orderedActive = [...active.entries()].sort((a, b) => a[0] - b[0]);
      for (const [, codeId] of orderedActive) {
        if (!seen.has(codeId)) { seen.add(codeId); codeIds.push(codeId); }
      }
      const previous = out[out.length - 1];
      if (previous && previous.end === start && previous.codeIds.length === codeIds.length
          && previous.codeIds.every((id, index) => id === codeIds[index])) {
        previous.end = end;
      } else {
        out.push({ start, end, codeIds });
      }
    }
    return out;
  }

  // Stable lane order: visible codes follow the hierarchy, unknown ids remain visible at the end.
  function stripeCodeIds(codings, orderedCodeIds) {
    const used = new Set(codings.map((c) => c.codeId));
    const out = orderedCodeIds.filter((id) => used.delete(id));
    for (const c of codings) if (used.delete(c.codeId)) out.push(c.codeId);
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

  // Precomputed UTF-16 text-node locator for repeated range mapping.
  function createLocator(lengths) {
    const ends = [];
    let total = 0;
    for (const length of lengths) { total += length; ends.push(total); }
    return (offset) => {
      if (!Number.isInteger(offset) || offset < 0 || offset > total || !ends.length) return null;
      let low = 0, high = ends.length - 1;
      while (low < high) {
        const mid = (low + high) >> 1;
        if (ends[mid] >= offset) high = mid;
        else low = mid + 1;
      }
      return { index: low, offset: offset - (low ? ends[low - 1] : 0) };
    };
  }

  // Memo link as one select value: "" (none), "d:12" (document) or "c:5" (code).
  const memoValue = (m) => (m.documentId != null ? "d:" + m.documentId : m.codeId != null ? "c:" + m.codeId : "");
  function memoTarget(value) {
    const m = /^([dc]):(\d+)$/.exec(value);
    if (!m) return { documentId: null, codeId: null };
    return m[1] === "d" ? { documentId: Number(m[2]), codeId: null } : { documentId: null, codeId: Number(m[2]) };
  }

  // M5 query builder: a chain "A op B op C" folds to the left into the expression tree the backend reads.
  function chainToExpr(steps) {
    let e = { t: "code", id: steps[0].code };
    for (const s of steps.slice(1)) {
      e = { t: s.op, a: e, b: { t: "code", id: s.code } };
      if (s.op === "near") e.distance = s.distance;
    }
    return e;
  }
  // Inverse of chainToExpr. Returns null for trees the chain builder cannot show (right-hand operands that are not a single code).
  function exprToChain(e) {
    const rest = [];
    let cur = e;
    while (cur && cur.t !== "code") {
      if (!cur.b || cur.b.t !== "code") return null;
      rest.push({ op: cur.t, code: cur.b.id, distance: cur.distance || 0 });
      cur = cur.a;
    }
    if (!cur || cur.t !== "code") return null;
    return [{ code: cur.id }, ...rest.reverse()];
  }

  const api = { chainToExpr, exprToChain, segments, stripeCodeIds, orderTree, locate, createLocator, descendantIds, memoValue, memoTarget };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.NFV = api;
})(typeof window !== "undefined" ? window : globalThis);
