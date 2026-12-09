import { useEffect, useState } from "react";
import { Plus, Trash2, X } from "lucide-react";
import type { CategoryStore } from "../../types";
import { ipc } from "../../lib/ipc";

export function CategoryRulesEditor({
  autoCategorize,
  onToggle,
  pushNote,
}: {
  autoCategorize: boolean;
  onToggle: (value: boolean) => void;
  pushNote: (level: string, message: string) => void;
}) {
  const [store, setStore] = useState<CategoryStore | null>(null);
  const [testName, setTestName] = useState("");
  const [preview, setPreview] = useState<string | null>(null);
  const [extDraft, setExtDraft] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    ipc
      .getCategories()
      .then(setStore)
      .catch((err) => pushNote("error", String(err)));
  }, [pushNote]);

  if (!store) {
    return <p className="section-hint">分类规则加载中…</p>;
  }

  function update(index: number, patch: Partial<CategoryStore["rules"][number]>) {
    setStore((current) => {
      if (!current) return current;
      const rules = current.rules.map((rule, i) =>
        i === index ? { ...rule, ...patch } : rule,
      );
      return { ...current, rules };
    });
    setPreview(null);
  }

  function addRule() {
    setStore((current) => {
      if (!current) return current;
      const id = `custom-${Date.now()}`;
      return {
        ...current,
        rules: [
          ...current.rules,
          {
            id,
            name: "新分类",
            extensions: [],
            target: "其他",
            color: "#6FD8CF",
            priority: 100 + current.rules.length,
            enabled: true,
            builtin: false,
          },
        ],
      };
    });
  }

  async function save() {
    if (!store) return;
    setSaving(true);
    try {
      const saved = await ipc.updateCategories(store);
      setStore(saved);
      pushNote("info", "分类规则已保存");
    } catch (err) {
      pushNote("error", String(err));
    } finally {
      setSaving(false);
    }
  }

  async function test() {
    if (!testName.trim()) return;
    try {
      const result = await ipc.testCategory(testName.trim());
      setPreview(
        result
          ? `${result.name} → ${result.target}`
          : "没有匹配的分类规则，文件会留在原目录",
      );
    } catch (err) {
      pushNote("error", String(err));
    }
  }

  return (
    <div className="category-editor">
      <div className="category-head">
        <div className="setting-copy">
          <span>自动归档</span>
          <small>下载完成后按后缀移动到分类子目录；可在下方编辑规则</small>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={autoCategorize}
          className={`switch ${autoCategorize ? "on" : ""}`}
          onClick={() => onToggle(!autoCategorize)}
        >
          <span className="switch-thumb" />
        </button>
      </div>

      <div className="category-list">
        {store.rules.map((rule, index) => (
          <div className={`category-rule ${rule.enabled ? "" : "off"}`} key={rule.id}>
            <span className="category-dot" style={{ background: rule.color }} />
            <div className="category-fields">
              <div className="category-line">
                <input
                  className="category-name"
                  value={rule.name}
                  onChange={(event) => update(index, { name: event.target.value })}
                  aria-label="分类名称"
                />
                <input
                  className="category-target"
                  value={rule.target}
                  onChange={(event) => update(index, { target: event.target.value })}
                  aria-label="目标子目录"
                />
                <button
                  type="button"
                  role="switch"
                  aria-checked={rule.enabled}
                  className={`switch small ${rule.enabled ? "on" : ""}`}
                  onClick={() => update(index, { enabled: !rule.enabled })}
                >
                  <span className="switch-thumb" />
                </button>
                <button
                  type="button"
                  className="icon-btn danger mini"
                  aria-label="删除规则"
                  onClick={() =>
                    setStore((current) =>
                      current
                        ? {
                            ...current,
                            rules: current.rules.filter((_, i) => i !== index),
                          }
                        : current,
                    )
                  }
                >
                  <Trash2 size={14} />
                </button>
              </div>
              <div className="ext-chips">
                {rule.extensions.map((ext) => (
                  <span className="ext-chip" key={ext}>
                    .{ext}
                    <button
                      type="button"
                      aria-label={`移除 .${ext}`}
                      onClick={() =>
                        update(index, {
                          extensions: rule.extensions.filter((item) => item !== ext),
                        })
                      }
                    >
                      <X size={10} />
                    </button>
                  </span>
                ))}
                <input
                  className="ext-input"
                  placeholder="+ 后缀"
                  value={extDraft[rule.id] ?? ""}
                  onChange={(event) =>
                    setExtDraft((current) => ({
                      ...current,
                      [rule.id]: event.target.value,
                    }))
                  }
                  onKeyDown={(event) => {
                    if (event.key !== "Enter") return;
                    event.preventDefault();
                    const value = (extDraft[rule.id] ?? "")
                      .trim()
                      .replace(/^\./, "")
                      .toLowerCase();
                    if (!value) return;
                    update(index, {
                      extensions: Array.from(new Set([...rule.extensions, value])),
                    });
                    setExtDraft((current) => ({ ...current, [rule.id]: "" }));
                  }}
                />
              </div>
            </div>
          </div>
        ))}
      </div>

      <div className="category-actions">
        <button type="button" className="btn-outlined" onClick={addRule}>
          <Plus size={14} /> 添加规则
        </button>
        <div className="category-test">
          <input
            value={testName}
            onChange={(event) => setTestName(event.target.value)}
            placeholder="输入文件名测试，如 setup.exe"
          />
          <button type="button" className="btn-text" onClick={test}>
            测试
          </button>
        </div>
        <button type="button" className="btn-filled" disabled={saving} onClick={save}>
          {saving ? "保存中…" : "保存规则"}
        </button>
      </div>
      {preview && <p className="category-preview">{preview}</p>}
    </div>
  );
}
