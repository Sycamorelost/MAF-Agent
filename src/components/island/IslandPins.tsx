/** 快捷方式:纯图标磁贴。
 *
 * 添加方式:拖文件到本浮层即加为路径快捷方式;会话 / 网址在设置页维护(齿轮按钮直达)。
 * 右键单个磁贴可移除;单击直接打开。
 */
import {
  islandOpenSettings,
  islandPinOpen,
  type PinItem,
} from '../../lib/ipc/island';
import { ChatIcon, GearIcon, KindIcon, PinIcon } from './IslandGlyphs';

interface Props {
  pins: PinItem[];
  /** 变更后回调父组件刷新。 */
  onChanged: () => void;
}

/** 按类型取图标:会话 → 对话,网址 → 链接,路径 → 文件。 */
function PinGlyph({ pin }: { pin: PinItem }) {
  if (pin.kind === 'session') return <ChatIcon />;
  if (pin.kind === 'url') return <PinIcon />;
  return <KindIcon kind="file" />;
}

export default function IslandPins({ pins, onChanged }: Props) {
  const run = (p: Promise<unknown>) => {
    void p.catch(() => {}).finally(onChanged);
  };

  return (
    <>
      <div className="island-head">
        <span className="island-head-title">快捷</span>
        <span className="island-count">{pins.length}</span>
        <span className="island-spacer" />
        <button
          className="island-ico-btn"
          title="在设置中管理快捷方式"
          onClick={() => void islandOpenSettings().catch(() => {})}
        >
          <GearIcon />
        </button>
      </div>

      <div className="island-grid is-pins">
        {pins.map((pin) => (
          <button
            type="button"
            key={pin.id}
            className="island-tile"
            title={pin.label}
            onClick={() => run(islandPinOpen(pin.id))}
          >
            <PinGlyph pin={pin} />
            <span className="island-tile-name">{pin.label}</span>
          </button>
        ))}
        {pins.length === 0 && (
          <span className="island-empty">
            <PinIcon />
          </span>
        )}
      </div>
    </>
  );
}
