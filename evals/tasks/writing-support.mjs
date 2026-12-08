import { verify } from './support.mjs';

/**
 * 文学类任务断言共用片段：
 * - 结构层：必备小节是否齐全、字数是否达标；
 * - 一致性层：称谓/地点/时间是否与 project.json 对齐；
 * - 审计层：conflicts.json 是否命中全部构造冲突、类型是否覆盖。
 */
const helper = `
const readJson = (file) => JSON.parse(read(file));
const hasSection = (text, title) => text.includes(title);
const countMatches = (text, re) => (text.match(re) ?? []).length;
`;

export const writingVerify = (body) => verify(helper + body);
