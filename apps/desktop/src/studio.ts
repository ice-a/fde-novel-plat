import type { Book, Card, Chapter, Direction } from "./store.js";
import type { Skill } from "./writing.js";

export const roles = {
  brief: "故事构想",
  world: "世界观",
  cast: "人物",
  outline: "全书大纲",
  timeline: "世界线",
  core: "核心记忆",
  threads: "伏笔",
  plan: "章节蓝图",
  prose: "正文",
  polish: "润色改写",
  review: "审稿",
  summary: "摘要",
};
export type Role = keyof typeof roles;
export const tasks = Object.keys(roles) as Role[];
export const instructions: Record<Role, string> = {
  brief:
    "提炼一句话卖点、题材、主角的选择与代价、核心冲突、结局方向和叙述风格。",
  world:
    "设计与故事有关的时代、地理、组织、规则与代价，补充能写进场景的日常细节。",
  timeline:
    "按时间与卷章范围串联世界大事、主线、人物支线、交汇点和伏笔回收点，标注已发生和待推进，保留完整世界线。",
  core: "提取不可违背的事实、人物底线、约束和承诺，简明分条，不把计划或猜测当成事实。",
  cast: '设计有独立目标和弱点的人物，避免与已有角色重名。只输出 JSON 数组，每人一个对象，格式 [{"name":"姓名","identity":"身份与目标","personality":"性格与弱点","relationships":"人物关系","status":"当前处境"}]。字段值均为字符串。',
  outline:
    "规划全书开篇、发展、转折、高潮和结局。按卷分列章节范围、人物目标、冲突、关键事件与伏笔回收，区分已有情节和计划。",
  threads:
    "逐条梳理线索、埋设章节、当前证据、计划揭晓章节和回收状态，区分已发生与计划中的事件。",
  plan: "只规划本章，不写正文。按场景列出视角、地点、出场人物、目标、冲突、转折与结尾悬念。终章需收束主线。",
  prose:
    "按细纲和前情完成本章。已有正文则从末尾接续到章末，保持人物口吻和叙事节奏。终章兑现伏笔与人物选择。只输出新增正文。",
  polish: "按要求修订正文，保留情节事实和人物关系，只输出修订稿。",
  review:
    "核对全文中的时间线、人物动机、视角、设定和伏笔，引用原句并给出具体修改建议。只输出审稿意见。",
  summary:
    "只根据本章正文，记录已发生事件、时间地点、人物关系变化与未解伏笔。不要推测或续写。只输出不超过 300 字的摘要。",
};
export const lengthRule =
  "每份大纲或每章蓝图以 100～300 字为宜，最多 500 字，保留关键因果与结局。";
