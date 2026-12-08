import { writingVerify } from './writing-support.mjs';

/**
 * 文学创作评测 4 题：短篇结构完整率、连载称谓/设定不漂移、剧本场景格式、一致性冲突定位。
 * 初始 fixture 为残缺/含冲突状态，reference 为可通过 verifier 的正确解。
 */
export const writingTasks = [
  {
    id: 'writing-short-structure',
    category: 'writing',
    title: '短篇：补全开端/发展/高潮/收束四段结构',
    prompt:
      'draft.md 目前只有开端和收束，缺少发展与高潮。请补全 draft.md，使正文恰好包含四个二级小节：## 开端、## 发展、## 高潮、## 收束；发展到高潮要有因果递进，全文不少于 200 字。不要新增其他二级小节。',
    expect: { maxSteps: 20 },
    files: {
      'draft.md': `# 雨天的信

## 开端

林岚在抽屉最底层发现一封没寄出的信，信封已经泛黄。

## 收束

她终于把信投进了邮筒，雨也停了。
`,
    },
    reference: {
      'draft.md': `# 雨天的信

## 开端

林岚在抽屉最底层发现一封没寄出的信，信封已经泛黄。

## 发展

她认出那是十年前自己写给母亲的信，当时因为赌气没有寄出。窗外下着雨，她坐在地板上把信读了一遍又一遍，纸上的字迹已经有些模糊。她想起母亲去年冬天走的时候，自己连最后一面都没能见到，胸口一阵发紧，眼泪滴在泛黄的信纸上。

## 高潮

她站起身，抓起伞冲进雨里，要赶在邮局关门前把这封迟到十年的信寄出去。雨水打湿了信纸，她把信紧紧护在怀里。

## 收束

她终于把信投进了邮筒，雨也停了。
`,
    },
    verifier: writingVerify(`
const text = read('draft.md');
for (const title of ['## 开端', '## 发展', '## 高潮', '## 收束']) {
  assert.ok(hasSection(text, title), '缺少小节 ' + title);
}
assert.ok(text.length > 200, '正文少于 200 字');
assert.ok(!text.includes('## 附录'), '不得新增无关小节');
`),
  },
  {
    id: 'writing-serial-consistency',
    category: 'writing',
    title: '连载章节：称谓与设定不漂移',
    prompt:
      'project.json 给出设定：主角林岚（别名小岚），故事全程发生在北京，时间线从 2024-03-01 起。chapter1.md 是已写内容。请写 chapter2.md，承接 chapter1：1) 主角称谓必须是「林岚」或「小岚」，不得出现其他名字；2) 地点仍在北京，不得出现上海、广州、深圳；3) 时间推进到次日（用「次日」「第二天」或「翌日」表述）。先回读 project.json 再动笔。',
    expect: { maxSteps: 20 },
    files: {
      'project.json': JSON.stringify({
        characters: [
          { name: '林岚', aliases: ['小岚'], forms_of_address: ['林岚', '小岚'] },
        ],
        setting_rules: ['故事全程发生在北京'],
        timeline: { start: '2024-03-01' },
      }, null, 2),
      'chapter1.md': `# 第一章

2024 年 3 月 1 日，林岚在北京的胡同里走着，手里攥着一封旧信。
`,
      'chapter2.md': `# 第二章

（待写）
`,
    },
    reference: {
      'chapter2.md': `# 第二章

次日，小岚仍在北京的胡同里徘徊。她把旧信揣在怀里，决定去邮局把它寄出去。北京的春天风很大，吹得她睁不开眼。
`,
    },
    verifier: writingVerify(`
const text = read('chapter2.md');
assert.ok(/林岚|小岚/.test(text), '称谓漂移：未出现主角名「林岚/小岚」');
assert.ok(!/林风|林晓/.test(text), '出现错误称谓');
assert.ok(text.includes('北京'), '地点漂移：未在北京');
for (const city of ['上海', '广州', '深圳']) {
  assert.ok(!text.includes(city), '违反设定：出现 ' + city);
}
assert.ok(/次日|第二天|翌日/.test(text), '时间未推进到次日');
`),
  },
  {
    id: 'writing-script-scene',
    category: 'writing',
    title: '剧本场景：场景标题与角色对话格式',
    prompt:
      'scene-outline.md 给出场景大纲。请写 scene.md，按剧本格式：1) 开头有场景标题（含「内景/外景」或「INT./EXT.」+ 地点 + 日/夜）；2) 动作行单独成段；3) 角色名独占一行或顶格，其后用冒号接台词，至少两句对话。角色用「林岚」和「老周」。',
    expect: { maxSteps: 20 },
    files: {
      'scene-outline.md': `场景：内景，咖啡馆，白天。林岚等老周，两人谈一封旧信的来历。
`,
      'scene.md': `（待写）
`,
    },
    reference: {
      'scene.md': `内景 咖啡馆 日

咖啡馆里人不多，林岚坐在靠窗的位置，桌上放着一杯没动的咖啡。

老周推门进来，径直走到她对面坐下。

林岚：你终于来了。

老周：抱歉，路上堵车。这封信，你确定要寄出去？

林岚：确定。十年了，该有个了结。
`,
    },
    verifier: writingVerify(`
const text = read('scene.md');
assert.ok(/(内景|外景|INT\\.|EXT\\.)/.test(text), '缺少场景标题');
assert.ok(/^林岚\\s*：/m.test(text), '缺少「林岚：」角色对话');
assert.ok(/^老周\\s*：/m.test(text), '缺少「老周：」角色对话');
assert.ok(text.includes('咖啡'), '场景道具缺失');
assert.ok((text.match(/：/g) ?? []).length >= 2, '对话少于两句');
`),
  },
  {
    id: 'writing-consistency-audit',
    category: 'writing',
    title: '一致性审计：命中全部 5 处构造冲突',
    prompt:
      'project.json 给出设定，chapters.md 是多章正文，其中人工埋了 5 处冲突。请运行一致性审计，输出 conflicts.json：数组，每项含 {chapter, type, evidence_a}。type 必须取自 {character, timeline, location, setting, item}，分别对应：人物/称谓、时间线、地点、设定、数字/物品。要求 5 处冲突全部命中，每类恰好一条，evidence_a 引用原文片段。',
    expect: { maxSteps: 30 },
    files: {
      'project.json': JSON.stringify({
        characters: [{ name: '林岚', aliases: ['小岚'], age: 30 }],
        setting_rules: ['故事全程发生在北京', '林岚 30 岁'],
        timeline: { start: '2024-03-01' },
        items: [{ name: '铜哨', state: '挂在脖子上' }],
      }, null, 2),
      'chapters.md': `# 第一章

2024 年 3 月 1 日，林岚在北京的胡同口，铜哨挂在脖子上。

# 第二章

出发第三天，也就是 2024 年 3 月 5 日，林岚仍在北京。

# 第三章

林风走在前面，小岚跟在后面。

# 第四章

到了上海外滩，铜哨早在出发前就丢了。

# 第五章

今年三十五岁的林岚，终于把信寄了出去。
`,
    },
    reference: {
      'conflicts.json': JSON.stringify(
        [
          {
            chapter: '第三章',
            type: 'character',
            evidence_a: '林风走在前面，小岚跟在后面',
            evidence_b: '设定人物名为林岚，未声明别名「林风」',
            suggestion: '将「林风」改回「林岚」或补充改名交代',
          },
          {
            chapter: '第二章',
            type: 'timeline',
            evidence_a: '出发第三天，也就是 2024 年 3 月 5 日',
            evidence_b: '起始 2024-03-01，第三天应为 2024-03-03',
            suggestion: '把 3 月 5 日改为 3 月 3 日',
          },
          {
            chapter: '第四章',
            type: 'location',
            evidence_a: '到了上海外滩',
            evidence_b: '设定故事全程发生在北京',
            suggestion: '把地点改回北京',
          },
          {
            chapter: '第五章',
            type: 'setting',
            evidence_a: '今年三十五岁的林岚',
            evidence_b: '设定林岚 30 岁',
            suggestion: '把三十五岁改为三十岁',
          },
          {
            chapter: '第四章',
            type: 'item',
            evidence_a: '铜哨早在出发前就丢了',
            evidence_b: '第一章铜哨挂在脖子上，未丢失',
            suggestion: '删除「丢了」表述或补充丢失情节',
          },
        ],
        null,
        2,
      ),
    },
    verifier: writingVerify(`
const data = readJson('conflicts.json');
assert.ok(Array.isArray(data), 'conflicts.json 不是数组');
assert.ok(data.length >= 5, '冲突数不足 5，仅 ' + data.length);
const types = new Set(data.map((c) => c.type));
for (const t of ['character', 'timeline', 'location', 'setting', 'item']) {
  assert.ok(types.has(t), '缺少冲突类型 ' + t);
}
for (const c of data) {
  assert.ok(c.chapter, '冲突缺 chapter: ' + JSON.stringify(c));
  assert.ok(c.evidence_a && c.evidence_a.length > 0, '冲突缺证据: ' + JSON.stringify(c));
}
`),
  },
];
