/** Mermaid 按需加载器:聊天与 PDF 共用同一 strict 安全配置。 */

export type MermaidMod = {
  initialize: (config: Record<string, unknown>) => void;
  run: (options?: { nodes?: Element[] }) => Promise<void>;
};

let mermaidPromise: Promise<MermaidMod> | null = null;

export function getMermaid(): Promise<MermaidMod> {
  if (!mermaidPromise) {
    mermaidPromise = import('mermaid').then((raw) => {
      const mod = (raw as any).default ?? raw;
      mod.initialize({
        securityLevel: 'strict',
        startOnLoad: false,
        theme: 'default',
        fontFamily: 'system-ui, -apple-system, sans-serif',
      });
      return mod as MermaidMod;
    });
  }
  return mermaidPromise;
}
