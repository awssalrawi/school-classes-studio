#!/usr/bin/env node
// The test server resolves "claude" to this executable in its private PATH.
import { readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
assert.equal(process.argv[4], "curriculum-planner");
const dir = process.argv.at(-1).match(/Read (data\/work\/ingest-[^/]+)\/class.json/)[1];
const read = (path) => JSON.parse(readFileSync(dir + "/" + path, "utf8"));
const {
  classId,
  books: [{ id: bookId, pages }],
} = read("class.json");
const [heading] = read("books/" + bookId + "/book-structure.json");
assert.equal(pages, 3);
const title = heading.children[0].title;
const ref = { bookId, pageStart: 1, pageEnd: pages, headingPath: [heading.title] };
const items = ["video", "practice"].map((kind, order) => ({
  id: order + 1,
  order,
  kind,
  title,
  goal: title,
  bookRefs: [ref],
  status: "queued",
  outputs: [],
  attempts: 0,
}));
const part = { id: 1, order: 0, title, items };
const plan = {
  id: 0,
  classId,
  version: 1,
  status: "draft",
  createdAt: new Date().toISOString(),
  skippedRanges: [],
  chapters: [{ id: 1, order: 0, title: heading.title, parts: [part] }],
};
writeFileSync(dir + "/plan.json", JSON.stringify(plan));
writeFileSync(
  dir + "/coverage.json",
  JSON.stringify([{ ...ref, planId: 0, itemIds: [1, 2], skipped: false }]),
);
