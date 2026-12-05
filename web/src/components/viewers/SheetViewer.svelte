<script lang="ts">
  import { api } from '../../lib/api/client';
  import type { Node } from '../../lib/api/types';
  import { formatBytes } from '../../lib/format';
  import Icon from '../Icon.svelte';

  interface Props {
    node: Node;
    onDownload: () => void;
  }

  let { node, onDownload }: Props = $props();

  const PAGE_SIZE = 200;

  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let sheets = $state<string[]>([]);
  let activeSheet = $state(0);
  let totalRows = $state(0);
  let totalCols = $state(0);
  let rows = $state<string[][]>([]);
  let filterQuery = $state('');
  let loadSeq = 0;

  function parseCsvFallback(text: string): string[][] {
    const out: string[][] = [];
    let row: string[] = [];
    let field = '';
    let inQuotes = false;

    for (let i = 0; i < text.length; i++) {
      const ch = text[i];
      if (inQuotes) {
        if (ch === '"' && text[i + 1] === '"') {
          field += '"';
          i++;
        } else if (ch === '"') {
          inQuotes = false;
        } else {
          field += ch;
        }
      } else if (ch === '"') {
        inQuotes = true;
      } else if (ch === ',') {
        row.push(field);
        field = '';
      } else if (ch === '\r' || ch === '\n') {
        if (ch === '\r' && text[i + 1] === '\n') i++;
        row.push(field);
        out.push(row);
        row = [];
        field = '';
      } else {
        field += ch;
      }
    }
    if (field.length > 0 || row.length > 0) {
      row.push(field);
      out.push(row);
    }
    return out;
  }

  async function loadSheet(sheetIdx: number, append = false) {
    const seq = ++loadSeq;
    if (append) {
      loadingMore = true;
    } else {
      loading = true;
      error = null;
      rows = [];
    }

    const offset = append ? rows.length : 0;

    try {
      const res = await api.fetchNodeSheetsPreview(node.id, sheetIdx, offset, PAGE_SIZE);
      if (seq !== loadSeq) return;
      sheets = res.sheets;
      activeSheet = res.active_sheet;
      totalRows = res.total_rows;
      totalCols = res.total_cols;
      rows = append ? [...rows, ...res.rows] : res.rows;
      loading = false;
      loadingMore = false;
    } catch (err) {
      if (seq !== loadSeq) return;
      const isCsv = node.name.toLowerCase().endsWith('.csv') || node.mime === 'text/csv';
      if (isCsv && !append) {
        try {
          const text = await api.fetchNodeTextPreview(node);
          if (seq !== loadSeq) return;
          const parsed = parseCsvFallback(text);
          sheets = ['CSV'];
          activeSheet = 0;
          totalRows = parsed.length;
          totalCols = parsed.reduce((max, r) => Math.max(max, r.length), 0);
          rows = parsed;
          loading = false;
          loadingMore = false;
          return;
        } catch {
          // fall through to error
        }
      }
      loading = false;
      loadingMore = false;
      error = err instanceof Error ? err.message : 'Không thể đọc bảng tính';
    }
  }

  $effect(() => {
    void node.id;
    filterQuery = '';
    void loadSheet(0, false);
  });

  let headerRow = $derived(rows.length > 0 ? rows[0] : []);
  let dataRows = $derived(rows.length > 1 ? rows.slice(1) : []);
  let colCount = $derived(Math.max(totalCols, headerRow.length));

  let filteredRows = $derived.by(() => {
    const q = filterQuery.trim().toLowerCase();
    if (!q) return dataRows;
    return dataRows.filter((r) => r.some((cell) => cell.toLowerCase().includes(q)));
  });

  let hasMore = $derived(rows.length < totalRows);
</script>

<div class="w-full max-w-6xl h-[80vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
  <!-- Sheet tabs + filter toolbar -->
  <div class="px-3 py-2 border-b border-white/10 flex flex-col sm:flex-row sm:items-center justify-between gap-2">
    <div class="flex items-center gap-1 overflow-x-auto pb-1 sm:pb-0">
      {#each sheets as name, idx}
        <button
          type="button"
          onclick={() => loadSheet(idx, false)}
          class="px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap cursor-pointer transition-colors {idx === activeSheet
            ? 'bg-[#1A73E8] text-white'
            : 'bg-white/10 text-white/75 hover:bg-white/20'}"
        >
          {name}
        </button>
      {/each}
    </div>

    <div class="flex items-center gap-2 shrink-0">
      <div class="relative flex-1 sm:w-52">
        <input
          type="search"
          bind:value={filterQuery}
          placeholder="Lọc nhanh trong sheet..."
          class="w-full px-3 py-1.5 rounded-lg bg-black/40 border border-white/15 text-xs text-white placeholder:text-white/40 focus:outline-none focus:border-[#8AB4F8]"
        />
      </div>
      <span class="text-[11px] text-white/60 tabular-nums whitespace-nowrap">
        {totalRows} dòng · {colCount} cột
      </span>
    </div>
  </div>

  <!-- Table area -->
  <div class="flex-1 overflow-auto bg-[#141517]">
    {#if loading}
      <div class="p-8 text-sm text-white/70 text-center">Đang tải dữ liệu bảng tính...</div>
    {:else if error}
      <div class="p-8 text-center space-y-3">
        <div class="text-sm text-[#F28B82]">{error}</div>
        <button
          type="button"
          onclick={onDownload}
          class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer inline-flex items-center gap-2"
        >
          <Icon name="download" size={16} />
          <span>Tải xuống ({formatBytes(node.size_bytes)})</span>
        </button>
      </div>
    {:else if rows.length === 0}
      <div class="p-8 text-sm text-white/60 text-center">Sheet này chưa có dữ liệu.</div>
    {:else}
      <table class="w-full border-collapse text-xs text-left">
        <thead class="sticky top-0 z-10 bg-[#282A2C] text-white/90">
          <tr>
            <th class="px-2.5 py-2 border-b border-r border-white/10 text-white/40 font-mono w-10 text-center">#</th>
            {#each Array.from({ length: colCount }) as _, cIdx}
              <th class="px-3 py-2 border-b border-r border-white/10 font-semibold whitespace-nowrap max-w-[260px] truncate">
                {headerRow[cIdx] ?? `Cột ${cIdx + 1}`}
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each filteredRows as row, rIdx}
            <tr class="hover:bg-white/5 border-b border-white/5">
              <td class="px-2.5 py-1.5 border-r border-white/10 text-white/40 font-mono text-center tabular-nums">
                {rIdx + 2}
              </td>
              {#each Array.from({ length: colCount }) as _, cIdx}
                <td class="px-3 py-1.5 border-r border-white/5 text-[#E3E3E3] whitespace-nowrap max-w-[320px] truncate" title={row[cIdx] ?? ''}>
                  {row[cIdx] ?? ''}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>

      {#if hasMore}
        <div class="p-4 flex justify-center border-t border-white/10">
          <button
            type="button"
            onclick={() => loadSheet(activeSheet, true)}
            disabled={loadingMore}
            class="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 disabled:opacity-50 text-xs font-medium cursor-pointer"
          >
            {loadingMore ? 'Đang tải...' : `Tải thêm dòng (${rows.length} / ${totalRows})`}
          </button>
        </div>
      {/if}
    {/if}
  </div>
</div>
