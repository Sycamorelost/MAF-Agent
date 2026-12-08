/**
 * 轻量语法高亮插件(rehype)。
 *
 * 背景:rehype-highlight 内部无条件 `import { common } from 'lowlight'`,
 * 会把 highlight.js 的全部 common 语言(37 种)打进 bundle,占用数十 KiB(gzip)。
 * 这里改用 highlight.js/lib/core(默认不注册任何语言)+ 精选子集,
 * 只注册本项目高频语言;未注册的语言降级为纯文本,不报错、不崩溃,
 * 与 rehype-highlight 默认行为(未知语言跳过)一致。
 */
import type { LanguageFn } from 'highlight.js';
import hljs from 'highlight.js/lib/core';

import bash from 'highlight.js/lib/languages/bash';
import c from 'highlight.js/lib/languages/c';
import cpp from 'highlight.js/lib/languages/cpp';
import csharp from 'highlight.js/lib/languages/csharp';
import css from 'highlight.js/lib/languages/css';
import diff from 'highlight.js/lib/languages/diff';
import go from 'highlight.js/lib/languages/go';
import graphql from 'highlight.js/lib/languages/graphql';
import ini from 'highlight.js/lib/languages/ini';
import java from 'highlight.js/lib/languages/java';
import javascript from 'highlight.js/lib/languages/javascript';
import json from 'highlight.js/lib/languages/json';
import kotlin from 'highlight.js/lib/languages/kotlin';
import less from 'highlight.js/lib/languages/less';
import makefile from 'highlight.js/lib/languages/makefile';
import markdown from 'highlight.js/lib/languages/markdown';
import php from 'highlight.js/lib/languages/php';
import plaintext from 'highlight.js/lib/languages/plaintext';
import python from 'highlight.js/lib/languages/python';
import r from 'highlight.js/lib/languages/r';
import ruby from 'highlight.js/lib/languages/ruby';
import rust from 'highlight.js/lib/languages/rust';
import scss from 'highlight.js/lib/languages/scss';
import shell from 'highlight.js/lib/languages/shell';
import sql from 'highlight.js/lib/languages/sql';
import swift from 'highlight.js/lib/languages/swift';
import typescript from 'highlight.js/lib/languages/typescript';
import xml from 'highlight.js/lib/languages/xml';
import yaml from 'highlight.js/lib/languages/yaml';

/** 注册的语言子集(从 common 中剔除罕见语言以缩减体积)。 */
const LANGUAGES: Record<string, LanguageFn> = {
  bash, c, cpp, csharp, css, diff, go, graphql, ini, java, javascript, json,
  kotlin, less, makefile, markdown, php, plaintext, python, r, ruby, rust,
  scss, shell, sql, swift, typescript, xml, yaml,
};
for (const [name, fn] of Object.entries(LANGUAGES)) {
  hljs.registerLanguage(name, fn);
}
// 别名(js/jsx/ts/tsx/yml/html/toml/md/sh 等)由各语言语法自身声明,
// 注册规范名后自动生效,行为与 rehype-highlight(lowlight)完全一致。

/** hast 节点的最小结构描述(仅用到的字段)。 */
interface HastNode {
  type: string;
  tagName?: string;
  properties?: Record<string, unknown>;
  children?: HastNode[];
  value?: string;
}

/** 把 hljs 输出的 HTML 片段转成 hast 子节点;无 DOMParser 的环境(node 单测)返回空数组。 */
function htmlFragmentToHast(html: string): HastNode[] {
  if (typeof DOMParser === 'undefined') return [];
  const doc = new DOMParser().parseFromString(html, 'text/html');
  const convert = (nodes: ArrayLike<ChildNode>): HastNode[] => {
    const out: HastNode[] = [];
    for (const node of Array.from(nodes)) {
      if (node.nodeType === 3) {
        out.push({ type: 'text', value: node.textContent ?? '' });
      } else if (node.nodeType === 1) {
        const el = node as Element;
        const cls = el.getAttribute('class');
        out.push({
          type: 'element',
          tagName: el.tagName.toLowerCase(),
          properties: { className: cls ? cls.split(/\s+/).filter(Boolean) : [] },
          children: convert(el.childNodes),
        });
      }
    }
    return out;
  };
  return convert(doc.body.childNodes);
}

/** 读取 code 节点的语言名(language-x / lang-x);命中 no-highlight 返回 null。 */
function readLanguage(el: HastNode): string | null {
  const classes = (el.properties?.className as string[] | undefined) ?? [];
  if (classes.includes('no-highlight') || classes.includes('nohighlight')) return null;
  for (const cls of classes) {
    if (cls.startsWith('language-')) return cls.slice(9);
  }
  for (const cls of classes) {
    if (cls.startsWith('lang-')) return cls.slice(5);
  }
  return null;
}

/** 递归拼接 code 节点的纯文本内容。 */
function textOf(el: HastNode): string {
  if (!el.children) return '';
  let out = '';
  for (const child of el.children) {
    if (child.type === 'text') out += child.value ?? '';
    else out += textOf(child);
  }
  return out;
}

/**
 * rehype 插件:遍历 pre > code,对已注册语言应用 hljs 高亮并替换子节点。
 * 与 rehype-highlight 默认行为对齐:detect 关闭、未知语言跳过、补 hljs class。
 * 以 attacher 形式导出,可直接放入 rehypePlugins 数组(与原 rehypeHighlight 用法一致)。
 */
export function rehypeHighlightLite(): (tree: HastNode) => void {
  return (tree: HastNode) => {
    const walk = (node: HastNode, parent: HastNode | null) => {
      if (
        node.type === 'element' &&
        node.tagName === 'code' &&
        parent?.type === 'element' &&
        parent.tagName === 'pre'
      ) {
        const lang = readLanguage(node);
        if (lang && hljs.getLanguage(lang)) {
          try {
            const html = hljs.highlight(textOf(node), {
              language: lang,
              ignoreIllegals: true,
            }).value;
            const children = htmlFragmentToHast(html);
            if (children.length) {
              node.children = children;
              const classes = (node.properties?.className as string[] | undefined) ?? [];
              if (!classes.includes('hljs')) classes.unshift('hljs');
              node.properties = { ...(node.properties ?? {}), className: classes };
            }
          } catch {
            // 高亮失败时保留原文,不中断整篇渲染
          }
        }
      }
      if (Array.isArray(node.children)) {
        for (const child of node.children) walk(child, node);
      }
    };
    walk(tree, null);
  };
}
