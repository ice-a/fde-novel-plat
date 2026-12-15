import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "./icons.js";
import { preview } from "./markdown.js";
import {
  applyText,
  builtins,
  messages,
  modelName,
  parseSkill,
  write,
  endpoint,
  type Skill,
  type Source,
  type Span,
} from "./writing.js";
import type { Book, Chapter, Card } from "./store.js";
import { chapter } from "./store.js";
import {
  adoptNext,
  checkLength,
  directionPrompt,
  parseDirections,
  missing,
  planned,
  writable,
  allowed,
  confirmStory,
  confirmPlan,
  batchPrompt,
  parseBlueprints,
  appendBlueprints,
  cardFields,
  contextFor,
  documentText,
  fields,
  instructions,
  parseCards,
  resolve,
  roles,
  setDocument,
  taskSkill,
  withChapter,
  type Role,
  type Team,
} from "./studio.js";
import { loadTeam, saveTeam, TeamEditor } from "./team.js";

const skillKey = "inkcase.writing.skills.1";
function loadSkills(): Skill[] {
  try {
    const saved = JSON.parse(localStorage.getItem(skillKey) ?? "[]");
    if (Array.isArray(saved))
      return saved.filter(
        (item) =>
          item &&
          ["body", "name", "description"].every(
            (key) => typeof item[key] === "string",
          ) &&
          item.body.trim(),
      );
  } catch {}
  return [];
}
type Tab = "book" | "chapter" | "team" | "next";
const bookTasks = [
  "brief",
  "world",
  "cast",
  "outline",
  "timeline",
  "core",
  "threads",
] as const;
function isBookTask(t: Role) {
  return bookTasks.some((v) => v === t);
}
const chapterTasks: Role[] = ["plan", "prose", "review", "summary"];
const whole = taskSkill("prose");
const skills = [whole, ...builtins.slice(0, 4)];
type Props = {
  visible: boolean;
  active: Chapter;
  book: Book;
  previous?: string;
  selection: Span;
  readSelection: () => Span;
  apply: (markdown: string, range: Span) => void;
  update: (book: Book, selected?: string) => void;
  nextChapter: () => void;
};
function explain(e: unknown) {
  return e instanceof TypeError
    ? "无法连接模型，请检查地址和跨域设置。"
    : e instanceof Error
      ? e.message
      : "模型请求失败。";
}
function Cards({ book, update }: { book: Book; update: (book: Book) => void }) {
  const [index, select] = useState(0);
  const card = book.cards[index];
  function edit(change: Partial<Card>) {
    update({
      ...book,
      cards: book.cards.map((c, i) => (i === index ? { ...c, ...change } : c)),
    });
  }
  return (
    <div className="team settings cast-list">
      <div className="writer-label">
        <select
          aria-label="人物列表"
          disabled={!book.cards.length}
          value={index}
          onChange={(e) => select(Number(e.target.value))}
        >
          {!book.cards.length && <option>暂无人物</option>}
          {book.cards.map((c, i) => (
            <option key={i} value={i}>
              {c.name || "人物 " + (i + 1)}
            </option>
          ))}
        </select>
        <button
          onClick={() => {
            select(book.cards.length);
            update({
              ...book,
              cards: [
                ...book.cards,
                {
                  name: "",
                  identity: "",
                  personality: "",
                  relationships: "",
                  status: "",
                },
              ],
            });
          }}
        >
          <Icon name="plus" />
          新人物
        </button>
      </div>
      {card && (
        <>
          {fields.map((f) => (
            <label key={f}>
              {cardFields[f]}
              <input
                value={card[f]}
                onChange={(e) => edit({ [f]: e.target.value })}
              />
            </label>
          ))}
          <button
            className="danger"
            onClick={() => {
              if (window.confirm("删除当前人物卡？")) {
                update({
                  ...book,
                  cards: book.cards.filter((_, i) => i !== index),
                });
                select(Math.max(0, index - 1));
              }
            }}
          >
            <Icon name="trash" />
            删除人物
          </button>
        </>
      )}
    </div>
  );
}

