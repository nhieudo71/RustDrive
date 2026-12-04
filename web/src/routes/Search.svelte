<script lang="ts">
  import { api } from '../lib/api/client';
  import type { Node, NodeKind } from '../lib/api/types';
  import { formatBytes, formatDateTime, getPreviewCategory } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon, { type IconName } from '../components/Icon.svelte';
  import PreviewModal from '../components/PreviewModal.svelte';
  import ShareDialog from '../components/ShareDialog.svelte';

  interface Props {
    query: string;
    onOpenFolder: (folderId: number | null) => void;
  }

  let { query, onOpenFolder }: Props = $props();

  let activeFilter = $state<'all' | 'folder' | 'image' | 'video' | 'doc'>('all');
  let results = $state<Node[]>([]);
  let loading = $state(false);
  let elapsedMs = $state(0);
  let previewIndex = $state<number | null>(null);
  let shareNode = $state<Node | null>(null);

  async function runSearch() {
    const q = query.trim();
    if (!q) {
      results = [];
      return;
    }
    loading = true;
    const t0 = performance.now();
    try {
      let kind: NodeKind | undefined;
      let mime_prefix: string | undefined;
      if (activeFilter === 'folder') kind = 'folder';
      else if (activeFilter === 'image') mime_prefix = 'image/';
      else if (activeFilter === 'video') mime_prefix = 'video/';
      else if (activeFilter === 'doc') mime_prefix = 'application/pdf';

      const page = await api.searchNodes({ q, kind, mime_prefix, limit: 100 });
      results = page.items;
      elapsedMs = Math.max(1, Math.round(performance.now() - t0));
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Tìm kiếm thất bại', { tone: 'danger' });
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void query;
    void activeFilter;
    void runSearch();
  });

  function nodeIcon(node: Node): IconName {
    if (node.kind === 'folder') return 'folder';
    const cat = getPreviewCategory(node.mime, node.name);
    if (cat === 'image') return 'image';
    if (cat === 'video') return 'video';
    if (cat === 'audio') return 'audio';
    if (cat === 'pdf') return 'pdf';
    if (cat === 'text') return 'code';
    return 'file';
  }

  function openNode(node: Node) {
    if (node.kind === 'folder') {
      onOpenFolder(node.id);
      return;
    }
    const files = results.filter((n) => n.kind === 'file');
    const idx = files.findIndex((f) => f.id === node.id);
    if (idx !== -1) previewIndex = idx;
  }

  const filters = [
    { id: 'all', label: 'Tất cả' },
    { id: 'folder', label: 'Thư mục' },
    { id: 'image', label: 'Ảnh' },
    { id: 'video', label: 'Video' },
    { id: 'doc', label: 'Tài liệu PDF' },
  ] as const;
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header class="px-4 sm:px-5 py-3.5 border-b space-y-2.5" style="border-color: var(--color-border-subtle);">
    <div class="flex items-center justify-between gap-2 flex-wrap">
      <h1 class="text-lg font-medium">
        {#if query.trim()}
          Kết quả tìm kiếm cho "{query.trim()}"
        {:else}
          Tìm kiếm trong Drive
        {/if}
      </h1>
      {#if query.trim() && !loading}
        <span class="text-xs tabular-nums" style="color: var(--color-text-secondary);">
          {results.length} kết quả · {elapsedMs} ms (FTS5)
        </span>
      {/if}
    </div>

    <div class="flex items-center gap-2 flex-wrap">
      {#each filters as f (f.id)}
        <button
          type="button"
          onclick={() => (activeFilter = f.id)}
          class="px-3 py-1.5 rounded-full text-xs font-medium border cursor-pointer min-h-[34px]"
          style={activeFilter === f.id
            ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container); border-color: transparent;'
            : 'background-color: var(--color-surface); border-color: var(--color-border-subtle); color: var(--color-text-secondary);'}
        >
          {f.label}
        </button>
      {/each}
    </div>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5">
    {#if !query.trim()}
      <p class="text-sm" style="color: var(--color-text-secondary);">
        Nhập từ khóa trên thanh tìm kiếm (hỗ trợ tiếng Việt có dấu qua SQLite FTS5).
      </p>
    {:else if loading}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tìm kiếm...</p>
    {:else if results.length === 0}
      <div class="py-14 text-center space-y-2">
        <p class="text-base font-medium">Không tìm thấy tệp hoặc thư mục phù hợp</p>
        <p class="text-sm" style="color: var(--color-text-secondary);">
          Thử từ khóa khác hoặc bỏ bộ lọc loại tệp.
        </p>
      </div>
    {:else}
      <div class="rounded-2xl border divide-y" style="border-color: var(--color-border-subtle);">
        {#each results as node (node.id)}
          <div class="flex items-center justify-between gap-3 px-4 py-2.5">
            <button
              type="button"
              onclick={() => openNode(node)}
              class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
            >
              <span style="color: var(--color-primary);"><Icon name={nodeIcon(node)} size={20} /></span>
              <span class="text-sm font-medium truncate">{node.name}</span>
            </button>
            <button
              type="button"
              onclick={() => onOpenFolder(node.parent_id)}
              class="hidden md:inline text-xs px-2 py-1 rounded hover:underline cursor-pointer"
              style="color: var(--color-text-secondary);"
            >
              Mở thư mục
            </button>
            <span class="hidden sm:inline text-xs tabular-nums" style="color: var(--color-text-secondary);">
              {formatDateTime(node.updated_at)}
            </span>
            <span class="text-xs tabular-nums w-20 text-right" style="color: var(--color-text-secondary);">
              {node.kind === 'folder' ? '—' : formatBytes(node.size_bytes)}
            </span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

{#if previewIndex !== null}
  <PreviewModal
    items={results.filter((n) => n.kind === 'file')}
    currentIndex={previewIndex}
    onChangeIndex={(i) => (previewIndex = i)}
    onClose={() => (previewIndex = null)}
    onDownload={(n) => {
      const url = api.getNodeContentUrl(n.id, true);
      if (url.startsWith('#mock-')) void api.downloadZip({ node_ids: [n.id], filename: n.name });
      else window.open(url, '_blank');
    }}
    onShare={(n) => (shareNode = n)}
    onToggleStar={async (n) => {
      const updated = await api.updateNode(n.id, { starred: !n.starred });
      results = results.map((r) => (r.id === updated.id ? updated : r));
    }}
  />
{/if}

{#if shareNode}
  <ShareDialog node={shareNode} onClose={() => (shareNode = null)} />
{/if}
