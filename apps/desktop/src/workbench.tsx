import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  chapter,
  count,
  current,
  exportBook,
  merge,
  newBook,
  openLibrary,
  removeBook,
  removeChapter,
  updateBook,
  editChapter,
  type Library,
} from "./store.js";
import { preview } from "./markdown.js";
import { Writer } from "./writer.js";
import { planned, writable } from "./studio.js";
import { Icon } from "./icons.js";

type Storage = Awaited<ReturnType<typeof openLibrary>>;
type Mode = "ai" | "edit" | "split" | "eye";
type Dialog = "add" | "rename" | "remove" | "delete" | "help";
const labels = {
  add: "新建作品",
  rename: "重命名作品",
  remove: "删除作品",
  delete: "删除章节",
  help: "Markdown 语法",
};
const modes = { ai: "AI 写作", edit: "编辑", split: "分栏", eye: "预览" };
const formats = [
  ["二级标题", "## ", "", "小标题", "H"],
  ["加粗", "**", "**", "重点", "B"],
  ["斜体", "*", "*", "强调", "I"],
  ["删除线", "~~", "~~", "删除", "S"],
  ["引用", "> ", "", "引用内容", "quote"],
  ["无序列表", "- ", "", "列表项", "list"],
  ["行内代码", "`", "`", "代码", "code"],
  ["分隔线", "\n---\n", "", "", "line"],
] as const;

