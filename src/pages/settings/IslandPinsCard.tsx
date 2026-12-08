//! 设置 · 状态岛快捷磁贴:新增 / 删除。
//! 类型按目标自动识别(https → 网址,含路径分隔符 → 文件,否则会话 ID);
//! 文件类也可以直接拖到状态岛的「快捷」浮窗添加。

import { useEffect, useState } from 'react';

import {
  islandPinsAdd,
  islandPinsList,
  islandPinsRemove,
  type PinItem,
} from '../../lib/ipc/island';

/** 按目标推断类型,省掉一个下拉框。 */
const kindOf = (t: string) =>
  /^https?:\/\//i.test(t) ? 'url' : /[\\/]/.test(t) ? 'path' : 'session';

export default function IslandPinsCard() {
  const [pins, setPins] = useState<PinItem[]>([]);
  const [label, setLabel] = useState('');
  const [target, setTarget] = useState('');

  const load = () => {
    void islandPinsList()
      .then(setPins)
      .catch(() => {});
  };
  useEffect(load, []);

  const add = () => {
    if (!label.trim() || !target.trim()) return;
    void islandPinsAdd(label.trim(), target.trim(), kindOf(target.trim()))
      .catch(() => 0)
      .finally(() => {
        setLabel('');
        setTarget('');
        load();
      });
  };

  return (
    <div className="set-card">
      <div className="set-card-h">
        快捷磁贴
        <span className="st">{pins.length}</span>
      </div>
      <div className="set-card-b">
        <div className="set-row">
          <label className="lbl">名称</label>
          <input
            type="text"
            value={label}
            placeholder="磁贴下方文字"
            onChange={(e) => setLabel(e.target.value)}
            style={{ width: 140 }}
          />
          <label className="lbl">目标</label>
          <input
            type="text"
            value={target}
            placeholder="会话 ID / https://… / D:\\文件"
            onChange={(e) => setTarget(e.target.value)}
            style={{ flex: 1, minWidth: 180 }}
          />
          <button className="btn btn-xs btn-primary" onClick={add}>
            添加
          </button>
        </div>

        {pins.map((p) => (
          <div key={p.id} className="set-row" style={{ marginTop: 'var(--space-2)' }}>
            <span style={{ minWidth: 100 }}>{p.label}</span>
            <span className="set-hint" title={p.target} style={{ flex: 1, minWidth: 0 }}>
              {p.target}
            </span>
            <button
              className="btn btn-xs"
              onClick={() => {
                void islandPinsRemove(p.id).catch(() => {}).finally(load);
              }}
            >
              移除
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
