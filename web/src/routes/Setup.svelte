<script lang="ts">
  import { ApiError, api } from '../lib/api/client';
  import type { User } from '../lib/api/types';
  import { evaluatePasswordStrength } from '../lib/format';
  import { themeStore, type ThemeMode } from '../lib/theme';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';

  interface Props {
    onAuthenticated: (user: User) => void;
    onAlreadySetup: () => void;
  }

  let { onAuthenticated, onAlreadySetup }: Props = $props();

  let username = $state('admin');
  let password = $state('');
  let confirmPassword = $state('');
  let showPassword = $state(false);
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);
  let theme = $state<ThemeMode>(themeStore.mode);

  const unsubTheme = themeStore.subscribe((m) => (theme = m));
  import { onDestroy } from 'svelte';
  onDestroy(unsubTheme);

  let usernameValid = $derived(/^[a-z0-9_-]{3,32}$/.test(username.trim()));
  let strength = $derived(evaluatePasswordStrength(password));
  let passwordsMatch = $derived(password.length >= 10 && password === confirmPassword);
  let canSubmit = $derived(usernameValid && passwordsMatch && !loading);

  async function handleSubmit(e: Event) {
    e.preventDefault();
    if (!canSubmit) return;
    loading = true;
    errorMsg = null;
    try {
      const res = await api.setupAdmin({ username: username.trim(), password });
      toastStore.show('Đã khởi tạo tài khoản quản trị RustDrive', { tone: 'ok' });
      onAuthenticated(res.user);
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) {
        toastStore.show('Hệ thống đã được thiết lập trước đó. Chuyển sang đăng nhập.', { tone: 'info' });
        onAlreadySetup();
        return;
      }
      errorMsg = err instanceof Error ? err.message : 'Không thể khởi tạo hệ thống';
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
      <Logo compact size={48} />
      <h1 class="text-xl font-semibold mt-1">Thiết lập RustDrive NAS</h1>
      <p class="text-sm" style="color: var(--color-text-secondary);">
        Tạo tài khoản quản trị viên đầu tiên để bắt đầu sử dụng
      </p>
    </div>

    {#if errorMsg}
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
        <label for="setup-username" class="text-xs font-medium block" style="color: var(--color-text-secondary);">
          Tên đăng nhập (Admin)
        </label>
        <input
          id="setup-username"
          type="text"
          bind:value={username}
          autocomplete="username"
          required
          class="w-full px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
          style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
        />
        {#if username && !usernameValid}
          <p class="text-xs" style="color: var(--status-danger);">
            Chỉ gồm chữ thường a-z, số 0-9, `_` hoặc `-` (3–32 ký tự).
          </p>
        {/if}
      </div>

      <div class="space-y-1.5">
        <label for="setup-password" class="text-xs font-medium block" style="color: var(--color-text-secondary);">
          Mật khẩu (tối thiểu 10 ký tự)
        </label>
        <div class="relative">
          <input
            id="setup-password"
            type={showPassword ? 'text' : 'password'}
            bind:value={password}
            autocomplete="new-password"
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

        <div class="space-y-1" aria-live="polite">
          <div class="grid grid-cols-5 gap-1">
            {#each [1, 2, 3, 4, 5] as bar}
              <div
                class="h-1.5 rounded-full"
                style="background-color: {bar <= strength.score
                  ? strength.tone === 'ok'
                    ? 'var(--status-ok)'
                    : strength.tone === 'warn'
                      ? 'var(--status-warn)'
                      : 'var(--status-danger)'
                  : 'var(--color-surface-container-highest)'};"
              ></div>
            {/each}
          </div>
          <p class="text-xs" style="color: var(--color-text-secondary);">
            Độ mạnh: {strength.label}
          </p>
        </div>
      </div>

      <div class="space-y-1.5">
        <label for="setup-confirm" class="text-xs font-medium block" style="color: var(--color-text-secondary);">
          Xác nhận mật khẩu
        </label>
        <input
          id="setup-confirm"
          type={showPassword ? 'text' : 'password'}
          bind:value={confirmPassword}
          autocomplete="new-password"
          required
          class="w-full px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
          style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
        />
        {#if confirmPassword && password !== confirmPassword}
          <p class="text-xs" style="color: var(--status-danger);">Mật khẩu xác nhận chưa khớp.</p>
        {/if}
      </div>

      <div
        class="p-3 rounded-xl border text-xs space-y-1"
        style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
      >
        <div class="font-semibold" style="color: var(--color-text-primary);">Phân tầng lưu trữ tối ưu</div>
        <div>• <strong>SSD (/):</strong> DB SQLite WAL + FTS5, Thumbnail cache, tmp/</div>
        <div>• <strong>HDD (/mnt/data):</strong> Lưu trữ blob tệp tin dung lượng lớn</div>
      </div>

      <button
        type="submit"
        disabled={!canSubmit}
        class="w-full py-2.5 px-4 rounded-xl text-sm font-medium cursor-pointer min-h-[44px] disabled:opacity-50"
        style="background-color: var(--color-primary); color: var(--color-on-primary);"
      >
        {loading ? 'Đang băm khóa Argon2id...' : 'Khởi tạo hệ thống NAS'}
      </button>
    </form>
  </div>

  <p class="mt-4 text-xs" style="color: var(--color-text-secondary);">
    RustDrive v1.0 · Tối ưu cho phần cứng Intel x86_64
  </p>
</div>
