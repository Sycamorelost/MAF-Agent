export interface ScopeOption {
  key: string;
  label: string;
  desc?: string;
}

export interface ScopePickerProps {
  options: ScopeOption[];
  /** 已选 key（受控）；未知 key 会被丢弃，不向上回传 */
  value: string[];
  onChange: (next: string[]) => void;
  /** 恒选中且不可取消的 key（如备份范围里的数据库） */
  locked?: string[];
  disabled?: boolean;
  /** 是否显示「全选 / 反选」 */
  showSelectAll?: boolean;
}

/**
 * 受控勾选组：备份范围、导入选项共用。
 *
 * 纯展示：不读 store、不调 ipc；结果按 `options` 顺序回传，锁定项始终包含。
 */
export function ScopePicker({
  options,
  value,
  onChange,
  locked = [],
  disabled = false,
  showSelectAll = true,
}: ScopePickerProps) {
  const lockedSet = new Set(locked);
  const known = new Set(options.map((o) => o.key));
  const selected = new Set([
    ...value.filter((k) => known.has(k)),
    ...locked.filter((k) => known.has(k)),
  ]);

  const emit = (next: Set<string>) => {
    onChange(options.filter((o) => next.has(o.key) || lockedSet.has(o.key)).map((o) => o.key));
  };

  const toggle = (key: string) => {
    if (disabled || lockedSet.has(key)) return;
    const next = new Set(selected);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    emit(next);
  };

  return (
    <div className={`ui-scope${disabled ? ' is-disabled' : ''}`}>
      {showSelectAll ? (
        <div className="ui-scope-ops">
          <button
            type="button"
            className="btn btn-xs"
            disabled={disabled}
            onClick={() => emit(new Set(options.map((o) => o.key)))}
          >
            全选
          </button>
          <button
            type="button"
            className="btn btn-xs"
            disabled={disabled}
            onClick={() =>
              emit(new Set(options.filter((o) => !selected.has(o.key)).map((o) => o.key)))
            }
          >
            反选
          </button>
        </div>
      ) : null}
      <ul className="ui-scope-list">
        {options.map((o) => {
          const isLocked = lockedSet.has(o.key);
          return (
            <li key={o.key} className="ui-scope-item">
              <label className="ui-scope-row">
                <input
                  type="checkbox"
                  checked={selected.has(o.key)}
                  disabled={disabled || isLocked}
                  onChange={() => toggle(o.key)}
                />
                <span className="ui-scope-label">{o.label}</span>
                {isLocked ? <span className="ui-scope-lock">必选</span> : null}
                {o.desc ? <span className="ui-scope-desc">{o.desc}</span> : null}
              </label>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
