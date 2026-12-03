<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { ApiError, api, isMockMode } from '../lib/api/client';
  import type { PublicShareInfo } from '../lib/api/types';
  import { formatBytes, formatDateTime, getPreviewCategory } from '../lib/format';
  import { themeStore, type ThemeMode } from '../lib/theme';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';

  interface Props {
    token: string;
  }

  let { token }: Props = $props();

  let info = $state<PublicShareInfo | null>(null);
  let loading = $state(true);
  let locked = $state(false);
  let password = $state('');
  let unlockedPassword = $state<string | undefined>(undefined);
  let errorMsg = $state<string | null>(null);
  let expiredOrMissing = $state(false);
  let retrySeconds = $state(0);
  let theme = $state<ThemeMode>(themeStore.mode);

  const unsubTheme = themeStore.subscribe((m) => (theme = m));
  let timer: ReturnType<typeof setInterval> | null = null;

  function startCountdown(sec: number) {
    if (timer) clearInterval(timer);
    retrySeconds = Math.max(1, Math.ceil(sec));
    timer = setInterval(() => {
      if (retrySeconds > 1) retrySeconds--;
      else {
        retrySeconds = 0;
        if (timer) clearInterval(timer);
      }
    }, 1000);
  }

  async function loadShare(pwd?: string) {
    loading = true;
    errorMsg = null;
    expiredOrMissing = false;
    try {
      const res = await api.getPublicShareInfo(token, pwd);
      info = res;
      locked = false;
      unlockedPassword = pwd;
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 401 || err.status === 403) {
          locked = true;
          errorMsg = pwd ? 'Mật khẩu không đúng. Vui lòng thử lại.' : null;
        } else if (err.status === 429) {
          locked = true;
          startCountdown(err.retryAfterSec ?? 30);
        } else if (err.status === 404 || err.status === 410) {
          expiredOrMissing = true;
          errorMsg = 'Liên kết chia sẻ đã hết hạn hoặc bị chủ sở hữu thu hồi.';
        } else {
          errorMsg = err.message;
        }
      } else {
        expiredOrMissing = true;
        errorMsg = err instanceof Error ? err.message : 'Không tải được liên kết chia sẻ';
      }
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadShare();
  });

  onDestroy(() => {
    unsubTheme();
    if (timer) clearInterval(timer);
  });

  async function handleUnlock(e: Event) {
    e.preventDefault();
    if (!password || retrySeconds > 0) return;
    await loadShare(password);
  }

  async function handleDownload() {
    if (!info) return;
    await api.downloadPublicShare(token, info.node_name, unlockedPassword);
  }

  let category = $derived(info ? getPreviewCategory(info.mime, info.node_name) : 'other');
</script>

