import { useEffect, useRef, useState } from 'react';

/**
 * 元素进入视口后才返回 true —— 用于「延迟挂载重内容」,不改变任何动画参数。
 *
 * - 默认 once:进入过一次就不再回退,避免滚动时反复卸载/重挂导致闪烁;
 * - 环境不支持 IntersectionObserver(jsdom / 老内核)时直接返回 true,保证内容一定渲染。
 */
export function useInView<T extends Element = HTMLDivElement>(options: {
  rootMargin?: string;
  once?: boolean;
} = {}) {
  const { rootMargin = '240px', once = true } = options;
  const ref = useRef<T | null>(null);
  const [inView, setInView] = useState(() => typeof IntersectionObserver === 'undefined');

  useEffect(() => {
    if (typeof IntersectionObserver === 'undefined') {
      setInView(true);
      return;
    }
    const el = ref.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            setInView(true);
            if (once) observer.disconnect();
          } else if (!once) {
            setInView(false);
          }
        }
      },
      { rootMargin },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [rootMargin, once]);

  return { ref, inView };
}