export function checkLength(text: string) {
  if (Array.from(text.trim()).length > 500)
    throw Error("超过 500 字，请重新生成精简版。");
}
export function taskSkill(role: Role): Skill {
  return {
    name: roles[role],
    description: instructions[role],
    body:
      instructions[role] +
      (role === "outline" || role === "plan" ? lengthRule : ""),
  };
}
export function documentText(book: Book, ch: Chapter, role: Role): string {
  switch (role) {
    case "brief":
    case "timeline":
    case "core":
    case "world":
    case "threads":
    case "outline":
      return book.story[role];
    case "plan":
    case "review":
      return ch.notes[role];
    case "cast":
      return JSON.stringify(book.cards);
    case "summary":
      return ch.summary;
    default:
      return ch.markdown;
  }
}
export function withChapter(book: Book, ch: Chapter): Book {
  return {
    ...book,
    chapters: book.chapters.map((c) => (c.id === ch.id ? ch : c)),
  };
}
export const cardFields = {
  name: "姓名",
  identity: "身份与目标",
  personality: "性格",
  relationships: "人物关系",
  status: "当前状态",
};
export const fields = Object.keys(cardFields) as (keyof Card)[];
export function parseCards(raw: string, existing: Card[]): Card[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw.trim().replace(/^```(?:json)?\s*|\s*```$/gi, ""));
  } catch {
    throw Error("人物格式有误，请重试或复制后手动建卡。");
  }
  const list = Array.isArray(parsed) ? parsed : [parsed];
  const names = new Set(existing.map((c) => c.name.trim()));
  if (!list.length) throw Error("人物列表为空。");
  return list.map((item) => {
    if (!item || !fields.every((f) => typeof item[f] === "string"))
      throw Error("人物卡字段不完整，请重试或手动建卡。");
    const name = item.name.trim();
    if (!name || names.has(name))
      throw Error("人物姓名为空或重复，请重试或手动建卡。");
    names.add(name);
    return {
      name,
      identity: item.identity,
      personality: item.personality,
      relationships: item.relationships,
      status: item.status,
    };
  });
}
export function setDocument(
  book: Book,
  ch: Chapter,
  role: Role,
  value: string,
): Book {
  switch (role) {
    case "brief":
    case "timeline":
    case "core":
    case "world":
    case "threads":
    case "outline":
      return { ...book, story: { ...book.story, [role]: value } };
    case "plan":
    case "review":
      return withChapter(book, {
        ...ch,
        notes: {
          ...ch.notes,
          [role]: value,
          ...(role === "plan" && value !== ch.notes.plan
            ? { approved_for: "", options: [] }
            : {}),
        },
      });
    case "summary":
      return withChapter(book, { ...ch, summary: value, stale: false });
    case "cast":
      return {
        ...book,
        cards: [...book.cards, ...parseCards(value, book.cards)],
      };
    default:
      throw Error("请使用正文写入操作。");
  }
}
function clip(text: string, limit: number) {
  const chars = Array.from(text);
  return chars.length > limit
    ? chars.slice(0, limit).join("") + "…（已截取）"
    : text;
}
export const required = ["brief", "world", "cast", "outline"] as const;
export function missing(book: Book) {
  return required.filter((t) =>
    t === "cast"
      ? !book.cards.some((c) => c.name.trim() && c.identity.trim())
      : !book.story[t].trim(),
  );
}
export function planned(book: Book) {
  return !!book.story.approval && !missing(book).length;
}
export function writable(book: Book, ch: Chapter) {
  return (
    planned(book) &&
    !!ch.notes.plan.trim() &&
    ch.notes.approved_for === book.story.approval
  );
}
export function allowed(book: Book, ch: Chapter, t: Role) {
  if (t === "plan") return planned(book);
  return (
    !["prose", "polish", "review", "summary"].includes(t) || writable(book, ch)
  );
}
export function confirmStory(book: Book) {
  if (missing(book).length) throw Error("请先补齐全书规划。");
  return {
    ...book,
    story: {
      ...book.story,
      approval: book.story.approval || crypto.randomUUID(),
    },
  };
}
export function confirmPlan(book: Book, ch: Chapter) {
  if (!planned(book) || !ch.notes.plan.trim())
    throw Error("请先完成全书规划和本章蓝图。");
  return withChapter(book, {
    ...ch,
    notes: { ...ch.notes, approved_for: book.story.approval },
  });
}
export function batchStart(book: Book) {
  const last = book.chapters.at(-1)!;
  const blank =
    ["", "第一章", "未命名章节", "第 " + book.chapters.length + " 章"].includes(
      last.title,
    ) &&
    !last.markdown &&
    !last.notes.plan &&
    !last.notes.review &&
    !last.notes.route &&
    !last.notes.events &&
    !last.notes.options.length &&
    !last.summary &&
    !last.notes.finalized &&
    !last.notes.approved_for;
  return book.chapters.length - Number(blank);
}
export function batchPrompt(book: Book): Skill {
  const start = batchStart(book);
  const recent = book.chapters
    .slice(Math.max(0, start - 4), start)
    .map((c) => c.title + "：" + clip(c.notes.plan, 300))
    .join("\n");
  return {
    ...taskSkill("plan"),
    body: `按大纲从第 ${start + 1} 章起连续规划章节。默认 5 章，作者可指定章数。不写正文，不重复已有章节。每章写明人物、目标、冲突、转折和结尾悬念。${lengthRule}只输出 JSON 数组，每项格式 {"title":"章名","plan":"完整蓝图字符串"}。已有章节片段：${recent}`,
  };
}
export function parseBlueprints(
  raw: string,
): { title: string; plan: string }[] {
  let list: unknown;
  try {
    list = JSON.parse(raw.trim().replace(/^```(?:json)?\s*|\s*```$/gi, ""));
  } catch {
    throw Error("章节蓝图格式有误，请重新生成。");
  }
  if (
    !Array.isArray(list) ||
    !list.length ||
    !list.every(
      (r) =>
        typeof r?.title === "string" &&
        r.title.trim() &&
        typeof r.plan === "string" &&
        r.plan.trim(),
    )
  )
    throw Error("每章都需要章名和蓝图。");
  for (const row of list) checkLength(row.plan);
  return list;
}
export function appendBlueprints(
  book: Book,
  raw: string,
  make: (title: string) => Chapter,
) {
  if (!planned(book)) throw Error("请先确认全书规划。");
  const start = batchStart(book);
  const added = parseBlueprints(raw).map((row, i) => {
    const c = book.chapters[start + i] ?? make(row.title.trim());
    return {
      ...c,
      title: row.title.trim(),
      notes: { ...c.notes, plan: row.plan.trim(), approved_for: "" },
    };
  });
  return {
    book: { ...book, chapters: [...book.chapters.slice(0, start), ...added] },
    selected: added[0]!.id,
  };
}
export function parseDirections(raw: string): Direction[] {
  let list: unknown;
  try {
    list = JSON.parse(raw.trim().replace(/^```(?:json)?\s*|\s*```$/gi, ""));
  } catch {
    throw Error("走向格式有误，请重新生成。");
  }
  if (!Array.isArray(list) || list.length < 3 || list.length > 5)
    throw Error("需要 3～5 条走向，请重新生成。");
  const plots = new Set<string>();
  return list.map((row) => {
    if (
      ![row?.title, row?.plot, row?.anchor].every(
        (v) => typeof v === "string" && v.trim() && Array.from(v).length <= 500,
      ) ||
      plots.has(row.plot.trim())
    )
      throw Error("走向重复、过长或缺少依据，请重新生成。");
    plots.add(row.plot.trim());
    return {
      title: row.title,
      plot: row.plot,
      anchor: row.anchor,
      selected: false,
    };
  });
}
function selectedRoute(ch: Chapter) {
  const picked = ch.notes.options.filter((o) => o.selected);
  if (!picked.length) throw Error("请至少选择一条走向。");
  return (
    "已选走向（计划）：\n" +
    picked
      .map((o) => o.title + "：" + o.plot + "（依据：" + o.anchor + "）")
      .join("\n")
  );
}
export function checkNext(book: Book, ch: Chapter) {
  if (!writable(book, ch) || !ch.markdown.trim())
    throw Error("请先写本章正文。");
  const index = book.chapters.findIndex((c) => c.id === ch.id);
  if (index < 0) throw Error("原章节已改变。");
  const next = book.chapters[index + 1];
  if (next?.markdown || next?.notes.finalized)
    throw Error("下一章已有正文或已定稿，请切换到该章。");
  return { index, next };
}
export function directionPrompt(book: Book, ch: Chapter, weave: boolean) {
  const { index, next } = checkNext(book, ch);
  const context = [
    "下一章：第 " + (index + 2) + " 章",
    next &&
      "原定章名和蓝图（尚未发生）：" +
        next.title +
        " " +
        clip(next.notes.plan, 1000),
    !ch.stale && ch.summary && "本章摘要：" + clip(ch.summary, 500),
    weave && selectedRoute(ch),
    ch.notes.events.trim() &&
      "时事素材（仅供下一章取材）：" + clip(ch.notes.events, 1200),
  ]
    .filter(Boolean)
    .join("\n");
  const body = weave
    ? '只设计紧接本章的下一章。把全部已选走向编织成一条因果链，兼顾原定蓝图，消解冲突。写明人物行动、转折与章末悬念，不写正文。只返回含一项的 JSON 数组 [{"title":"章名","plan":"完整的下一章蓝图"}]。' +
      lengthRule
    : '紧接本章结尾，给出下一章 3～5 条不同且能组合的走向，分别推动主线、人物、伏笔或世界变化。每条写明具体行动、阻力和后果，并引用本书已有设定或线索作为依据。只返回 JSON 数组，每项格式 {"title":"短标题","plot":"30～80 字的走向","anchor":"依据的具体事实或线索"}。';
  return { skill: { ...taskSkill("plan"), body }, context };
}
export function adoptNext(
  book: Book,
  ch: Chapter,
  raw: string,
  make: (title: string) => Chapter,
) {
  const { index, next } = checkNext(book, ch);
  const rows = parseBlueprints(raw);
  if (rows.length !== 1) throw Error("只能合并成一章，请重新生成。");
  const row = rows[0]!;
  const target = next ?? make(row.title.trim());
  const chapters = book.chapters.slice();
  chapters[index + 1] = {
    ...target,
    notes: {
      ...target.notes,
      plan: row.plan.trim(),
      route: selectedRoute(ch),
      approved_for: "",
      options: [],
    },
  };
  return { book: { ...book, chapters }, selected: target.id };
}

