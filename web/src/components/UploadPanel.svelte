<script lang="ts">
  import { onDestroy } from 'svelte';
  import { formatBytes, formatDuration, formatSpeed } from '../lib/format';
  import { uploadManager, type UploadTask } from '../lib/uploader';
  import Icon from './Icon.svelte';

  interface Props {
    onNavigateTrash?: () => void;
  }

  let { onNavigateTrash }: Props = $props();

  let tasks = $state<UploadTask[]>([]);
  let minimized = $state(false);
  const unsub = uploadManager.subscribe((next) => {
    tasks = next;
  });
  onDestroy(unsub);

  let activeCount = $derived(
    tasks.filter((t) => t.status === 'uploading' || t.status === 'queued').length
  );
  let hasQuotaError = $derived(tasks.some((t) => t.errorCode === 'HTTP_507' || t.errorMessage?.includes('dung lượng')));

  function progressPct(t: UploadTask): number {
    if (t.totalBytes === 0) return t.status === 'completed' ? 100 : 0;
    return Math.min(100, Math.round((t.offset / t.totalBytes) * 100));
  }
</script>

{#if tasks.length > 0}
  <section
    aria-label="Hàng đợi tải lên"
    class="fixed bottom-20 md:bottom-4 right-4 w-[calc(100vw-2rem)] sm:w-96 rounded-2xl border overflow-hidden"
    style="
      z-index: var(--z-sticky);
      background-color: var(--color-surface);
      border-color: var(--color-border-subtle);
      box-shadow: var(--shadow-4);
    "
  >
    <header
      class="flex items-center justify-between px-4 py-2.5 border-b"
      style="
        background-color: var(--color-surface-container);
        border-color: var(--color-border-subtle);
      "
    >
      <div class="flex items-center gap-2 min-w-0">
        <Icon name="upload" size={18} />
        <span class="text-sm font-medium truncate" style="color: var(--color-text-primary);">
          {#if activeCount > 0}
            Đang tải lên ({activeCount} tệp)
          {:else}
            Tải lên ({tasks.length} mục)
          {/if}
        </span>
      </div>
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (minimized = !minimized)}
          aria-label={minimized ? 'Mở rộng bảng tải lên' : 'Thu gọn bảng tải lên'}
          class="p-1.5 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[32px] min-h-[32px] flex items-center justify-center"
          style="color: var(--color-text-secondary);"
        >
          <Icon name={minimized ? 'chevron-left' : 'chevron-down'} size={18} />
        </button>
        {#if activeCount === 0}
          <button
            type="button"
            onclick={() => uploadManager.clearCompleted()}
            aria-label="Đóng danh sách đã xong"
            class="p-1.5 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[32px] min-h-[32px] flex items-center justify-center"
            style="color: var(--color-text-secondary);"
          >
            <Icon name="close" size={16} />
          </button>
        {/if}
      </div>
    </header>

    {#if !minimized}
      {#if hasQuotaError && onNavigateTrash}
        <div
          class="px-4 py-2 flex items-center justify-between gap-2 text-xs border-b"
          style="
            background-color: var(--status-danger-bg);
            color: var(--status-danger);
            border-color: var(--status-danger-border);
          "
        >
          <span>Hết dung lượng lưu trữ khả dụng</span>
          <button
            type="button"
            onclick={onNavigateTrash}
            class="px-2 py-1 rounded font-medium underline cursor-pointer"
          >
            Dọn thùng rác
          </button>
        </div>
      {/if}

      <div class="max-h-72 overflow-y-auto divide-y" style="border-color: var(--color-border-subtle);">
        {#each tasks as task (task.id)}
          {@const pct = progressPct(task)}
          <div class="px-4 py-2.5 flex items-center gap-3">
            <div class="flex-1 min-w-0">
              <div class="flex items-center justify-between gap-2">
                <span class="text-sm font-medium truncate" style="color: var(--color-text-primary);">
                  {task.file.name}
                </span>
                <span class="text-xs tabular-nums shrink-0" style="color: var(--color-text-secondary);">
                  {pct}%
                </span>
              </div>

              <div
                class="mt-1.5 w-full h-1.5 rounded-full overflow-hidden"
                style="background-color: var(--color-surface-container-highest);"
              >
                <div
                  class="h-full rounded-full transition-all"
                  style="
                    width: {pct}%;
                    background-color: {task.status === 'error'
                      ? 'var(--status-danger)'
                      : task.status === 'completed'
                        ? 'var(--status-ok)'
                        : 'var(--color-accent)'};
                  "
                ></div>
              </div>

              <div class="mt-1 flex items-center justify-between text-xs tabular-nums" style="color: var(--color-text-secondary);">
                {#if task.status === 'completed'}
                  <span style="color: var(--status-ok);">Hoàn tất · {formatBytes(task.totalBytes)}</span>
                {:else if task.status === 'error'}
                  <span class="truncate" style="color: var(--status-danger);">
                    {task.errorMessage || 'Lỗi tải lên'}
                  </span>
                {:else if task.status === 'paused'}
                  <span>Đã tạm dừng · {formatBytes(task.offset)} / {formatBytes(task.totalBytes)}</span>
                {:else if task.status === 'queued'}
                  <span>Đang chờ · {formatBytes(task.totalBytes)}</span>
                {:else}
                  <span>
                    {formatBytes(task.offset)} / {formatBytes(task.totalBytes)}
                    {#if task.speedBytesPerSec > 0}
                      · {formatSpeed(task.speedBytesPerSec)}
                    {/if}
                    {#if task.etaSeconds !== null && task.etaSeconds > 0}
                      · còn {formatDuration(task.etaSeconds)}
                    {/if}
                  </span>
                {/if}
              </div>
            </div>

            <div class="flex items-center gap-1 shrink-0">
              {#if task.status === 'uploading' || task.status === 'queued'}
                <button
                  type="button"
                  onclick={() => uploadManager.pause(task.id)}
                  aria-label="Tạm dừng {task.file.name}"
                  class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[36px] min-h-[36px] flex items-center justify-center"
                  style="color: var(--color-text-secondary);"
                >
                  <Icon name="pause" size={16} />
                </button>
              {:else if task.status === 'paused' || task.status === 'error'}
                <button
                  type="button"
                  onclick={() => uploadManager.resume(task.id)}
                  aria-label="Tiếp tục {task.file.name}"
                  class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[36px] min-h-[36px] flex items-center justify-center"
                  style="color: var(--color-primary);"
                >
                  <Icon name="play" size={16} />
                </button>
              {/if}

              {#if task.status !== 'completed'}
                <button
                  type="button"
                  onclick={() => uploadManager.cancel(task.id)}
                  aria-label="Huỷ tải lên {task.file.name}"
                  class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[36px] min-h-[36px] flex items-center justify-center"
                  style="color: var(--color-text-secondary);"
                >
                  <Icon name="close" size={16} />
                </button>
              {:else}
                <span style="color: var(--status-ok);" class="p-1.5">
                  <Icon name="check" size={18} />
                </span>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>
{/if}
