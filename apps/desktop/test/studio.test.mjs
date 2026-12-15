import test from "node:test";
import {
  allowed,
  confirmStory,
  confirmPlan,
  appendBlueprints,
  parseDirections,
  directionPrompt,
  adoptNext,
  checkLength,
  planned,
  writable,
} from "../src/studio.ts";
import { updateBook } from "../src/store.ts";
import assert from "node:assert/strict";
import {
  chapter,
  current,
  editChapter,
  initial,
  merge,
  newBook,
  validate,
  exportBook,
} from "../src/store.ts";
import {
  createProfile,
  resolve,
  removeProfile,
  contextFor,
  parseCards,
  setDocument,
} from "../src/studio.ts";
import { endpoint, write } from "../src/writing.ts";
test("三百万字只取相关前情与收尾", () => {
  const book = newBook(
    "归乡",
    Array.from({ length: 1000 }, (_, i) =>
      chapter(String(i), "灯".repeat(3000)),
    ),
  );
  book.story.target = "300";
  book.chapters[0].summary = "旧钥匙藏在码头";
  book.chapters[998].markdown = "雪".repeat(2996) + "潮声忽起";
  const result = contextFor(book, book.chapters[999], "plan", "旧钥匙", true);
  for (const s of ["3000000 字", "旧钥匙藏在码头", "潮声忽起"])
    assert.ok(result.includes(s));
  assert.ok(result.length < 3200);
});

test("长篇走向多选只合并勾选项，承接既有蓝图，不覆盖原稿", () => {
  let book = newBook("夜航", [
    chapter("出发", "阿渡抵达码头"),
    chapter("夜雨"),
  ]);
  Object.assign(book.story, {
    brief: "回家",
    world: "群岛",
    outline: "航海",
    target: "300",
    core: "不能点火",
    timeline: "海".repeat(4000) + "晨钟惊醒渡鸦" + "夜".repeat(4000),
    threads: "丢失的信",
  });
  book.cards.push({
    name: "阿渡",
    identity: "船长",
    personality: "",
    relationships: "",
    status: "",
  });
  book.chapters[0].notes.plan = "听晨钟";
  book.chapters[1].notes.plan = "入港";
  book = confirmPlan(confirmStory(book), book.chapters[0]);
  const ch = book.chapters[0];
  const ctx = contextFor(book, ch, "prose", "晨钟惊醒渡鸦", true);
  for (const s of ["晨钟惊醒渡鸦", "300 万字", "丢失的信", "不能点火", "阿渡"])
    assert.ok(ctx.includes(s));
  assert.ok(ctx.length < 4000);
  const options = ["搜船", "拆信", "封港"].map((plot) => ({
    title: plot,
    plot,
    anchor: "钟声",
    selected: true,
  }));
  ch.notes.options = parseDirections(JSON.stringify(options));
  assert.throws(() => directionPrompt(book, ch, true));
  ch.notes.options[0].selected = ch.notes.options[2].selected = true;
  ch.notes.events = "强降雨";
  const req = directionPrompt(book, ch, true);
  assert.match(req.context, /入港.*搜船.*封港.*强降雨/s);
  assert.doesNotMatch(req.context, /拆信/);
  const output = '[{"title":"暴雨","plan":"封港前搜船"}]';
  const merged = adoptNext(book, ch, output, chapter);
  assert.equal(merged.book.chapters[1].title, "夜雨");
  assert.equal(merged.book.chapters.length, 2);
  assert.ok(!writable(merged.book, merged.book.chapters[1]));
  assert.match(merged.book.chapters[1].notes.route, /封港/);
  assert.deepEqual(editChapter(ch, { markdown: "修改" }).notes.options, []);
  book.chapters[1].markdown = "原稿";
  assert.throws(() => adoptNext(book, ch, output, chapter));
  assert.equal(book.chapters[1].markdown, "原稿");
  const restored = current(
    merge(initial(), { version: 1, books: [book], selected: ch.id }),
  );
  assert.deepEqual(restored.active.notes.options, ch.notes.options);
  assert.equal(restored.book.story.core, "不能点火");
});
test("生成大纲和单章蓝图不超过 500 字，走向限定 3～5 个", () => {
  assert.doesNotThrow(() => checkLength("海".repeat(500)));
  assert.throws(() => checkLength("海".repeat(501)));
  assert.throws(() => parseDirections("[]"));
  assert.throws(() =>
    parseDirections(
      JSON.stringify(
        Array.from({ length: 6 }, (_, i) => ({
          title: "夜",
          plot: String(i),
          anchor: "火",
        })),
      ),
    ),
  );
  assert.throws(() =>
    parseDirections(
      JSON.stringify(
        Array(3).fill({ title: "夜", plot: "同一行动", anchor: "火" }),
      ),
    ),
  );
});

