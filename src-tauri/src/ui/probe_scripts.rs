//! 预览采集注入脚本(从 preview_probe.rs 拆出,守住单文件行数上限)。
//!
//! 采集结果编码进 `document.title`,由 Rust 侧轮询读取;axe-core 走初始化脚本注入,
//! 仅存在于隐藏预览窗口,不进前端 bundle。

pub(super) const HOOK_JS: &str = r#"(function(){
  var buf = { errors: [] };
  window.__maf_probe = buf;
  function fmt(a){
    try {
      if (a && a.stack) return String(a.stack);
      if (typeof a === 'object') return JSON.stringify(a);
      return String(a);
    } catch (e) { return String(a); }
  }
  var ce = console.error;
  console.error = function(){
    try { buf.errors.push(Array.prototype.map.call(arguments, fmt).join(' ').slice(0, 600)); } catch (e) {}
    return ce.apply(console, arguments);
  };
  window.addEventListener('error', function(e){
    buf.errors.push('window.onerror: ' + (e.message || '') + ' @ ' + (e.filename || '') + ':' + (e.lineno || 0));
  });
  window.addEventListener('unhandledrejection', function(e){
    var r = e.reason;
    buf.errors.push('unhandledrejection: ' + String((r && (r.stack || r.message)) || r).slice(0, 500));
  });
})();"#;

pub(super) const COLLECT_JS: &str = r#"(function(){
  function visible(el){
    var r = el.getBoundingClientRect();
    var s = getComputedStyle(el);
    return r.width > 1 && r.height > 1 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.05;
  }
  function sel(q){ return Array.prototype.filter.call(document.querySelectorAll(q), visible); }
  function name(el){
    return (el.getAttribute('aria-label') || el.getAttribute('title') || (el.innerText || '').trim() || el.getAttribute('alt') || '').slice(0, 40);
  }
  var counts = {
    buttons: sel('button,[role=button]').length,
    inputs: sel('input,textarea,select').length,
    links: sel('a[href]').length,
    lists: sel('ul,ol,[role=list]').length,
    headings: sel('h1,h2,h3,h4,h5,h6,[role=heading]').length,
    images: sel('img').length
  };
  var overflow = [];
  var de = document.documentElement;
  if (de.scrollWidth > de.clientWidth + 4) overflow.push('document ' + de.scrollWidth + '>' + de.clientWidth);
  Array.prototype.forEach.call(document.querySelectorAll('body *'), function(el){
    if (overflow.length >= 12 || !visible(el)) return;
    if (el.scrollWidth > el.clientWidth + 8 && getComputedStyle(el).overflowX !== 'auto' && getComputedStyle(el).overflowX !== 'scroll') {
      var tag = el.tagName.toLowerCase();
      var cls = (el.className && String(el.className).slice(0, 40)) || '';
      overflow.push(tag + (cls ? '.' + cls : '') + ' ' + el.scrollWidth + '>' + el.clientWidth);
    }
  });
  var body = document.body;
  var text = ((body && body.innerText) || '').replace(/\s+/g, ' ').slice(0, 1200);
  var states = {
    empty: /暂无|没有数据|空空如也|no data|nothing here/i.test(text),
    loading: /加载中|载入中|loading|skeleton/i.test(text),
    error: /出错|错误|失败|error|failed|重试|retry/i.test(text),
    success: text.length > 20
  };
  var a11y = [];
  if (!document.documentElement.lang) a11y.push({ rule: 'html-has-lang', impact: 'serious', detail: 'html 缺少 lang' });
  if (!document.querySelector('h1')) a11y.push({ rule: 'page-has-heading-one', impact: 'moderate', detail: '页面没有 h1' });
  Array.prototype.slice.call(document.querySelectorAll('img')).forEach(function(img){
    if (!img.hasAttribute('alt')) a11y.push({ rule: 'image-alt', impact: 'critical', detail: '图片缺少 alt: ' + (img.src || '').slice(-60) });
  });
  Array.prototype.slice.call(document.querySelectorAll('button,[role=button]')).forEach(function(b){
    if (!name(b)) a11y.push({ rule: 'button-name', impact: 'critical', detail: '按钮没有可访问名称' });
  });
  Array.prototype.slice.call(document.querySelectorAll('input,textarea,select')).forEach(function(i){
    var id = i.getAttribute('id');
    var labelled = (id && document.querySelector('label[for="' + id + '"]')) || i.getAttribute('aria-label') || i.getAttribute('placeholder') || i.closest('label');
    if (!labelled) a11y.push({ rule: 'label', impact: 'critical', detail: '表单控件缺少标签: ' + (i.name || i.type || i.tagName) });
  });
  var seen = {};
  Array.prototype.slice.call(document.querySelectorAll('[id]')).forEach(function(el){
    var id = el.id;
    if (seen[id]) a11y.push({ rule: 'duplicate-id', impact: 'moderate', detail: '重复 id: ' + id });
    seen[id] = true;
  });
  var payload = {
    url: location.href,
    title: document.title,
    viewport: { w: window.innerWidth, h: window.innerHeight },
    counts: counts,
    overflow: overflow.slice(0, 12),
    states: states,
    a11y: a11y.slice(0, 30),
    errors: ((window.__maf_probe && window.__maf_probe.errors) || []).slice(0, 20),
    textSample: text.slice(0, 400)
  };
  document.title = 'MAF-PROBE:' + btoa(encodeURIComponent(JSON.stringify(payload)));
})();"#;

pub(super) const AXE_RUN_JS: &str = r#"(function(){
  function done(obj){
    document.title = 'MAF-AXE:' + btoa(encodeURIComponent(JSON.stringify(obj)));
  }
  try {
    if (!window.axe || !window.axe.run) { done({ available: false }); return; }
    window.axe.run(document, { runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa'] } }).then(function(r){
      var v = r.violations.filter(function(x){ return x.impact === 'critical' || x.impact === 'serious'; })
        .map(function(x){ return { id: x.id, impact: x.impact, help: x.help, nodes: x.nodes.length }; });
      done({ available: true, total: r.violations.length, violations: v.slice(0, 20) });
    }).catch(function(e){ done({ available: false, error: String(e) }); });
  } catch (e) { done({ available: false, error: String(e) }); }
})();"#;

/// axe-core 4.10.2(MPL-2.0,见 NOTICE)。
pub(super) const AXE_SRC: &str = include_str!("../../assets/axe.min.js");
