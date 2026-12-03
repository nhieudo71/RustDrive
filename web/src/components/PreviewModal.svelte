<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api, isMockMode } from '../lib/api/client';
  import type { Node } from '../lib/api/types';
  import { formatBytes, getPreviewCategory } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from './Icon.svelte';

  interface Props {
    items: Node[];
    currentIndex: number;
    onChangeIndex: (nextIndex: number) => void;
    onClose: () => void;
    onDownload: (node: Node) => void;
    onShare: (node: Node) => void;
    onToggleStar: (node: Node) => void;
  }

  let {
    items,
    currentIndex,
    onChangeIndex,
    onClose,
    onDownload,
    onShare,
    onToggleStar,
  }: Props = $props();

  let node = $derived(items[currentIndex]);
  let category = $derived(node ? getPreviewCategory(node.mime, node.name) : 'other');
  let zoom = $state(1);
  let textContent = $state<string | null>(null);
  let textLoading = $state(false);
  let mediaError = $state<string | null>(null);
  let showInfo = $state(false);

  $effect(() => {
    const active = node;
    zoom = 1;
    mediaError = null;
    textContent = null;
    if (active && getPreviewCategory(active.mime, active.name) === 'text') {
      textLoading = true;
      api
        .fetchNodeTextPreview(active)
        .then((txt) => {
          textContent = txt;
        })
        .catch((err) => {
          mediaError = err instanceof Error ? err.message : 'Không tải được nội dung';
        })
        .finally(() => {
          textLoading = false;
        });
    }
  });

  function prev() {
    if (currentIndex > 0) onChangeIndex(currentIndex - 1);
  }

  function next() {
    if (currentIndex < items.length - 1) onChangeIndex(currentIndex + 1);
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onClose();
    } else if (e.key === 'ArrowLeft') {
      prev();
    } else if (e.key === 'ArrowRight') {
      next();
    }
  }

  onMount(() => {
    window.addEventListener('keydown', handleKeyDown);
  });

  onDestroy(() => {
    window.removeEventListener('keydown', handleKeyDown);
  });

  async function copyText() {
    if (!textContent) return;
    await navigator.clipboard.writeText(textContent);
    toastStore.show('Đã sao chép nội dung tệp', { tone: 'ok' });
  }
</script>

