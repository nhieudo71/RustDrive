<script lang="ts">
  import { onDestroy } from 'svelte';
  import { toastStore, type ToastItem } from '../lib/toast';
  import Icon from './Icon.svelte';

  let items = $state<ToastItem[]>([]);
  const unsub = toastStore.subscribe((next) => {
    items = next;
  });
  onDestroy(unsub);

  function toneStyle(tone: ToastItem['tone']): string {
    switch (tone) {
      case 'ok':
        return 'background-color: var(--color-surface-container-highest); border-color: var(--status-ok-border); color: var(--color-text-primary);';
      case 'warn':
        return 'background-color: var(--status-warn-bg); border-color: var(--status-warn-border); color: var(--status-warn);';
      case 'danger':
        return 'background-color: var(--status-danger-bg); border-color: var(--status-danger-border); color: var(--status-danger);';
      default:
        return 'background-color: var(--color-surface-container-highest); border-color: var(--color-border); color: var(--color-text-primary);';
    }
  }
</script>

<div
  class="fixed bottom-4 left-4 right-4 sm:left-6 sm:right-auto flex flex-col gap-2 pointer-events-none"
  style="z-index: var(--z-toast);"
  aria-live="polite"
  aria-atomic="false"
>
  {#each items as item (item.id)}
    <div
      role="status"
      class="pointer-events-auto flex items-center gap-3 px-4 py-2.5 rounded-xl border text-sm max-w-md"
      style="{toneStyle(item.tone)} box-shadow: var(--shadow-3);"
    >
      <span class="flex-1 leading-snug">{item.message}</span>
      {#if item.actionLabel && item.onAction}
        <button
          type="button"
          onclick={() => toastStore.triggerAction(item.id)}
          class="px-2.5 py-1 rounded-lg font-medium text-sm cursor-pointer shrink-0 hover:opacity-85"
          style="color: var(--color-primary);"
        >
          {item.actionLabel}
        </button>
      {/if}
      <button
        type="button"
        onclick={() => toastStore.dismiss(item.id)}
        aria-label="Đóng thông báo"
        class="p-1.5 rounded-full cursor-pointer opacity-75 hover:opacity-100 min-w-[32px] min-h-[32px] flex items-center justify-center"
      >
        <Icon name="close" size={16} />
      </button>
    </div>
  {/each}
</div>