<div class="min-h-screen flex flex-col" style="background-color: var(--color-background); color: var(--color-text-primary);">
  <header
    class="h-16 px-4 sm:px-6 border-b flex items-center justify-between gap-3"
    style="background-color: var(--color-surface); border-color: var(--color-border-subtle);"
  >
    <div class="flex items-center gap-3">
      <Logo size={30} />
      <span class="hidden sm:inline text-xs px-2.5 py-1 rounded-full" style="background-color: var(--color-surface-container); color: var(--color-text-secondary);">
        Chia sẻ công khai · Không cần đăng nhập
      </span>
    </div>
    <button
      type="button"
      onclick={() => themeStore.cycle()}
      aria-label="Chuyển giao diện Sáng/Tối"
      class="p-2 rounded-full border cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
      style="border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
    >
      <Icon name={theme === 'dark' ? 'moon' : theme === 'light' ? 'sun' : 'monitor'} size={18} />
    </button>
  </header>

  <main class="flex-1 flex items-center justify-center p-4 sm:p-8">
    <div
      class="w-full max-w-3xl rounded-2xl border overflow-hidden"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-2);"
    >
      {#if loading}
        <div class="p-10 text-center text-sm" style="color: var(--color-text-secondary);">
          Đang kiểm tra liên kết chia sẻ...
        </div>
      {:else if expiredOrMissing}
        <div class="p-10 text-center space-y-3">
          <div class="w-14 h-14 mx-auto rounded-2xl flex items-center justify-center" style="background-color: var(--status-danger-bg); color: var(--status-danger);">
            <Icon name="warning" size={28} />
          </div>
          <h1 class="text-lg font-semibold">Liên kết không khả dụng</h1>
          <p class="text-sm" style="color: var(--color-text-secondary);">
            {errorMsg || 'Liên kết chia sẻ đã hết hạn hoặc bị chủ sở hữu thu hồi.'}
          </p>
        </div>
      {:else if locked}
        <div class="p-8 sm:p-10 text-center max-w-md mx-auto space-y-4">
          <div class="w-14 h-14 mx-auto rounded-2xl flex items-center justify-center" style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);">
            <Icon name="lock" size={26} />
          </div>
          <h1 class="text-lg font-semibold">Liên kết được bảo vệ bằng mật khẩu</h1>
          {#if retrySeconds > 0}
            <p class="text-sm tabular-nums" style="color: var(--status-warn);">
              Thử sai quá nhiều lần. Vui lòng chờ {retrySeconds} giây.
            </p>
          {:else if errorMsg}
            <p class="text-sm" style="color: var(--status-danger);">{errorMsg}</p>
          {/if}
          <form onsubmit={handleUnlock} class="flex flex-col sm:flex-row gap-2">
            <input
              type="password"
              bind:value={password}
              placeholder="Nhập mật khẩu..."
              required
              class="flex-1 px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
              style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
            />
            <button
              type="submit"
              disabled={retrySeconds > 0}
              class="px-5 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px] disabled:opacity-50"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              Mở khóa
            </button>
          </form>
        </div>
      {:else if info}
        <div
          class="px-5 py-4 border-b flex flex-wrap items-center justify-between gap-3"
          style="background-color: var(--color-surface-low); border-color: var(--color-border-subtle);"
        >
          <div class="min-w-0">
            <h1 class="text-base font-semibold truncate">{info.node_name}</h1>
            <p class="text-xs tabular-nums" style="color: var(--color-text-secondary);">
              {info.node_kind === 'folder' ? 'Thư mục (.zip)' : formatBytes(info.size_bytes)}
              {#if info.expires_at}
                · Hết hạn: {formatDateTime(info.expires_at)}
              {/if}
            </p>
          </div>

          {#if info.allow_download}
            <button
              type="button"
              onclick={handleDownload}
              class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer inline-flex items-center gap-2 min-h-[42px]"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              <Icon name="download" size={18} />
              <span>Tải xuống tệp</span>
            </button>
          {/if}
        </div>

        <div class="p-6 flex items-center justify-center min-h-[260px]">
          {#if !isMockMode() && category === 'image' && !info.requires_password}
            <img
              src={`/api/v1/s/${encodeURIComponent(token)}?download=true`}
              alt={info.node_name}
              class="max-h-[60vh] rounded-xl object-contain"
            />
          {:else if !isMockMode() && category === 'video' && !info.requires_password}
            <!-- svelte-ignore a11y_media_has_caption -->
            <video
              src={`/api/v1/s/${encodeURIComponent(token)}?download=true`}
              controls
              class="max-h-[60vh] w-full rounded-xl bg-black"
            ></video>
          {:else}
            <div class="text-center space-y-3 py-6">
              <div class="w-16 h-16 mx-auto rounded-2xl flex items-center justify-center" style="background-color: var(--color-surface-container); color: var(--color-primary);">
                <Icon name={category === 'pdf' ? 'pdf' : 'file'} size={34} />
              </div>
              <p class="text-sm" style="color: var(--color-text-secondary);">
                {info.allow_download
                  ? 'Nhấn "Tải xuống tệp" ở góc trên để lưu về thiết bị.'
                  : 'Chủ sở hữu chỉ cho phép xem thông tin liên kết này.'}
              </p>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </main>
</div>
