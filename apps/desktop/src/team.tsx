import { useEffect, useState } from "react";
import {
  createProfile,
  removeProfile,
  roles,
  tasks,
  type Profile,
  type Team,
} from "./studio.js";
import { endpoint, models } from "./writing.js";
import { Icon } from "./icons.js";

const storageKey = "inkcase.models.1";
export function loadTeam(): Team {
  try {
    const saved = JSON.parse(
      localStorage.getItem(storageKey) ?? "null",
    ) as Team | null;
    if (
      saved &&
      Array.isArray(saved.profiles) &&
      saved.profiles.some((p) => p.id === saved.active) &&
      saved.profiles.every((p) =>
        [p.id, p.name, p.model, p.address].every((v) => typeof v === "string"),
      ) &&
      saved.routes &&
      tasks.every(
        (t) =>
          !saved.routes[t] ||
          saved.profiles.some((p) => p.id === saved.routes[t]),
      )
    )
      return saved;
  } catch {}
  const p = createProfile(1);
  try {
    p.address = localStorage.getItem("inkcase.port") || "7331";
  } catch {}
  return { active: p.id, profiles: [p], routes: {} };
}
export function TeamEditor({
  team,
  save,
  keys,
  setKeys,
}: {
  team: Team;
  save: (next: Team) => void;
  keys: Record<string, string>;
  setKeys: (v: Record<string, string>) => void;
}) {
  const p = team.profiles.find((item) => item.id === team.active)!;
  const [choices, setChoices] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [ctrl] = useState(() => new AbortController());
  useEffect(() => () => ctrl.abort(), [ctrl]);
  function edit(patch: Partial<Profile>) {
    setError("");
    if (patch.address !== undefined) setChoices([]);
    save({
      ...team,
      profiles: team.profiles.map((v) => (v === p ? { ...p, ...patch } : v)),
    });
  }
  async function connect() {
    setBusy(true);
    setError("");
    setChoices([]);
    try {
      const items = await models(
        p.address,
        AbortSignal.any([ctrl.signal, AbortSignal.timeout(15000)]),
        keys[p.id],
      );
      if (ctrl.signal.aborted) return;
      setChoices(items);
      if (!p.model) edit({ model: items[0]! });
    } catch (err) {
      setError(
        err instanceof TypeError
          ? "无法连接，检查服务地址和跨域设置。"
          : err instanceof Error
            ? err.message
            : "读取模型失败",
      );
    } finally {
      setBusy(false);
    }
  }
  const options = team.profiles.map((v) => (
    <option key={v.id} value={v.id}>
      {v.name || "未命名"} · {v.model || "未配置"}
    </option>
  ));
  return (
    <fieldset disabled={busy} className="settings team">
      <div className="writer-label">
        <strong>模型配置</strong>
        <button
          onClick={() => {
            const added = createProfile(team.profiles.length + 1);
            save({
              ...team,
              active: added.id,
              profiles: [...team.profiles, added],
            });
          }}
        >
          <Icon name="plus" />
          新配置
        </button>
      </div>
      <select
        aria-label="当前配置"
        value={p.id}
        onChange={(e) => save({ ...team, active: e.target.value })}
      >
        {options}
      </select>
      <label>
        配置名称
        <input
          value={p.name}
          onChange={(e) => edit({ name: e.target.value })}
        />
      </label>
      <label>
        服务地址
        <input
          placeholder="本机端口或 HTTPS 根地址"
          value={p.address}
          onChange={(e) => {
            if (keys[p.id]) setKeys({ ...keys, [p.id]: "" });
            edit({ address: e.target.value });
          }}
        />
      </label>
      <label>
        API Key
        <input
          autoComplete="off"
          type="password"
          placeholder="可选，仅本次会话有效"
          value={keys[p.id] ?? ""}
          onChange={(e) => setKeys({ ...keys, [p.id]: e.target.value })}
        />
      </label>
      <label>
        模型 ID
        <input
          value={p.model}
          placeholder="手填或从列表选择"
          onChange={(e) => edit({ model: e.target.value })}
        />
      </label>
      <div className="writer-label">
        <button onClick={() => void connect()}>
          {busy ? "正在读取…" : "读取模型"}
        </button>
        {team.profiles.length > 1 && (
          <button
            className="danger"
            onClick={() => {
              if (!window.confirm("删除该配置？关联的分工将跟随当前配置。"))
                return;
              const next = { ...keys };
              delete next[p.id];
              setKeys(next);
              save(removeProfile(team));
            }}
          >
            <Icon name="trash" />
            删除配置
          </button>
        )}
      </div>
      {choices.length > 0 && (
        <select
          aria-label="可用模型"
          value={p.model}
          onChange={(e) => edit({ model: e.target.value })}
        >
          <option value="">选择模型</option>
          {choices.map((id) => (
            <option key={id}>{id}</option>
          ))}
        </select>
      )}
      {error && <p role="alert">{error}</p>}
      {p.address.trim().startsWith("https:") && (
        <small>生成时，相关稿件和资料将发往此服务。</small>
      )}
      <div className="writer-label">
        <strong>AI 分工</strong>
        <small>所有作品共用</small>
      </div>
      {tasks.map((t) => (
        <label key={t}>
          {roles[t]}
          <select
            value={team.routes[t] ?? ""}
            onChange={(e) => {
              const routes = { ...team.routes };
              if (e.target.value) routes[t] = e.target.value;
              else delete routes[t];
              save({ ...team, routes });
            }}
          >
            <option value="">跟随当前配置</option>
            {options}
          </select>
        </label>
      ))}
    </fieldset>
  );
}

export function saveTeam(team: Team) {
  const profiles = team.profiles.map((p) => {
    // Avoid persisting accidentally pasted credentials in an invalid endpoint.
    try {
      endpoint(p.address);
      return p;
    } catch {
      return { ...p, address: "" };
    }
  });
  localStorage.setItem(storageKey, JSON.stringify({ ...team, profiles }));
}
