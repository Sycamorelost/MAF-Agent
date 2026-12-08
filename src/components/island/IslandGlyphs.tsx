/** 状态岛线性图标集(stroke 1.5,不用 emoji)。
 *
 * 单独成文件:IslandApp 只管交互与布局,图标属于纯展示,拆开可保持主文件精简。
 */

/** 统一的线性图标外壳参数。 */
const box = {
  width: 16,
  height: 16,
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.5,
  'aria-hidden': true,
} as const;

/** 中转条目类型图标:image / archive / doc / 其他文件。 */
export function KindIcon({ kind, size = 16 }: { kind: string; size?: number }) {
  const common = { ...box, width: size, height: size };
  if (kind === 'image') {
    return (
      <svg {...common}>
        <rect x="3" y="4" width="18" height="16" rx="2" />
        <circle cx="8.5" cy="9.5" r="1.5" />
        <path d="M21 15l-5-5L5 20" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (kind === 'archive') {
    return (
      <svg {...common}>
        <path d="M4 7h16v13a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z" />
        <path d="M2 4h20v3H2z" />
        <path d="M10 11h4" strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg {...common}>
      <path d="M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7z" />
      <path d="M14 3v4h4" strokeLinecap="round" />
      {kind === 'doc' && <path d="M9 13h6M9 17h4" strokeLinecap="round" />}
    </svg>
  );
}

/** 文件中转(归档盒,兼作空态图标)。 */
export function ArchiveIcon() {
  return <KindIcon kind="archive" />;
}

/** 待你处理(铃铛)。 */
export function BellIcon() {
  return (
    <svg {...box}>
      <path d="M6 17l1-4a5 5 0 0 1 10 0l1 4zM10 20h4" strokeLinecap="round" />
    </svg>
  );
}

/** 添加(加号)。 */
export function PlusIcon() {
  return (
    <svg {...box}>
      <path d="M12 5v14M5 12h14" strokeLinecap="round" />
    </svg>
  );
}

/** 设置(齿轮简化)。 */
export function GearIcon() {
  return (
    <svg {...box}>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 3v3M12 18v3M3 12h3M18 12h3" strokeLinecap="round" />
    </svg>
  );
}

/** 快捷方式图标。 */
export function PinIcon() {
  return (
    <svg {...box}>
      <path d="M6 3h12v18l-6-4-6 4z" strokeLinejoin="round" />
    </svg>
  );
}

/** 移除 / 删除。 */
export function TrashIcon() {
  return (
    <svg {...box}>
      <path d="M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

/** 文件夹(打开中转站目录)。 */
export function FolderIcon() {
  return (
    <svg {...box}>
      <path d="M3 6h6l2 2h10v12H3z" />
    </svg>
  );
}

/** 会话(跳回对话)。 */
export function ChatIcon() {
  return (
    <svg {...box}>
      <path d="M20 7v10h-8l-5 4v-4H4V7z" />
    </svg>
  );
}

