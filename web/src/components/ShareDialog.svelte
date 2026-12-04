<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { Node, Share } from '../lib/api/types';
  import { formatDateTime } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from './Icon.svelte';

  interface Props {
    node: Node;
    onClose: () => void;
  }

  let { node, onClose }: Props = $props();

  let loading = $state(true);
  let saving = $state(false);
  let existingShare = $state<Share | null>(null);
  let usePassword = $state(false);
  let password = $state('');
  let useExpiry = $state(false);
  let expiryInput = $state('');
  let allowDownload = $state(true);
  let errorMsg = $state<string | null>(null);

  onMount(async () => {
    const defaultDate = new Date(Date.now() + 7 * 86_400_000);
    expiryInput = defaultDate.toISOString().slice(0, 16);
    try {
      const shares = await api.listShares();
      const found = shares.find((s) => s.node_id === node.id) ?? null;
      existingShare = found;
      if (found) {
        usePassword = found.has_password;
        allowDownload = found.allow_download;
        if (found.expires_at) {
          useExpiry = true;
          expiryInput = new Date(found.expires_at).toISOString().slice(0, 16);
        }
      }
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : 'Không tải được trạng thái chia sẻ';
    } finally {
      loading = false;
    }
  });

  async function handleCreateOrUpdate() {
    saving = true;
    errorMsg = null;
    try {
      if (existingShare) {
        await api.deleteShare(existingShare.id);
      }
      const created = await api.createShare({
        node_id: node.id,
        password: usePassword && password.trim() ? password.trim() : null,
        allow_download: allowDownload,
        expires_at: useExpiry && expiryInput ? new Date(expiryInput).toISOString() : null,
      });
      existingShare = created;
      password = '';
      toastStore.show('Đã tạo liên kết chia sẻ công khai', { tone: 'ok' });
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : 'Không thể tạo liên kết chia sẻ';
    } finally {
      saving = false;
    }
  }

  async function handleRevoke() {
    if (!existingShare) return;
    saving = true;
    try {
      await api.deleteShare(existingShare.id);
      existingShare = null;
      toastStore.show('Đã thu hồi liên kết chia sẻ', { tone: 'info' });
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : 'Không thể thu hồi liên kết';
    } finally {
      saving = false;
    }
  }

  async function copyLink() {
    if (!existingShare) return;
    const url = existingShare.share_url.startsWith('http')
      ? existingShare.share_url
      : `${window.location.origin}/s/${existingShare.token}`;
    try {
      await navigator.clipboard.writeText(url);
      toastStore.show('Đã sao chép liên kết chia sẻ', { tone: 'ok' });
    } catch {
      toastStore.show(url, { tone: 'info' });
    }
  }
</script>

<div
  class="fixed inset-0 flex items-end sm:items-center justify-center p-0 sm:p-4"
  style="background-color: var(--color-scrim); z-index: var(--z-modal);"
  role="dialog"
  aria-modal="true"
  aria-labelledby="share-dialog-title"
