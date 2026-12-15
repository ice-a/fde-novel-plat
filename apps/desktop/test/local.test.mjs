import test from "node:test";
import assert from "node:assert/strict";
import { renderToStaticMarkup } from "react-dom/server";
import { preview } from "../src/markdown.ts";
import {
  current,
  initial,
  merge,
  removeBook,
  removeChapter,
  validate,
  exportBook,
  count,
} from "../src/store.ts";

test("Markdown renders headings, tasks, tables, code and emphasis", () => {
  const html = renderToStaticMarkup(
    preview(
      "# 标题\n\n> **重点**\n\n- [x] 任务\n\n|人|地点|\n|---|---|\n|甲|城南|\n\n```\n<x>\n```",
    ),
  );
  for (const piece of [
    "<h1>标题</h1>",
    "<blockquote>",
    "<strong>重点</strong>",
    "<table>",
    "<td>城南</td>",
    "<code>&lt;x&gt;</code>",
    'checked=""',
  ])
    assert.ok(html.includes(piece), html);
});
test("preview never loads external media or creates navigable links", () => {
  const html = renderToStaticMarkup(
    preview(
      '![远山](https://example.invalid/image) [链接](https://example.invalid)\n\n<img src="https://example.invalid">\n\n<script>alert(1)</script>',
    ),
  );
  assert.doesNotMatch(html, /<(?:a |img|script|iframe)/);
  assert.match(html, /&lt;script&gt;/);
  assert.match(html, /远山/);
});
test("a restore appends independent copies and selects the restored chapter", () => {
  const data = initial();
  const restored = validate(merge(data, JSON.parse(JSON.stringify(data))));
  assert.equal(restored.books.length, 2);
  assert.notEqual(data.selected, restored.selected);
  assert.equal(
    current(restored).active.markdown,
    current(data).active.markdown,
  );
  assert.equal(restored.books[0], data.books[0]);
});
test("reject partial or ambiguous backups", () => {
  const d = initial();
  assert.throws(() => merge(d, { ...d, books: [] }));
  assert.throws(() => merge(d, { ...d, books: [...d.books, ...d.books] }));
  assert.throws(() => merge(d, { ...d, selected: "missing" }));
  delete d.books[0].chapters[0].markdown;
  assert.throws(() => validate(d));
});
test("deletion preserves a writable chapter and does not reset sample text", () => {
  let d = initial();
  for (let i = 0; i < 3; i++) d = validate(removeChapter(d));
  assert.equal(current(d).active.markdown, "");
  assert.equal(current(validate(removeBook(d))).active.markdown, "");
});
test("export keeps raw markdown and chapter order", () => {
  const { book } = current(initial());
  const text = exportBook(book);
  assert.ok(text.startsWith("# 长夜将尽\n\n## 故人西来"));
  assert.ok(text.includes("**顾长风**"));
  assert.ok(text.indexOf("灯下黑") < text.indexOf("夜访城南"));
  assert.equal(count("中 文\n𠮷"), 3);
});
