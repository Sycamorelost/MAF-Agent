import { describe, expect, it } from 'vitest';
import {
  LAYOUTS,
  cellsOf,
  gridAreas,
  layoutById,
  nextLayoutWithMore,
  rectsOf,
} from './layouts';

describe('工作区分栏布局', () => {
  it('六种布局的格数与设计一致', () => {
    expect(LAYOUTS.map((l) => cellsOf(l).length)).toEqual([1, 2, 3, 3, 4, 6]);
    expect(LAYOUTS.map((l) => l.id)).toEqual(['single', 'split', 'triple', 'main-side', 'grid4', 'six']);
  });

  it('区域名去重且 grid-template-areas 行数正确', () => {
    expect(cellsOf(layoutById('main-side'))).toEqual(['a', 'b', 'c']);
    expect(gridAreas(layoutById('main-side'))).toBe('"a b" "a c"');
    expect(gridAreas(layoutById('six'))).toBe('"a b c" "d e f"');
    expect(layoutById('nope').id).toBe('single');
  });

  it('缩略图矩形覆盖全部格且在画布内', () => {
    for (const layout of LAYOUTS) {
      const rects = rectsOf(layout, 16, 12, 1.4);
      expect(rects).toHaveLength(cellsOf(layout).length);
      for (const r of rects) {
        expect(r.w).toBeGreaterThan(0);
        expect(r.h).toBeGreaterThan(0);
        expect(r.x).toBeGreaterThanOrEqual(0);
        expect(r.y).toBeGreaterThanOrEqual(0);
        expect(r.x + r.w).toBeLessThanOrEqual(16.001);
        expect(r.y + r.h).toBeLessThanOrEqual(12.001);
      }
    }
  });

  it('扩布局按档位递进,六格封顶', () => {
    expect(nextLayoutWithMore('single')).toBe('split');
    expect(nextLayoutWithMore('split')).toBe('triple');
    expect(nextLayoutWithMore('triple')).toBe('grid4');
    expect(nextLayoutWithMore('grid4')).toBe('six');
    expect(nextLayoutWithMore('six')).toBe('six');
  });
});