export function Writer({
  visible,
  active,
  book,
  previous,
  selection,
  readSelection,
  apply,
  update,
  nextChapter,
}: Props) {
  const [custom, setCustom] = useState(loadSkills);
  const [skill, setSkill] = useState<Skill>(whole);
  const ready = planned(book),
    unlocked = writable(book, active);
  const gaps = missing(book);
  const first: Role = unlocked
    ? "prose"
    : ready
      ? "plan"
      : (gaps[0] ?? "brief");
  const [tab, setTab] = useState<Tab>(ready ? "chapter" : "book");
  const [task, setTask] = useState<Role>(first);
  const role =
    task === "prose" && builtins.slice(1, 4).includes(skill) ? "polish" : task;
  const [instruction, setInstruction] = useState("");
  const [memory, setMemory] = useState(true);
  const [includePrevious, setIncludePrevious] = useState(false);
  const [team, setTeam] = useState(loadTeam);
  const [keys, setKeys] = useState<Record<string, string>>({});
  const profile = resolve(team, role);
  const [problem, setProblem] = useState("");
  const [info, setInfo] = useState("");
  const [working, setWorking] = useState(false);
  const [suggesting, setSuggesting] = useState(false);
  const [auto, setAuto] = useState(
    () => localStorage.getItem("inkcase.autoNext") !== "off",
  );
  const autoPending = useRef<string>();
  const latest = useRef({ book, active, update });
  latest.current = { book, active, update };
  const index = book.chapters.findIndex((c) => c.id === active.id);
  const next = book.chapters[index + 1];
  const canPlanNext = !next?.markdown && !next?.notes.finalized;
  const selectedCount = active.notes.options.filter((o) => o.selected).length;
  function editNotes(change: Partial<Chapter["notes"]>) {
    update(
      withChapter(book, { ...active, notes: { ...active.notes, ...change } }),
    );
  }
  const [result, setResult] = useState("");
  const [source, setSource] = useState<
    Source & {
      role: Role;
      original: string;
      model: string;
      batch: boolean;
      weave: boolean;
      whole: boolean;
      story: Book["story"];
      approval: string;
      plan: string;
      chapters: Chapter[];
    }
  >();
  const [previousEdit, setPreviousEdit] = useState<{
    id: string;
    before: string;
    after: string;
  }>();
  const picker = useRef<HTMLInputElement>(null);
  const request = useRef<AbortController>();
  const panel = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const hasSelection =
    task === "prose" && skill !== whole && selection.end > selection.start;
  const input = hasSelection
    ? active.markdown.slice(selection.start, selection.end)
    : active.markdown;
  const stale =
    source &&
    (source.id !== active.id ||
      !allowed(book, active, source.role) ||
      ((source.batch || source.weave) && source.chapters !== book.chapters) ||
      source.story !== book.story ||
      (["plan", "prose", "polish", "review", "summary"].includes(source.role) &&
        (source.approval !== book.story.approval ||
          source.plan !== active.notes.plan)) ||
      source.markdown !== active.markdown ||
      source.original !== documentText(book, active, source.role));
  const hasRange = source && source.range.start !== source.range.end;
  const isProse =
    source && (source.role === "prose" || source.role === "polish");
  const context = useMemo(
    () => contextFor(book, active, role, input + "\n" + instruction, memory),
    [book, active, role, input, instruction, memory],
  );
  const done = book.chapters.filter((c) => c.notes.finalized).length;
  useEffect(() => {
    const el = panel.current;
    if (working && !suggesting && visible && el && follow.current)
      el.scrollTop = el.scrollHeight;
  }, [result, working, visible]);
  useEffect(() => () => request.current?.abort(), []);
  useEffect(() => {
    if (autoPending.current !== active.id || !active.markdown.trim()) return;
    autoPending.current = undefined;
    if (memory && canPlanNext) {
      navigate("next", "plan");
      void generate(false, "suggest");
    }
  }, [active.id, active.markdown]);
  useEffect(() => {
    navigate(ready ? "chapter" : "book", first);
    setSkill(whole);
  }, [active.id]);
  useEffect(() => {
    if (!allowed(book, active, task))
      navigate(ready ? "chapter" : "book", first);
  }, [ready, unlocked, task]);
  useEffect(() => {
    setIncludePrevious(false);
    setInstruction("");
    setPreviousEdit(undefined);
    setProblem("");
    setInfo("");
  }, [active.id, task]);
  function configure(next: Team) {
    setTeam(next);
    try {
      saveTeam(next);
      setProblem("");
    } catch {
      setProblem("配置保存失败，请检查本地存储空间。");
    }
  }
  function navigate(next: Tab, what?: Role) {
    setTab(next);
    if (what) setTask(what);
    setProblem("");
    setInfo("");
    panel.current?.scrollTo(0, 0);
  }
  function saveSkills(next: Skill[]) {
    try {
      localStorage.setItem(skillKey, JSON.stringify(next));
      setCustom(next);
      return true;
    } catch {
      setProblem("技能保存失败，请检查浏览器存储空间。");
      return false;
    }
  }
  async function importSkills(files: File[]) {
    if (!files.length) return;
    setProblem("");
    setInfo("");
    try {
      const next = [...custom];
      for (const f of files) {
        if (!/\.md$/i.test(f.name) || f.size > 256 * 1024)
          throw Error("请选择不超过 256 KB 的 SKILL.md 或 Markdown 文件。");
        const parsed = parseSkill(
          new TextDecoder("utf-8", { fatal: true }).decode(
            await f.arrayBuffer(),
          ),
          f.name,
        );
        const base = parsed.name;
        let n = 2;
        while ([...builtins, ...next].some((s) => s.name === parsed.name))
          parsed.name = `${base} (${n++})`;
        next.push(parsed);
      }
      if (saveSkills(next)) {
        setSkill(next.at(-1)!);
        setInfo(`已在本机保存 ${files.length} 个技能`);
      }
    } catch (err) {
      setProblem(
        err instanceof TypeError
          ? "请使用 UTF-8 编码的 Markdown 文件。"
          : explain(err),
      );
    }
  }
  async function generate(batch = false, branch?: "suggest" | "weave") {
    if (request.current) return;
    const job = branch ? "plan" : role;
    if (!allowed(book, active, job) || (batch && job !== "plan")) return;
    setInfo("");
    setProblem("");
    const ctrl = new AbortController();
    try {
      if (branch && !memory) throw Error("请先开启参考资料与前情。");
      const model = resolve(team, job);
      if (!model.model.trim())
        throw Error("请先在 AI 分工中配置章节蓝图模型。");
      const route = branch && directionPrompt(book, active, branch === "weave");
      const range =
        !branch && task === "prose" && skill !== whole
          ? readSelection()
          : { start: 0, end: 0 };
      const selected = range.end > range.start;
      const text = selected
        ? active.markdown.slice(range.start, range.end)
        : active.markdown;
      const draftSkill = route
        ? route.skill
        : batch
          ? batchPrompt(book)
          : task === "prose"
            ? skill
            : taskSkill(task);
      if ((task === "review" || task === "summary") && !text.trim())
        throw Error("请先输入本章正文。");
      const prompt = messages(
        draftSkill,
        branch || task === "summary" ? "" : instruction,
        book.title,
        "第 " + (book.chapters.indexOf(active) + 1) + " 章 · " + active.title,
        branch
          ? Array.from(text).slice(-4500).join("")
          : isBookTask(task) || task === "plan"
            ? Array.from(text).slice(0, 1600).join("")
            : text,
        !branch && task === "prose" && includePrevious
          ? (previous?.slice(-1000) ?? "")
          : "",
        selected,
        route
          ? contextFor(book, active, job, text + "\n" + route.context, true) +
              "\n\n" +
              route.context
          : context,
      );
      endpoint(model.address);
      if (result && !window.confirm("重新生成会清除当前候选稿，继续吗？"))
        return;
      follow.current = true;
      request.current = ctrl;
      setWorking(true);
      setSuggesting(branch === "suggest");
      setResult("");
      setSource(
        branch === "suggest"
          ? undefined
          : {
              id: active.id,
              markdown: active.markdown,
              range,
              role: job,
              batch,
              weave: branch === "weave",
              whole: job === "prose" && skill === whole,
              story: book.story,
              approval: book.story.approval,
              plan: active.notes.plan,
              chapters: book.chapters,
              original: documentText(book, active, job),
              model: model.name + " · " + model.model,
            },
      );
      let output = "";
      const cut = await write(
        model.address,
        model.model.trim(),
        prompt,
        ctrl.signal,
        (value) => {
          output = value;
          if (branch !== "suggest") setResult(value);
        },
        keys[model.id],
      );
      if (ctrl.signal.aborted) return;
      if (branch === "suggest") {
        if (cut) throw Error("走向输出不完整，请重新生成。");
        if (
          latest.current.book !== book ||
          latest.current.active.id !== active.id
        )
          throw Error("原章节或设定已改变，请重新生成走向。");
        const options = parseDirections(output);
        latest.current.update(
          withChapter(book, { ...active, notes: { ...active.notes, options } }),
        );
      } else if (batch || branch === "weave") {
        const rows = parseBlueprints(output);
        if (branch === "weave" && rows.length !== 1)
          throw Error("只能合并成一章，请重新生成。");
      } else if (job === "plan" || job === "outline") checkLength(output);
      if (cut) setInfo("已达到输出上限，候选稿可能不完整。");
    } catch (err) {
      if (ctrl.signal.aborted) setInfo("已停止生成");
      else setProblem(explain(err));
    } finally {
      request.current = undefined;
      setSuggesting(false);
      setWorking(false);
    }
  }
  function acceptDocument() {
    if (!source || stale || working || !result.trim()) return;
    try {
      const t = source.role;
      if (source.weave) {
        const merged = adoptNext(book, active, result, chapter);
        if (next?.notes.plan && !window.confirm("用合并后的蓝图更新下一章？"))
          return;
        update(merged.book, merged.selected);
        navigate("chapter", "plan");
        setResult("");
        return;
      }
      if (source.batch) {
        const next = appendBlueprints(book, result, chapter);
        update(next.book, next.selected);
        navigate("chapter", "plan");
        setResult("");
        setInstruction("");
        return;
      }
      if (t === "outline" || t === "plan") checkLength(result);
      if (
        t !== "cast" &&
        source.original.trim() &&
        !window.confirm("替换现有的" + roles[t] + "？")
      )
        return;
      update(setDocument(book, active, t, result));
      navigate(isBookTask(t) ? "book" : "chapter", t);
      setResult("");
      setInfo("已采纳到" + roles[t]);
      setInstruction("");
    } catch (err) {
      setProblem(explain(err));
    }
  }
  function candidate() {
    if (source?.batch || source?.weave) {
      try {
        return parseBlueprints(result).map((r, i) => (
          <div key={i} className="cast-preview">
            <strong>{r.title}</strong>
            <p>{r.plan}</p>
          </div>
        ));
      } catch {}
    }
    if (source?.role === "cast") {
      try {
        return parseCards(result, []).map((card) => (
          <div key={card.name} className="cast-preview">
            <strong>{card.name}</strong>
            {fields.slice(1).map((f) => (
              <p key={f}>
                {cardFields[f]} · {card[f]}
              </p>
            ))}
          </div>
        ));
      } catch {}
    }
    return preview(result);
  }
  function accept(replace: boolean) {
    if (!source || stale || working || !result.trim() || !unlocked || !isProse)
      return;
    if (
      replace &&
      !hasRange &&
      active.markdown &&
      !window.confirm("用候选稿替换本章全部正文？")
    )
      return;
    const after = applyText(source, result, replace);
    const end =
      replace && hasRange ? source.range.start + result.length : after.length;
    setPreviousEdit({ id: active.id, before: active.markdown, after });
    if (
      source.whole &&
      auto &&
      memory &&
      canPlanNext &&
      after !== active.markdown
    )
      autoPending.current = active.id;
    apply(after, { start: end, end });
    setResult("");
    setInfo("已写入正文");
    setProblem("");
  }
  function choose(item: Skill) {
    setSkill(item);
    setProblem("");
    setInfo("");
  }
  return (
    <>
      {visible && !unlocked && (
        <section className="planning-board">
          <div className="phases">
            <strong className={!ready ? "current" : ""}>01　全书规划</strong>
            <span>/</span>
            <strong className={ready ? "current" : ""}>02　章节蓝图</strong>
            <span>/</span>
            <strong>03　正文写作</strong>
          </div>
          {!ready ? (
            <>
              <div className="plan-caption">
                <h2>全书规划</h2>
                <span>已完成 {4 - gaps.length} / 4</span>
              </div>
              {bookTasks.map((t) => (
                <button
                  key={t}
                  className={"plan-line " + t}
                  aria-label={"编辑" + roles[t]}
                  aria-pressed={tab === "book" && task === t}
                  disabled={working}
                  onClick={() => navigate("book", t)}
                >
                  <span className="step-mark">
                    {(t === "cast"
                      ? !gaps.includes(t)
                      : !!book.story[t].trim()) && <Icon name="check" />}
                  </span>
                  <strong>{roles[t]}</strong>
                  <span>
                    {t === "cast"
                      ? book.cards
                          .map((c) => c.name)
                          .filter(Boolean)
                          .join("、")
                      : book.story[t]}
                  </span>
                  <small>
                    {gaps.some((g) => g === t)
                      ? "待补充"
                      : t !== "cast" && !book.story[t].trim()
                        ? "选填"
                        : "已填写"}
                  </small>
                  <Icon name="edit" />
                </button>
              ))}
              <div className="plan-submit">
                <small>
                  {gaps.length
                    ? "待补充　" + gaps.map((t) => roles[t]).join("、")
                    : "四项规划已齐备"}
                </small>
                <button
                  className="primary"
                  disabled={!!gaps.length || working || !!result}
                  onClick={() => {
                    update(confirmStory(book));
                    navigate("chapter", "plan");
                  }}
                >
                  确认全书规划，进入章节蓝图
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="plan-caption">
                <h2>本章蓝图</h2>
                <button onClick={() => navigate("chapter", "plan")}>
                  <Icon name="edit" />
                  编辑蓝图
                </button>
              </div>
              <div className="blueprint-text">
                {active.notes.plan ||
                  "待规划　出场人物、目标、冲突、转折与结尾悬念"}
              </div>
              {active.notes.route && (
                <div className="route-text">{active.notes.route}</div>
              )}
              <div className="plan-submit">
                <small>第 {book.chapters.indexOf(active) + 1} 章</small>
                <button
                  className="primary"
                  disabled={!active.notes.plan.trim() || working || !!result}
                  onClick={() => {
                    update(confirmPlan(book, active));
                    navigate("chapter", "prose");
                    setSkill(whole);
                  }}
                >
                  确认本章蓝图，开始写作
                </button>
              </div>
            </>
          )}
        </section>
      )}
      <div className="writer" hidden={!visible}>
        <div className="writer-top">
          <Icon name="ai" />
          <strong>{unlocked ? "AI 写作" : "AI 规划"}</strong>
          <button
            disabled={working}
            title={profile.name + " · " + profile.model}
            aria-label="模型设置"
            onClick={() => navigate("team")}
          >
            <i className={profile.model ? "online" : ""} />
            <span>
              {profile.model
                ? profile.name + " · " + modelName(profile.model)
                : "配置 AI"}
            </span>
            <Icon name="down" />
          </button>
        </div>
        <nav className="studio-tabs" aria-label="创作工作台">
          {(["book", "chapter", "team"] as const).map((key, i) => (
            <button
              key={key}
              aria-pressed={tab === key}
              disabled={working || (key === "chapter" && !ready)}
              onClick={() =>
                navigate(
                  key,
                  key === "book"
                    ? "brief"
                    : key === "chapter"
                      ? unlocked
                        ? "prose"
                        : "plan"
                      : undefined,
                )
              }
            >
              {["创作资料", unlocked ? "章节写作" : "章节蓝图", "AI 分工"][i]}
            </button>
          ))}
        </nav>
        <div
          className="writer-scroll"
          ref={panel}
          onScroll={(e) => {
            const el = e.currentTarget;
            follow.current =
              el.scrollHeight - el.scrollTop - el.clientHeight < 80;
          }}
        >
          {tab === "team" ? (
            <TeamEditor
              key={team.active}
              team={team}
              save={configure}
              keys={keys}
              setKeys={setKeys}
            />
          ) : tab === "next" ? (
            <>
              <div className="writer-label">
                <strong>第 {index + 2} 章走向</strong>
                <button
                  disabled={working}
                  onClick={() => navigate("chapter", "prose")}
                >
                  返回写作
                </button>
              </div>
              <label className="auto-next">
                <input
                  type="checkbox"
                  checked={auto}
                  onChange={(e) => {
                    setAuto(e.target.checked);
                    localStorage.setItem(
                      "inkcase.autoNext",
                      e.target.checked ? "on" : "off",
                    );
                  }}
                />
                采纳整章后自动推荐
              </label>
              <div className="writer-label">
                <strong>时事素材</strong>
                <small>选填 · 仅供下一章取材</small>
              </div>
              <textarea
                className="instruction"
                aria-label="时事素材"
                placeholder="粘贴时事或灵感…"
                disabled={working}
                value={active.notes.events}
                onChange={(e) => editNotes({ events: e.target.value })}
              />
              {!canPlanNext ? (
                <p>下一章已有正文或已定稿。</p>
              ) : !active.markdown.trim() ? (
                <p>请先写本章正文。</p>
              ) : !memory ? (
                <button className="batch-plan" onClick={() => setMemory(true)}>
                  开启参考资料与前情
                </button>
              ) : working ? (
                <div className="writer-actions">
                  <small>
                    {suggesting ? "正在构思走向…" : "正在合并走向…"}
                  </small>
                  <button
                    className="stop"
                    onClick={() => request.current?.abort()}
                  >
                    停止生成
                  </button>
                </div>
              ) : (
                <>
                  <div className="writer-label">
                    <small>
                      {active.notes.options.length
                        ? "可多选 · 已选 " + selectedCount + " 条"
                        : "章节蓝图 · " + profile.name}
                    </small>
                    <button onClick={() => void generate(false, "suggest")}>
                      <Icon name="ai" />
                      {active.notes.options.length
                        ? "换一组"
                        : "生成 3～5 条走向"}
                    </button>
                  </div>
                  {active.notes.options.map((option, i) => (
                    <label className="direction" key={i}>
                      <input
                        type="checkbox"
                        checked={option.selected}
                        disabled={!!result}
                        onChange={() =>
                          editNotes({
                            options: active.notes.options.map((o, j) =>
                              j === i ? { ...o, selected: !o.selected } : o,
                            ),
                          })
                        }
                      />
                      <span>
                        <strong>{option.title}</strong>
                        {option.plot}
                        <small>依据 · {option.anchor}</small>
                      </span>
                    </label>
                  ))}
                  {!!active.notes.options.length && (
                    <button
                      disabled={!selectedCount}
                      className="primary merge-next"
                      onClick={() => void generate(false, "weave")}
                    >
                      合并为下一章蓝图
                    </button>
                  )}
                </>
              )}
            </>
          ) : (
            <>
              <div className="writer-label">
                <strong>
                  {tab === "book"
                    ? "全书设定"
                    : "第 " + (book.chapters.indexOf(active) + 1) + " 章"}
                </strong>
                <small>
                  {ready
                    ? "已定稿 " + done + " / " + book.chapters.length + " 章"
                    : "规划 " + (4 - gaps.length) + " / 4"}
                </small>
              </div>
              <div className={"skill-list task-list " + tab}>
                {(tab === "book" ? bookTasks : chapterTasks).map((t) => {
                  const filled =
                    t === "cast"
                      ? !gaps.includes("cast")
                      : !!documentText(book, active, t).trim();
                  return (
                    <button
                      key={t}
                      disabled={working || !allowed(book, active, t)}
                      aria-pressed={task === t}
                      onClick={() => navigate(tab, t)}
                    >
                      <span>{roles[t]}</span>
                      {filled && <Icon name="check" />}
                    </button>
                  );
                })}
              </div>
              {tab === "chapter" && unlocked && (
                <button
                  className="batch-plan"
                  disabled={working || !!result}
                  onClick={() => navigate("next", "plan")}
                >
                  <Icon name="list" />
                  下一章走向
                </button>
              )}
              {task === "brief" && (
                <label className="writer-label goal">
                  目标篇幅（万字）
                  <input
                    aria-label="目标篇幅（万字）"
                    inputMode="numeric"
                    placeholder="例如 300"
                    value={book.story.target}
                    onChange={(e) =>
                      update({
                        ...book,
                        story: { ...book.story, target: e.target.value },
                      })
                    }
                  />
                </label>
              )}
              {task === "cast" ? (
                <>
                  <small>必填　姓名、身份与目标</small>
                  <Cards key={book.id} book={book} update={update} />
                </>
              ) : task !== "prose" ? (
                <>
                  <div className="writer-label">
                    <strong>{roles[task]}</strong>
                    <small>
                      {task === "outline" || task === "plan"
                        ? "AI 目标 100～300 字，最多 500 字"
                        : Array.from(documentText(book, active, task)).length +
                          " 字符"}
                    </small>
                  </div>
                  {task === "summary" && active.stale && (
                    <div className="writer-label">
                      <small>正文已修改，摘要待核对</small>
                      <button
                        onClick={() =>
                          update(withChapter(book, { ...active, stale: false }))
                        }
                      >
                        已核对
                      </button>
                    </div>
                  )}
                  <textarea
                    className="instruction material"
                    key={active.id + task}
                    aria-label={roles[task]}
                    value={documentText(book, active, task)}
                    onChange={(e) =>
                      update(setDocument(book, active, task, e.target.value))
                    }
                    placeholder={instructions[task]}
                  />
                </>
              ) : (
                <>
                  <div className="writer-label">
                    <strong>写作技能</strong>
                    <button
                      disabled={working}
                      onClick={() => picker.current?.click()}
                    >
                      <Icon name="plus" />
                      加载 Skill
                    </button>
                    <input
                      type="file"
                      accept=".md"
                      multiple
                      hidden
                      ref={picker}
                      aria-label="加载 SKILL.md"
                      onChange={(e) => {
                        void importSkills(Array.from(e.target.files ?? []));
                        e.target.value = "";
                      }}
                    />
                  </div>
                  <div className="skill-list">
                    {[...skills, ...custom].map((item, i) => (
                      <button
                        key={item.name}
                        aria-pressed={item === skill}
                        disabled={working}
                        title={item.description}
                        onClick={() => choose(item)}
                      >
                        {i >= skills.length && <Icon name="file" />}
                        <span>{item === whole ? "写本章" : item.name}</span>
                      </button>
                    ))}
                  </div>
                  <details className="skill-detail" key={skill.name}>
                    <summary>{skill.description}</summary>
                    <pre>{skill.body}</pre>
                    {custom.includes(skill) && (
                      <button
                        disabled={working}
                        className="danger"
                        onClick={() => {
                          if (
                            window.confirm(
                              `从本机移除技能「${skill.name}」？`,
                            ) &&
                            saveSkills(custom.filter((s) => s !== skill))
                          )
                            choose(skills[0]!);
                        }}
                      >
                        移除技能
                      </button>
                    )}
                  </details>
                </>
              )}
              {task !== "summary" && (
                <>
                  <div className="writer-label">
                    <strong>本次要求</strong>
                    <small>
                      {hasSelection
                        ? "选段 " + input.length + " 字符"
                        : roles[role] + " · " + profile.name}
                    </small>
                  </div>
                  <textarea
                    className="instruction"
                    value={instruction}
                    aria-label="写作要求"
                    disabled={working}
                    placeholder={
                      task === "prose"
                        ? "例如，让旧友说出一个秘密，用对话推进剧情。"
                        : task === "cast"
                          ? "例如，设计一对因同一场事故决裂的师徒。"
                          : "可补充方向、风格或篇幅…"
                    }
                    onChange={(e) => setInstruction(e.target.value)}
                    onKeyDown={(e) => {
                      if (
                        (e.ctrlKey || e.metaKey) &&
                        e.key === "Enter" &&
                        !e.nativeEvent.isComposing
                      ) {
                        e.preventDefault();
                        if (profile.model.trim()) void generate();
                      }
                    }}
                  />
                  <div className="writer-actions sources">
                    <label>
                      <input
                        type="checkbox"
                        checked={memory}
                        onChange={(e) => setMemory(e.target.checked)}
                      />
                      参考资料与前情
                    </label>
                    {task === "prose" && previous && (
                      <label>
                        <input
                          type="checkbox"
                          checked={includePrevious}
                          onChange={(e) => setIncludePrevious(e.target.checked)}
                        />
                        上章结尾
                      </label>
                    )}
                  </div>
                  {context && (
                    <details className="skill-detail">
                      <summary>查看本次参考 · {context.length} 字符</summary>
                      <pre>{context}</pre>
                    </details>
                  )}
                </>
              )}
              <div className="writer-actions">
                <small title={profile.address}>
                  {profile.address.startsWith("https:") ? "远程" : "本机"} ·{" "}
                  {profile.name}
                </small>
                {working ? (
                  <button
                    className="stop"
                    onClick={() => request.current?.abort()}
                  >
                    停止生成
                  </button>
                ) : !profile.model.trim() || !profile.address.trim() ? (
                  <button className="primary" onClick={() => navigate("team")}>
                    配置 AI
                  </button>
                ) : (
                  <button
                    className="primary"
                    title="Ctrl + Enter"
                    onClick={() => void generate()}
                  >
                    <Icon name="ai" />
                    {result
                      ? "重新生成"
                      : task === "prose"
                        ? "开始生成"
                        : "生成" + roles[task]}
                  </button>
                )}
              </div>
              {task === "plan" && ready && profile.model.trim() && (
                <button
                  className="batch-plan"
                  disabled={working}
                  onClick={() => void generate(true)}
                >
                  <Icon name="list" />
                  AI 批量拆章
                </button>
              )}
              {tab === "chapter" && unlocked && (
                <div className="writer-label progress">
                  <button
                    disabled={!active.markdown.trim() || working}
                    onClick={() =>
                      update(
                        withChapter(book, {
                          ...active,
                          notes: {
                            ...active.notes,
                            finalized: !active.notes.finalized,
                          },
                        }),
                      )
                    }
                  >
                    <Icon name="check" />
                    {active.notes.finalized ? "取消定稿" : "本章定稿"}
                  </button>
                  <button
                    disabled={working}
                    onClick={() => {
                      nextChapter();
                      navigate("chapter", "plan");
                    }}
                  >
                    {book.chapters.at(-1) === active ? "新建下一章" : "下一章"}
                    <Icon name="file" />
                  </button>
                </div>
              )}
            </>
          )}
          {problem && <p role="alert">{problem}</p>}
          {info && <p role="status">{info}</p>}
          {previousEdit?.id === active.id &&
            previousEdit.after === active.markdown &&
            unlocked &&
            !working && (
              <button
                className="undo"
                onClick={() => {
                  apply(previousEdit.before, {
                    start: previousEdit.before.length,
                    end: previousEdit.before.length,
                  });
                  setPreviousEdit(undefined);
                  setInfo("已撤销写入");
                }}
              >
                撤销上次写入
              </button>
            )}

          {((working && !suggesting) || result) && (
            <div className="candidate">
              <div className="writer-label">
                <strong>
                  {source?.weave
                    ? "下一章蓝图"
                    : source?.batch
                      ? "批量拆章"
                      : source && roles[source.role]}
                  候选稿
                </strong>
                <button
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(result);
                      setInfo("已复制候选稿");
                    } catch {
                      setProblem("复制失败，请手动选择候选稿复制。");
                    }
                  }}
                >
                  复制
                </button>
              </div>
              <small>{source?.model}</small>
              <article>{result ? candidate() : "正在构思…"}</article>
            </div>
          )}
        </div>
        {((working && !suggesting) || result) && (
          <div className="accept">
            {working ? (
              <span role="status">正在生成 · {result.length} 字符</span>
            ) : (
              <>
                <button
                  onClick={() => {
                    setResult("");
                    setInfo("");
                    setProblem("");
                  }}
                >
                  舍弃
                </button>
                {stale ? (
                  <small>原章节或资料已更改，请核对后复制或重新生成。</small>
                ) : isProse ? (
                  <>
                    <button onClick={() => accept(true)}>
                      {hasRange ? "替换选段" : "替换本章"}
                    </button>
                    <button className="primary" onClick={() => accept(false)}>
                      追加到章末
                    </button>
                  </>
                ) : (
                  <button className="primary" onClick={acceptDocument}>
                    {source?.weave
                      ? "采纳下一章蓝图"
                      : source?.batch
                        ? "采纳章节蓝图"
                        : source?.role === "cast"
                          ? "新增人物卡"
                          : "采纳到" + (source && roles[source.role])}
                  </button>
                )}
              </>
            )}
          </div>
        )}
      </div>
    </>
  );
}
