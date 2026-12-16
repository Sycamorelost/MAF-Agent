import { describe, expect, it } from 'vitest';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { BinaryRegistryList } from './BinaryRegistryCard';
import type { BinaryEntry, BinaryRegistryView } from '../../lib/ipc/mcp';

function entry(over: Partial<BinaryEntry>): BinaryEntry {
  return {
    server: '项目文件',
    command: 'npx',
    path: 'C:\\Program Files\\nodejs\\npx.cmd',
    version: '10.9.0',
    version_error: '',
    sha256: 'abcdef0123456789abcdef0123456789',
    previous_sha256: '',
    hash_changed: false,
    status: 'ok',
    package: '',
    package_spec: '',
    package_version: '',
    pinned: false,
    message: '',
    updated_at: '2026-12-09T10:00:00+08:00',
    ...over,
  };
}

const view = (servers: BinaryEntry[]): BinaryRegistryView => ({ servers });

describe('BinaryRegistryList', () => {
  it('展示命令路径、版本与哈希', () => {
    const html = renderToStaticMarkup(createElement(BinaryRegistryList, { view: view([entry({})]) }));
    expect(html).toContain('项目文件');
    expect(html).toContain('1 台 / 0 台异常');
    expect(html).toContain('npx.cmd');
    expect(html).toContain('10.9.0');
    expect(html).toContain('abcdef012345');
    expect(html).toContain('正常');
  });

  it('哈希变化时展示上次哈希并可再次检测', () => {
    const html = renderToStaticMarkup(
      createElement(BinaryRegistryList, {
        view: view([
          entry({
            status: 'hash_changed',
            hash_changed: true,
            sha256: '1111111111111111',
            previous_sha256: '2222222222222222',
            message: '二进制哈希与上次登记不同',
          }),
        ]),
        scanning: true,
      }),
    );
    expect(html).toContain('哈希已变化');
    expect(html).toContain('上次 222222222222');
    expect(html).toContain('正在检测…');
  });

  it('未锁定的 npx 包给出锁定入口,已锁定则不再提示', () => {
    const unpinned = renderToStaticMarkup(
      createElement(BinaryRegistryList, {
        view: view([
          entry({
            package: 'agent-search-mcp',
            package_spec: 'agent-search-mcp@latest',
            package_version: '0.2.7',
            pinned: false,
          }),
        ]),
        onPin: () => {},
      }),
    );
    expect(unpinned).toContain('agent-search-mcp@latest');
    expect(unpinned).toContain('未锁定');
    expect(unpinned).toContain('锁定版本');

    const pinned = renderToStaticMarkup(
      createElement(BinaryRegistryList, {
        view: view([
          entry({
            package: 'agent-search-mcp',
            package_spec: 'agent-search-mcp@0.2.7',
            package_version: '0.2.7',
            pinned: true,
          }),
        ]),
        onPin: () => {},
      }),
    );
    expect(pinned).toContain('已锁定');
    expect(pinned).not.toContain('锁定版本</button>');
  });

  it('命令缺失时展示异常数量与原因', () => {
    const html = renderToStaticMarkup(
      createElement(BinaryRegistryList, {
        view: view([
          entry({
            server: '自定义',
            path: '',
            sha256: '',
            status: 'missing',
            message: '未找到命令；不会自动下载',
          }),
        ]),
      }),
    );
    expect(html).toContain('1 台 / 1 台异常');
    expect(html).toContain('未找到命令');
    expect(html).toContain('不会自动下载');
  });

  it('空登记给出检测提示', () => {
    const html = renderToStaticMarkup(createElement(BinaryRegistryList, { view: view([]) }));
    expect(html).toContain('还没有登记');
    expect(html).toContain('重新检测');
  });
});
