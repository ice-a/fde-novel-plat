export type Story = {
  approval: string;
  target: string;
  core: string;
  timeline: string;
  brief: string;
  world: string;
  outline: string;
  threads: string;
};
export type Direction = {
  title: string;
  plot: string;
  anchor: string;
  selected: boolean;
};
export type Card = {
  name: string;
  identity: string;
  personality: string;
  relationships: string;
  status: string;
};
export type Chapter = {
  id: string;
  title: string;
  markdown: string;
  summary: string;
  stale: boolean;
  notes: {
    events: string;
    route: string;
    options: Direction[];
    plan: string;
    review: string;
    finalized: boolean;
    approved_for: string;
  };
};
export type Book = {
  id: string;
  title: string;
  chapters: Chapter[];
  story: Story;
  cards: Card[];
};
export type Library = { version: 1; books: Book[]; selected: string };

export function chapter(title = "未命名章节", markdown = ""): Chapter {
  return {
    id: crypto.randomUUID(),
    title,
    markdown,
    summary: "",
    stale: false,
    notes: {
      plan: "",
      review: "",
      finalized: false,
      approved_for: "",
      events: "",
      route: "",
      options: [],
    },
  };
}
export function editChapter(c: Chapter, patch: Partial<Chapter>): Chapter {
  if (patch.markdown === undefined || patch.markdown === c.markdown)
    return { ...c, ...patch };
  return {
    ...c,
    ...patch,
    stale: !!c.summary.trim(),
    notes: { ...c.notes, finalized: false, options: [] },
  };
}
export function newBook(title: string, chapters = [chapter()]): Book {
  return {
    id: crypto.randomUUID(),
    title,
    chapters,
    story: {
      brief: "",
      world: "",
      outline: "",
      threads: "",
      approval: "",
      target: "",
      core: "",
      timeline: "",
    },
    cards: [],
  };
}
export function initial(): Library {
  const book = newBook("长夜将尽", [
    chapter(
      "故人西来",
      `城南的雨下到三更还没有停的意思。

谢临安把油纸伞压得很低。巷尾的灯笼晃了两晃，一个熟悉的声音隔着雨帘问他：

> 「这回打算留几日？」

他没有答话。十年过去了，连青石板缝里的苔痕都换了几茬，唯独这声音，和记忆中分毫不差。

**顾长风**倚在门边，手里提着一盏旧灯。风一吹，纸罩上那只墨画的白鹭便像要飞出去。

「等雨停吧。」谢临安收了伞。

---

那场雨，一直下到了第二年春天。`,
    ),
    chapter(
      "灯下黑",
      "满屋的浆糊味混着陈年纸张的霉气扑面而来。\n\n他挑亮灯芯，将画轴一点点展开。画上的长街空无一人，只有街角的门半掩着。\n\n门缝里，露出半柄油纸伞。",
    ),
    chapter(
      "夜访城南",
      "十年前长夜侯府抄家那晚，这半卷《长夜帖》随他父亲一起，被埋进了火里。\n\n他数着门牌走过第七户，在挂着「裱糊」木牌的铺子前站定。\n\n屋里有人在磨墨。",
    ),
  ]);
  return { version: 1, books: [book], selected: book.chapters[0]!.id };
}
export function current(data: Library) {
  const book = data.books.find((b) =>
    b.chapters.some((c) => c.id === data.selected),
  )!;
  return { book, active: book.chapters.find((c) => c.id === data.selected)! };
}
export function updateBook(
  data: Library,
  book: Book,
  selected = data.selected,
): Library {
  const prev = data.books.find((b) => b.id === book.id);
  if (
    prev &&
    (prev.cards !== book.cards ||
      (Object.keys(book.story) as (keyof Story)[]).some(
        (k) => k !== "approval" && book.story[k] !== prev.story[k],
      ))
  ) {
    book = {
      ...book,
      chapters: book.chapters.map((c) =>
        c.notes.options.length
          ? { ...c, notes: { ...c.notes, options: [] } }
          : c,
      ),
    };
  }
  if (
    prev &&
    book.story.approval &&
    (prev.cards !== book.cards ||
      prev.story.brief !== book.story.brief ||
      prev.story.world !== book.story.world ||
      prev.story.outline !== book.story.outline)
  ) {
    book = { ...book, story: { ...book.story, approval: "" } };
  }
  return {
    ...data,
    books: data.books.map((b) => (b.id === book.id ? book : b)),
    selected,
  };
}
export function removeChapter(data: Library): Library {
  const { book, active } = current(data);
  const chapters = book.chapters.filter((c) => c !== active);
  if (!chapters.length) chapters.push(chapter());
  return updateBook(
    data,
    { ...book, chapters },
    (chapters[book.chapters.indexOf(active)] ?? chapters.at(-1))!.id,
  );
}
export function removeBook(data: Library): Library {
  const books = data.books.filter((b) => b !== current(data).book);
  if (!books.length) books.push(newBook("未命名作品"));
  return { version: 1, books, selected: books[0]!.chapters[0]!.id };
}
export function validate(input: unknown): Library {
  const data = input as Library;
  const ids = new Set<string>();
  function check(entry: Book | Chapter) {
    if (
      !entry ||
      typeof entry.id !== "string" ||
      !entry.id ||
      ids.has(entry.id) ||
      typeof entry.title !== "string"
    )
      throw Error("无效的作品或章节");
    ids.add(entry.id);
  }
  if (data?.version !== 1 || !Array.isArray(data.books) || !data.books.length)
    throw Error("无法识别备份");
  let needsUpgrade = false;
  function fields<T extends object>(value: unknown, defaults: T): T {
    if (value === undefined) {
      needsUpgrade = true;
      return defaults;
    }
    if (!value || typeof value !== "object" || Array.isArray(value))
      throw Error("创作资料格式错误");
    for (const key of Object.keys(defaults) as (keyof T)[]) {
      const v = (value as T)[key];
      if (v === undefined) {
        needsUpgrade = true;
        continue;
      }
      if (typeof v !== typeof defaults[key]) throw Error("创作字段格式错误");
      defaults[key] = v;
    }
    return defaults;
  }
  const books = data.books.map((book) => {
    check(book);
    needsUpgrade = book.cards === undefined;
    const story = fields(book.story, {
      approval: "",
      target: "",
      core: "",
      timeline: "",
      brief: "",
      world: "",
      outline: "",
      threads: "",
    });
    if (book.cards !== undefined && !Array.isArray(book.cards))
      throw Error("人物卡格式错误");
    const cards = (book.cards ?? []).map((c) =>
      fields(c, {
        name: "",
        identity: "",
        personality: "",
        relationships: "",
        status: "",
      }),
    );
    if (!Array.isArray(book.chapters) || !book.chapters.length)
      throw Error("缺少章节");
    const chapters = book.chapters.map((c) => {
      check(c);
      if (typeof c.markdown !== "string") throw Error("缺少正文");
      const base = fields(c.notes, {
        plan: "",
        events: "",
        route: "",
        review: "",
        finalized: false,
        approved_for: "",
      });
      if (c.notes?.options === undefined) needsUpgrade = true;
      else if (!Array.isArray(c.notes.options)) throw Error("走向格式错误");
      const options = (c.notes?.options ?? []).map((d) =>
        fields(d, { title: "", plot: "", anchor: "", selected: false }),
      );
      const notes = { ...base, options };
      return {
        id: c.id,
        title: c.title,
        markdown: c.markdown,
        notes,
        ...fields(c, { summary: "", stale: false }),
      };
    });
    return needsUpgrade
      ? { id: book.id, title: book.title, story, cards, chapters }
      : book;
  });
  if (!data.books.some((b) => b.chapters.some((c) => c.id === data.selected)))
    throw Error("找不到选中章节");
  return { version: 1, books, selected: data.selected };
}
// Reassign every imported ID, even when restoring a backup from this browser.
export function merge(data: Library, raw: unknown): Library {
  const backup = structuredClone(validate(raw));
  let selected = data.selected;
  const copies = backup.books.map((b) => ({
    ...b,
    id: crypto.randomUUID(),
    chapters: b.chapters.map((c) => {
      const copy = { ...c, id: crypto.randomUUID() };
      if (c.id === backup.selected) selected = copy.id;
      return copy;
    }),
  }));
  return { ...data, books: [...data.books, ...copies], selected };
}
export function exportBook(book: Book) {
  return (
    `# ${book.title}\n\n` +
    book.chapters.map((c) => `## ${c.title}\n\n${c.markdown}`).join("\n\n")
  );
}
export function count(markdown: string) {
  return Array.from(markdown.replace(/\s/g, "")).length;
}

