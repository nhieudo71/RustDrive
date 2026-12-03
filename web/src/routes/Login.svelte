<script lang="ts">
  import { onDestroy } from 'svelte';
  import { ApiError, api, isMockMode } from '../lib/api/client';
  import type { User } from '../lib/api/types';
  import { themeStore, type ThemeMode } from '../lib/theme';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';

  interface Props {
    onAuthenticated: (user: User) => void;
  }

  let { onAuthenticated }: Props = $props();

  let username = $state(isMockMode() ? 'admin' : '');
  let password = $state('');
  let showPassword = $state(false);
  let remember = $state(true);
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);
  let retrySeconds = $state(0);
  let passwordEl = $state<HTMLInputElement | null>(null);
  let theme = $state<ThemeMode>(themeStore.mode);

  const unsubTheme = themeStore.subscribe((m) => (theme = m));
  let countdownTimer: ReturnType<typeof setInterval> | null = null;

  onDestroy(() => {
    unsubTheme();
    if (countdownTimer) clearInterval(countdownTimer);
  });

  function startCountdown(seconds: number) {
    if (countdownTimer) clearInterval(countdownTimer);
    retrySeconds = Math.max(1, Math.ceil(seconds));
    countdownTimer = setInterval(() => {
      if (retrySeconds > 1) {
        retrySeconds -= 1;
      } else {
        retrySeconds = 0;
        if (countdownTimer) clearInterval(countdownTimer);
      }
    }, 1000);
  }

  async function handleSubmit(e: Event) {
    e.preventDefault();
    if (loading || retrySeconds > 0) return;
    loading = true;
    errorMsg = null;
    try {
      const res = await api.login({ username: username.trim(), password });
      onAuthenticated(res.user);
    } catch (err) {
      if (err instanceof ApiError && err.status === 429) {
        startCountdown(err.retryAfterSec ?? 30);
        errorMsg = null;
      } else if (err instanceof ApiError && err.status === 401) {
        errorMsg = 'Tên đăng nhập hoặc mật khẩu không đúng';
        passwordEl?.focus();
      } else {
        errorMsg = err instanceof Error ? err.message : 'Đăng nhập thất bại';
      }
    } finally {
      loading = false;
    }
  }
</script>

<div
  class="min-h-screen flex flex-col items-center justify-center p-4"
  style="background-color: var(--color-background); color: var(--color-text-primary);"
>
  <div class="w-full flex justify-end max-w-md mb-3">
    <button
      type="button"
      onclick={() => themeStore.cycle()}
      class="px-3 py-1.5 rounded-full border text-xs font-medium flex items-center gap-1.5 cursor-pointer min-h-[36px]"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
    >
      <Icon name={theme === 'dark' ? 'moon' : theme === 'light' ? 'sun' : 'monitor'} size={15} />
      <span>{theme === 'dark' ? 'Tối' : theme === 'light' ? 'Sáng' : 'Hệ thống'}</span>
    </button>
  </div>

  <div
    class="w-full max-w-md rounded-2xl border p-6 sm:p-8 space-y-5"
    style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-2);"
  >
    <div class="flex flex-col items-center text-center gap-2">
      <Logo size={36} />
      <p class="text-sm" style="color: var(--color-text-secondary);">
        Đăng nhập vào kho lưu trữ cá nhân
      </p>
    </div>

    {#if retrySeconds > 0}
      <div
        role="alert"
        aria-live="polite"
        class="px-3.5 py-2.5 rounded-xl border text-sm flex items-start gap-2.5"
        style="background-color: var(--status-warn-bg); border-color: var(--status-warn-border); color: var(--status-warn);"
      >
        <Icon name="warning" size={18} />
        <span class="tabular-nums">
          Quá nhiều lần thử sai. Vui lòng chờ <strong>{retrySeconds}</strong> giây trước khi thử lại.
        </span>
      </div>
    {:else if errorMsg}
      <div
        role="alert"
        class="px-3.5 py-2.5 rounded-xl border text-sm"
        style="background-color: var(--status-danger-bg); border-color: var(--status-danger-border); color: var(--status-danger);"
      >
        {errorMsg}
      </div>
    {/if}

    <form onsubmit={handleSubmit} class="space-y-4">
      <div class="space-y-1.5">
        <label for="login-user" class="text-xs font-medium block" style="color: var(--color-text-secondary);">
          Tên đăng nhập
        </label>
        <input
          id="login-user"
          type="text"
          bind:value={username}
          autocomplete="username"
          required
          class="w-full px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
          style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
        />
      </div>

      <div class="space-y-1.5">
        <label for="login-pass" class="text-xs font-medium block" style="color: var(--color-text-secondary);">
          Mật khẩu
        </label>
        <div class="relative">
          <input
            bind:this={passwordEl}
            id="login-pass"
            type={showPassword ? 'text' : 'password'}
            bind:value={password}
            autocomplete="current-password"
            required
            class="w-full px-3.5 py-2.5 pr-11 rounded-xl border text-sm min-h-[44px]"
            style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
          />
          <button
            type="button"
            onclick={() => (showPassword = !showPassword)}
            aria-label={showPassword ? 'Ẩn mật khẩu' : 'Hiện mật khẩu'}
            class="absolute right-1.5 top-1/2 -translate-y-1/2 p-2 rounded-full cursor-pointer min-w-[36px] min-h-[36px] flex items-center justify-center"
            style="color: var(--color-text-secondary);"
          >
            <Icon name={showPassword ? 'eye-off' : 'eye'} size={18} />
          </button>
        </div>
      </div>

      <label class="flex items-center gap-2.5 text-sm cursor-pointer">
        <input type="checkbox" bind:checked={remember} class="w-4 h-4 accent-[var(--color-primary)]" />
        <span>Duy trì đăng nhập</span>
      </label>

      <button
        type="submit"
        disabled={loading || retrySeconds > 0}
        class="w-full py-2.5 px-4 rounded-xl text-sm font-medium cursor-pointer min-h-[44px] disabled:opacity-50"
        style="background-color: var(--color-primary); color: var(--color-on-primary);"
      >
        {loading ? 'Đang xác thực...' : retrySeconds > 0 ? `Chờ ${retrySeconds}s...` : 'Đăng nhập'}
      </button>
    </form>

    {#if isMockMode()}
      <p class="text-xs text-center pt-2 border-t" style="border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
        Chế độ Mock: nhập tên <code class="font-mono">admin</code> và mật khẩu bất kỳ để vào Drive.
      </p>
    {/if}
  </div>
</div>
