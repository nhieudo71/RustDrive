<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { User, UserRole } from '../lib/api/types';
  import { formatBytes, getUsagePctTone } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';

  interface Props {
    currentUser: User;
  }

  let { currentUser }: Props = $props();

  let users = $state<User[]>([]);
  let loading = $state(true);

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

  async function loadUsers() {
    loading = true;
    try {
      users = await api.listUsers();
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được danh sách người dùng', {
        tone: 'danger',
      });
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadUsers();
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

  async function removeUser(u: User) {
    if (u.id === currentUser.id) return;
    try {
      await api.deleteUser(u.id);
      users = users.filter((item) => item.id !== u.id);
      toastStore.show(`Đã xóa tài khoản "${u.username}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Xóa tài khoản thất bại', {
        tone: 'danger',
      });
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0">
  <header class="px-5 py-3.5 border-b flex items-center justify-between gap-3" style="border-color: var(--color-border-subtle);">
    <div>
      <h1 class="text-lg font-medium">Quản trị Người dùng & Hạn mức (Quota)</h1>
      <p class="text-xs" style="color: var(--color-text-secondary);">
        Đặt hạn mức 0 GB để cấp dung lượng không giới hạn
      </p>
    </div>
    <button
      type="button"
      onclick={() => (showCreateModal = true)}
      class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer inline-flex items-center gap-1.5 min-h-[40px]"
      style="background-color: var(--color-primary); color: var(--color-on-primary);"
    >
      <Icon name="plus" size={18} />
      <span>Tạo tài khoản</span>
    </button>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5">
    {#if loading}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải danh sách người dùng...</p>
    {:else}
      <div class="rounded-2xl border overflow-x-auto" style="border-color: var(--color-border-subtle);">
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
            {#each users as u (u.id)}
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
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Tạo tài khoản mới"
  >
    <form
      onsubmit={handleCreateUser}
      class="w-full max-w-md rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Tạo tài khoản mới</h2>
      <div class="space-y-3">
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Tên đăng nhập</span>
          <input type="text" bind:value={newUsername} required class="w-full px-3 py-2 rounded-xl border text-sm" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Mật khẩu (tối thiểu 8 ký tự)</span>
          <input type="password" bind:value={newPassword} minlength={8} required class="w-full px-3 py-2 rounded-xl border text-sm" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
        <div class="grid grid-cols-2 gap-3">
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Vai trò</span>
            <select bind:value={newRole} class="w-full px-3 py-2 rounded-xl border text-sm" style="background-color: var(--color-surface); border-color: var(--color-border);">
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Hạn mức (GB, 0 = không giới hạn)</span>
            <input type="number" bind:value={newQuotaGb} min={0} step={1} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
          </label>
        </div>
      </div>
      <div class="flex justify-end gap-2">
        <button type="button" onclick={() => (showCreateModal = false)} class="px-4 py-2 rounded-xl text-sm cursor-pointer" style="color: var(--color-text-secondary);">
          Hủy
        </button>
        <button type="submit" disabled={saving} class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer" style="background-color: var(--color-primary); color: var(--color-on-primary);">
          {saving ? 'Đang tạo...' : 'Tạo tài khoản'}
        </button>
      </div>
    </form>
  </div>
{/if}

{#if editingUser}
  <div
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Chỉnh sửa người dùng"
  >
    <form
      onsubmit={handleUpdateUser}
      class="w-full max-w-md rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Chỉnh sửa "{editingUser.username}"</h2>
      <div class="space-y-3">
        <div class="grid grid-cols-2 gap-3">
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Vai trò</span>
            <select bind:value={editRole} class="w-full px-3 py-2 rounded-xl border text-sm" style="background-color: var(--color-surface); border-color: var(--color-border);">
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label class="block text-xs space-y-1">
            <span style="color: var(--color-text-secondary);">Hạn mức (GB)</span>
            <input type="number" bind:value={editQuotaGb} min={0} step={0.5} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
          </label>
        </div>
        <label class="block text-xs space-y-1">
          <span style="color: var(--color-text-secondary);">Đặt lại mật khẩu mới (để trống nếu giữ nguyên)</span>
          <input type="password" bind:value={editPassword} minlength={8} class="w-full px-3 py-2 rounded-xl border text-sm" style="background-color: var(--color-surface); border-color: var(--color-border);" />
        </label>
      </div>
      <div class="flex justify-end gap-2">
        <button type="button" onclick={() => (editingUser = null)} class="px-4 py-2 rounded-xl text-sm cursor-pointer" style="color: var(--color-text-secondary);">
          Hủy
        </button>
        <button type="submit" disabled={saving} class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer" style="background-color: var(--color-primary); color: var(--color-on-primary);">
          {saving ? 'Đang lưu...' : 'Lưu thay đổi'}
        </button>
      </div>
    </form>
  </div>
{/if}
