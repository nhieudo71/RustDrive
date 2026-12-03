<script lang="ts" generics="T">
  import { onDestroy, onMount, type Snippet } from 'svelte';
  import { computeGridWindow, computeVirtualWindow } from '../lib/virtual';

  interface Props {
    items: T[];
    mode: 'list' | 'grid';
    rowHeight?: number;
    gridRowHeight?: number;
    gridColumns?: number;
    overscan?: number;
    hasMore?: boolean;
    loadingMore?: boolean;
    onLoadMore?: () => void;
    children: Snippet<[T, number]>;
  }

  let {
    items,
    mode,
    rowHeight = 48,
    gridRowHeight = 228,
    gridColumns = 4,
    overscan = 6,
    hasMore = false,
    loadingMore = false,
    onLoadMore,
    children,
  }: Props = $props();

  let container = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(640);
  let containerWidth = $state(960);
  let resizeObserver: ResizeObserver | null = null;

  let effectiveColumns = $derived.by(() => {
    if (mode === 'list') return 1;
    if (containerWidth < 520) return 2;
    if (containerWidth < 820) return 3;
    return Math.max(2, gridColumns);
  });

  let win = $derived.by(() => {
    if (mode === 'list') {
      return computeVirtualWindow({
        totalItems: items.length,
        itemHeight: rowHeight,
        scrollTop,
        viewportHeight,
        overscan,
      });
    }
    return computeGridWindow({
      totalItems: items.length,
      columns: effectiveColumns,
      rowHeight: gridRowHeight,
      scrollTop,
      viewportHeight,
      overscanRows: 3,
    });
  });

  let visibleItems = $derived.by(() => {
    const out: { item: T; index: number }[] = [];
    for (let i = win.startIndex; i < win.endIndex; i++) {
      if (i < items.length) out.push({ item: items[i], index: i });
    }
    return out;
  });

  function handleScroll(e: Event) {
    const el = e.currentTarget as HTMLDivElement;
    scrollTop = el.scrollTop;
    if (
      hasMore &&
      !loadingMore &&
      onLoadMore &&
      el.scrollTop + el.clientHeight >= el.scrollHeight - 280
    ) {
      onLoadMore();
    }
  }

  onMount(() => {
    if (!container) return;
    viewportHeight = container.clientHeight || 640;
    containerWidth = container.clientWidth || 960;
    if (typeof ResizeObserver !== 'undefined') {
      resizeObserver = new ResizeObserver((entries) => {
        for (const entry of entries) {
          viewportHeight = entry.contentRect.height || 640;
          containerWidth = entry.contentRect.width || 960;
        }
      });
      resizeObserver.observe(container);
    }
  });

  onDestroy(() => {
    resizeObserver?.disconnect();
  });
</script>

<div
  bind:this={container}
  onscroll={handleScroll}
  class="flex-1 overflow-y-auto relative"
  style="will-change: scroll-position;"
>
  <div style="height: {win.totalHeight}px; position: relative; width: 100%;">
    <div
      style="transform: translateY({win.offsetTop}px); position: absolute; top: 0; left: 0; right: 0;"
      class={mode === 'grid'
        ? 'grid gap-3 px-4 py-2'
        : 'flex flex-col'}
      style:grid-template-columns={mode === 'grid'
        ? `repeat(${effectiveColumns}, minmax(0, 1fr))`
        : undefined}
    >
      {#each visibleItems as entry (entry.index)}
        {@render children(entry.item, entry.index)}
      {/each}
    </div>
  </div>
</div>
