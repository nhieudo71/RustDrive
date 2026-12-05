<script lang="ts">
  import { formatBytes } from '../../lib/format';
  import { sanitizeDocxHtml } from '../../lib/sanitizeHtml';
  import Icon from '../Icon.svelte';

  interface Props {
    srcUrl: string;
    fileName: string;
    fileSize?: number;
    isMock?: boolean;
    onDownload: () => void;
  }

  let { srcUrl, fileName, fileSize = 0, isMock = false, onDownload }: Props = $props();

  let loading = $state(true);
  let error = $state<string | null>(null);
  let cleanHtml = $state('');
  let loadSeq = 0;

  async function loadDocx(targetSrc: string) {
    const seq = ++loadSeq;
    loading = true;
    error = null;
    cleanHtml = '';

    if (isMock) {
      cleanHtml = sanitizeDocxHtml(
        `<h1>${fileName.replace(/</g, '&lt;')}</h1>` +
          '<p>Đây là bản xem trước <strong>DOCX</strong> ở chế độ Mock.</p>' +
          '<ul><li>Hỗ trợ tiêu đề, danh sách, in đậm/nghiêng, bảng biểu</li><li>HTML được làm sạch nghiêm ngặt chống XSS</li></ul>'
      );
      loading = false;
      return;
    }

    try {
      const [mammothMod, res] = await Promise.all([
        import('mammoth'),
        fetch(targetSrc, { credentials: 'include' }),
      ]);
      if (seq !== loadSeq) return;
      if (!res.ok) {
        throw new Error(`HTTP ${res.status}`);
      }
      const arrayBuffer = await res.arrayBuffer();
      if (seq !== loadSeq) return;

      const mammoth = mammothMod.default ?? mammothMod;
      const result = await mammoth.convertToHtml({ arrayBuffer });
      if (seq !== loadSeq) return;

      cleanHtml = sanitizeDocxHtml(result.value);
      loading = false;
    } catch (err) {
      if (seq !== loadSeq) return;
      loading = false;
      error = err instanceof Error ? `Không thể đọc tài liệu DOCX (${err.message})` : 'Không thể đọc tài liệu DOCX';
    }
  }

  $effect(() => {
    void loadDocx(srcUrl);
  });
</script>

<div class="w-full max-w-4xl h-[80vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
  <div class="px-4 py-2.5 border-b border-white/10 flex items-center justify-between text-xs text-white/75">
    <span class="truncate font-medium">{fileName} · Tài liệu Word (.docx)</span>
    <span class="text-white/50 tabular-nums shrink-0">{formatBytes(fileSize)}</span>
  </div>

  <div class="flex-1 overflow-auto p-3 sm:p-6 bg-[#141517]">
    {#if loading}
      <div class="p-6 text-sm text-white/70 text-center">Đang chuyển đổi tài liệu DOCX...</div>
    {:else if error}
      <div class="p-6 text-center space-y-3">
        <div class="text-sm text-[#F28B82]">{error}</div>
        <button
          type="button"
          onclick={onDownload}
          class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer inline-flex items-center gap-2"
        >
          <Icon name="download" size={16} />
          <span>Tải xuống DOCX ({formatBytes(fileSize)})</span>
        </button>
      </div>
    {:else if !cleanHtml.trim()}
      <div class="p-6 text-sm text-white/60 text-center">Tài liệu không có nội dung văn bản hiển thị được.</div>
    {:else}
      <article class="docx-paper mx-auto max-w-3xl bg-white text-[#1F1F1F] rounded-xl shadow-xl p-5 sm:p-10 text-sm sm:text-base leading-relaxed">
        <!-- eslint-disable-next-line svelte/no-at-html-tags -->
        {@html cleanHtml}
      </article>
    {/if}
  </div>
</div>

<style>
  .docx-paper :global(h1) {
    font-size: 1.5rem;
    font-weight: 700;
    margin: 0 0 0.75rem;
    line-height: 1.3;
  }
  .docx-paper :global(h2) {
    font-size: 1.25rem;
    font-weight: 600;
    margin: 1.25rem 0 0.5rem;
  }
  .docx-paper :global(h3),
  .docx-paper :global(h4) {
    font-size: 1.05rem;
    font-weight: 600;
    margin: 1rem 0 0.4rem;
  }
  .docx-paper :global(p) {
    margin: 0 0 0.75rem;
  }
  .docx-paper :global(ul),
  .docx-paper :global(ol) {
    margin: 0 0 0.75rem;
    padding-left: 1.5rem;
  }
  .docx-paper :global(ul) {
    list-style-type: disc;
  }
  .docx-paper :global(ol) {
    list-style-type: decimal;
  }
  .docx-paper :global(li) {
    margin-bottom: 0.25rem;
  }
  .docx-paper :global(blockquote) {
    border-left: 3px solid #1a73e8;
    padding-left: 0.85rem;
    color: #444746;
    margin: 0.75rem 0;
  }
  .docx-paper :global(pre),
  .docx-paper :global(code) {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    background: #f1f3f4;
    border-radius: 4px;
    padding: 0.1rem 0.3rem;
    font-size: 0.875em;
  }
  .docx-paper :global(pre) {
    padding: 0.75rem;
    overflow-x: auto;
  }
  .docx-paper :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 0.75rem 0;
    display: block;
    overflow-x: auto;
  }
  .docx-paper :global(th),
  .docx-paper :global(td) {
    border: 1px solid #dadce0;
    padding: 0.4rem 0.6rem;
    text-align: left;
    vertical-align: top;
  }
  .docx-paper :global(th) {
    background: #f8f9fa;
    font-weight: 600;
  }
  .docx-paper :global(a) {
    color: #1a73e8;
    text-decoration: underline;
    word-break: break-word;
  }
  .docx-paper :global(img) {
    max-width: 100%;
    height: auto;
    border-radius: 6px;
    margin: 0.5rem 0;
  }
</style>
