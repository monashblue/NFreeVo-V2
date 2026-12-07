// Run: node app/ui/logic.test.js
const assert = require("node:assert");
const { descendantIds, memoValue, memoTarget } = require("./logic.js");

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
