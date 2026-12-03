import { describe, expect, it } from 'vitest';
import { resolveSessionModel } from './sessionModel';

const templates = [
  { id: 'deepseek', models: ['deepseek-chat', 'deepseek-reasoner'] },
  { id: 'glm', models: ['glm-4.5'] },
];
const hasKey = { deepseek: true, glm: false };

describe('resolveSessionModel', () => {
  it('provider/model 命中已配置 Key 的模板', () => {
    expect(resolveSessionModel('deepseek/deepseek-reasoner', templates, hasKey)).toEqual({
      providerId: 'deepseek',
      model: 'deepseek-reasoner',
    });
  });

  it('旧数据裸模型名命中', () => {
    expect(resolveSessionModel('deepseek-chat', templates, hasKey)).toEqual({
      providerId: 'deepseek',
      model: 'deepseek-chat',
    });
  });

  it('未配置 Key 的厂商不可用', () => {
    expect(resolveSessionModel('glm/glm-4.5', templates, hasKey)).toBeNull();
    expect(resolveSessionModel('glm-4.5', templates, hasKey)).toBeNull();
  });

  it('模型不在启用列表时不可用', () => {
    expect(resolveSessionModel('deepseek/not-exist', templates, hasKey)).toBeNull();
    expect(resolveSessionModel('not-exist', templates, hasKey)).toBeNull();
    expect(resolveSessionModel('unknown/deepseek-chat', templates, hasKey)).toBeNull();
  });

  it('空值返回 null', () => {
    expect(resolveSessionModel(null, templates, hasKey)).toBeNull();
    expect(resolveSessionModel(undefined, templates, hasKey)).toBeNull();
    expect(resolveSessionModel('', templates, hasKey)).toBeNull();
  });
});
