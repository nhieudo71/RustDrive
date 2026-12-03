<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { PairInitResponse } from '../lib/api/types';
  import { formatCountdownMmSs } from '../lib/format';
  import Icon from './Icon.svelte';

  interface Props {
    onClose: () => void;
    onPaired?: () => void;
  }

  let { onClose }: Props = $props();

  let loading = $state(true);
  let errorMsg = $state<string | null>(null);
  let pairInfo = $state<PairInitResponse | null>(null);
  let qrDataUrl = $state<string>('');
  let secondsLeft = $state(300);
  let timer: ReturnType<typeof setInterval> | null = null;

  async function initPairing() {
    loading = true;
    errorMsg = null;
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
    try {
      const [info, QRCode] = await Promise.all([
        api.initDevicePairing(),
        import('qrcode'),
      ]);
      pairInfo = info;
      secondsLeft = info.ttl_seconds || 300;
      qrDataUrl = await QRCode.toDataURL(info.qr_payload, {
        margin: 1,
        width: 220,
        color: {
          dark: '#1F1F1F',
          light: '#FFFFFF',
        },
      });

      timer = setInterval(() => {
        if (secondsLeft > 0) {
          secondsLeft -= 1;
        } else if (timer) {
          clearInterval(timer);
          timer = null;
        }
      }, 1000);
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : 'Không thể tạo mã QR ghép thiết bị';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void initPairing();
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
  });
</script>

<div
  class="fixed inset-0 flex items-center justify-center p-4"
  style="background-color: var(--color-scrim); z-index: var(--z-modal);"
  role="dialog"
  aria-modal="true"
  aria-labelledby="qr-modal-title"
>
  <div
    class="w-full max-w-md rounded-2xl border overflow-hidden"
    style="
      background-color: var(--color-surface);
      border-color: var(--color-border-subtle);
      box-shadow: var(--shadow-5);
    "
  >
    <header
      class="px-5 py-4 border-b flex items-center justify-between"
      style="border-color: var(--color-border-subtle);"
    >
      <div class="flex items-center gap-2">
        <span style="color: var(--color-primary);">
          <Icon name="qr" size={20} />
        </span>
        <h2 id="qr-modal-title" class="text-base font-semibold">
          Ghép thiết bị Android bằng mã QR
        </h2>
      </div>
      <button
        type="button"
        onclick={onClose}
        aria-label="Đóng mã QR"
        class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[40px] min-h-[40px] flex items-center justify-center"
        style="color: var(--color-text-secondary);"
      >
        <Icon name="close" size={20} />
      </button>
    </header>

    <div class="p-6 flex flex-col items-center text-center space-y-4">
      {#if loading}
        <div class="w-56 h-56 rounded-2xl flex items-center justify-center text-sm" style="background-color: var(--color-surface-container); color: var(--color-text-secondary);">
          Đang tạo mã QR một lần...
        </div>
      {:else if errorMsg}
        <div class="p-4 rounded-xl border text-sm" style="background-color: var(--status-danger-bg); border-color: var(--status-danger-border); color: var(--status-danger);">
          {errorMsg}
        </div>
        <button
          type="button"
          onclick={initPairing}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          Thử lại
        </button>
      {:else if pairInfo}
        <div class="relative p-3 bg-white rounded-2xl border" style="border-color: var(--color-border);">
          <img
            src={qrDataUrl}
            alt="Mã QR ghép thiết bị"
            width="220"
            height="220"
            class="w-[220px] h-[220px] block {secondsLeft <= 0 ? 'blur-sm opacity-40' : ''}"
          />
          {#if secondsLeft <= 0}
            <div class="absolute inset-0 flex flex-col items-center justify-center gap-2 p-4">
              <span class="px-3 py-1 rounded-full text-xs font-semibold bg-black/80 text-white">
                Mã QR đã hết hạn
              </span>
              <button
                type="button"
                onclick={initPairing}
                class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer shadow"
                style="background-color: var(--color-primary); color: var(--color-on-primary);"
              >
                Tạo mã QR mới
              </button>
            </div>
          {/if}
        </div>

        <div class="space-y-1.5">
          <div class="text-sm font-medium tabular-nums" style="color: {secondsLeft <= 30 ? 'var(--status-danger)' : 'var(--color-text-primary)'};">
            {#if secondsLeft > 0}
              Mã dùng 1 lần · Hết hạn sau {formatCountdownMmSs(secondsLeft)}
            {:else}
              Mã đã hết hạn (00:00)
            {/if}
          </div>
          <p class="text-xs leading-relaxed" style="color: var(--color-text-secondary);">
            Mở ứng dụng <strong>RustDrive Android</strong> → quét mã QR để cấu hình tự động LAN, Tailscale, Quick Tunnel và token thiết bị.
          </p>
        </div>
      {/if}
    </div>

    <footer
      class="px-5 py-3 border-t flex justify-end gap-2"
      style="background-color: var(--color-surface-low); border-color: var(--color-border-subtle);"
    >
      <button
        type="button"
        onclick={initPairing}
        disabled={loading}
        class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px]"
        style="color: var(--color-primary);"
      >
        Làm mới mã
      </button>
      <button
        type="button"
        onclick={onClose}
        class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px]"
        style="background-color: var(--color-surface-container-high); color: var(--color-text-primary);"
      >
        Đóng
      </button>
    </footer>
  </div>
</div>
