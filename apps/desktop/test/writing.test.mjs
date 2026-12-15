import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  parseSkill,
  applyText,
  localApi,
  readStream,
  messages,
  builtins,
} from "../src/writing.ts";

test("reads the provided example and plain Markdown", () => {
  const skill = parseSkill(
    readFileSync(
      new URL("../../../docs/skills/dialogue/SKILL.md", import.meta.url),
      "utf8",
    ),
  );
  assert.equal(skill.name, "对话潜台词");
  assert.match(skill.body, /潜|动机/);
  assert.doesNotMatch(skill.body, /description:/);
  assert.equal(parseSkill("# 诗意\n简短").name, "诗意");
  assert.equal(parseSkill("写两句", "试写.md").name, "试写");
});
test("supports BOM, CRLF, folded descriptions and rejects invalid skills", () => {
  const skill = parseSkill(
    '\uFEFF---\r\nname: "场景"\r\ndescription: >-\r\n  雨夜\r\n  风声\r\n---\r\n写作',
  );
  assert.deepEqual(skill, {
    name: "场景",
    description: "雨夜 风声",
    body: "写作",
  });
  for (const input of [
    "",
    "---\nname: broken",
    "---\nname: empty\n---",
    "a\0b",
  ])
    assert.throws(() => parseSkill(input));
});
test("only accepts port numbers on loopback", () => {
  assert.equal(localApi("7331"), "http://127.0.0.1:7331/v1");
  for (const address of [
    "0",
    "-1",
    "65536",
    "http://example.invalid",
    "1234@example.invalid",
    "1234/path",
  ])
    assert.throws(() => localApi(address));
});
test("prompt uses the selected skill, author request, selection and optional previous text", () => {
  const prompt = messages(
    builtins[1],
    "要求",
    "书",
    "章",
    "片段",
    "前情",
    true,
  );
  assert.ok(prompt[0].content.includes(builtins[1].body));
  assert.match(prompt[1].content, /前情.*选中片段.*片段.*要求/s);
  assert.throws(() => messages(builtins[0], "", "书", "章", "", "", false));
});
test("replace uses the whole chapter for collapsed selection and keeps surrounding text for a range", () => {
  const source = { id: "1", markdown: "甲乙丙", range: { start: 1, end: 1 } };
  assert.equal(applyText(source, "丁", true), "丁");
  assert.equal(applyText(source, "丁", false), "甲乙丙\n\n丁");
  source.range.end = 2;
  assert.equal(applyText(source, "丁", true), "甲丁丙");
});
function bytes(text) {
  return new ReadableStream({
    start(controller) {
      for (const b of new TextEncoder().encode(text))
        controller.enqueue(Uint8Array.of(b));
      controller.close();
    },
  });
}
test("decodes streamed UTF-8 across packet boundaries, handling completion and interruptions", async () => {
  let received = "";
  const packet = 'data: {"choices":[{"delta":{"content":"冬日"}}]}\r\n\r\n';
  assert.equal(
    await readStream(bytes(packet + "data: [DONE]"), (s) => (received = s)),
    false,
  );
  assert.equal(received, "冬日");
  await assert.rejects(
    readStream(bytes(packet), () => {}),
    /中断/,
  );
  assert.equal(
    await readStream(
      bytes(packet + 'data: {"choices":[{"finish_reason":"length"}]}\n'),
      () => {},
    ),
    true,
  );
});
