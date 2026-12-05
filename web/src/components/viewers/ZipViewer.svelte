<script lang="ts">
  import { api, isMockMode } from '../../lib/api/client';
  import type { ArchiveEntry, Node } from '../../lib/api/types';
  import { formatBytes, getPreviewCategory } from '../../lib/format';
  import { toastStore } from '../../lib/toast';
  import Icon from '../Icon.svelte';
  import PdfViewer from './PdfViewer.svelte';

  interface Props {
    node: Node;
    onDownload: () => void;
    onExtracted?: () => void;
  }

  let { node, onDownload, onExtracted }: Props = $props();

  interface TreeRow {
    name: string;
    path: string;
    is_dir: boolean;
    size_bytes: number;
    compressed_bytes: number;
    entry: ArchiveEntry | null;
  }

  let loading = $state(true);
  let error = $state<string | null>(null);
  let entries = $state<ArchiveEntry[]>([]);
  let currentDir = $state('');
  let extracting = $state(false);
  let loadSeq = 0;

  // In-place preview state for an archive entry
  let previewEntry = $state<ArchiveEntry | null>(null);
  let previewText = $state<string | null>(null);
  let previewLoading = $state(false);
  let previewError = $state<string | null>(null);

  async function loadList(nodeId: number) {
    const seq = ++loadSeq;
    loading = true;
    error = null;
    entries = [];
    currentDir = '';
    previewEntry = null;
    try {
      const res = await api.fetchArchiveList(nodeId);
      if (seq !== loadSeq) return;
      entries = res.entries;
      loading = false;
    } catch (err) {
      if (seq !== loadSeq) return;
      loading = false;
      error = err instanceof Error ? err.message : 'Không thể đọc danh sách tệp trong ZIP';
    }
  }

  $effect(() => {
    void loadList(node.id);
  });

  function normalizePath(p: string): string {
    return p.replace(/^\/+|\/+$/g, '');
  }

  let breadcrumbs = $derived.by(() => {
    if (!currentDir) return [];
    const parts = currentDir.split('/').filter(Boolean);
    return parts.map((label, idx) => ({
      label,
      path: parts.slice(0, idx + 1).join('/'),
    }));
  });

  let currentRows = $derived.by<TreeRow[]>(() => {
    const prefix = currentDir ? `${currentDir}/` : '';
    const map = new Map<string, TreeRow>();

    for (const e of entries) {
      const norm = normalizePath(e.path);
      if (!norm) continue;
      if (prefix && !norm.startsWith(prefix)) continue;

      const rest = prefix ? norm.slice(prefix.length) : norm;
      if (!rest) continue;

      const slashIdx = rest.indexOf('/');
      if (slashIdx !== -1) {
        const dirName = rest.slice(0, slashIdx);
        const dirPath = `${prefix}${dirName}`;
        if (!map.has(`dir:${dirPath}`)) {
          map.set(`dir:${dirPath}`, {
            name: dirName,
            path: dirPath,
            is_dir: true,
            size_bytes: 0,
            compressed_bytes: 0,
            entry: null,
          });
        }
      } else if (e.is_dir) {
        const dirPath = norm;
        if (!map.has(`dir:${dirPath}`)) {
          map.set(`dir:${dirPath}`, {
            name: rest,
            path: dirPath,
            is_dir: true,
            size_bytes: 0,
            compressed_bytes: 0,
            entry: e,
          });
        }
      } else {
        map.set(`file:${norm}`, {
          name: rest,
          path: e.path,
          is_dir: false,
          size_bytes: e.size_bytes,
          compressed_bytes: e.compressed_bytes,
          entry: e,
        });
      }
    }

    return Array.from(map.values()).sort((a, b) => {
      if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
      return a.name.localeCompare(b.name, 'vi');
    });
  });

  function canPreviewEntry(name: string): boolean {
    const cat = getPreviewCategory(null, name);
    return cat === 'image' || cat === 'text' || cat === 'pdf';
  }

  async function openEntryPreview(row: TreeRow) {
    if (row.is_dir || !row.entry) {
      currentDir = row.path;
      previewEntry = null;
      return;
    }

    const entry = row.entry;
    const cat = getPreviewCategory(null, entry.name);
    if (cat !== 'image' && cat !== 'text' && cat !== 'pdf') {
      toastStore.show('Định dạng này chưa hỗ trợ xem trước trong ZIP — hãy tải xuống tệp lẻ.', {
        tone: 'info',
      });
      return;
    }

    previewEntry = entry;
    previewText = null;
    previewError = null;

    if (cat === 'text') {
      if (isMockMode()) {
        previewText = `// Xem trước Mock cho ${entry.path}\n// Kích thước: ${entry.size_bytes} bytes\n`;
        return;
      }
      previewLoading = true;
      try {
        const res = await fetch(api.archiveEntryUrl(node.id, entry.path, false), {
          credentials: 'include',
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const text = await res.text();
        previewText = text.slice(0, 262_144);
      } catch (err) {
        previewError = err instanceof Error ? err.message : 'Không thể đọc tệp';
      } finally {
        previewLoading = false;
      }
    }
  }

  async function handleExtract() {
    if (extracting) return;
    extracting = true;
    try {
      const res = await api.extractArchive(node.id, {
        target_parent_id: node.parent_id,
      });
      toastStore.show(
        `Đã giải nén ${res.extracted_files} tệp (${res.created_folders} thư mục)`,
        { tone: 'ok' }
      );
      onExtracted?.();
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Giải nén thất bại', {
        tone: 'danger',
      });
    } finally {
      extracting = false;
    }
  }

  let previewCat = $derived(previewEntry ? getPreviewCategory(null, previewEntry.name) : 'other');
