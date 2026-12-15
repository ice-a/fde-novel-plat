import { useEffect, useRef, useState } from "react";
import { Icon } from "./icons.js";
import { preview } from "./markdown.js";
import {
  applyText,
  builtins,
  localApi,
  messages,
  models,
  modelName,
  parseSkill,
  write,
  type Skill,
  type Source,
  type Span,
} from "./writing.js";
import type { Chapter } from "./store.js";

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
function defaultPort() {
  try {
    return localStorage.getItem("inkcase.port") || "7331";
  } catch {
    return "7331";
  }
}
function explain(err: unknown) {
  return err instanceof TypeError
    ? "无法连接本地模型。请检查服务、端口及跨域设置。"
    : err instanceof Error
      ? err.message
      : "本地模型请求失败。";
}

type Props = {
  visible: boolean;
  active: Chapter;
  book: string;
  previous?: string;
  selection: Span;
  readSelection: () => Span;
  apply: (markdown: string, range: Span) => void;
};
export function Writer({
  visible,
  active,
  book,
  previous,
  selection,
  readSelection,
  apply,
}: Props) {
  const [custom, setCustom] = useState(loadSkills);
  const [skill, setSkill] = useState<Skill>(builtins[0]!);
  const [instruction, setInstruction] = useState("");
  const [includePrevious, setIncludePrevious] = useState(false);
  const [port, setPort] = useState(defaultPort);
  const [address, setAddress] = useState(port);
  const [model, setModel] = useState("");
  const [choices, setChoices] = useState<string[]>([]);
  const [settings, setSettings] = useState(false);
  const [checking, setChecking] = useState(true);
  const [connection, setConnection] = useState("");
  const [problem, setProblem] = useState("");
  const [info, setInfo] = useState("");
  const [working, setWorking] = useState(false);
  const [result, setResult] = useState("");
  const [source, setSource] = useState<Source>();
  const [previousEdit, setPreviousEdit] = useState<{
    id: string;
    before: string;
    after: string;
  }>();
  const [attempt, setAttempt] = useState(0);
  const picker = useRef<HTMLInputElement>(null);
  const request = useRef<AbortController>();
  const panel = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  useEffect(() => {
    const el = panel.current;
    if (working && visible && el && follow.current)
      el.scrollTop = el.scrollHeight;
  }, [result, working, visible]);
  const hasSelection = selection.end > selection.start;
  const input = hasSelection
    ? active.markdown.slice(selection.start, selection.end)
    : active.markdown;
  const stale =
    source && (source.id !== active.id || source.markdown !== active.markdown);
  const hasRange = source && source.range.start !== source.range.end;
  useEffect(() => {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort("timeout"), 12000);
    setChecking(true);
    setConnection("");
    setChoices([]);
    setModel("");
    models(port, ctrl.signal)
      .then((ids) => {
        if (ctrl.signal.aborted) return;
        setChoices(ids);
        setModel(ids[0]!);
        try {
          localStorage.setItem("inkcase.port", port);
        } catch {}
      })
      .catch((err) => {
        if (ctrl.signal.reason === "closed") return;
        setConnection(
          ctrl.signal.aborted ? "等待模型超时，请重试。" : explain(err),
        );
        setSettings(true);
      })
      .finally(() => {
        clearTimeout(timer);
        if (ctrl.signal.reason !== "closed") setChecking(false);
      });
    return () => {
      clearTimeout(timer);
      ctrl.abort("closed");
    };
  }, [port, attempt]);
  useEffect(() => () => request.current?.abort(), []);
  useEffect(() => {
    setIncludePrevious(false);
    setInstruction("");
    setPreviousEdit(undefined);
    setProblem("");
    setInfo("");
  }, [active.id]);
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
  async function generate() {
    if (!model || request.current) return;
    setProblem("");
    setInfo("");
    const ctrl = new AbortController();
    try {
      const range = readSelection();
      const selected = range.end > range.start;
      const text = selected
        ? active.markdown.slice(range.start, range.end)
        : active.markdown;
      const prompt = messages(
        skill,
        instruction,
        book,
        active.title,
        text,
        includePrevious ? (previous?.slice(-1000) ?? "") : "",
        selected,
      );
      if (result && !window.confirm("重新生成会清除当前候选稿，继续吗？"))
        return;
      follow.current = true;
      request.current = ctrl;
      setWorking(true);
      setResult("");
      setSource({ id: active.id, markdown: active.markdown, range });
      const cut = await write(port, model, prompt, ctrl.signal, setResult);
      if (cut) setInfo("已达到生成长度上限，可以采纳后继续写。");
    } catch (err) {
      if (ctrl.signal.aborted) setInfo("已停止生成");
      else setProblem(explain(err));
    } finally {
      request.current = undefined;
      setWorking(false);
    }
  }
  function accept(replace: boolean) {
    if (!source || stale || working || !result.trim()) return;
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
    <div className="writer" hidden={!visible}>
      <div className="writer-top">
        <Icon name="ai" />
        <strong>AI 写作</strong>
        <button
          disabled={working}
          title={modelName(model) || "本地模型设置"}
          aria-label="本地模型设置"
          aria-expanded={settings}
          onClick={() => setSettings(!settings)}
        >
          <i className={model ? "online" : ""} />
          <span>
            {checking ? "连接中…" : model ? modelName(model) : "模型未连接"}
          </span>
          <Icon name="down" />
        </button>
      </div>
      <div
        className="writer-scroll"
        ref={panel}
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current =
            el.scrollHeight - el.scrollTop - el.clientHeight < 80;
        }}
      >
        {settings && (
          <div className="settings">
            <label>
              本地端口
              <input
                aria-label="本地端口"
                value={address}
                inputMode="numeric"
                onChange={(e) => setAddress(e.target.value)}
                list="ports"
              />
              <datalist id="ports">
                <option value="7331">墨案</option>
                <option value="1234">LM Studio</option>
                <option value="11434">Ollama</option>
              </datalist>
            </label>
            <button
              disabled={working}
              onClick={() => {
                try {
                  localApi(address);
                  setPort(address.trim());
                  setAttempt((n) => n + 1);
                } catch (err) {
                  setConnection(explain(err));
                }
              }}
            >
              重新连接
            </button>
            {!!choices.length && (
              <select
                aria-label="选择本地模型"
                value={model}
                disabled={working}
                onChange={(e) => setModel(e.target.value)}
              >
                {choices.map((id) => (
                  <option key={id} value={id}>
                    {modelName(id)}
                  </option>
                ))}
              </select>
            )}
            <small>
              仅连接本机 127.0.0.1。可运行 scripts/local-model.ps1
              启动模型，或填写兼容服务的端口。
            </small>
          </div>
        )}
        {connection && <p role="alert">{connection}</p>}
        <div className="writer-label">
          <strong>写作技能</strong>
          <button disabled={working} onClick={() => picker.current?.click()}>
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
          {[...builtins, ...custom].map((item, i) => (
            <button
              key={item.name}
              aria-pressed={item === skill}
              disabled={working}
              title={item.description}
              onClick={() => choose(item)}
            >
              {i >= builtins.length && <Icon name="file" />}
              <span>{item.name}</span>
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
                  window.confirm(`从本机移除技能「${skill.name}」？`) &&
                  saveSkills(custom.filter((s) => s !== skill))
                )
                  choose(builtins[0]!);
              }}
            >
              移除技能
            </button>
          )}
        </details>
        <div className="writer-label">
          <strong>写作要求</strong>
          <small>
            {hasSelection ? "已选" : "本章"} {input.length} 字符（含空白）
          </small>
        </div>
        <textarea
          className="instruction"
          value={instruction}
          aria-label="写作要求"
          disabled={working}
          placeholder="例如：让旧友说出一个秘密，用对话推进剧情，写 300 字。"
          onChange={(e) => setInstruction(e.target.value)}
          onKeyDown={(e) => {
            if (
              (e.ctrlKey || e.metaKey) &&
              e.key === "Enter" &&
              !e.nativeEvent.isComposing
            ) {
              e.preventDefault();
              void generate();
            }
          }}
        />
        <div className="writer-actions">
          {previous ? (
            <label>
              <input
                type="checkbox"
                checked={includePrevious}
                disabled={working}
                onChange={(e) => setIncludePrevious(e.target.checked)}
              />
              参考上章结尾
            </label>
          ) : (
            <small>选中正文可只处理选段</small>
          )}
          {working ? (
            <button className="stop" onClick={() => request.current?.abort()}>
              停止生成
            </button>
          ) : (
            <button
              className="primary"
              disabled={!model}
              title="Ctrl + Enter"
              onClick={() => void generate()}
            >
              <Icon name="ai" />
              {result ? "重新生成" : "开始生成"}
            </button>
          )}
        </div>
        {problem && <p role="alert">{problem}</p>}
        {info && <p role="status">{info}</p>}
        {previousEdit?.id === active.id &&
          previousEdit.after === active.markdown &&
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
        <div className="candidate">
          <div className="writer-label">
            <strong>候选稿</strong>
            {result && (
              <button
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(result);
                    setInfo("已复制候选稿");
                  } catch {
                    setProblem("复制失败，请手动选中候选稿复制。");
                  }
                }}
              >
                复制
              </button>
            )}
          </div>
          {result ? (
            <article>{preview(result)}</article>
          ) : (
            <div className="empty-result">
              {working ? "正在构思…" : "生成后可在这里预览，确认后再写入正文。"}
            </div>
          )}
        </div>
      </div>
      {(working || result) && (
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
                <small>原章节已切换或修改，请复制候选稿或重新生成。</small>
              ) : (
                <>
                  <button onClick={() => accept(true)}>
                    {hasRange ? "替换选段" : "替换本章"}
                  </button>
                  <button className="primary" onClick={() => accept(false)}>
                    追加到章末
                  </button>
                </>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}