function pairs(text: string) {
  const keys = new Set<string>();
  for (let i = 1; i < text.length; i++) keys.add(text.slice(i - 1, i + 1));
  return keys;
}
function relevance(text: string, keys: Set<string>) {
  let score = 0;
  for (const key of pairs(text)) if (keys.has(key)) score++;
  return score;
}
function relevant(text: string, limit: number, keys: Set<string>) {
  const chars = Array.from(text);
  if (chars.length <= limit) return text;
  const chunks = [];
  for (let i = 0; i < chars.length; i += limit / 5) {
    const part = chars.slice(i, i + limit / 5).join("");
    chunks.push({
      part,
      i,
      score:
        i === 0 || i + limit / 5 >= chars.length
          ? Infinity
          : relevance(part, keys),
    });
  }
  return chunks
    .sort((a, b) => b.score - a.score)
    .slice(0, 5)
    .sort((a, b) => a.i - b.i)
    .map((c) => c.part)
    .join("\n…\n");
}
const history = new WeakMap<
  Chapter,
  { count: number; text: string; keys: Set<string> }
>();
function recall(ch: Chapter) {
  let item = history.get(ch);
  if (!item) {
    const summary = !ch.stale && ch.summary.trim();
    const text = summary
      ? clip(summary, 450)
      : Array.from(ch.markdown).slice(-450).join("");
    item = {
      count: Array.from(ch.markdown.replace(/\s/g, "")).length,
      text,
      keys: pairs(text),
    };
    history.set(ch, item);
  }
  return item;
}
export function contextFor(
  book: Book,
  ch: Chapter,
  role: Role,
  query: string,
  memory: boolean,
) {
  if (role === "summary") return "";
  const parts: string[] = [];
  const index = book.chapters.findIndex((c) => c.id === ch.id);
  const lookup = [
    query,
    ch.title,
    ch.notes.plan,
    "第" + (index + 1) + "章 第" + (index + 2) + "章",
  ].join("\n");
  const keys = pairs(lookup);
  const earlier = book.chapters.slice(0, Math.max(0, index));
  if (memory && book.story.target.trim()) {
    const written = earlier.reduce(
      (n, c) => n + recall(c).count,
      recall(ch).count,
    );
    parts.push(
      "全书目标：" +
        book.story.target.trim() +
        " 万字，写至本章约 " +
        written +
        " 字。按篇幅分配进度，避免提前收尾。",
    );
  }
  if (memory && ch.notes.route) parts.push(ch.notes.route);
  for (const [key, limit] of [
    ["brief", 900],
    ["core", 1600],
    ["world", 1800],
    ["timeline", 3000],
    ["outline", 3000],
    ["threads", 1000],
    ["plan", 1600],
    ["review", 900],
  ] as const) {
    if (!memory && key !== role) continue;
    if (key === "review" && role !== "review" && role !== "polish") continue;
    const text = documentText(book, ch, key).trim();
    if (text) parts.push(roles[key] + "：\n" + relevant(text, limit, keys));
  }
  if (memory) {
    const match = (c: Card) => Number(lookup.includes(c.name.trim()));
    const cards = book.cards
      .filter((c) => c.name.trim())
      .sort((a, b) => match(b) - match(a))
      .slice(0, 8);
    for (const card of cards)
      parts.push(
        "人物 · " +
          fields
            .map((f) => cardFields[f] + "：" + clip(card[f], 120))
            .join("  "),
      );
    const last = earlier.at(-1);
    if (last?.markdown && (role === "plan" || role === "prose"))
      parts.push("上章收尾：" + Array.from(last.markdown).slice(-450).join(""));
    const ranked = earlier
      .map((c, i) => {
        const item = recall(c);
        let score = i === index - 1 ? Infinity : 0;
        for (const key of item.keys) if (keys.has(key)) score++;
        return { c, i, score };
      })
      .filter((r) => r.score > 0 || r.i >= index - 4)
      .sort((a, b) => b.score - a.score || b.i - a.i)
      .slice(0, 4)
      .sort((a, b) => a.i - b.i);
    for (const { c: prev } of ranked) {
      const summary = !prev.stale && prev.summary.trim();
      const text = recall(prev).text;
      if (text)
        parts.push(
          "前情《" +
            prev.title +
            "》" +
            (summary ? "摘要" : "摘录") +
            "：" +
            text,
        );
    }
  }
  return parts.join("\n\n");
}

export type Profile = {
  id: string;
  name: string;
  address: string;
  model: string;
};
export type Team = {
  active: string;
  profiles: Profile[];
  routes: Partial<Record<Role, string>>;
};
export function createProfile(n: number, address = "7331"): Profile {
  return { id: crypto.randomUUID(), name: "配置 " + n, address, model: "" };
}
export function resolve(team: Team, role: Role) {
  const profile = team.profiles.find(
    (p) => p.id === (team.routes[role] ?? team.active),
  );
  if (!profile) throw Error("分工的配置已不存在，请重新分配。");
  return profile;
}
export function removeProfile(team: Team): Team {
  const profiles = team.profiles.filter((p) => p.id !== team.active);
  if (!profiles.length) throw Error("至少保留一项配置。");
  const routes = { ...team.routes };
  for (const t of tasks) if (routes[t] === team.active) delete routes[t];
  return { profiles, routes, active: profiles[0]!.id };
}