test("全书确认后才可拆章，按章确认后才可写作，修改设定撤回确认", () => {
  let book = newBook("航行");
  book.story.brief = "出海";
  book.story.outline = "回乡";
  book.cards.push({
    name: "阿渡",
    identity: "船长",
    personality: "",
    relationships: "",
    status: "",
  });
  assert.throws(() => confirmStory(book));
  assert.equal(allowed(book, book.chapters[0], "plan"), false);
  book.story.world = "孤岛";
  book = confirmStory(book);
  assert.throws(() => confirmPlan(book, book.chapters[0]));
  book = appendBlueprints(
    book,
    '[{"title":"出发","plan":"登船"},{"title":"归来","plan":"靠岸"}]',
    chapter,
  ).book;
  assert.equal(book.chapters.length, 2);
  assert.equal(allowed(book, book.chapters[0], "prose"), false);
  book = confirmPlan(book, book.chapters[0]);
  assert.equal(writable(book, book.chapters[0]), true);
  assert.equal(writable(book, book.chapters[1]), false);
  assert.throws(() =>
    appendBlueprints(book, '[{"title":"空章","plan":" "}]', chapter),
  );
  book.chapters[0].markdown = "原稿";
  const library = { version: 1, books: [book], selected: book.chapters[0].id };
  const copy = current(merge(initial(), library));
  assert.ok(writable(copy.book, copy.active));
  const changed = current(
    updateBook(library, setDocument(book, book.chapters[0], "world", "冰海")),
  );
  assert.equal(planned(changed.book), false);
  assert.equal(writable(confirmStory(changed.book), changed.active), false);
  assert.equal(changed.active.markdown, "原稿");
});
test("旧备份补齐资料，新备份独立复制，整书导出只保留正文", () => {
  const old = {
    version: 1,
    selected: "c",
    books: [
      {
        id: "b",
        title: "书",
        chapters: [{ id: "c", title: "章", markdown: "正文" }],
      },
    ],
  };
  let { book, active } = current(validate(old));
  assert.deepEqual(book.cards, []);
  assert.equal(active.notes.plan, "");
  book = setDocument(book, active, "world", "月下潮汐");
  book = setDocument(book, active, "plan", "抵达断桥");
  const copy = current(merge(initial(), { ...old, books: [book] }));
  assert.notEqual(copy.active.id, "c");
  assert.equal(copy.active.notes.plan, "抵达断桥");
  assert.equal(copy.book.story.world, "月下潮汐");
  assert.doesNotMatch(exportBook(copy.book), /月下|断桥/);
  assert.throws(() =>
    validate({ ...old, books: [{ ...book, story: { world: 1 } }] }),
  );
});
test("分工绑定配置标识，切换或改名后有效，删除后回到当前配置", () => {
  const a = createProfile(1),
    b = createProfile(2);
  const team = {
    active: b.id,
    profiles: [a, b],
    routes: { world: a.id, outline: b.id },
  };
  a.name = "新名字";
  assert.equal(resolve(team, "world"), a);
  assert.equal(resolve(team, "outline"), b);
  assert.equal(resolve(team, "prose"), b);
  assert.equal(resolve(removeProfile(team), "outline"), a);
  assert.throws(() => removeProfile(removeProfile(team)));
});
test("修改正文撤销定稿，过期摘要与未来章节不进入前情", () => {
  const book = newBook("海", [
    chapter("前", "旧稿"),
    chapter("今"),
    chapter("后", "未来章节"),
  ]);
  const [prev, ch] = book.chapters;
  prev.notes.finalized = true;
  prev.summary = "旧摘要";
  book.story.world = "月亮失踪";
  ch.notes.plan = "去港口";
  assert.match(contextFor(book, ch, "prose", "", true), /旧摘要/);
  book.chapters[0] = editChapter(prev, { markdown: "修订稿" });
  assert.equal(book.chapters[0].notes.finalized, false);
  const ctx = contextFor(book, ch, "prose", "", true);
  assert.match(ctx, /月亮失踪.*去港口.*修订稿/s);
  assert.doesNotMatch(ctx, /旧摘要|未来章节/);
  assert.equal(contextFor(book, ch, "prose", "", false), "");
  assert.equal(contextFor(book, ch, "summary", "", true), "");
});
test("人物卡完整解析，重名或字段缺失时整批拒绝", () => {
  const card = {
    name: "白川",
    identity: "旅人",
    personality: "沉静",
    relationships: "兄长",
    status: "离家",
  };
  assert.deepEqual(
    parseCards("```json\n" + JSON.stringify([card]) + "\n```", []),
    [card],
  );
  assert.throws(() => parseCards(JSON.stringify([card, card]), []));
  assert.throws(() => parseCards(JSON.stringify([card]), [card]));
  assert.throws(() => parseCards('[{"name":"白川"}]', []));
});
test("传输只允许本地端口或 HTTPS 根地址，密钥仅进入鉴权头", async (t) => {
  assert.equal(
    endpoint("https://api.example.org/"),
    "https://api.example.org/v1",
  );
  assert.equal(
    endpoint("http://localhost:9821/v1"),
    "http://127.0.0.1:9821/v1",
  );
  for (const v of [
    "https://x:key@example.org",
    "https://example.org?k=1",
    "http://example.org",
    "https://example.org/v1/models",
  ])
    assert.throws(() => endpoint(v));
  t.mock.method(globalThis, "fetch", async (url, options) => {
    assert.equal(url, "https://api.example.org/v1/chat/completions");
    assert.equal(options.headers.Authorization, "Bearer fixture-key");
    assert.doesNotMatch(options.body, /fixture-key/);
    assert.equal(options.redirect, "error");
    return Response.json({ choices: [{ message: { content: "完成" } }] });
  });
  let text = "";
  await write(
    "https://api.example.org",
    "test",
    [],
    new AbortController().signal,
    (v) => (text = v),
    "fixture-key",
  );
  assert.equal(text, "完成");
});
