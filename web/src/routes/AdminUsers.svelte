<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { AdminStorageSummary, User, UserRole } from '../lib/api/types';
  import { formatBytes, getUsagePctTone } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';

  interface Props {
    currentUser: User;
  }

  let { currentUser }: Props = $props();

  let users = $state<User[]>([]);
  let summary = $state<AdminStorageSummary | null>(null);
  let loading = $state(true);

  let searchQuery = $state('');
  let roleFilter = $state<'all' | UserRole>('all');

  let showCreateModal = $state(false);
  let newUsername = $state('');
  let newPassword = $state('');
  let newRole = $state<UserRole>('user');
  let newQuotaGb = $state(50);

  let editingUser = $state<User | null>(null);
  let editRole = $state<UserRole>('user');
  let editQuotaGb = $state(50);
  let editPassword = $state('');
  let saving = $state(false);

  const GB = 1024 * 1024 * 1024;

  let filteredUsers = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return users.filter((u) => {
      if (roleFilter !== 'all' && u.role !== roleFilter) return false;
      if (q && !u.username.toLowerCase().includes(q)) return false;
      return true;
    });
  });

  let hddUsedBytes = $derived(
    summary ? Math.max(0, summary.total_hdd_bytes - summary.free_hdd_bytes) : 0
  );
  let unlimitedUsers = $derived(users.filter((u) => u.quota_bytes === 0).length);

  let hddPct = $derived.by(() => {
    if (!summary || summary.total_hdd_bytes <= 0) return 0;
    return Math.min(100, Math.round((hddUsedBytes / summary.total_hdd_bytes) * 1000) / 10);
  });

  async function loadAll() {
    loading = true;
    try {
      const [userList, storageSum] = await Promise.all([
        api.listUsers(),
        api.getAdminStorageSummary().catch(() => null),
      ]);
      users = userList;
      summary = storageSum;
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được danh sách người dùng', {
        tone: 'danger',
      });
    } finally {
      loading = false;
    }
  }

  async function refreshSummary() {
    try {
      summary = await api.getAdminStorageSummary();
    } catch {
      // ignore
    }
  }

  onMount(() => {
    void loadAll();
  });

  async function handleCreateUser(e: Event) {
    e.preventDefault();
    if (!newUsername.trim() || newPassword.length < 8) return;
    saving = true;
    try {
      const created = await api.createUser({
        username: newUsername.trim(),
        password: newPassword,
        role: newRole,
        quota_bytes: Math.max(0, Math.round(newQuotaGb * GB)),
      });
      users = [...users, created];
      showCreateModal = false;
      newUsername = '';
      newPassword = '';
      void refreshSummary();
      toastStore.show(`Đã tạo tài khoản "${created.username}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Tạo tài khoản thất bại', {
        tone: 'danger',
      });
    } finally {
      saving = false;
    }
  }

  function openEdit(u: User) {
    editingUser = u;
    editRole = u.role;
    editQuotaGb = u.quota_bytes > 0 ? Math.round((u.quota_bytes / GB) * 10) / 10 : 0;
    editPassword = '';
  }

  async function handleUpdateUser(e: Event) {
    e.preventDefault();
    if (!editingUser) return;
    saving = true;
    try {
      const updated = await api.updateUser(editingUser.id, {
        role: editRole,
        quota_bytes: Math.max(0, Math.round(editQuotaGb * GB)),
        password: editPassword.trim() ? editPassword.trim() : null,
      });
      users = users.map((u) => (u.id === updated.id ? updated : u));
      editingUser = null;
      void refreshSummary();
      toastStore.show(`Đã cập nhật "${updated.username}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Cập nhật thất bại', {
        tone: 'danger',
      });
    } finally {
      saving = false;
    }
  }

  async function toggleDisabled(u: User) {
    try {
      const updated = await api.updateUser(u.id, { disabled: !u.disabled });
      users = users.map((item) => (item.id === updated.id ? updated : item));
      toastStore.show(updated.disabled ? `Đã khóa "${u.username}"` : `Đã mở khóa "${u.username}"`, {
        tone: 'info',
      });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Thao tác thất bại', {
        tone: 'danger',
      });
    }
  }

  async function forceLogoutUser(u: User) {
    try {
      const res = await api.revokeUserSessions(u.id);
      toastStore.show(
        `Đã ép đăng xuất "${u.username}" (${res.revoked_sessions} phiên)`,
        { tone: 'ok' }
      );
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Ép đăng xuất thất bại', {
        tone: 'danger',
      });
    }
  }

  async function removeUser(u: User) {
    if (u.id === currentUser.id) return;
    try {
      await api.deleteUser(u.id);
      users = users.filter((item) => item.id !== u.id);
      void refreshSummary();
      toastStore.show(`Đã xóa tài khoản "${u.username}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Xóa tài khoản thất bại', {
        tone: 'danger',
      });
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header
    class="px-4 sm:px-5 py-3.5 border-b flex flex-wrap items-center justify-between gap-3"
    style="border-color: var(--color-border-subtle);"
  >
    <div class="min-w-0">
      <h1 class="text-lg font-medium">Quản trị Người dùng &amp; Hạn mức</h1>
      <p class="text-xs" style="color: var(--color-text-secondary);">
        Đặt hạn mức 0 GB để cấp dung lượng không giới hạn
      </p>
    </div>
    <button
      type="button"
      onclick={() => (showCreateModal = true)}
      class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer inline-flex items-center gap-1.5 min-h-[44px]"
      style="background-color: var(--color-primary); color: var(--color-on-primary);"
    >
      <Icon name="plus" size={18} />
      <span>Tạo tài khoản</span>
    </button>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-4">
    <!-- Top Storage Summary Cards -->
    {#if summary}
      {@const hddTone = getUsagePctTone(hddPct)}
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <section
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
        >
          <div class="flex items-center justify-between gap-2 text-xs font-medium" style="color: var(--color-text-secondary);">
            <span class="flex items-center gap-1.5">
              <Icon name="disk" size={16} />
              <span>Ổ đĩa dữ liệu HDD</span>
            </span>
            <span class="tabular-nums font-semibold" style="color: var(--color-text-primary);">
              {hddPct.toFixed(1).replace('.', ',')}%
            </span>
          </div>
          <div class="text-sm sm:text-base font-semibold tabular-nums">
            {formatBytes(hddUsedBytes)} / {formatBytes(summary.total_hdd_bytes, 0)}
          </div>
          <div class="w-full h-2 rounded-full overflow-hidden" style="background-color: var(--color-surface-container-highest);">
            <div
              class="h-full rounded-full"
              style="
                width: {hddPct}%;
                background-color: {hddTone === 'danger'
                  ? 'var(--status-danger)'
                  : hddTone === 'warn'
                    ? 'var(--status-warn)'
                    : 'var(--color-primary)'};
              "
            ></div>
          </div>
          <div class="text-xs tabular-nums" style="color: var(--color-text-secondary);">
            Còn trống: <strong>{formatBytes(summary.free_hdd_bytes)}</strong>
          </div>
        </section>

        <section
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
        >
          <div class="flex items-center justify-between gap-2 text-xs font-medium" style="color: var(--color-text-secondary);">
            <span class="flex items-center gap-1.5">
              <Icon name="users" size={16} />
              <span>Hạn mức đã cấp / Đã dùng</span>
            </span>
            <span class="tabular-nums">{summary.user_count} tài khoản</span>
          </div>
          <div class="text-sm sm:text-base font-semibold tabular-nums">
            {formatBytes(summary.total_used_bytes)} / {formatBytes(summary.allocated_quota_bytes, 0)}
          </div>
          <div class="text-xs" style="color: var(--color-text-secondary);">
            {#if unlimitedUsers > 0}
              Có {unlimitedUsers} tài khoản không giới hạn hạn mức
            {:else}
              Tất cả tài khoản đều có hạn mức cụ thể
            {/if}
          </div>
        </section>
      </div>
    {/if}

    <!-- Search & Role Filter Bar -->
    <div class="flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
      <div
        class="flex-1 flex items-center gap-2 px-3.5 rounded-xl border min-h-[44px]"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle);"
      >
        <span style="color: var(--color-text-secondary);">
          <Icon name="search" size={18} />
        </span>
        <input
          type="search"
          bind:value={searchQuery}
          placeholder="Tìm theo tên đăng nhập..."
          aria-label="Tìm người dùng"
          class="flex-1 bg-transparent text-sm outline-none min-w-0"
          style="color: var(--color-text-primary);"
        />
      </div>

      <div class="flex items-center gap-1.5">
        {#each [
          { id: 'all', label: 'Tất cả' },
          { id: 'admin', label: 'Admin' },
          { id: 'user', label: 'User' },
        ] as f (f.id)}
          <button
            type="button"
            onclick={() => (roleFilter = f.id as 'all' | UserRole)}
            class="px-3.5 py-2 rounded-xl text-xs font-medium border cursor-pointer min-h-[44px]"
            style={roleFilter === f.id
              ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container); border-color: transparent;'
              : 'background-color: var(--color-surface); border-color: var(--color-border-subtle); color: var(--color-text-secondary);'}
          >
            {f.label}
          </button>
        {/each}
      </div>
    </div>

    {#if loading}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải danh sách người dùng...</p>
    {:else if filteredUsers.length === 0}
      <p class="text-sm" style="color: var(--color-text-secondary);">Không tìm thấy tài khoản phù hợp.</p>
    {:else}
      <!-- Mobile Card Layout (< 768px) — Zero Horizontal Scroll -->
      <div class="md:hidden space-y-3">
        {#each filteredUsers as u (u.id)}
          {@const pct = u.quota_bytes > 0 ? Math.min(100, (u.used_bytes / u.quota_bytes) * 100) : 0}
          {@const tone = getUsagePctTone(pct)}
          <article
            class="rounded-2xl border p-4 space-y-3"
            style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex items-center gap-2 flex-wrap">
                  <span class="text-sm font-semibold truncate">{u.username}</span>
                  {#if u.id === currentUser.id}
                    <span class="text-xs" style="color: var(--color-text-secondary);">(Bạn)</span>
                  {/if}
                  <span
                    class="px-2 py-0.5 rounded-md text-[10px] font-semibold uppercase"
                    style="background-color: var(--color-surface-container-high);"
                  >
                    {u.role}
                  </span>
                </div>
              </div>
              <span
                class="px-2.5 py-0.5 rounded-full border text-[11px] font-medium shrink-0"
                style={u.disabled
                  ? 'background-color: var(--status-danger-bg); color: var(--status-danger); border-color: var(--status-danger-border);'
                  : 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);'}
              >
                {u.disabled ? 'Đã khóa' : 'Hoạt động'}
              </span>
            </div>

            <div class="space-y-1">
              <div class="flex justify-between text-xs tabular-nums" style="color: var(--color-text-secondary);">
                <span>
                  {formatBytes(u.used_bytes)} / {u.quota_bytes > 0 ? formatBytes(u.quota_bytes, 0) : 'Không giới hạn'}
                </span>
                {#if u.quota_bytes > 0}
                  <span>{Math.round(pct)}%</span>
                {/if}
              </div>
              <div class="w-full h-1.5 rounded-full overflow-hidden" style="background-color: var(--color-surface-container-highest);">
                <div
                  class="h-full rounded-full"
                  style="
                    width: {u.quota_bytes > 0 ? pct : 10}%;
                    background-color: {tone === 'danger'
                      ? 'var(--status-danger)'
                      : tone === 'warn'
                        ? 'var(--status-warn)'
                        : 'var(--color-primary)'};
                  "
                ></div>
              </div>
            </div>

            <div class="flex flex-wrap gap-2 pt-1">
              <button
                type="button"
                onclick={() => openEdit(u)}
                class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[40px]"
                style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
              >
                Sửa
              </button>
              <button
                type="button"
                onclick={() => forceLogoutUser(u)}
                class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[40px]"
                style="background-color: var(--color-surface-container-high);"
              >
                Ép đăng xuất
              </button>
              {#if u.id !== currentUser.id}
                <button
                  type="button"
                  onclick={() => toggleDisabled(u)}
                  class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[40px]"
                  style="background-color: var(--color-surface-container-high);"
                >
                  {u.disabled ? 'Mở khóa' : 'Khóa'}
                </button>
                <button
                  type="button"
                  onclick={() => removeUser(u)}
                  class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[40px]"
                  style="background-color: var(--status-danger-bg); color: var(--status-danger);"
                >
                  Xóa
                </button>
              {/if}
            </div>
          </article>
        {/each}
      </div>

      <!-- Desktop Table (>= 768px) -->
      <div class="hidden md:block rounded-2xl border overflow-x-auto" style="border-color: var(--color-border-subtle);">
        <table class="w-full text-sm text-left">
          <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
            <tr>
              <th class="px-4 py-3 font-medium">Tên tài khoản</th>
              <th class="px-4 py-3 font-medium">Vai trò</th>
              <th class="px-4 py-3 font-medium">Dung lượng / Hạn mức</th>
              <th class="px-4 py-3 font-medium">Trạng thái</th>
              <th class="px-4 py-3 font-medium text-right">Hành động</th>
            </tr>
          </thead>
          <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
            {#each filteredUsers as u (u.id)}
              {@const pct = u.quota_bytes > 0 ? Math.min(100, (u.used_bytes / u.quota_bytes) * 100) : 0}
              {@const tone = getUsagePctTone(pct)}
              <tr>
                <td class="px-4 py-3 font-medium">
                  {u.username}
                  {#if u.id === currentUser.id}
                    <span class="text-xs font-normal" style="color: var(--color-text-secondary);">(Bạn)</span>
                  {/if}
                </td>
                <td class="px-4 py-3 text-xs uppercase font-semibold">{u.role}</td>
                <td class="px-4 py-3 min-w-[200px]">
                  <div class="flex justify-between text-xs tabular-nums mb-1">
                    <span>
                      {formatBytes(u.used_bytes)} / {u.quota_bytes > 0 ? formatBytes(u.quota_bytes, 0) : 'Không giới hạn'}
                    </span>
                    {#if u.quota_bytes > 0}
                      <span>{Math.round(pct)}%</span>
                    {/if}
                  </div>
                  <div class="w-full h-1.5 rounded-full overflow-hidden" style="background-color: var(--color-surface-container-highest);">
                    <div
                      class="h-full rounded-full"
                      style="
                        width: {u.quota_bytes > 0 ? pct : 10}%;
                        background-color: {tone === 'danger'
                          ? 'var(--status-danger)'
                          : tone === 'warn'
                            ? 'var(--status-warn)'
                            : 'var(--color-primary)'};
                      "
                    ></div>
                  </div>
                </td>
                <td class="px-4 py-3 text-xs">
                  <span
                    class="px-2.5 py-0.5 rounded-full border font-medium"
                    style={u.disabled
                      ? 'background-color: var(--status-danger-bg); color: var(--status-danger); border-color: var(--status-danger-border);'
                      : 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);'}
                  >
                    {u.disabled ? 'Đã khóa' : 'Hoạt động'}
                  </span>
                </td>
                <td class="px-4 py-3 text-right space-x-1.5 whitespace-nowrap">
                  <button
                    type="button"
                    onclick={() => openEdit(u)}
                    class="px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                    style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
                  >
                    Sửa
                  </button>
                  <button
                    type="button"
                    onclick={() => forceLogoutUser(u)}
                    class="px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                    style="background-color: var(--color-surface-container-high);"
                  >
                    Ép đăng xuất
                  </button>
                  {#if u.id !== currentUser.id}
                    <button
                      type="button"
                      onclick={() => toggleDisabled(u)}
                      class="px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                      style="background-color: var(--color-surface-container-high);"
                    >
                      {u.disabled ? 'Mở' : 'Khóa'}
                    </button>
                    <button
                      type="button"
                      onclick={() => removeUser(u)}
                      class="px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                      style="color: var(--status-danger);"
                    >
                      Xóa
                    </button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
</div>

{#if showCreateModal}
  <div
    class="fixed inset-0 flex items-end sm:items-center justify-center p-0 sm:p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Tạo tài khoản mới"
  >
    <form
      onsubmit={handleCreateUser}
      class="w-full sm:max-w-md rounded-t-3xl sm:rounded-2xl border p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Tạo tài khoản mới</h2>
      <div class="space-y-3">
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Tên đăng nhập</span>
          <input type="text" bind:value={newUsername} required class="w-full px-3 py-2.5 rounded-xl border text-sm min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Mật khẩu (tối thiểu 8 ký tự)</span>
          <input type="password" bind:value={newPassword} minlength={8} required class="w-full px-3 py-2.5 rounded-xl border text-sm min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
        <div class="grid grid-cols-2 gap-3">
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Vai trò</span>
            <select bind:value={newRole} class="w-full px-3 py-2.5 rounded-xl border text-sm min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);">
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Hạn mức (GB, 0 = vô hạn)</span>
            <input type="number" bind:value={newQuotaGb} min={0} step={1} class="w-full px-3 py-2.5 rounded-xl border text-sm tabular-nums min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);" />
          </label>
        </div>
      </div>
      <div class="flex justify-end gap-2">
        <button type="button" onclick={() => (showCreateModal = false)} class="px-4 py-2.5 rounded-xl text-sm cursor-pointer min-h-[44px]" style="color: var(--color-text-secondary);">
          Hủy
        </button>
        <button type="submit" disabled={saving} class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px]" style="background-color: var(--color-primary); color: var(--color-on-primary);">
          {saving ? 'Đang tạo...' : 'Tạo tài khoản'}
        </button>
      </div>
    </form>
  </div>
{/if}

{#if editingUser}
  <div
    class="fixed inset-0 flex items-end sm:items-center justify-center p-0 sm:p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Chỉnh sửa người dùng"
  >
    <form
      onsubmit={handleUpdateUser}
      class="w-full sm:max-w-md rounded-t-3xl sm:rounded-2xl border p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Chỉnh sửa "{editingUser.username}"</h2>
      <div class="space-y-3">
        <div class="grid grid-cols-2 gap-3">
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Vai trò</span>
            <select bind:value={editRole} class="w-full px-3 py-2.5 rounded-xl border text-sm min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);">
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Hạn mức (GB)</span>
            <input type="number" bind:value={editQuotaGb} min={0} step={0.5} class="w-full px-3 py-2.5 rounded-xl border text-sm tabular-nums min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);" />
          </label>
        </div>
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Đặt lại mật khẩu mới (để trống nếu giữ nguyên)</span>
          <input type="password" bind:value={editPassword} minlength={8} class="w-full px-3 py-2.5 rounded-xl border text-sm min-h-[44px]" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
      </div>
      <div class="flex justify-end gap-2">
        <button type="button" onclick={() => (editingUser = null)} class="px-4 py-2.5 rounded-xl text-sm cursor-pointer min-h-[44px]" style="color: var(--color-text-secondary);">
          Hủy
        </button>
        <button type="submit" disabled={saving} class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer min-h-[44px]" style="background-color: var(--color-primary); color: var(--color-on-primary);">
          {saving ? 'Đang lưu...' : 'Lưu thay đổi'}
        </button>
      </div>
    </form>
  </div>
{/if}