const lengths = new WeakMap<{ markdown: string }, number>();
function lengthOf(c: { markdown: string }) {
  let n = lengths.get(c);
  if (n === undefined) {
    n = count(c.markdown);
    lengths.set(c, n);
  }
  return n;
}
function download(name: string, content: string) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(
    new Blob([content], { type: "application/octet-stream" }),
  );
  link.download = name.replace(/[\\/:*?"<>|]/g, "_");
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
export function Workbench() {
  const [storage, setStorage] = useState<Storage | null>(null);
  const [error, setError] = useState(false);
  useEffect(() => {
    let stopped = false;
    const request = openLibrary();
    request.then(
      (value) => {
        if (!stopped) setStorage(value);
      },
      () => {
        if (!stopped) setError(true);
      },
    );
    return () => {
      stopped = true;
      void request.then(
        (value) => value.close(),
        () => {},
      );
    };
  }, []);
  if (error)
    return (
      <div className="loading">
        无法读取本地书架。原数据未覆盖，请检查浏览器存储权限后重试。
        <button onClick={() => location.reload()}>重试</button>
      </div>
    );
  return storage ? (
    <Desk storage={storage} />
  ) : (
    <div className="loading">正在打开本地书架…</div>
  );
}

function Desk({ storage }: { storage: Storage }) {
  const [data, setData] = useState(storage.data);
  const latest = useRef(data);
  const [status, setStatus] = useState(
    storage.fresh ? "正在保存" : "已保存到本地",
  );
  const [failure, setFailure] = useState("");
  const pending = useRef(storage.fresh);
  const [mode, setMode] = useState<Mode>("ai");
  const [selection, setSelection] = useState({ start: 0, end: 0 });
  const [sidebar, setSidebar] = useState(
    () => !matchMedia("(max-width: 900px)").matches,
  );
  useEffect(() => {
    const narrow = matchMedia("(max-width: 900px)");
    const resize = () => setSidebar(!narrow.matches);
    narrow.addEventListener("change", resize);
    return () => narrow.removeEventListener("change", resize);
  }, []);
  const [query, setQuery] = useState("");
  const [menu, setMenu] = useState("");
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [name, setName] = useState("");
  const [notice, setNotice] = useState("");
  const editor = useRef<HTMLTextAreaElement>(null);
  const title = useRef<HTMLInputElement>(null);
  const reading = useRef<HTMLElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const { book, active } = current(data);
  const unlocked = writable(book, active);
  const ready = planned(book);
  const index = book.chapters.indexOf(active);
  const rendered = useMemo(
    () => (mode === "edit" || mode === "ai" ? null : preview(active.markdown)),
    [active.markdown, mode],
  );
  const needle = query.toLowerCase().trim();
  const chapters = needle
    ? book.chapters.filter((c) =>
        `${c.title}\n${c.markdown}`.toLowerCase().includes(needle),
      )
    : book.chapters;
  const words = lengthOf(active);

  function persist(value: Library) {
    const operation = storage.save(value);
    operation.then(
      () => {
        if (value !== latest.current) return;
        pending.current = false;
        setStatus("已保存到本地");
        setFailure("");
      },
      (err: Error) => {
        if (value !== latest.current) return;
        setFailure(err.message);
        setStatus("保存失败");
      },
    );
  }
  function change(value: Library) {
    latest.current = value;
    pending.current = true;
    setStatus("正在保存");
    setData(value);
  }
  useEffect(() => {
    if (!pending.current) return;
    const timer = setTimeout(() => {
      if (pending.current && latest.current === data) persist(data);
    }, 240);
    return () => clearTimeout(timer);
  }, [data]);
  useEffect(() => {
    function flush() {
      if (pending.current) persist(latest.current);
    }
    function unload(e: BeforeUnloadEvent) {
      if (pending.current) {
        flush();
        e.preventDefault();
        e.returnValue = true;
      }
    }
    function hide() {
      if (document.hidden) flush();
    }
    function outside(e: PointerEvent) {
      if (!(e.target as Element).closest(".popup")) setMenu("");
    }
    function keys(e: KeyboardEvent) {
      if (e.key === "Escape") {
        setDialog(null);
        setMenu("");
        if (matchMedia("(max-width: 900px)").matches) setSidebar(false);
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (pending.current) flush();
        else setNotice("已保存到本地");
      }
    }
    window.addEventListener("beforeunload", unload);
    document.addEventListener("visibilitychange", hide);
    document.addEventListener("pointerdown", outside);
    window.addEventListener("keydown", keys);
    return () => {
      window.removeEventListener("beforeunload", unload);
      document.removeEventListener("visibilitychange", hide);
      document.removeEventListener("pointerdown", outside);
      window.removeEventListener("keydown", keys);
    };
  }, []);
  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(""), 3200);
    return () => clearTimeout(t);
  }, [notice]);
  function select(value: Library, focus = false) {
    const next = current(value);
    const locked = !writable(next.book, next.active);
    if (locked) setMode("ai");
    if (value.selected !== data.selected) setSelection({ start: 0, end: 0 });
    change(value);
    setQuery("");
    setMenu("");
    if (matchMedia("(max-width: 900px)").matches) setSidebar(false);
    if (focus && !locked) {
      if (mode === "eye") setMode("edit");
      requestAnimationFrame(() => title.current?.select());
    }
  }
  function edit(patch: Partial<{ title: string; markdown: string }>) {
    if (!unlocked && patch.markdown !== undefined) return;
    change(
      updateBook(data, {
        ...book,
        chapters: book.chapters.map((c) =>
          c === active ? editChapter(active, patch) : c,
        ),
      }),
    );
  }
  function show(next: Dialog) {
    setDialog(next);
    setName(next === "rename" ? book.title : "");
    setMenu("");
  }
  function confirm() {
    switch (dialog) {
      case "add": {
        const b = newBook(name.trim());
        select(
          { ...data, books: [...data.books, b], selected: b.chapters[0]!.id },
          true,
        );
        break;
      }
      case "rename":
        change(updateBook(data, { ...book, title: name.trim() }));
        break;
      case "remove":
        select(removeBook(data));
        break;
      case "delete":
        select(removeChapter(data));
        break;
    }
    setDialog(null);
  }
  function toggle(value: string) {
    setMenu(menu === value ? "" : value);
  }
  function format([, before, after, sample]: (typeof formats)[number]) {
    const el = editor.current;
    if (!el) return;
    const { selectionStart: start, selectionEnd: end, value } = el;
    const line = ["> ", "## ", "- "].includes(before);
    const prefix =
      line && start && value[start - 1] !== "\n" ? "\n" + before : before;
    const text = before === "\n---\n" ? "" : value.slice(start, end) || sample;
    const insert = prefix + text + after;
    if (before === "\n---\n") el.setSelectionRange(start, start);
    el.focus();
    // Native insertText keeps toolbar edits in the textarea's undo history.
    if (!document.execCommand?.("insertText", false, insert))
      edit({
        markdown:
          value.slice(0, start) +
          insert +
          value.slice(before === "\n---\n" ? start : end),
      });
    requestAnimationFrame(() =>
      el.setSelectionRange(
        start + prefix.length,
        start + prefix.length + text.length,
      ),
    );
  }
  async function loadFiles(files: File[]) {
    if (!files.length) return;
    const dest = book.id;
    try {
      const texts = await Promise.all(
        files.map(async (f) =>
          new TextDecoder("utf-8", { fatal: true }).decode(
            await f.arrayBuffer(),
          ),
        ),
      );
      const state = latest.current;
      if (files.length === 1 && /\.json$/i.test(files[0]!.name)) {
        select(merge(state, JSON.parse(texts[0]!)));
        setNotice("备份已追加到书架，原作品保留");
      } else {
        if (files.some((f) => !/\.(md|markdown|txt)$/i.test(f.name)))
          throw Error();
        const target = state.books.find((b) => b.id === dest);
        if (!target) throw Error();
        const added = files.map((f, i) =>
          chapter(
            f.name.replace(/\.[^.]+$/, ""),
            texts[i]!.replace(/\r\n?/g, "\n"),
          ),
        );
        select(
          updateBook(
            state,
            { ...target, chapters: [...target.chapters, ...added] },
            added[0]!.id,
          ),
        );
        setNotice(`已导入 ${added.length} 章`);
      }
    } catch {
      setNotice("未导入。请选择 UTF-8 的 Markdown、TXT 文件或一份墨案备份。");
    }
  }
  function file(name: string, text: string) {
    download(name, text);
    setMenu("");
  }
  function action(
    label: string,
    icon: Parameters<typeof Icon>[0]["name"],
    run: () => void,
  ) {
    return (
      <button onClick={run} className={icon === "trash" ? "danger" : ""}>
        <Icon name={icon} />
        {label}
      </button>
    );
  }
  return (
    <div className={`app ${sidebar ? "expanded" : ""}`}>
      {sidebar && (
        <>
          <button
            className="curtain"
            aria-label="关闭侧栏"
            onClick={() => setSidebar(false)}
          />
          <aside>
            <div className="brand">
              <i />
              墨案 <em>InkCase</em>
              <button title="收起侧栏" onClick={() => setSidebar(false)}>
                <Icon name="panel" />
              </button>
            </div>
            <div className="popup">
              <button
                className="book"
                aria-expanded={menu === "books"}
                onClick={() => toggle("books")}
              >
                <div className="cover" />
                <div>
                  <strong>{book.title}</strong>
                  <small>
                    {ready ? book.chapters.length + " 章" : "全书规划中"} ·{" "}
                    {book.chapters
                      .reduce((n, c) => n + lengthOf(c), 0)
                      .toLocaleString()}{" "}
                    字符
                  </small>
                </div>
                <Icon name="down" />
              </button>
              {menu === "books" && (
                <div className="menu shelf">
                  {data.books.map((b) => (
                    <button
                      key={b.id}
                      className={b === book ? "selected" : ""}
                      onClick={() =>
                        select({
                          ...data,
                          selected: b === book ? active.id : b.chapters[0]!.id,
                        })
                      }
                    >
                      <Icon name="book" />
                      <span>{b.title}</span>
                    </button>
                  ))}
                  <hr />
                  {action("新建作品", "plus", () => show("add"))}
                  {action("重命名作品", "edit", () => show("rename"))}
                  {action("删除作品", "trash", () => show("remove"))}
                </div>
              )}
            </div>
            <label className="search">
              <Icon name="search" />
              <input
                aria-label="搜索章节"
                type="search"
                placeholder="搜索章节或正文"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </label>
            <div className="catalog">
              章节目录
              <button
                title="新建章节"
                disabled={!ready}
                onClick={() => {
                  if (!ready) return;
                  const c = chapter();
                  select(
                    updateBook(
                      data,
                      { ...book, chapters: [...book.chapters, c] },
                      c.id,
                    ),
                    true,
                  );
                }}
              >
                <Icon name="plus" />
              </button>
            </div>
            <div className="chapters">
              {chapters
                .filter((c) => ready || c.markdown || c.notes.plan)
                .map((c) => (
                  <button
                    key={c.id}
                    className={c === active ? "selected" : ""}
                    onClick={() => select({ ...data, selected: c.id })}
                  >
                    <Icon name={c.notes.finalized ? "check" : "file"} />
                    <span>{c.title || "未命名章节"}</span>
                    <small>{lengthOf(c)}</small>
                  </button>
                ))}
              {!chapters.length && <p>没有匹配的章节</p>}
            </div>
            <div className="scenery" />
            <div className="local">
              <Icon name="lock" />
              仅本地存储
              <button
                onClick={() => file("墨案书架.json", JSON.stringify(data))}
              >
                备份书架
              </button>
            </div>
          </aside>
        </>
      )}
      <main>
        <header>
          {!sidebar && (
            <button title="打开书架" onClick={() => setSidebar(true)}>
              <Icon name="panel" />
            </button>
          )}
          <div className="breadcrumb">
            <Icon name="book" />
            <span>{book.title}</span>
            <b>/</b>
            <span>{ready ? active.title || "未命名章节" : "全书规划"}</span>
          </div>
          <div className="modes">
            {(Object.keys(modes) as Mode[])
              .filter((m) => unlocked || m === "ai" || m === "eye")
              .map((m) => (
                <button
                  key={m}
                  aria-pressed={mode === m}
                  onClick={() => {
                    setMode(m);
                    if (m === "eye") setSelection({ start: 0, end: 0 });
                  }}
                >
                  <Icon name={m} />
                  {m === "ai" && !unlocked ? "创作规划" : modes[m]}
                </button>
              ))}
          </div>
          <div className="files">
            <input
              type="file"
              ref={picker}
              hidden
              multiple
              accept=".md,.markdown,.txt,.json"
              onChange={(e) => {
                void loadFiles(Array.from(e.target.files ?? []));
                e.target.value = "";
              }}
            />
            <button
              title="导入 Markdown、TXT 或书架备份"
              aria-label="导入"
              onClick={() => picker.current?.click()}
            >
              <Icon name="upload" />
              <span>导入</span>
            </button>
            <div className="popup">
              <button
                className="primary"
                aria-expanded={menu === "export"}
                onClick={() => toggle("export")}
              >
                <Icon name="download" />
                导出
                <Icon name="down" />
              </button>
              {menu === "export" && (
                <div className="menu">
                  {action("当前章节 · Markdown", "file", () =>
                    file(`${active.title || "未命名章节"}.md`, active.markdown),
                  )}
                  {action("整本作品 · Markdown", "book", () =>
                    file(`${book.title}.md`, exportBook(book)),
                  )}
                  {action("备份书架 · JSON", "library", () =>
                    file("墨案书架.json", JSON.stringify(data)),
                  )}
                </div>
              )}
            </div>
          </div>
        </header>
        {failure && (
          <div className="failure" role="alert">
            {failure}
            <button onClick={() => persist(data)}>重试保存</button>
            <button onClick={() => file("墨案书架.json", JSON.stringify(data))}>
              备份书架
            </button>
          </div>
        )}
        {!ready && mode !== "eye" ? (
          <div className="heading planning-heading">
            <strong>{book.title}</strong>
          </div>
        ) : (
          <div className="heading">
            <input
              aria-label="章节标题"
              ref={title}
              placeholder="未命名章节"
              value={active.title}
              onChange={(e) => edit({ title: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing)
                  editor.current?.focus();
              }}
            />
            <div className="popup">
              <button title="章节操作" onClick={() => toggle("chapter")}>
                <Icon name="more" />
              </button>
              {menu === "chapter" && (
                <div className="menu">
                  {action("重命名章节", "edit", () => {
                    setMenu("");
                    title.current?.select();
                  })}
                  {action("删除章节", "trash", () => show("delete"))}
                </div>
              )}
            </div>
          </div>
        )}
        <div className={"panes " + mode}>
          {mode !== "eye" && unlocked && (
            <section>
              <div className="tools">
                <span>Markdown</span>
                {formats.map((f) => (
                  <button
                    key={f[0]}
                    title={f[0]}
                    aria-label={f[0]}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => format(f)}
                  >
                    {f[4] === "H" ? (
                      <b>H</b>
                    ) : f[4] === "I" ? (
                      <i>I</i>
                    ) : f[4] === "B" ? (
                      <b>B</b>
                    ) : f[4] === "S" ? (
                      <s>S</s>
                    ) : (
                      <Icon name={f[4]} />
                    )}
                  </button>
                ))}
                <button title="Markdown 语法" onClick={() => show("help")}>
                  <Icon name="help" />
                </button>
              </div>
              <textarea
                key={active.id}
                ref={editor}
                onBlur={(e) =>
                  setSelection({
                    start: e.currentTarget.selectionStart,
                    end: e.currentTarget.selectionEnd,
                  })
                }
                onSelect={(e) => {
                  const { selectionStart: start, selectionEnd: end } =
                    e.currentTarget;
                  setSelection({ start, end });
                }}
                aria-label="Markdown 正文"
                value={active.markdown}
                spellCheck={false}
                autoCorrect="off"
                placeholder="从这里开始写作…"
                onChange={(e) => {
                  setSelection({
                    start: e.target.selectionStart,
                    end: e.target.selectionEnd,
                  });
                  edit({ markdown: e.target.value });
                }}
                onScroll={(e) => {
                  const el = e.currentTarget,
                    p = reading.current;
                  if (p && el.scrollHeight > el.clientHeight)
                    p.scrollTop =
                      (el.scrollTop / (el.scrollHeight - el.clientHeight)) *
                      (p.scrollHeight - p.clientHeight);
                }}
              />
            </section>
          )}
          <Writer
            visible={mode === "ai"}
            active={active}
            book={book}
            update={(next, selected) => {
              const updated = updateBook(data, next, selected);
              if (selected && selected !== active.id) select(updated);
              else change(updated);
            }}
            nextChapter={() => {
              const next =
                book.chapters[index + 1] ?? chapter(`第 ${index + 2} 章`);
              select(
                updateBook(
                  data,
                  book.chapters.includes(next)
                    ? book
                    : { ...book, chapters: [...book.chapters, next] },
                  next.id,
                ),
                true,
              );
            }}
            previous={book.chapters[index - 1]?.markdown}
            selection={selection}
            readSelection={() =>
              editor.current
                ? {
                    start: editor.current.selectionStart,
                    end: editor.current.selectionEnd,
                  }
                : selection
            }
            apply={(markdown, range) => {
              edit({ markdown });
              setSelection(range);
              requestAnimationFrame(() => {
                const el = editor.current;
                if (el) {
                  el.focus();
                  el.setSelectionRange(range.start, range.end);
                  if (range.end === markdown.length)
                    el.scrollTop = el.scrollHeight;
                }
              });
            }}
          />
          {mode !== "edit" && mode !== "ai" && (
            <section className="preview">
              <div className="tools">
                <Icon name="eye" />
                排版预览
                <button
                  title={
                    !unlocked
                      ? "返回规划"
                      : mode === "eye"
                        ? "返回分栏"
                        : "展开预览"
                  }
                  onClick={() =>
                    setMode(!unlocked ? "ai" : mode === "eye" ? "split" : "eye")
                  }
                >
                  <Icon name="focus" />
                </button>
              </div>
              <article key={active.id} ref={reading}>
                {active.markdown ? (
                  rendered
                ) : (
                  <span className="placeholder">
                    输入正文后将在此显示排版效果
                  </span>
                )}
              </article>
            </section>
          )}
        </div>
        <footer>
          <span>{ready ? "第 " + (index + 1) + " 章" : "全书规划"}</span>
          <span>{words.toLocaleString()} 字符</span>
          <span>
            {active.markdown.split(/\n\s*\n/).filter((s) => s.trim()).length} 段
          </span>
          <div className={failure ? "danger" : ""} role="status">
            {!pending.current && <Icon name="check" />}
            {status}
          </div>
        </footer>
      </main>
      {notice && (
        <div className="notice" role="status">
          {notice}
        </div>
      )}
      {dialog && (
        <Modal close={() => setDialog(null)}>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              confirm();
            }}
          >
            <h2>{labels[dialog]}</h2>
            {dialog === "help" ? (
              <pre>
                {
                  "## 小标题\n**加粗**  *斜体*  ~~删除线~~\n> 引用\n- 无序列表\n1. 有序列表\n- [ ] 待办事项\n`行内代码`\n```\n代码块\n```\n| 人物 | 地点 |\n| --- | --- |\n| 临安 | 城南 |\n\n---"
                }
              </pre>
            ) : dialog === "delete" || dialog === "remove" ? (
              <p>
                确定删除「
                {dialog === "delete"
                  ? active.title || "未命名章节"
                  : book.title}
                」{dialog === "remove" ? "及其全部章节" : ""}？删除后无法撤销。
              </p>
            ) : (
              <input
                aria-label="作品名称"
                placeholder="作品名称"
                value={name}
                onChange={(e) => setName(e.target.value)}
                maxLength={120}
                required
              />
            )}
            <div>
              {dialog !== "help" && (
                <button type="button" onClick={() => setDialog(null)}>
                  取消
                </button>
              )}
              <button
                className="primary"
                disabled={
                  (dialog === "add" || dialog === "rename") && !name.trim()
                }
              >
                {dialog === "remove" || dialog === "delete"
                  ? "确认删除"
                  : dialog === "help"
                    ? "关闭"
                    : "确定"}
              </button>
            </div>
          </form>
        </Modal>
      )}
    </div>
  );
}
function Modal({
  close,
  children,
}: {
  close: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    el.querySelector("input")?.select();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={close}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
    >
      {children}
    </dialog>
  );
}