{#if node}
  <div
    class="fixed inset-0 flex flex-col text-white"
    style="background-color: rgba(19, 19, 20, 0.94); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Xem trước {node.name}"
  >
    <!-- Top toolbar -->
    <header class="h-16 px-4 flex items-center justify-between gap-3 border-b border-white/10 shrink-0">
      <div class="flex items-center gap-3 min-w-0">
        <button
          type="button"
          onclick={onClose}
          aria-label="Đóng trình xem trước"
          class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[44px] min-h-[44px] flex items-center justify-center"
        >
          <Icon name="close" size={22} />
        </button>
        <div class="min-w-0">
          <h2 class="text-sm sm:text-base font-medium truncate">{node.name}</h2>
          <p class="text-xs text-white/70 tabular-nums">
            {formatBytes(node.size_bytes)} · Tệp {currentIndex + 1} / {items.length}
          </p>
        </div>
      </div>

      <div class="flex items-center gap-1 sm:gap-2">
        {#if category === 'image'}
          <button
            type="button"
            onclick={() => (zoom = Math.max(0.5, zoom - 0.25))}
            aria-label="Thu nhỏ"
            class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
          >
            <Icon name="zoom-out" size={20} />
          </button>
          <button
            type="button"
            onclick={() => (zoom = 1)}
            class="px-2 py-1 text-xs rounded hover:bg-white/10 tabular-nums cursor-pointer"
          >
            {Math.round(zoom * 100)}%
          </button>
          <button
            type="button"
            onclick={() => (zoom = Math.min(3, zoom + 0.25))}
            aria-label="Phóng to"
            class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
          >
            <Icon name="zoom-in" size={20} />
          </button>
        {/if}

        <button
          type="button"
          onclick={() => onToggleStar(node)}
          aria-label={node.starred ? 'Bỏ gắn sao' : 'Gắn sao'}
          class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
          style="color: {node.starred ? '#FDD663' : 'white'};"
        >
          <Icon name={node.starred ? 'star-filled' : 'star'} size={20} />
        </button>

        <button
          type="button"
          onclick={() => onShare(node)}
          aria-label="Chia sẻ"
          class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
        >
          <Icon name="share" size={20} />
        </button>

        <button
          type="button"
          onclick={() => onDownload(node)}
          aria-label="Tải xuống"
          class="px-3 py-2 rounded-xl bg-[#1A73E8] hover:bg-[#1765CC] text-white text-sm font-medium flex items-center gap-1.5 cursor-pointer min-h-[40px]"
        >
          <Icon name="download" size={18} />
          <span class="hidden sm:inline">Tải xuống</span>
        </button>

        <button
          type="button"
          onclick={() => (showInfo = !showInfo)}
          aria-label="Chi tiết tệp"
          class="p-2 rounded-full hover:bg-white/10 cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
        >
          <Icon name="info" size={20} />
        </button>
      </div>
    </header>

    <!-- Main preview stage -->
    <div class="flex-1 relative flex items-center justify-center overflow-hidden p-4 sm:p-10">
      {#if currentIndex > 0}
        <button
          type="button"
          onclick={prev}
          aria-label="Tệp trước"
          class="absolute left-3 sm:left-5 z-10 w-11 h-11 rounded-full bg-black/50 hover:bg-black/75 flex items-center justify-center cursor-pointer"
        >
          <Icon name="chevron-left" size={26} />
        </button>
      {/if}

      {#if category === 'image'}
        <div class="max-w-full max-h-full overflow-auto flex items-center justify-center">
          <img
            src={isMockMode() ? api.getNodeThumbUrl(node, 512) : api.getNodeContentUrl(node.id)}
            alt={node.name}
            class="max-h-[78vh] max-w-[85vw] object-contain rounded-lg transition-transform"
            style="transform: scale({zoom});"
          />
        </div>
      {:else if category === 'video'}
        {#if isMockMode()}
          <div class="w-full max-w-2xl rounded-2xl bg-[#1E1F20] border border-white/15 p-8 text-center space-y-3">
            <Icon name="video" size={44} />
            <div class="text-base font-medium">{node.name}</div>
            <p class="text-xs text-white/70">
              Trình phát Video HTTP Range (`206 Partial Content`) sẵn sàng khi kết nối máy chủ RustDrive.
            </p>
            <button
              type="button"
              onclick={() => onDownload(node)}
              class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer"
            >
              Tải xuống ({formatBytes(node.size_bytes)})
            </button>
          </div>
        {:else}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            src={api.getNodeContentUrl(node.id)}
            controls
            playsinline
            preload="metadata"
            class="max-h-[78vh] max-w-[88vw] rounded-xl bg-black"
          >
            Trình duyệt không hỗ trợ phát video này.
          </video>
        {/if}
      {:else if category === 'audio'}
        <div class="w-full max-w-md rounded-2xl bg-[#1E1F20] border border-white/15 p-6 text-center space-y-4">
          <div class="w-16 h-16 mx-auto rounded-2xl bg-[#1A73E8]/20 text-[#8AB4F8] flex items-center justify-center">
            <Icon name="audio" size={32} />
          </div>
          <div class="font-medium truncate">{node.name}</div>
          {#if !isMockMode()}
            <audio src={api.getNodeContentUrl(node.id)} controls class="w-full">
              Trình duyệt không hỗ trợ phát âm thanh.
            </audio>
          {/if}
        </div>
      {:else if category === 'pdf'}
        {#if isMockMode()}
          <div class="w-full max-w-xl rounded-2xl bg-[#1E1F20] border border-white/15 p-8 text-center space-y-3">
            <Icon name="pdf" size={44} />
            <div class="text-base font-medium">{node.name}</div>
            <p class="text-xs text-white/70">
              Chế độ xem PDF nhúng trình duyệt (`&lt;iframe&gt;`) hoạt động trực tiếp với endpoint `/api/v1/nodes/{node.id}/content`.
            </p>
            <button
              type="button"
              onclick={() => onDownload(node)}
              class="px-4 py-2 rounded-xl bg-[#1A73E8] text-sm font-medium cursor-pointer"
            >
              Tải xuống PDF ({formatBytes(node.size_bytes)})
            </button>
          </div>
        {:else}
          <iframe
            title={node.name}
            src={api.getNodeContentUrl(node.id)}
            sandbox="allow-same-origin"
            class="w-full h-[80vh] max-w-5xl rounded-xl bg-white"
          ></iframe>
        {/if}
      {:else if category === 'text'}
        <div class="w-full max-w-4xl h-[78vh] rounded-2xl bg-[#1E1F20] border border-white/15 flex flex-col overflow-hidden">
          <div class="px-4 py-2.5 border-b border-white/10 flex items-center justify-between text-xs text-white/75">
            <span class="font-mono">{node.mime || 'text/plain'}</span>
            <button
              type="button"
              onclick={copyText}
              class="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white cursor-pointer flex items-center gap-1"
            >
              <Icon name="copy" size={14} />
              <span>Sao chép</span>
            </button>
          </div>
          {#if textLoading}
            <div class="p-6 text-sm text-white/70">Đang tải nội dung...</div>
          {:else if mediaError}
            <div class="p-6 text-sm text-[#F28B82]">{mediaError}</div>
          {:else}
            <pre class="flex-1 overflow-auto p-4 text-xs sm:text-sm font-mono leading-relaxed text-[#E3E3E3] whitespace-pre-wrap">{textContent}</pre>
          {/if}
        </div>
      {:else}
        <div class="w-full max-w-md rounded-2xl bg-[#1E1F20] border border-white/15 p-8 text-center space-y-4">
          <div class="w-16 h-16 mx-auto rounded-2xl bg-white/10 flex items-center justify-center">
            <Icon name="file" size={32} />
          </div>
          <div>
            <div class="text-base font-medium break-all">{node.name}</div>
            <div class="text-xs text-white/70 mt-1 tabular-nums">
              {formatBytes(node.size_bytes)} · Không hỗ trợ xem trước trực tiếp
            </div>
          </div>
          <button
            type="button"
            onclick={() => onDownload(node)}
            class="px-4 py-2.5 rounded-xl bg-[#1A73E8] hover:bg-[#1765CC] text-sm font-medium inline-flex items-center gap-2 cursor-pointer"
          >
            <Icon name="download" size={18} />
            <span>Tải xuống tệp ({formatBytes(node.size_bytes)})</span>
          </button>
        </div>
      {/if}

      {#if currentIndex < items.length - 1}
        <button
          type="button"
          onclick={next}
          aria-label="Tệp tiếp theo"
          class="absolute right-3 sm:right-5 z-10 w-11 h-11 rounded-full bg-black/50 hover:bg-black/75 flex items-center justify-center cursor-pointer"
        >
          <Icon name="chevron-right" size={26} />
        </button>
      {/if}

      {#if showInfo}
        <aside class="absolute top-4 right-4 w-72 rounded-2xl bg-[#282A2C] border border-white/15 p-4 text-xs space-y-2 shadow-2xl">
          <div class="font-semibold text-sm">Thông tin tệp</div>
          <div class="flex justify-between gap-2"><span class="text-white/60">Tên:</span><span class="truncate">{node.name}</span></div>
          <div class="flex justify-between gap-2"><span class="text-white/60">Loại MIME:</span><span class="font-mono truncate">{node.mime || '—'}</span></div>
          <div class="flex justify-between gap-2"><span class="text-white/60">Kích thước:</span><span class="tabular-nums">{formatBytes(node.size_bytes)}</span></div>
          <div class="flex justify-between gap-2"><span class="text-white/60">Node ID:</span><span class="font-mono">{node.id}</span></div>
        </aside>
      {/if}
    </div>
  </div>
{/if}
