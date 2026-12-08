// Run: node app/ui/logic.test.js
const assert = require("node:assert");
const { descendantIds, memoValue, memoTarget, segments, stripeCodeIds, createLocator } = require("./logic.js");

const items = [{ id: 1, parentId: null }, { id: 2, parentId: 1 }, { id: 3, parentId: 2 }, { id: 4, parentId: null }];
assert.deepStrictEqual([...descendantIds(items, 1)].sort(), [1, 2, 3]);
assert.deepStrictEqual([...descendantIds(items, 4)], [4]);
// A corrupted loop (2 -> 3 -> 2) must still terminate.
assert.deepStrictEqual([...descendantIds([{ id: 2, parentId: 3 }, { id: 3, parentId: 2 }], 2)].sort(), [2, 3]);
assert.strictEqual(memoValue({ documentId: 3, codeId: null }), "d:3");
assert.strictEqual(memoValue({ documentId: null, codeId: 7 }), "c:7");
assert.strictEqual(memoValue({ documentId: null, codeId: null }), "");
assert.deepStrictEqual(memoTarget("d:3"), { documentId: 3, codeId: null });
assert.deepStrictEqual(memoTarget("c:7"), { documentId: null, codeId: 7 });
assert.deepStrictEqual(memoTarget(""), { documentId: null, codeId: null });
assert.deepStrictEqual(memoTarget("x:1"), { documentId: null, codeId: null });
console.log("logic.test.js lulus");


// Overlapping codes create explicit, deterministic segments for multi-code display.
assert.deepStrictEqual(segments(8, [
  { codeId: 9, start: 0, end: 5 },
  { codeId: 4, start: 2, end: 8 },
]), [
  { start: 0, end: 2, codeIds: [9] },
  { start: 2, end: 5, codeIds: [9, 4] },
  { start: 5, end: 8, codeIds: [4] },
]);
assert.deepStrictEqual(stripeCodeIds([
  { codeId: 9 }, { codeId: 4 }, { codeId: 9 }, { codeId: 20 },
], [4, 9, 12]), [4, 9, 20]);
// UTF-16 offsets include both code units of an emoji.
assert.deepStrictEqual(segments("😀x".length, [{ codeId: 1, start: 2, end: 3 }]), [
  { start: 0, end: 2, codeIds: [] },
  { start: 2, end: 3, codeIds: [1] },
]);
console.log("coding stripes logic lulus");

const locateTextNode = createLocator([4, 3, 5]);
assert.deepStrictEqual(locateTextNode(0), { index: 0, offset: 0 });
assert.deepStrictEqual(locateTextNode(4), { index: 0, offset: 4 });
assert.deepStrictEqual(locateTextNode(5), { index: 1, offset: 1 });
assert.deepStrictEqual(locateTextNode(12), { index: 2, offset: 5 });
assert.strictEqual(locateTextNode(13), null);
console.log("offset locator lulus");
assert.deepStrictEqual(segments(10, [
  { codeId: 7, start: 0, end: 5 },
  { codeId: 7, start: 5, end: 10 },
]), [{ start: 0, end: 10, codeIds: [7] }]);
assert.deepStrictEqual(segments(5, [{ codeId: 3, start: -2, end: 8 }]), [
  { start: 0, end: 5, codeIds: [3] },
]);
console.log("interval boundary checks lulus");
