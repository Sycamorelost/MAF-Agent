/// <reference types="vite/client" />

// highlight.js 单个语言文件没有随附 .d.ts,这里用通配声明补齐类型,
// 供 src/lib/highlight.ts 按需注册语言子集时导入使用。
declare module 'highlight.js/lib/languages/*' {
  const language: import('highlight.js').LanguageFn;
  export default language;
}