>
  <div
    class="w-full sm:max-w-lg rounded-t-3xl sm:rounded-2xl border overflow-hidden max-h-[90vh] overflow-y-auto pb-[max(0.5rem,env(safe-area-inset-bottom))]"
    style="
      background-color: var(--color-surface);
      border-color: var(--color-border-subtle);
      box-shadow: var(--shadow-5);
    "
  >
    <header
      class="px-5 py-4 border-b flex items-center justify-between gap-3"
      style="border-color: var(--color-border-subtle);"
    >
      <div class="flex items-center gap-2.5 min-w-0">
        <span style="color: var(--color-primary);">
          <Icon name="share" size={20} />
        </span>
        <h2 id="share-dialog-title" class="text-base font-semibold truncate">
          Chia sẻ "{node.name}"
        </h2>
      </div>
      <button
        type="button"
        onclick={onClose}
        aria-label="Đóng hộp thoại chia sẻ"
        class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[40px] min-h-[40px] flex items-center justify-center"
        style="color: var(--color-text-secondary);"
      >
        <Icon name="close" size={20} />
      </button>
    </header>

    <div class="p-5 space-y-4">
      {#if loading}
        <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải thông tin chia sẻ...</p>
      {:else}
        {#if errorMsg}
          <div
            class="px-3 py-2 rounded-xl border text-sm"
            style="background-color: var(--status-danger-bg); border-color: var(--status-danger-border); color: var(--status-danger);"
          >
            {errorMsg}
          </div>
        {/if}

        {#if existingShare}
          <div class="space-y-1.5">
            <label class="text-xs font-medium block" style="color: var(--color-text-secondary);" for="share-url-input">
              Liên kết chia sẻ công khai
            </label>
            <div class="flex gap-2">
              <input
                id="share-url-input"
                type="text"
                readonly
                value={existingShare.share_url.startsWith('http')
                  ? existingShare.share_url
                  : `${typeof window !== 'undefined' ? window.location.origin : ''}/s/${existingShare.token}`}
                class="flex-1 px-3 py-2 rounded-xl border text-xs font-mono"
                style="
                  background-color: var(--color-surface-container);
                  border-color: var(--color-border);
                  color: var(--color-text-primary);
                "
              />
              <button
                type="button"
                onclick={copyLink}
                class="px-3.5 py-2 rounded-xl text-sm font-medium cursor-pointer flex items-center gap-1.5 min-h-[40px]"
                style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
              >
                <Icon name="copy" size={16} />
                <span>Sao chép</span>
              </button>
            </div>
            {#if existingShare.expires_at}
              <p class="text-xs" style="color: var(--color-text-secondary);">
                Hết hạn: {formatDateTime(existingShare.expires_at)}
              </p>
            {/if}
          </div>
        {/if}

        <div class="space-y-3 pt-1">
          <div class="text-xs font-semibold uppercase tracking-wide" style="color: var(--color-text-secondary);">
            Tùy chọn bảo vệ
          </div>

          <label class="flex items-center gap-2.5 text-sm cursor-pointer min-h-[36px]">
            <input type="checkbox" bind:checked={allowDownload} class="w-4 h-4 accent-[var(--color-primary)]" />
            <span>Cho phép người nhận tải xuống tệp</span>
          </label>

          <div class="space-y-2">
            <label class="flex items-center gap-2.5 text-sm cursor-pointer min-h-[36px]">
              <input type="checkbox" bind:checked={usePassword} class="w-4 h-4 accent-[var(--color-primary)]" />
              <span>Đặt mật khẩu truy cập</span>
            </label>
            {#if usePassword}
              <input
                type="password"
                bind:value={password}
                placeholder={existingShare?.has_password ? 'Nhập mật khẩu mới (bắt buộc khi cập nhật)' : 'Nhập mật khẩu bảo vệ...'}
                class="w-full px-3 py-2 rounded-xl border text-sm"
                style="
                  background-color: var(--color-surface);
                  border-color: var(--color-border);
                  color: var(--color-text-primary);
                "
              />
            {/if}
          </div>

          <div class="space-y-2">
            <label class="flex items-center gap-2.5 text-sm cursor-pointer min-h-[36px]">
              <input type="checkbox" bind:checked={useExpiry} class="w-4 h-4 accent-[var(--color-primary)]" />
              <span>Đặt ngày hết hạn</span>
            </label>
            {#if useExpiry}
              <input
                type="datetime-local"
                bind:value={expiryInput}
                class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums"
                style="
                  background-color: var(--color-surface);
                  border-color: var(--color-border);
                  color: var(--color-text-primary);
                "
              />
            {/if}
          </div>
        </div>
      {/if}
    </div>

    <footer
      class="px-5 py-3.5 border-t flex flex-wrap items-center justify-between gap-2"
      style="
        background-color: var(--color-surface-low);
        border-color: var(--color-border-subtle);
      "
    >
      {#if existingShare}
        <button
          type="button"
          onclick={handleRevoke}
          disabled={saving}
          class="px-3.5 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px]"
          style="color: var(--status-danger);"
        >
          Thu hồi liên kết
        </button>
      {:else}
        <span></span>
      {/if}

      <div class="flex items-center gap-2">
        <button
          type="button"
          onclick={onClose}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px]"
          style="color: var(--color-text-secondary);"
        >
          Đóng
        </button>
        <button
          type="button"
          onclick={handleCreateOrUpdate}
          disabled={saving || loading}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px] disabled:opacity-50"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          {saving ? 'Đang lưu...' : existingShare ? 'Cập nhật liên kết' : 'Tạo liên kết'}
        </button>
      </div>
    </footer>
  </div>
</div>
