<script lang="ts">
  import { onDestroy } from 'svelte';
  import { formatBytes } from '../../lib/format';
  import Icon from '../Icon.svelte';

  interface Props {
    srcUrl: string;
    fileName: string;
    fileSize?: number;
    isMock?: boolean;
    onDownload?: () => void;
  }

  let { srcUrl, fileName, fileSize = 0, isMock = false, onDownload }: Props = $props();

  let containerEl = $state<HTMLDivElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);

  let loading = $state(false);
  let rendering = $state(false);
  let error = $state<string | null>(null);
  let totalPages = $state(0);
  let currentPage = $state(1);
  let pageInput = $state('1');
  let zoom = $state(1);
  let fitWidth = $state(true);

  // Non-reactive internal handles for pdfjs lifecycle
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let pdfDoc: { numPages: number; getPage: (n: number) => Promise<any>; destroy?: () => Promise<void> } | null = null;
  let activeRenderTask: { cancel: () => void; promise: Promise<void> } | null = null;
  let loadGeneration = 0;

  async function cleanupDoc() {
    if (activeRenderTask) {
      try {
        activeRenderTask.cancel();
      } catch {
        // ignore cancel errors
      }
      activeRenderTask = null;
    }
    if (pdfDoc) {
      try {
        await pdfDoc.destroy?.();
      } catch {
        // ignore destroy errors
      }
      pdfDoc = null;
    }
  }

  async function renderPage(pageNum: number) {
    if (!pdfDoc || !canvasEl) return;
    if (activeRenderTask) {
      try {
        activeRenderTask.cancel();
      } catch {
        // ignore
      }
      activeRenderTask = null;
    }

    rendering = true;
    try {
      const page = await pdfDoc.getPage(pageNum);
      const baseViewport = page.getViewport({ scale: 1 });
      let scale = zoom;
      if (fitWidth && containerEl) {
        const availWidth = Math.max(240, containerEl.clientWidth - 32);
        scale = availWidth / baseViewport.width;
        // Cap auto-fit scale on wide desktop screens so pages stay readable
        scale = Math.min(scale, 1.8);
      }

      const dpr = typeof window !== 'undefined' ? Math.min(window.devicePixelRatio || 1, 2.5) : 1;
      const viewport = page.getViewport({ scale: scale * dpr });

      canvasEl.width = Math.floor(viewport.width);
      canvasEl.height = Math.floor(viewport.height);
      canvasEl.style.width = `${Math.floor(viewport.width / dpr)}px`;
      canvasEl.style.height = `${Math.floor(viewport.height / dpr)}px`;

      const ctx = canvasEl.getContext('2d');
      if (!ctx) return;

      const task = page.render({ canvasContext: ctx, viewport, canvas: canvasEl });
      activeRenderTask = task;
      await task.promise;
      if (activeRenderTask === task) {
        activeRenderTask = null;
      }
    } catch (err: unknown) {
      const name = (err as { name?: string })?.name;
      if (name !== 'RenderingCancelledException') {
        error = err instanceof Error ? err.message : 'Không thể hiển thị trang PDF';
      }
    } finally {
      rendering = false;
    }
  }

  $effect(() => {
    const url = srcUrl;
    const mock = isMock;
    if (mock) {
      void cleanupDoc();
      totalPages = 0;
      currentPage = 1;
      error = null;
      loading = false;
      return;
    }

    const gen = ++loadGeneration;
    loading = true;
    error = null;
    totalPages = 0;
    currentPage = 1;
    pageInput = '1';

    (async () => {
      await cleanupDoc();
      try {
        const [pdfjs, workerMod] = await Promise.all([
          import('pdfjs-dist'),
          import('pdfjs-dist/build/pdf.worker.min.mjs?url'),
        ]);
        if (gen !== loadGeneration) return;

        pdfjs.GlobalWorkerOptions.workerSrc = workerMod.default;
        const loadingTask = pdfjs.getDocument({
          url,
          withCredentials: true,
        });
        const doc = await loadingTask.promise;
        if (gen !== loadGeneration) {
          await (doc as { destroy?: () => Promise<void> }).destroy?.();
          return;
        }
        pdfDoc = doc as typeof pdfDoc;
        totalPages = doc.numPages;
        currentPage = 1;
        pageInput = '1';
      } catch (err: unknown) {
        if (gen !== loadGeneration) return;
        error = err instanceof Error ? err.message : 'Không thể tải tài liệu PDF';
      } finally {
        if (gen === loadGeneration) {
          loading = false;
        }
      }
    })();
  });

  $effect(() => {
    // Re-render whenever currentPage, zoom, fitWidth, or canvas/doc readiness changes
    const page = currentPage;
    void zoom;
    void fitWidth;
    const canvas = canvasEl;
    if (!loading && !error && pdfDoc && canvas && totalPages > 0) {
      void renderPage(page);
    }
  });

  onDestroy(() => {
    loadGeneration++;
    void cleanupDoc();
  });

  function goToPage(p: number) {
    if (totalPages <= 0) return;
    const clamped = Math.max(1, Math.min(totalPages, p));
    currentPage = clamped;
    pageInput = String(clamped);
  }

  function handlePageSubmit(e: Event) {
    e.preventDefault();
    const parsed = Number.parseInt(pageInput, 10);
    if (Number.isFinite(parsed)) {
      goToPage(parsed);
    } else {
      pageInput = String(currentPage);
    }
  }

  function zoomOut() {
    fitWidth = false;
    zoom = Math.max(0.5, Number((zoom - 0.2).toFixed(2)));
  }

  function zoomIn() {
    fitWidth = false;
    zoom = Math.min(3, Number((zoom + 0.2).toFixed(2)));
  }

  function toggleFitWidth() {
    fitWidth = !fitWidth;
    if (!fitWidth) zoom = 1;
  }
