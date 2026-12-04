<script lang="ts">
  import { onMount } from 'svelte';
  import { parseUserAgentSummary, validatePasswordChange } from '../lib/accounts';
  import { api } from '../lib/api/client';
  import type { Device, SessionInfo, StorageBreakdown, User } from '../lib/api/types';
  import {
    evaluatePasswordStrength,
    formatBytes,
    formatDateTime,
    formatRelativeTime,
  } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';

  interface Props {
    currentUser: User;
  }

  let { currentUser }: Props = $props();

  let sessions = $state<SessionInfo[]>([]);
  let devices = $state<Device[]>([]);
  let breakdown = $state<StorageBreakdown | null>(null);
  let loading = $state(true);

  let currentPassword = $state('');
  let newPassword = $state('');
  let confirmPassword = $state('');
  let showCurrent = $state(false);
  let showNew = $state(false);
  let changingPassword = $state(false);
  let loggingOutOthers = $state(false);

  let strength = $derived(evaluatePasswordStrength(newPassword));

  async function loadAccountData() {
    loading = true;
    try {
      const [sess, devs, brk] = await Promise.all([
        api.listMySessions(),
        api.listMyDevices(),
        api.getStorageBreakdown(),
      ]);
      sessions = sess;
      devices = devs;
      breakdown = brk;
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được thông tin tài khoản', {
        tone: 'danger',
      });
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadAccountData();
  });

  async function handleChangePassword(e: Event) {
    e.preventDefault();
    const validationErr = validatePasswordChange(currentPassword, newPassword, confirmPassword);
    if (validationErr) {
      toastStore.show(validationErr, { tone: 'warn' });
      return;
    }
    changingPassword = true;
    try {
      await api.changePassword(currentPassword, newPassword);
      currentPassword = '';
      newPassword = '';
      confirmPassword = '';
      toastStore.show('Đã đổi mật khẩu thành công', { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Đổi mật khẩu thất bại', {
        tone: 'danger',
      });
    } finally {
      changingPassword = false;
    }
  }

  async function handleLogoutOtherDevices() {
    loggingOutOthers = true;
    try {
      const res = await api.logoutAll(true);
      sessions = await api.listMySessions();
      toastStore.show(
        res?.revoked_sessions
          ? `Đã đăng xuất khỏi ${res.revoked_sessions} thiết bị khác`
          : 'Đã đăng xuất khỏi mọi thiết bị khác',
        { tone: 'ok' }
      );
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Thao tác thất bại', { tone: 'danger' });
    } finally {
      loggingOutOthers = false;
    }
  }

  async function handleRevokeSession(session: SessionInfo) {
    if (session.is_current) return;
    try {
      await api.revokeMySession(session.session_id);
      sessions = sessions.filter((s) => s.session_id !== session.session_id);
      toastStore.show('Đã thu hồi phiên đăng nhập', { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Thu hồi phiên thất bại', {
        tone: 'danger',
      });
    }
  }

  async function handleRevokeDevice(device: Device) {
    try {
      await api.revokeMyDevice(device.id);
      devices = devices.filter((d) => d.id !== device.id);
      toastStore.show(`Đã thu hồi thiết bị "${device.name}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Thu hồi thiết bị thất bại', {
        tone: 'danger',
      });
    }
  }

  let storageSegments = $derived.by(() => {
    if (!breakdown) return [];
    const denom =
      breakdown.quota_bytes > 0
        ? Math.max(breakdown.quota_bytes, breakdown.total_used_bytes, 1)
        : Math.max(breakdown.total_used_bytes, 1);
    const cats = [
      { key: 'images', label: 'Ảnh', bytes: breakdown.images_bytes, color: '#1A73E8' },
      { key: 'videos', label: 'Video', bytes: breakdown.videos_bytes, color: '#C85A32' },
      { key: 'documents', label: 'Tài liệu', bytes: breakdown.documents_bytes, color: '#146C2E' },
      { key: 'other', label: 'Khác', bytes: breakdown.other_bytes, color: '#7C4DFF' },
      { key: 'trash', label: 'Thùng rác', bytes: breakdown.trash_bytes, color: '#945200' },
    ];
    return cats.map((c) => ({
      ...c,
      pct: Math.round((c.bytes / denom) * 1000) / 10,
    }));
  });
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header
    class="px-4 sm:px-5 py-3.5 border-b flex flex-wrap items-center justify-between gap-3"
    style="border-color: var(--color-border-subtle);"
  >
    <div class="min-w-0">
      <h1 class="text-lg font-medium truncate">Tài khoản &amp; Bảo mật</h1>
      <p class="text-xs" style="color: var(--color-text-secondary);">
        Quản lý mật khẩu, phiên đăng nhập trình duyệt, thiết bị Android và phân bổ dung lượng
      </p>
    </div>
    <button
      type="button"
      onclick={loadAccountData}
      aria-label="Làm mới thông tin tài khoản"
      class="p-2 rounded-full border cursor-pointer min-w-[44px] min-h-[44px] flex items-center justify-center shrink-0"
      style="border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
    >
      <Icon name="refresh" size={18} />
    </button>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-5">
    <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <!-- Card 1: Hồ sơ & Đổi mật khẩu -->
      <section
        class="rounded-2xl border p-4 sm:p-5 space-y-4"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex items-center gap-3 pb-3 border-b" style="border-color: var(--color-border-subtle);">
          <div
            class="w-12 h-12 rounded-full font-semibold text-base uppercase flex items-center justify-center shrink-0"
            style="background-color: var(--color-primary); color: var(--color-on-primary);"
          >
            {currentUser.username.slice(0, 2)}
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2 flex-wrap">
              <h2 class="text-base font-semibold truncate">{currentUser.username}</h2>
              <span
                class="px-2 py-0.5 rounded-full text-[11px] font-semibold uppercase"
                style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
              >
                {currentUser.role}
              </span>
            </div>
            <p class="text-xs mt-0.5" style="color: var(--color-text-secondary);">
              Tạo tài khoản: {formatDateTime(currentUser.created_at)}
            </p>
          </div>
        </div>

        <form onsubmit={handleChangePassword} class="space-y-3">
          <div class="flex items-center gap-2 text-sm font-semibold">
            <Icon name="key" size={18} />
            <h3>Đổi mật khẩu</h3>
          </div>

          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Mật khẩu hiện tại</span>
            <div class="relative">
              <input
                type={showCurrent ? 'text' : 'password'}
                bind:value={currentPassword}
                autocomplete="current-password"
                required
                class="w-full px-3.5 py-2.5 pr-11 rounded-xl border text-sm min-h-[44px]"
                style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
              />
              <button
                type="button"
                onclick={() => (showCurrent = !showCurrent)}
                aria-label={showCurrent ? 'Ẩn mật khẩu hiện tại' : 'Hiện mật khẩu hiện tại'}
                class="absolute right-1 top-1/2 -translate-y-1/2 p-2 rounded-full cursor-pointer min-w-[38px] min-h-[38px] flex items-center justify-center"
                style="color: var(--color-text-secondary);"
              >
                <Icon name={showCurrent ? 'eye-off' : 'eye'} size={18} />
              </button>
            </div>
          </label>

          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Mật khẩu mới (tối thiểu 8 ký tự)</span>
            <div class="relative">
              <input
                type={showNew ? 'text' : 'password'}
                bind:value={newPassword}
                autocomplete="new-password"
                minlength={8}
                required
                class="w-full px-3.5 py-2.5 pr-11 rounded-xl border text-sm min-h-[44px]"
                style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
              />
              <button
                type="button"
                onclick={() => (showNew = !showNew)}
                aria-label={showNew ? 'Ẩn mật khẩu mới' : 'Hiện mật khẩu mới'}
                class="absolute right-1 top-1/2 -translate-y-1/2 p-2 rounded-full cursor-pointer min-w-[38px] min-h-[38px] flex items-center justify-center"
                style="color: var(--color-text-secondary);"
              >
                <Icon name={showNew ? 'eye-off' : 'eye'} size={18} />
              </button>
            </div>
            {#if newPassword}
              <div class="pt-1 space-y-1">
                <div class="w-full h-1.5 rounded-full overflow-hidden" style="background-color: var(--color-surface-container-highest);">
                  <div
                    class="h-full rounded-full transition-all"
                    style="
                      width: {(strength.score / 5) * 100}%;
                      background-color: {strength.tone === 'danger'
                        ? 'var(--status-danger)'
                        : strength.tone === 'warn'
                          ? 'var(--status-warn)'
                          : 'var(--status-ok)'};
                    "
                  ></div>
                </div>
                <div class="text-[11px]" style="color: var(--color-text-secondary);">
                  Độ mạnh: <strong>{strength.label}</strong>
                </div>
              </div>
            {/if}
          </label>

          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Xác nhận mật khẩu mới</span>
            <input
              type="password"
              bind:value={confirmPassword}
              autocomplete="new-password"
              minlength={8}
              required
              class="w-full px-3.5 py-2.5 rounded-xl border text-sm min-h-[44px]"
              style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
            />
          </label>

          <div class="flex flex-col sm:flex-row gap-2 pt-1">
            <button
              type="submit"
              disabled={changingPassword}
              class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px] disabled:opacity-50"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              {changingPassword ? 'Đang cập nhật...' : 'Cập nhật mật khẩu'}
            </button>

            <button
              type="button"
              onclick={handleLogoutOtherDevices}
              disabled={loggingOutOthers}
              class="px-4 py-2.5 rounded-xl text-sm font-medium border cursor-pointer min-h-[44px] flex items-center justify-center gap-2 disabled:opacity-50"
              style="border-color: var(--color-border); color: var(--color-text-primary);"
            >
              <Icon name="shield" size={16} />
              <span>{loggingOutOthers ? 'Đang xử lý...' : 'Đăng xuất khỏi mọi thiết bị khác'}</span>
            </button>
          </div>
        </form>
      </section>

      <!-- Card 2: Phân bổ dung lượng cá nhân -->
      <section
        class="rounded-2xl border p-4 sm:p-5 space-y-4"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2 text-sm font-semibold">
            <Icon name="disk" size={18} />
            <h2>Phân bổ dung lượng cá nhân</h2>
          </div>
          {#if breakdown}
            <span class="text-xs tabular-nums" style="color: var(--color-text-secondary);">
              {formatBytes(breakdown.total_used_bytes)} / {breakdown.quota_bytes > 0 ? formatBytes(breakdown.quota_bytes, 0) : 'Không giới hạn'}
            </span>
          {/if}
        </div>

        {#if loading && !breakdown}
          <p class="text-sm" style="color: var(--color-text-secondary);">Đang tính toán dung lượng...</p>
        {:else if breakdown}
          <!-- Stacked Bar -->
          <div
            class="w-full h-3.5 rounded-full overflow-hidden flex"
            style="background-color: var(--color-surface-container-highest);"
            role="img"
            aria-label="Biểu đồ phân bổ dung lượng"
          >
            {#each storageSegments as seg (seg.key)}
              {#if seg.pct > 0}
                <div
                  style="width: {Math.max(seg.pct, 2)}%; background-color: {seg.color};"
                  title="{seg.label}: {formatBytes(seg.bytes)}"
                ></div>
              {/if}
            {/each}
          </div>

          <!-- Category Cards -->
          <div class="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
            {#each storageSegments as seg (seg.key)}
              <div
                class="rounded-xl border p-3 space-y-1"
                style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
              >
                <div class="flex items-center gap-2 text-xs font-medium">
                  <span class="w-2.5 h-2.5 rounded-full shrink-0" style="background-color: {seg.color};"></span>
                  <span class="truncate">{seg.label}</span>
                </div>
                <div class="text-sm font-semibold tabular-nums">
                  {formatBytes(seg.bytes)}
                </div>
                <div class="text-[11px] tabular-nums" style="color: var(--color-text-secondary);">
                  {seg.pct.toFixed(1).replace('.', ',')}%
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    </div>

    <!-- Card 3: Phiên trình duyệt đang hoạt động -->
    <section
      class="rounded-2xl border p-4 sm:p-5 space-y-3"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
    >
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 text-sm font-semibold">
          <Icon name="monitor" size={18} />
          <h2>Phiên trình duyệt ({sessions.length})</h2>
        </div>
      </div>

      {#if loading && sessions.length === 0}
        <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải phiên đăng nhập...</p>
      {:else if sessions.length === 0}
        <p class="text-sm" style="color: var(--color-text-secondary);">Không có phiên trình duyệt nào.</p>
      {:else}
        <!-- Mobile Card List (< 768px) -->
        <div class="md:hidden space-y-2.5">
          {#each sessions as s (s.session_id)}
            <div
              class="rounded-xl border p-3.5 space-y-2"
              style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0">
                  <div class="text-sm font-medium flex items-center gap-2 flex-wrap">
                    <span>{parseUserAgentSummary(s.user_agent)}</span>
                    {#if s.is_current}
                      <span
                        class="px-2 py-0.5 rounded-full text-[11px] font-medium border"
                        style="background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);"
                      >
                        Phiên hiện tại
                      </span>
                    {/if}
                  </div>
                  <div class="text-xs font-mono mt-0.5" style="color: var(--color-text-secondary);">
                    IP: {s.ip_hint || '—'} · {formatRelativeTime(s.last_seen_at)}
                  </div>
                </div>
                {#if !s.is_current}
                  <button
                    type="button"
                    onclick={() => handleRevokeSession(s)}
                    class="px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer min-h-[38px] shrink-0"
                    style="background-color: var(--status-danger-bg); color: var(--status-danger);"
                  >
                    Thu hồi
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>

        <!-- Desktop Table (>= 768px) -->
        <div class="hidden md:block rounded-xl border overflow-hidden" style="border-color: var(--color-border-subtle);">
          <table class="w-full text-sm text-left">
            <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
              <tr>
                <th class="px-4 py-2.5 font-medium">Trình duyệt &amp; Hệ điều hành</th>
                <th class="px-4 py-2.5 font-medium">Địa chỉ IP</th>
                <th class="px-4 py-2.5 font-medium">Hoạt động cuối</th>
                <th class="px-4 py-2.5 font-medium text-right">Hành động</th>
              </tr>
            </thead>
            <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
              {#each sessions as s (s.session_id)}
                <tr>
                  <td class="px-4 py-3">
                    <div class="flex items-center gap-2">
                      <span class="font-medium">{parseUserAgentSummary(s.user_agent)}</span>
                      {#if s.is_current}
                        <span
                          class="px-2 py-0.5 rounded-full text-[11px] font-medium border"
                          style="background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);"
                        >
                          Phiên hiện tại
                        </span>
                      {/if}
                    </div>
                  </td>
                  <td class="px-4 py-3 text-xs font-mono">{s.ip_hint || '—'}</td>
                  <td class="px-4 py-3 text-xs tabular-nums" style="color: var(--color-text-secondary);">
                    {formatRelativeTime(s.last_seen_at)}
                  </td>
                  <td class="px-4 py-3 text-right">
                    {#if s.is_current}
                      <span class="text-xs" style="color: var(--color-text-disabled);">Đang dùng</span>
                    {:else}
                      <button
                        type="button"
                        onclick={() => handleRevokeSession(s)}
                        class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                        style="background-color: var(--status-danger-bg); color: var(--status-danger);"
                      >
                        Thu hồi
                      </button>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>

    <!-- Card 4: Thiết bị Android đã ghép đôi -->
    <section
      class="rounded-2xl border p-4 sm:p-5 space-y-3"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
    >
      <div class="flex items-center gap-2 text-sm font-semibold">
        <Icon name="devices" size={18} />
        <h2>Thiết bị đã ghép đôi ({devices.length})</h2>
      </div>

      {#if devices.length === 0}
        <p class="text-sm" style="color: var(--color-text-secondary);">
          Chưa có thiết bị Android nào được ghép đôi với tài khoản này.
        </p>
      {:else}
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          {#each devices as dev (dev.id)}
            <div
              class="rounded-xl border p-3.5 flex items-center justify-between gap-3"
              style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
            >
              <div class="min-w-0">
                <div class="text-sm font-medium truncate">{dev.name}</div>
                <div class="text-xs mt-0.5" style="color: var(--color-text-secondary);">
                  <span class="uppercase">{dev.platform}</span> · Lần cuối: {formatRelativeTime(dev.last_seen_at)}
                </div>
              </div>
              <button
                type="button"
                onclick={() => handleRevokeDevice(dev)}
                class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[40px] shrink-0"
                style="background-color: var(--status-danger-bg); color: var(--status-danger);"
              >
                Thu hồi
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>
</div>
