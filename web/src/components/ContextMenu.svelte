<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { Node } from '../lib/api/types';
  import Icon, { type IconName } from './Icon.svelte';

  interface Props {
    node: Node;
    x: number;
    y: number;
    onClose: () => void;
    onPreview: (node: Node) => void;
    onDownload: (node: Node) => void;
    onShare: (node: Node) => void;
    onToggleStar: (node: Node) => void;
    onRename: (node: Node) => void;
    onMove: (node: Node) => void;
    onTrash: (node: Node) => void;
  }

  let {
    node,
    x,
    y,
    onClose,
    onPreview,
    onDownload,
    onShare,
    onToggleStar,
    onRename,
    onMove,
    onTrash,
  }: Props = $props();

  let menuEl = $state<HTMLDivElement | null>(null);

  let clampedX = $derived.by(() => {
    if (typeof window === 'undefined') return x;
    return Math.max(8, Math.min(x, window.innerWidth - 256));
  });
  let clampedY = $derived.by(() => {
    if (typeof window === 'undefined') return y;
    return Math.max(8, Math.min(y, window.innerHeight - 360));
  });

  function handleWindowClick(e: MouseEvent) {
    if (menuEl && !menuEl.contains(e.target as HTMLElement)) {
      onClose();
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onClose();
    }
  }

  onMount(() => {
    setTimeout(() => {
      window.addEventListener('mousedown', handleWindowClick);
      window.addEventListener('keydown', handleKeyDown);
      menuEl?.querySelector<HTMLButtonElement>('button')?.focus();
    }, 0);
  });

  onDestroy(() => {
    window.removeEventListener('mousedown', handleWindowClick);
    window.removeEventListener('keydown', handleKeyDown);
  });

  interface MenuItem {
    id: string;
    label: string;
    shortcut?: string;
    icon: IconName;
    danger?: boolean;
    dividerBefore?: boolean;
    action: () => void;
  }

  let items = $derived<MenuItem[]>([
    ...(node.kind === 'file'
      ? [
          {
            id: 'preview',
            label: 'Xem trước',
            shortcut: 'Space',
            icon: 'eye' as IconName,
            action: () => onPreview(node),
          },
        ]
      : []),
    {
      id: 'download',
      label: node.kind === 'folder' ? 'Tải xuống (.zip)' : 'Tải xuống',
      icon: 'download',
      action: () => onDownload(node),
    },
    {
      id: 'share',
      label: 'Chia sẻ liên kết',
      icon: 'share',
      action: () => onShare(node),
    },
    {
      id: 'star',
      label: node.starred ? 'Bỏ gắn sao' : 'Gắn sao',
      shortcut: 'S',
      icon: node.starred ? 'star-filled' : 'star',
      action: () => onToggleStar(node),
    },
    {
      id: 'rename',
      label: 'Đổi tên',
      shortcut: 'F2',
      icon: 'rename',
      action: () => onRename(node),
    },
    {
      id: 'move',
      label: 'Di chuyển tới...',
      icon: 'move',
      action: () => onMove(node),
    },
    {
      id: 'trash',
      label: 'Chuyển vào thùng rác',
      shortcut: 'Del',
      icon: 'trash',
      danger: true,
      dividerBefore: true,
      action: () => onTrash(node),
    },
  ]);
</script>

<!-- Mobile scrim (< 768px) -->
<div
  class="fixed inset-0 md:hidden"
  style="background-color: var(--color-scrim); z-index: var(--z-dropdown);"
  onclick={onClose}
  aria-hidden="true"
></div>

<div
  bind:this={menuEl}
  role="menu"
  aria-label="Thao tác cho {node.name}"
  class="fixed md:w-60 left-0 right-0 bottom-0 md:bottom-auto md:right-auto rounded-t-2xl md:rounded-xl border py-2 px-1"
  style="
    z-index: var(--z-dropdown);
    background-color: var(--color-surface);
    border-color: var(--color-border-subtle);
    box-shadow: var(--shadow-4);
    left: var(--menu-x, 0px);
    top: var(--menu-y, auto);
  "
  style:--menu-x="{clampedX}px"
  style:--menu-y="{clampedY}px"
>
  <div class="md:hidden px-3 py-2 border-b mb-1 flex items-center justify-between" style="border-color: var(--color-border-subtle);">
    <span class="text-sm font-medium truncate pr-2" style="color: var(--color-text-primary);">
      {node.name}
    </span>
    <button
      type="button"
      onclick={onClose}
      aria-label="Đóng menu"
      class="p-1.5 rounded-full min-w-[36px] min-h-[36px] flex items-center justify-center"
      style="color: var(--color-text-secondary);"
    >
      <Icon name="close" size={18} />
    </button>
  </div>

  {#each items as item (item.id)}
    {#if item.dividerBefore}
      <div class="my-1 border-t" style="border-color: var(--color-border-subtle);"></div>
    {/if}
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        onClose();
        item.action();
      }}
      class="w-full flex items-center justify-between gap-3 px-3 py-2.5 md:py-2 rounded-lg text-sm cursor-pointer text-left min-h-[44px] md:min-h-[36px] hover:bg-black/5 dark:hover:bg-white/5 transition-colors"
      style="color: {item.danger ? 'var(--status-danger)' : 'var(--color-text-primary)'};"
    >
      <span class="flex items-center gap-3 min-w-0">
        <Icon name={item.icon} size={18} />
        <span class="truncate">{item.label}</span>
      </span>
      {#if item.shortcut}
        <span class="hidden md:inline text-xs font-mono" style="color: var(--color-text-disabled);">
          {item.shortcut}
        </span>
      {/if}
    </button>
  {/each}
</div>

<style>
  @media (max-width: 767px) {
    [role='menu'] {
      left: 0 !important;
      right: 0 !important;
      top: auto !important;
      bottom: 0 !important;
    }
  }
</style>
