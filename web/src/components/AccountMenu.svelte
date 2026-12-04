<script lang="ts">
  import { onDestroy } from 'svelte';
  import { accountsStore, type RememberedAccount } from '../lib/accounts';
  import { ApiError, api, isMockMode } from '../lib/api/client';
  import type { StorageQuota, User } from '../lib/api/types';
  import { formatBytes, getUsagePctTone } from '../lib/format';
  import Icon from './Icon.svelte';

  interface Props {
    user: User;
    quota: StorageQuota | null;
    open: boolean;
    onClose: () => void;
    onNavigate: (path: string) => void;
    onLogout: () => void;
    onLogoutAll: () => void;
    onSwitchSuccess: (user: User) => void;
  }

  let {
    user,
    quota,
    open,
    onClose,
    onNavigate,
    onLogout,
    onLogoutAll,
    onSwitchSuccess,
  }: Props = $props();

  let accounts = $state<RememberedAccount[]>(accountsStore.items);
  let switchExpanded = $state(true);

  let switchModalOpen = $state(false);
  let switchUsername = $state('');
  let switchPassword = $state('');
  let showSwitchPass = $state(false);
  let switching = $state(false);
  let switchError = $state<string | null>(null);
  let retrySeconds = $state(0);
  let retryTimer: ReturnType<typeof setInterval> | null = null;

  const unsubAccounts = accountsStore.subscribe((list) => {
    accounts = list;
  });

  onDestroy(() => {
    unsubAccounts();
    if (retryTimer) clearInterval(retryTimer);
  });

  let otherAccounts = $derived(accounts.filter((a) => a.username !== user.username));

  let usedBytes = $derived(quota?.used_bytes ?? user.used_bytes);
  let quotaBytes = $derived(quota?.quota_bytes ?? user.quota_bytes);
  let usagePct = $derived(
    quotaBytes > 0 ? Math.min(100, Math.round((usedBytes / quotaBytes) * 1000) / 10) : 0
  );
  let barTone = $derived(getUsagePctTone(usagePct));

  function openSwitchModal(presetUsername = '') {
    switchUsername = presetUsername;
    switchPassword = '';
    showSwitchPass = false;
    switchError = null;
    switchModalOpen = true;
    onClose();
  }

  function startCountdown(seconds: number) {
    if (retryTimer) clearInterval(retryTimer);
    retrySeconds = Math.max(1, Math.ceil(seconds));
    retryTimer = setInterval(() => {
      if (retrySeconds > 1) retrySeconds -= 1;
      else {
        retrySeconds = 0;
        if (retryTimer) clearInterval(retryTimer);
      }
    }, 1000);
  }

  async function handleQuickSwitch(e: Event) {
    e.preventDefault();
    if (switching || retrySeconds > 0) return;
    const uname = switchUsername.trim();
    if (!uname || !switchPassword) return;
    switching = true;
    switchError = null;
    try {
      const res = await api.login({ username: uname, password: switchPassword });
      accountsStore.remember(res.user);
      switchModalOpen = false;
      switchPassword = '';
      onSwitchSuccess(res.user);
    } catch (err) {
      if (err instanceof ApiError && err.status === 429) {
        startCountdown(err.retryAfterSec ?? 30);
        switchError = null;
      } else if (err instanceof ApiError && err.status === 401) {
        switchError = 'Tên đăng nhập hoặc mật khẩu không đúng';
      } else {
        switchError = err instanceof Error ? err.message : 'Chuyển tài khoản thất bại';
      }
    } finally {
      switching = false;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      if (switchModalOpen) switchModalOpen = false;
      else if (open) onClose();
    }
  }}
/>

