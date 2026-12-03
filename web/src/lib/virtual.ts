export interface VirtualWindow {
  startIndex: number;
  endIndex: number;
  totalHeight: number;
  offsetTop: number;
}

export function computeVirtualWindow(params: {
  totalItems: number;
  itemHeight: number;
  scrollTop: number;
  viewportHeight: number;
  overscan?: number;
}): VirtualWindow {
  const { totalItems, itemHeight, scrollTop, viewportHeight, overscan = 6 } = params;
  if (totalItems <= 0 || itemHeight <= 0) {
    return { startIndex: 0, endIndex: 0, totalHeight: 0, offsetTop: 0 };
  }

  const totalHeight = totalItems * itemHeight;
  const clampedScroll = Math.max(0, Math.min(scrollTop, Math.max(0, totalHeight - viewportHeight)));
  const visibleStart = Math.floor(clampedScroll / itemHeight);
  const visibleCount = Math.max(1, Math.ceil(Math.max(viewportHeight, itemHeight) / itemHeight));

  const startIndex = Math.max(0, visibleStart - overscan);
  const endIndex = Math.min(totalItems, visibleStart + visibleCount + overscan);
  const offsetTop = startIndex * itemHeight;

  return { startIndex, endIndex, totalHeight, offsetTop };
}

export interface GridWindow extends VirtualWindow {
  columns: number;
  totalRows: number;
  startRow: number;
  endRow: number;
}

export function computeGridWindow(params: {
  totalItems: number;
  columns: number;
  rowHeight: number;
  scrollTop: number;
  viewportHeight: number;
  overscanRows?: number;
}): GridWindow {
  const cols = Math.max(1, Math.floor(params.columns));
  const totalRows = Math.ceil(Math.max(0, params.totalItems) / cols);
  const rowWindow = computeVirtualWindow({
    totalItems: totalRows,
    itemHeight: params.rowHeight,
    scrollTop: params.scrollTop,
    viewportHeight: params.viewportHeight,
    overscan: params.overscanRows ?? 3,
  });
  return {
    columns: cols,
    totalRows,
    startRow: rowWindow.startIndex,
    endRow: rowWindow.endIndex,
    startIndex: rowWindow.startIndex * cols,
    endIndex: Math.min(params.totalItems, rowWindow.endIndex * cols),
    totalHeight: rowWindow.totalHeight,
    offsetTop: rowWindow.offsetTop,
  };
}