</script>

{#if isMock}
  <div class="w-full max-w-xl rounded-2xl bg-[#1E1F20] border border-white/15 p-8 text-center space-y-3">
    <Icon name="pdf" size={44} />
    <div class="text-base font-medium">{fileName}</div>
    <p class="text-xs text-white/70">
      Trình đọc PDF (`pdfjs-dist` lazy-chunk) hoạt động trực tiếp với endpoint tài liệu khi kết nối máy chủ RustDrive.
    </p>
    {#if onDownload}
      <button
        type="button"
        onclick={onDownload}
        class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer"
      >
        Tải xuống PDF ({formatBytes(fileSize)})
      </button>
    {/if}
  </div>
{:else}
  <div class="w-full max-w-5xl h-[80vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
    <!-- PDF Toolbar -->
    <div class="px-3 py-2 border-b border-white/10 flex flex-wrap items-center justify-between gap-2 bg-[#252729] text-xs">
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => goToPage(currentPage - 1)}
          disabled={currentPage <= 1 || loading}
          aria-label="Trang trước"
          class="p-1.5 rounded-lg hover:bg-white/10 disabled:opacity-40 cursor-pointer min-w-[36px] min-h-[36px] flex items-center justify-center"
        >
          <Icon name="chevron-left" size={18} />
        </button>
        <form onsubmit={handlePageSubmit} class="flex items-center gap-1.5">
          <input
            type="text"
            inputmode="numeric"
            bind:value={pageInput}
            aria-label="Số trang"
            class="w-11 px-1.5 py-1 text-center rounded bg-black/30 border border-white/15 text-white tabular-nums focus:outline-none focus:border-[#8AB4F8]"
          />
          <span class="text-white/70 tabular-nums">/ {totalPages || '—'}</span>
        </form>
        <button
          type="button"
          onclick={() => goToPage(currentPage + 1)}
          disabled={currentPage >= totalPages || loading}
          aria-label="Trang sau"
          class="p-1.5 rounded-lg hover:bg-white/10 disabled:opacity-40 cursor-pointer min-w-[36px] min-h-[36px] flex items-center justify-center"
        >
          <Icon name="chevron-right" size={18} />
        </button>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={zoomOut}
          aria-label="Thu nhỏ PDF"
          class="p-1.5 rounded-lg hover:bg-white/10 cursor-pointer min-w-[36px] min-h-[36px] flex items-center justify-center"
        >
          <Icon name="zoom-out" size={18} />
        </button>
        <span class="px-1.5 tabular-nums text-white/80 min-w-[44px] text-center">
          {fitWidth ? 'Vừa' : `${Math.round(zoom * 100)}%`}
        </span>
        <button
          type="button"
          onclick={zoomIn}
          aria-label="Phóng to PDF"
          class="p-1.5 rounded-lg hover:bg-white/10 cursor-pointer min-w-[36px] min-h-[36px] flex items-center justify-center"
        >
          <Icon name="zoom-in" size={18} />
        </button>
        <button
          type="button"
          onclick={toggleFitWidth}
          class="ml-1 px-2.5 py-1.5 rounded-lg text-xs cursor-pointer transition-colors {fitWidth
            ? 'bg-[#1A73E8] text-white'
            : 'bg-white/10 hover:bg-white/20 text-white/85'}"
        >
          Vừa chiều rộng
        </button>
      </div>
    </div>

    <!-- Canvas stage -->
    <div
      bind:this={containerEl}
      class="flex-1 overflow-auto p-3 sm:p-5 flex justify-center items-start bg-[#161718]"
    >
      {#if loading}
        <div class="my-auto text-sm text-white/70">Đang tải tài liệu PDF...</div>
      {:else if error}
        <div class="my-auto max-w-md text-center space-y-3 p-6">
          <p class="text-sm text-[#F28B82]">{error}</p>
          {#if onDownload}
            <button
              type="button"
              onclick={onDownload}
              class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer"
            >
              Tải xuống tệp gốc
            </button>
          {/if}
        </div>
      {:else}
        <div class="relative">
          <canvas
            bind:this={canvasEl}
            class="rounded shadow-2xl bg-white block"
          ></canvas>
          {#if rendering}
            <div class="absolute top-2 right-2 px-2 py-0.5 rounded bg-black/60 text-[11px] text-white/80">
              Đang vẽ...
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>
{/if}