</script>

<div class="w-full max-w-5xl h-[80vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
  <!-- Top bar: breadcrumbs & extract button -->
  <div class="px-3 py-2.5 border-b border-white/10 flex flex-wrap items-center justify-between gap-2 text-xs">
    <nav class="flex items-center gap-1 flex-wrap min-w-0" aria-label="Đường dẫn trong ZIP">
      <button
        type="button"
        onclick={() => {
          currentDir = '';
          previewEntry = null;
        }}
        class="px-2 py-1 rounded hover:bg-white/10 font-medium text-[#8AB4F8] cursor-pointer"
      >
        {node.name}
      </button>
      {#each breadcrumbs as bc}
        <span class="text-white/40">/</span>
        <button
          type="button"
          onclick={() => {
            currentDir = bc.path;
            previewEntry = null;
          }}
          class="px-2 py-1 rounded hover:bg-white/10 text-white/85 cursor-pointer truncate max-w-[160px]"
        >
          {bc.label}
        </button>
      {/each}
    </nav>

    <button
      type="button"
      onclick={handleExtract}
      disabled={extracting || loading}
      class="px-3 py-1.5 rounded-xl bg-[#1A73E8] hover:bg-[#1765CC] disabled:opacity-50 text-white font-medium cursor-pointer flex items-center gap-1.5 shrink-0"
    >
      <Icon name="folder-plus" size={16} />
      <span>{extracting ? 'Đang giải nén...' : 'Giải nén vào thư mục hiện tại'}</span>
    </button>
  </div>

  <!-- Main content: either entry preview or folder list -->
  <div class="flex-1 overflow-auto bg-[#141517]">
    {#if previewEntry}
      <div class="h-full flex flex-col">
        <div class="px-3 py-2 bg-[#1E1F20] border-b border-white/10 flex items-center justify-between gap-2 text-xs">
          <button
            type="button"
            onclick={() => (previewEntry = null)}
            class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 cursor-pointer flex items-center gap-1"
          >
            <Icon name="chevron-left" size={16} />
            <span>Quay lại danh sách</span>
          </button>
          <span class="truncate font-mono text-white/80">{previewEntry.path}</span>
          <a
            href={api.archiveEntryUrl(node.id, previewEntry.path, true)}
            download={previewEntry.name}
            class="px-2.5 py-1 rounded-lg bg-[#1A73E8] hover:bg-[#1765CC] text-white flex items-center gap-1 shrink-0"
          >
            <Icon name="download" size={14} />
            <span>Tải tệp</span>
          </a>
        </div>

        <div class="flex-1 overflow-auto p-3 flex items-center justify-center">
          {#if previewCat === 'image'}
            <img
              src={api.archiveEntryUrl(node.id, previewEntry.path, false)}
              alt={previewEntry.name}
              class="max-h-full max-w-full object-contain rounded-lg"
            />
          {:else if previewCat === 'pdf'}
            <PdfViewer
              srcUrl={api.archiveEntryUrl(node.id, previewEntry.path, false)}
              fileName={previewEntry.name}
              fileSize={previewEntry.size_bytes}
              isMock={isMockMode()}
              onDownload={() => {
                if (previewEntry) {
                  window.open(api.archiveEntryUrl(node.id, previewEntry.path, true), '_blank');
                }
              }}
            />
          {:else if previewCat === 'text'}
            {#if previewLoading}
              <div class="text-sm text-white/70">Đang tải nội dung...</div>
            {:else if previewError}
              <div class="text-sm text-[#F28B82]">{previewError}</div>
            {:else}
              <pre class="w-full h-full overflow-auto p-4 rounded-xl bg-[#1E1F20] text-xs sm:text-sm font-mono text-[#E3E3E3] whitespace-pre-wrap">{previewText}</pre>
            {/if}
          {/if}
        </div>
      </div>
    {:else if loading}
      <div class="p-8 text-sm text-white/70 text-center">Đang đọc cấu trúc tệp nén...</div>
    {:else if error}
      <div class="p-8 text-center space-y-3">
        <div class="text-sm text-[#F28B82]">{error}</div>
        <button
          type="button"
          onclick={onDownload}
          class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer inline-flex items-center gap-2"
        >
          <Icon name="download" size={16} />
          <span>Tải xuống ZIP ({formatBytes(node.size_bytes)})</span>
        </button>
      </div>
    {:else if currentRows.length === 0}
      <div class="p-8 text-sm text-white/60 text-center">Thư mục này trống.</div>
    {:else}
      <div class="divide-y divide-white/5">
        {#each currentRows as row}
          <div class="px-4 py-2.5 flex items-center justify-between gap-3 hover:bg-white/5">
            <button
              type="button"
              onclick={() => openEntryPreview(row)}
              class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
            >
              <span class="text-[#8AB4F8] shrink-0">
                <Icon name={row.is_dir ? 'folder' : canPreviewEntry(row.name) ? 'eye' : 'file'} size={20} />
              </span>
              <div class="min-w-0">
                <div class="text-sm text-[#E3E3E3] truncate">{row.name}</div>
                {#if !row.is_dir}
                  <div class="text-[11px] text-white/50 tabular-nums">
                    {formatBytes(row.size_bytes)} · Nén: {formatBytes(row.compressed_bytes)}
                  </div>
                {/if}
              </div>
            </button>

            {#if !row.is_dir && row.entry}
              <div class="flex items-center gap-1.5 shrink-0">
                {#if canPreviewEntry(row.name)}
                  <button
                    type="button"
                    onclick={() => openEntryPreview(row)}
                    class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-xs cursor-pointer"
                  >
                    Xem
                  </button>
                {/if}
                <a
                  href={api.archiveEntryUrl(node.id, row.entry.path, true)}
                  download={row.name}
                  class="p-2 rounded-lg bg-white/10 hover:bg-white/20 text-white flex items-center justify-center"
                  aria-label="Tải {row.name}"
                >
                  <Icon name="download" size={15} />
                </a>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