{#if open}
  <!-- Backdrop (scrim on mobile, transparent click-away on desktop) -->
  <div
    class="fixed inset-0 bg-black/35 sm:bg-transparent"
    style="z-index: var(--z-dropdown);"
    onclick={onClose}
    aria-hidden="true"
  ></div>

  <!-- Mobile Bottom Sheet (< 640px) / Desktop Dropdown Card (>= 640px) -->
  <div
    role="menu"
    aria-label="Menu tài khoản"
    class="
      fixed inset-x-0 bottom-0 rounded-t-3xl border-t p-3 pb-[max(1rem,env(safe-area-inset-bottom))] max-h-[85vh] overflow-y-auto
      sm:absolute sm:inset-x-auto sm:bottom-auto sm:right-0 sm:top-full sm:mt-2 sm:w-80 sm:rounded-2xl sm:border sm:p-2.5 sm:max-h-[calc(100vh-5rem)]
    "
    style="
      z-index: var(--z-dropdown);
      background-color: var(--color-surface);
      border-color: var(--color-border-subtle);
      box-shadow: var(--shadow-5);
    "
  >
    <!-- Mobile drag handle -->
    <div class="sm:hidden flex justify-center pb-2">
      <div class="w-10 h-1 rounded-full" style="background-color: var(--color-border);"></div>
    </div>

    <!-- Active User Card -->
    <div
      class="rounded-2xl p-3 space-y-2.5"
      style="background-color: var(--color-surface-container);"
    >
      <div class="flex items-center gap-3 min-w-0">
        <div
          class="w-11 h-11 rounded-full font-semibold text-sm uppercase flex items-center justify-center shrink-0"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          {user.username.slice(0, 2)}
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-1.5 flex-wrap">
            <span class="text-sm font-semibold truncate">{user.username}</span>
            <span
              class="px-1.5 py-0.5 rounded-md text-[10px] font-semibold uppercase"
              style={user.role === 'admin'
                ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                : 'background-color: var(--color-surface-container-highest); color: var(--color-text-secondary);'}
            >
              {user.role}
            </span>
            {#if isMockMode()}
              <span class="px-1.5 py-0.5 rounded-md bg-amber-500/15 text-amber-600 dark:text-amber-300 text-[10px] font-medium">
                Mock
              </span>
            {/if}
          </div>
          <div class="text-xs tabular-nums mt-0.5" style="color: var(--color-text-secondary);">
            {#if quotaBytes > 0}
              {formatBytes(usedBytes)} / {formatBytes(quotaBytes, 0)} ({Math.round(usagePct)}%)
            {:else}
              {formatBytes(usedBytes)} · Không giới hạn
            {/if}
          </div>
        </div>
      </div>

      <!-- Mini Quota Bar -->
      <div
        class="w-full h-1.5 rounded-full overflow-hidden"
        style="background-color: var(--color-surface-container-highest);"
      >
        <div
          class="h-full rounded-full transition-all"
          style="
            width: {quotaBytes > 0 ? usagePct : 12}%;
            background-color: {barTone === 'danger'
              ? 'var(--status-danger)'
              : barTone === 'warn'
                ? 'var(--status-warn)'
                : 'var(--color-primary)'};
          "
        ></div>
      </div>
    </div>

    <!-- Primary Account Actions -->
    <div class="mt-2 space-y-0.5">
      <button
        type="button"
        role="menuitem"
        onclick={() => {
          onClose();
          onNavigate('/account');
        }}
        class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-h-[44px]"
      >
        <Icon name="user" size={18} />
        <span>Quản lý tài khoản RustDrive</span>
      </button>

      {#if user.role === 'admin'}
        <button
          type="button"
          role="menuitem"
          onclick={() => {
            onClose();
            onNavigate('/admin/users');
          }}
          class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-h-[44px]"
        >
          <Icon name="users" size={18} />
          <span>Quản trị người dùng &amp; Quota</span>
        </button>
      {/if}
    </div>

    <!-- Account Switcher Section -->
    <div class="mt-2 pt-2 border-t" style="border-color: var(--color-border-subtle);">
      <button
        type="button"
        onclick={() => (switchExpanded = !switchExpanded)}
        aria-expanded={switchExpanded}
        class="w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs font-semibold uppercase tracking-wider cursor-pointer hover:bg-black/5 dark:hover:bg-white/5"
        style="color: var(--color-text-secondary);"
      >
        <span class="flex items-center gap-2">
          <Icon name="switch" size={15} />
          <span>Chuyển đổi tài khoản</span>
        </span>
        <Icon name={switchExpanded ? 'chevron-down' : 'chevron-right'} size={16} />
      </button>

      {#if switchExpanded}
        <div class="mt-1 space-y-1">
          {#each otherAccounts as acc (acc.username)}
            <div class="flex items-center gap-1 rounded-xl hover:bg-black/5 dark:hover:bg-white/5 pr-1">
              <button
                type="button"
                role="menuitem"
                onclick={() => openSwitchModal(acc.username)}
                class="flex-1 flex items-center gap-2.5 px-3 py-2 text-left cursor-pointer min-h-[44px] min-w-0"
              >
                <div
                  class="w-8 h-8 rounded-full text-xs font-semibold uppercase flex items-center justify-center shrink-0"
                  style="background-color: var(--color-surface-container-highest); color: var(--color-text-primary);"
                >
                  {acc.username.slice(0, 2)}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-sm font-medium truncate">{acc.username}</div>
                  <div class="text-[11px] uppercase" style="color: var(--color-text-secondary);">
                    {acc.role} · Chạm để chuyển
                  </div>
                </div>
              </button>
              <button
                type="button"
                onclick={() => accountsStore.remove(acc.username)}
                aria-label="Xóa tài khoản đã nhớ {acc.username}"
                class="p-2 rounded-full cursor-pointer hover:bg-black/10 dark:hover:bg-white/10 min-w-[36px] min-h-[36px] flex items-center justify-center"
                style="color: var(--color-text-secondary);"
              >
                <Icon name="close" size={14} />
              </button>
            </div>
          {/each}

          <button
            type="button"
            role="menuitem"
            onclick={() => openSwitchModal('')}
            class="w-full flex items-center gap-2.5 px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-h-[44px]"
            style="color: var(--color-primary);"
          >
            <Icon name="plus" size={18} />
            <span>Thêm tài khoản khác</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Sign Out Actions -->
    <div class="mt-2 pt-2 border-t space-y-0.5" style="border-color: var(--color-border-subtle);">
      <button
        type="button"
        role="menuitem"
        onclick={onLogout}
        class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-h-[44px]"
        style="color: var(--status-danger);"
      >
        <Icon name="logout" size={18} />
        <span>Đăng xuất</span>
      </button>

      <button
        type="button"
        role="menuitem"
        onclick={onLogoutAll}
        class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-h-[40px]"
        style="color: var(--color-text-secondary);"
      >
        <Icon name="shield" size={16} />
        <span>Đăng xuất tất cả thiết bị</span>
      </button>
    </div>
  </div>
{/if}

<!-- Quick-Switch Login Modal -->
{#if switchModalOpen}
  <div
    class="fixed inset-0 flex items-end sm:items-center justify-center p-0 sm:p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Chuyển đổi tài khoản"
  >
    <form
      onsubmit={handleQuickSwitch}
      class="w-full sm:max-w-sm rounded-t-3xl sm:rounded-2xl border p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <Icon name="switch" size={20} />
          <h2 class="text-base font-semibold">Chuyển đổi tài khoản</h2>
        </div>
        <button
          type="button"
          onclick={() => (switchModalOpen = false)}
          aria-label="Đóng"
          class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[40px] min-h-[40px] flex items-center justify-center"
        >
          <Icon name="close" size={18} />
        </button>
      </div>

      {#if retrySeconds > 0}
        <div
          role="alert"
          class="px-3 py-2.5 rounded-xl border text-xs tabular-nums"
          style="background-color: var(--status-warn-bg); border-color: var(--status-warn-border); color: var(--status-warn);"
        >
          Quá nhiều lần thử sai. Vui lòng chờ <strong>{retrySeconds}s</strong>.
        </div>
      {:else if switchError}
        <div
          role="alert"
          class="px-3 py-2.5 rounded-xl border text-xs"
          style="background-color: var(--status-danger-bg); border-color: var(--status-danger-border); color: var(--status-danger);"
        >
          {switchError}
        </div>
      {/if}

      <div class="space-y-3">
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Tên đăng nhập</span>
          <input
            type="text"
            bind:value={switchUsername}
            autocomplete="username"
            required
            class="w-full px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
            style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
          />
        </label>

        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Mật khẩu</span>
          <div class="relative">
            <input
              type={showSwitchPass ? 'text' : 'password'}
              bind:value={switchPassword}
              autocomplete="current-password"
              required
              class="w-full px-3.5 py-2.5 pr-11 rounded-xl border text-sm min-h-[44px]"
              style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
            />
            <button
              type="button"
              onclick={() => (showSwitchPass = !showSwitchPass)}
              aria-label={showSwitchPass ? 'Ẩn mật khẩu' : 'Hiện mật khẩu'}
              class="absolute right-1 top-1/2 -translate-y-1/2 p-2 rounded-full cursor-pointer min-w-[38px] min-h-[38px] flex items-center justify-center"
              style="color: var(--color-text-secondary);"
            >
              <Icon name={showSwitchPass ? 'eye-off' : 'eye'} size={18} />
            </button>
          </div>
        </label>
      </div>

      <div class="flex justify-end gap-2 pt-1">
        <button
          type="button"
          onclick={() => (switchModalOpen = false)}
          class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px]"
          style="color: var(--color-text-secondary);"
        >
          Hủy
        </button>
        <button
          type="submit"
          disabled={switching || retrySeconds > 0}
          class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px] disabled:opacity-50"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          {switching ? 'Đang chuyển...' : 'Đăng nhập'}
        </button>
      </div>
    </form>
  </div>
{/if}