// Serialize writes and reject stale tabs inside the same read/write transaction.
export async function openLibrary() {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open("inkcase.local", 1);
    req.onupgradeneeded = () => req.result.createObjectStore("library");
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  db.onversionchange = () => db.close();
  const saved = await new Promise<
    { revision: number; data: Library } | undefined
  >((resolve, reject) => {
    const req = db.transaction("library").objectStore("library").get("current");
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  let revision = saved?.revision ?? 0;
  function save(data: Library) {
    return new Promise<void>((resolve, reject) => {
      const tx = db.transaction("library", "readwrite");
      const table = tx.objectStore("library");
      const req = table.get("current");
      let conflict = false;
      req.onsuccess = () => {
        if ((req.result?.revision ?? 0) !== revision) {
          conflict = true;
          tx.abort();
        } else table.put({ revision: revision + 1, data }, "current");
      };
      tx.oncomplete = () => {
        revision++;
        resolve();
      };
      tx.onabort = () =>
        reject(
          Error(
            conflict
              ? "其他窗口已修改书架，请先备份，再刷新。"
              : "写入失败，请检查本地存储空间并备份。",
          ),
        );
    });
  }
  return {
    fresh: saved === undefined,
    data: saved === undefined ? initial() : validate(saved.data),
    save,
    close: () => db.close(),
  };
}
