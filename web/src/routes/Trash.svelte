<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { Node } from '../lib/api/types';
  import { daysUntilTrashPurge, formatBytes, formatDateTime } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';

  interface Props {
    onQuotaChange?: () => void;
  }

  let { onQuotaChange }: Props = $props();

  let items = $state<Node[]>([]);
  let loading = $state(true);
  let selectedIds = $state<Set<number>>(new Set());
  let confirmAction = $state<'empty' | 'delete-selected' | null>(null);
  let busy = $state(false);

  async function loadTrash() {
    loading = true;
    try {
      const res = await api.listTrashedNodes();
      items = res.items;
      selectedIds = new Set();
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được thùng rác', { tone: 'danger' });
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadTrash();
  });

  let selectedSize = $derived(
    items.filter((n) => selectedIds.has(n.id)).reduce((sum, n) => sum + n.size_bytes, 0)
  );
  let totalTrashSize = $derived(items.reduce((sum, n) => sum + n.size_bytes, 0));

  async function restoreItems(ids: number[]) {
    busy = true;
    try {
      await Promise.all(ids.map((id) => api.restoreNode(id)));
      const set = new Set(ids);
      items = items.filter((n) => !set.has(n.id));
      selectedIds = new Set();
      onQuotaChange?.();
      toastStore.show(`Đã khôi phục ${ids.length} mục về Drive`, { tone: 'ok' });
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Khôi phục thất bại', { tone: 'danger' });
    } finally {
      busy = false;
    }
  }

  async function executePermanentDelete() {
    busy = true;
    try {
      if (confirmAction === 'empty') {
        const res = await api.emptyTrash();
        items = [];
        selectedIds = new Set();
        toastStore.show(
          `Đã dọn sạch thùng rác (giải phóng ${formatBytes(res.reclaimed_bytes)})`,
          { tone: 'ok' }
        );
      } else if (confirmAction === 'delete-selected') {
        const ids = Array.from(selectedIds);
        await Promise.all(ids.map((id) => api.deleteNode(id, true)));
        const set = new Set(ids);
        items = items.filter((n) => !set.has(n.id));
        selectedIds = new Set();
        toastStore.show(`Đã xóa vĩnh viễn ${ids.length} mục`, { tone: 'ok' });
      }
      onQuotaChange?.();
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Xóa vĩnh viễn thất bại', { tone: 'danger' });
    } finally {
      confirmAction = null;
      busy = false;
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header class="px-4 sm:px-5 py-3.5 border-b flex flex-wrap items-center justify-between gap-3" style="border-color: var(--color-border-subtle);">
    <h1 class="text-lg font-medium">Thùng rác</h1>
    {#if items.length > 0}
      <button
        type="button"
        onclick={() => (confirmAction = 'empty')}
        class="px-3.5 py-2 rounded-xl text-xs sm:text-sm font-medium cursor-pointer flex items-center gap-1.5 min-h-[38px]"
        style="background-color: var(--status-danger-bg); color: var(--status-danger);"
      >
        <Icon name="trash" size={16} />
        <span>Dọn sạch thùng rác</span>
      </button>
    {/if}
  </header>

  <div class="p-4 sm:p-5 space-y-4 flex-1 overflow-y-auto">
    <div
      class="px-4 py-3 rounded-xl border text-xs sm:text-sm flex items-center gap-2.5"
      style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
    >
      <Icon name="info" size={18} />
      <span>
        Các mục trong thùng rác sẽ tự động bị xóa vĩnh viễn sau <strong>30 ngày</strong> để giải phóng dung lượng HDD.
      </span>
    </div>

    {#if selectedIds.size > 0}
      <div
        class="px-4 py-2.5 rounded-xl flex flex-wrap items-center justify-between gap-2"
        style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
      >
        <span class="text-sm font-medium tabular-nums">Đã chọn {selectedIds.size} mục</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onclick={() => restoreItems(Array.from(selectedIds))}
            class="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/70 dark:bg-black/30 cursor-pointer flex items-center gap-1.5"
          >
            <Icon name="restore" size={15} />
            <span>Khôi phục</span>
          </button>
          <button
            type="button"
            disabled={busy}
            onclick={() => (confirmAction = 'delete-selected')}
            class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
            style="background-color: var(--status-danger-bg); color: var(--status-danger);"
          >
            Xóa vĩnh viễn
          </button>
        </div>
      </div>
    {/if}

    {#if loading}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải thùng rác...</p>
    {:else if items.length === 0}
      <div class="py-16 text-center space-y-2">
        <div class="w-14 h-14 mx-auto rounded-2xl flex items-center justify-center" style="background-color: var(--color-surface-container); color: var(--color-text-secondary);">
          <Icon name="trash" size={28} />
        </div>
        <div class="text-base font-medium">Thùng rác trống</div>
        <p class="text-sm" style="color: var(--color-text-secondary);">
          Không có mục nào đang chờ xóa.
        </p>
      </div>
    {:else}
      <div class="rounded-2xl border overflow-x-auto" style="border-color: var(--color-border-subtle);">
        <table class="w-full text-sm text-left">
          <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
            <tr>
              <th class="px-4 py-3 w-10">
                <input
                  type="checkbox"
                  aria-label="Chọn tất cả trong thùng rác"
                  checked={selectedIds.size === items.length}
                  onchange={(e) => {
                    const checked = (e.currentTarget as HTMLInputElement).checked;
                    selectedIds = checked ? new Set(items.map((n) => n.id)) : new Set();
                  }}
                  class="w-4 h-4 accent-[var(--color-primary)]"
                />
              </th>
              <th class="px-4 py-3 font-medium">Tên mục</th>
              <th class="px-4 py-3 font-medium hidden sm:table-cell">Ngày xóa</th>
              <th class="px-4 py-3 font-medium">Còn lại</th>
              <th class="px-4 py-3 font-medium text-right">Kích thước</th>
              <th class="px-4 py-3 font-medium text-right">Hành động</th>
            </tr>
          </thead>
          <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
            {#each items as node (node.id)}
              {@const daysLeft = daysUntilTrashPurge(node.trashed_at)}
              <tr>
                <td class="px-4 py-3">
                  <input
                    type="checkbox"
                    checked={selectedIds.has(node.id)}
                    onchange={(e) => {
                      const next = new Set(selectedIds);
                      if ((e.currentTarget as HTMLInputElement).checked) next.add(node.id);
                      else next.delete(node.id);
                      selectedIds = next;
                    }}
                    aria-label="Chọn {node.name}"
                    class="w-4 h-4 accent-[var(--color-primary)]"
                  />
                </td>
                <td class="px-4 py-3 font-medium">{node.name}</td>
                <td class="px-4 py-3 text-xs tabular-nums hidden sm:table-cell" style="color: var(--color-text-secondary);">
                  {formatDateTime(node.trashed_at)}
                </td>
                <td class="px-4 py-3 text-xs tabular-nums">
                  <span style="color: {daysLeft <= 7 ? 'var(--status-danger)' : 'var(--color-text-secondary)'};">
                    {daysLeft} ngày
                  </span>
                </td>
                <td class="px-4 py-3 text-xs tabular-nums text-right" style="color: var(--color-text-secondary);">
                  {node.kind === 'folder' ? '—' : formatBytes(node.size_bytes)}
                </td>
                <td class="px-4 py-3 text-right">
                  <button
                    type="button"
                    disabled={busy}
                    onclick={() => restoreItems([node.id])}
                    class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                    style="color: var(--color-primary);"
                  >
                    Khôi phục
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
</div>

{#if confirmAction}
  <div
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="trash-confirm-title"
  >
    <div
      class="w-full max-w-md rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 id="trash-confirm-title" class="text-base font-semibold" style="color: var(--status-danger);">
        {confirmAction === 'empty' ? 'Dọn sạch thùng rác vĩnh viễn?' : 'Xóa vĩnh viễn các mục đã chọn?'}
      </h2>
      <p class="text-sm" style="color: var(--color-text-secondary);">
        Hành động này không thể hoàn tác. Khoảng
        <strong class="tabular-nums">
          +{formatBytes(confirmAction === 'empty' ? totalTrashSize : selectedSize)}
        </strong>
        sẽ được hoàn trả vào hạn mức lưu trữ của bạn.
      </p>
      <div class="flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (confirmAction = null)}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="color: var(--color-text-secondary);"
        >
          Hủy
        </button>
        <button
          type="button"
          disabled={busy}
          onclick={executePermanentDelete}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="background-color: var(--status-danger); color: var(--status-on-danger);"
        >
          {busy ? 'Đang xóa...' : 'Xóa vĩnh viễn'}
        </button>
      </div>
    </div>
  </div>
{/if}
