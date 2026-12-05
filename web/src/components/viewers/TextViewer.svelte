<script lang="ts">
  import { api } from '../../lib/api/client';
  import type { Node } from '../../lib/api/types';
  import { formatBytes } from '../../lib/format';
  import { toastStore } from '../../lib/toast';
  import Icon from '../Icon.svelte';

  interface Props {
    node: Node;
    onDownload?: () => void;
  }

  let { node, onDownload }: Props = $props();

  const PREVIEW_LIMIT_BYTES = 262_144;

  let loading = $state(true);
  let error = $state<string | null>(null);
  let content = $state('');
  let showLineNumbers = $state(true);
  let searchQuery = $state('');
  let loadSeq = 0;

  async function loadText(target: Node) {
    const seq = ++loadSeq;
    loading = true;
    error = null;
    content = '';
    try {
      const txt = await api.fetchNodeTextPreview(target);
      if (seq !== loadSeq) return;
      content = txt;
      loading = false;
    } catch (err) {
      if (seq !== loadSeq) return;
      loading = false;
      error = err instanceof Error ? err.message : 'Không tải được nội dung';
    }
  }

  $effect(() => {
    void loadText(node);
  });

  let isTruncated = $derived(node.size_bytes > PREVIEW_LIMIT_BYTES);
  let lines = $derived(content.split(/\r?\n/));

  let matchCount = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return 0;
    let count = 0;
    const lower = content.toLowerCase();
    let idx = 0;
    while ((idx = lower.indexOf(q, idx)) !== -1) {
      count++;
      idx += q.length;
    }
    return count;
  });

  function splitHighlight(line: string, query: string): Array<{ text: string; hit: boolean }> {
    const q = query.trim();
    if (!q) return [{ text: line, hit: false }];
    const lowerLine = line.toLowerCase();
    const lowerQ = q.toLowerCase();
    const parts: Array<{ text: string; hit: boolean }> = [];
    let cursor = 0;
    let idx = lowerLine.indexOf(lowerQ, cursor);
    while (idx !== -1) {
      if (idx > cursor) {
        parts.push({ text: line.slice(cursor, idx), hit: false });
      }
      parts.push({ text: line.slice(idx, idx + q.length), hit: true });
      cursor = idx + q.length;
      idx = lowerLine.indexOf(lowerQ, cursor);
    }
    if (cursor < line.length) {
      parts.push({ text: line.slice(cursor), hit: false });
    }
    return parts.length > 0 ? parts : [{ text: line, hit: false }];
  }

  async function copyText() {
    if (!content) return;
    await navigator.clipboard.writeText(content);
    toastStore.show('Đã sao chép nội dung tệp', { tone: 'ok' });
  }
</script>

<div class="w-full max-w-5xl h-[80vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
  <!-- Toolbar -->
  <div class="px-3 py-2 border-b border-white/10 flex flex-wrap items-center justify-between gap-2 text-xs text-white/75">
    <div class="flex items-center gap-2 min-w-0">
      <span class="font-mono text-white/60 truncate">{node.mime || 'text/plain'}</span>
      <span class="text-white/40 tabular-nums">({lines.length} dòng)</span>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <div class="relative flex items-center">
        <input
          type="search"
          bind:value={searchQuery}
          placeholder="Tìm trong văn bản..."
          aria-label="Tìm trong văn bản"
          class="w-40 sm:w-52 px-2.5 py-1 rounded-lg bg-black/40 border border-white/15 text-xs text-white placeholder:text-white/40 focus:outline-none focus:border-[#8AB4F8]"
        />
        {#if searchQuery.trim()}
          <span class="ml-1.5 text-[11px] text-[#8AB4F8] tabular-nums">{matchCount} kết quả</span>
        {/if}
      </div>

      <button
        type="button"
        onclick={() => (showLineNumbers = !showLineNumbers)}
        class="px-2.5 py-1 rounded-lg cursor-pointer transition-colors {showLineNumbers
          ? 'bg-[#1A73E8] text-white'
          : 'bg-white/10 hover:bg-white/20 text-white/80'}"
      >
        Số dòng
      </button>

      <button
        type="button"
        onclick={copyText}
        disabled={!content}
        class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 disabled:opacity-40 text-white cursor-pointer flex items-center gap-1"
      >
        <Icon name="copy" size={14} />
        <span>Sao chép</span>
      </button>
    </div>
  </div>

  {#if isTruncated}
    <div class="px-3 py-2 bg-[#F9AB00]/15 border-b border-[#F9AB00]/30 text-xs text-[#FDD663] flex flex-wrap items-center justify-between gap-2">
      <span>
        Tệp lớn ({formatBytes(node.size_bytes)}) — chỉ hiển thị {formatBytes(PREVIEW_LIMIT_BYTES)} đầu tiên để tối ưu tốc độ.
      </span>
      {#if onDownload}
        <button
          type="button"
          onclick={onDownload}
          class="px-2.5 py-1 rounded bg-[#F9AB00]/25 hover:bg-[#F9AB00]/40 text-white font-medium cursor-pointer"
        >
          Tải toàn bộ
        </button>
      {/if}
    </div>
  {/if}

  <!-- Text body -->
  {#if loading}
    <div class="p-6 text-sm text-white/70">Đang tải nội dung...</div>
  {:else if error}
    <div class="p-6 text-sm text-[#F28B82]">{error}</div>
  {:else}
    <div class="flex-1 overflow-auto p-3 sm:p-4 font-mono text-xs sm:text-sm leading-relaxed text-[#E3E3E3]">
      {#each lines as line, idx}
        <div class="flex gap-3 hover:bg-white/5 rounded px-1">
          {#if showLineNumbers}
            <span class="select-none text-white/35 text-right w-10 shrink-0 tabular-nums">{idx + 1}</span>
          {/if}
          <span class="whitespace-pre-wrap break-all flex-1">
            {#if searchQuery.trim()}
              {#each splitHighlight(line, searchQuery) as seg}
                {#if seg.hit}
                  <mark class="bg-[#FDD663] text-[#1F1F1F] rounded-xs px-0.5">{seg.text}</mark>
                {:else}
                  {seg.text}
                {/if}
              {/each}
            {:else}
              {line || ' '}
            {/if}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</div>
