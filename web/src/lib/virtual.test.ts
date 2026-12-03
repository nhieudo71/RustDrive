import { describe, expect, it } from 'vitest';
import { computeGridWindow, computeVirtualWindow } from './virtual';

describe('virtual windowing for 50,000+ items', () => {
  it('computes bounded visible slice for 50,000 list items', () => {
    const win = computeVirtualWindow({
      totalItems: 50_000,
      itemHeight: 48,
      scrollTop: 48 * 12_345,
      viewportHeight: 600,
      overscan: 5,
    });
    expect(win.totalHeight).toBe(50_000 * 48);
    expect(win.startIndex).toBe(12_340);
    expect(win.endIndex - win.startIndex).toBeLessThan(30);
    expect(win.offsetTop).toBe(12_340 * 48);
  });

  it('handles empty list safely', () => {
    const win = computeVirtualWindow({
      totalItems: 0,
      itemHeight: 48,
      scrollTop: 100,
      viewportHeight: 500,
    });
    expect(win).toEqual({ startIndex: 0, endIndex: 0, totalHeight: 0, offsetTop: 0 });
  });

  it('computes grid window across multi-column rows', () => {
    const grid = computeGridWindow({
      totalItems: 50_000,
      columns: 4,
      rowHeight: 200,
      scrollTop: 200 * 100,
      viewportHeight: 800,
      overscanRows: 2,
    });
    expect(grid.totalRows).toBe(12_500);
    expect(grid.startRow).toBe(98);
    expect(grid.startIndex).toBe(98 * 4);
    expect(grid.endIndex).toBeLessThanOrEqual(50_000);
    expect(grid.endIndex - grid.startIndex).toBeLessThanOrEqual(40);
  });
});
