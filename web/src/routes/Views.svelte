<script lang="ts">
  import { api } from '../lib/api/client';
  import type { Node, Share } from '../lib/api/types';
  import { formatBytes, formatDateTime, getPreviewCategory } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import PreviewModal from '../components/PreviewModal.svelte';
  import ShareDialog from '../components/ShareDialog.svelte';

  interface Props {
    mode: 'recent' | 'starred' | 'shared';
    onOpenFolder: (folderId: number | null) => void;
  }

  let { mode, onOpenFolder }: Props = $props();

  let nodes = $state<Node[]>([]);
  let shares = $state<Share[]>([]);
  let loading = $state(true);
  let previewIndex = $state<number | null>(null);
  let shareNode = $state<Node | null>(null);

  async function loadView() {
    loading = true;
    try {
      if (mode === 'shared') {
        shares = await api.listShares();
      } else if (mode === 'recent') {
        const res = await api.listRecentNodes();
        nodes = res.items;
      } else {
        const res = await api.listStarredNodes();
        nodes = res.items;
      }
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được dữ liệu', { tone: 'danger' });
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void mode;
    void loadView();
  });

  function getIcon(node: Node): IconName {
    if (node.kind === 'folder') return 'folder';
    const cat = getPreviewCategory(node.mime, node.name);
    if (cat === 'image') return 'image';
    if (cat === 'video') return 'video';
    if (cat === 'audio') return 'audio';
    if (cat === 'pdf') return 'pdf';
    if (cat === 'text') return 'code';
    return 'file';
  }

  let recentGroups = $derived.by(() => {
    if (mode !== 'recent') return [];
    const now = Date.now();
    const today: Node[] = [];
    const week: Node[] = [];
    const earlier: Node[] = [];
    for (const n of nodes) {
      const diff = now - new Date(n.updated_at).getTime();
      if (diff < 86_400_000) today.push(n);
      else if (diff < 7 * 86_400_000) week.push(n);
      else earlier.push(n);
    }
    return [
      { label: 'Hôm nay', items: today },
      { label: 'Tuần này', items: week },
      { label: 'Trước đó', items: earlier },
    ].filter((g) => g.items.length > 0);
  });

  async function toggleStar(node: Node) {
    const nextStarred = !node.starred;
    try {
      await api.updateNode(node.id, { starred: nextStarred });
      if (mode === 'starred' && !nextStarred) {
        nodes = nodes.filter((n) => n.id !== node.id);
        toastStore.show(`Đã bỏ gắn sao "${node.name}"`, {
          tone: 'info',
          actionLabel: 'Hoàn tác',
          onAction: async () => {
            await api.updateNode(node.id, { starred: true });
            await loadView();
          },
        });
      } else {
        nodes = nodes.map((n) => (n.id === node.id ? { ...n, starred: nextStarred } : n));
      }
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Lỗi cập nhật', { tone: 'danger' });
    }
  }

  async function revokeShare(share: Share) {
    try {
      await api.deleteShare(share.id);
      shares = shares.filter((s) => s.id !== share.id);
      toastStore.show('Đã thu hồi liên kết chia sẻ', { tone: 'ok' });
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không thu hồi được liên kết', { tone: 'danger' });
    }
  }

  async function copyShareUrl(share: Share) {
    const url = share.share_url.startsWith('http')
      ? share.share_url
      : `${window.location.origin}/s/${share.token}`;
    await navigator.clipboard.writeText(url);
    toastStore.show('Đã sao chép liên kết', { tone: 'ok' });
  }

  function openPreview(node: Node) {
    if (node.kind === 'folder') {
      onOpenFolder(node.id);
      return;
    }
    const fileList = nodes.filter((n) => n.kind === 'file');
    const idx = fileList.findIndex((n) => n.id === node.id);
    if (idx !== -1) previewIndex = idx;
  }

  function downloadNode(node: Node) {
    const url = api.getNodeContentUrl(node.id, true);
    if (url.startsWith('#mock-')) {
      void api.downloadZip({ node_ids: [node.id], filename: node.name });
      return;
    }
    const a = document.createElement('a');
    a.href = url;
    a.download = node.name;
    document.body.appendChild(a);
    a.click();
    a.remove();
  }
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header class="px-4 sm:px-5 py-3.5 border-b flex items-center justify-between" style="border-color: var(--color-border-subtle);">
    <h1 class="text-lg font-medium">
      {mode === 'recent' ? 'Gần đây' : mode === 'starred' ? 'Có sao' : 'Đã chia sẻ'}
    </h1>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-6">
    {#if loading}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải...</p>
    {:else if mode === 'shared'}
      {#if shares.length === 0}
        <div class="py-16 text-center space-y-2">
          <p class="text-base font-medium">Chưa có liên kết chia sẻ nào</p>
          <p class="text-sm" style="color: var(--color-text-secondary);">
            Nhấn chuột phải vào tệp hoặc thư mục trong Drive để tạo liên kết công khai.
          </p>
        </div>
      {:else}
        <div class="rounded-2xl border overflow-x-auto" style="border-color: var(--color-border-subtle);">
          <table class="w-full text-sm text-left">
            <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
              <tr>
                <th class="px-4 py-3 font-medium">Tên mục</th>
                <th class="px-4 py-3 font-medium">Bảo vệ</th>
                <th class="px-4 py-3 font-medium">Hết hạn</th>
                <th class="px-4 py-3 font-medium text-right">Thao tác</th>
              </tr>
            </thead>
            <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
              {#each shares as share (share.id)}
                <tr>
                  <td class="px-4 py-3 font-medium">{share.node_name}</td>
                  <td class="px-4 py-3 text-xs">
                    {share.has_password ? 'Có mật khẩu' : 'Công khai'}
                    · {share.allow_download ? 'Cho tải' : 'Chỉ xem'}
                  </td>
                  <td class="px-4 py-3 text-xs tabular-nums" style="color: var(--color-text-secondary);">
                    {share.expires_at ? formatDateTime(share.expires_at) : 'Không giới hạn'}
                  </td>
                  <td class="px-4 py-3 text-right space-x-2">
                    <button
                      type="button"
                      onclick={() => copyShareUrl(share)}
                      class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                      style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
                    >
                      Sao chép
                    </button>
                    <button
                      type="button"
                      onclick={() => revokeShare(share)}
                      class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                      style="color: var(--status-danger);"
                    >
                      Thu hồi
                    </button>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if nodes.length === 0}
      <div class="py-16 text-center space-y-2">
        <p class="text-base font-medium">
          {mode === 'recent' ? 'Chưa có tệp nào gần đây' : 'Chưa có mục nào được gắn sao'}
        </p>
      </div>
    {:else if mode === 'recent'}
      {#each recentGroups as group (group.label)}
        <section class="space-y-2">
          <h2 class="text-xs font-semibold uppercase tracking-wide" style="color: var(--color-text-secondary);">
            {group.label}
          </h2>
          <div class="rounded-2xl border divide-y" style="border-color: var(--color-border-subtle);">
            {#each group.items as node (node.id)}
              <div class="flex items-center justify-between gap-3 px-4 py-2.5">
                <button
                  type="button"
                  onclick={() => openPreview(node)}
                  class="flex items-center gap-3 min-w-0 text-left flex-1 cursor-pointer"
                >
                  <span style="color: var(--color-primary);"><Icon name={getIcon(node)} size={20} /></span>
                  <span class="text-sm font-medium truncate">{node.name}</span>
                </button>
                <span class="hidden sm:inline text-xs tabular-nums" style="color: var(--color-text-secondary);">
                  {formatDateTime(node.updated_at)}
                </span>
                <span class="text-xs tabular-nums w-20 text-right" style="color: var(--color-text-secondary);">
                  {formatBytes(node.size_bytes)}
                </span>
                <button
                  type="button"
                  onclick={() => toggleStar(node)}
                  aria-label="Gắn sao"
                  class="p-2 rounded-full cursor-pointer"
                  style="color: {node.starred ? 'var(--status-warn)' : 'var(--color-text-secondary)'};"
                >
                  <Icon name={node.starred ? 'star-filled' : 'star'} size={18} />
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    {:else}
      <div class="rounded-2xl border divide-y" style="border-color: var(--color-border-subtle);">
        {#each nodes as node (node.id)}
          <div class="flex items-center justify-between gap-3 px-4 py-2.5">
            <button
              type="button"
              onclick={() => openPreview(node)}
              class="flex items-center gap-3 min-w-0 text-left flex-1 cursor-pointer"
            >
              <span style="color: var(--color-primary);"><Icon name={getIcon(node)} size={20} /></span>
              <span class="text-sm font-medium truncate">{node.name}</span>
            </button>
            <span class="hidden sm:inline text-xs tabular-nums" style="color: var(--color-text-secondary);">
              {formatDateTime(node.updated_at)}
            </span>
            <span class="text-xs tabular-nums w-20 text-right" style="color: var(--color-text-secondary);">
              {node.kind === 'folder' ? '—' : formatBytes(node.size_bytes)}
            </span>
            <button
              type="button"
              onclick={() => toggleStar(node)}
              aria-label="Bỏ gắn sao"
              class="p-2 rounded-full cursor-pointer"
              style="color: var(--status-warn);"
            >
              <Icon name="star-filled" size={18} />
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

{#if previewIndex !== null}
  <PreviewModal
    items={nodes.filter((n) => n.kind === 'file')}
    currentIndex={previewIndex}
    onChangeIndex={(i) => (previewIndex = i)}
    onClose={() => (previewIndex = null)}
    onDownload={downloadNode}
    onShare={(n) => (shareNode = n)}
    onToggleStar={toggleStar}
  />
{/if}

{#if shareNode}
  <ShareDialog node={shareNode} onClose={() => (shareNode = null)} />
{/if}
