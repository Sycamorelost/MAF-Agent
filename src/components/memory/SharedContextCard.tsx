interface Props {
  value: string;
  dirty: boolean;
  onChange: (v: string) => void;
  onSave: () => void;
}

/** 项目共享上下文:人工工作区约定,注入顺序先于项目记忆。 */
export function SharedContextCard({ value, dirty, onChange, onSave }: Props) {
  return (
    <div className="mc-shared">
      <div className="mc-shared-head">
        <span>共享上下文(注入先于项目记忆)</span>
        <span className="sp" />
        <button type="button" className="btn ghost" disabled={!dirty} onClick={onSave}>
          保存
        </button>
      </div>
      <textarea
        value={value}
        placeholder="人工维护的工作区约定(技术栈、命令、目录、禁止事项…)"
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}
