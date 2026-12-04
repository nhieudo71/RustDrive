<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { ConnectivityStatus, Device } from '../lib/api/types';
  import { formatRelativeTime } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';
  import PairQrModal from '../components/PairQrModal.svelte';

  let connectivity = $state<ConnectivityStatus | null>(null);
  let devices = $state<Device[]>([]);
  let loading = $state(true);
  let showQrModal = $state(false);
  let notifying = $state(false);
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  async function refreshAll() {
    try {
      const [conn, devs] = await Promise.all([
        api.getSystemConnectivity(),
        api.listDevices(),
      ]);
      connectivity = conn;
      devices = devs;
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được trạng thái kết nối', {
        tone: 'danger',
      });
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refreshAll();
    // Auto-refresh < 30s to catch Quick Tunnel restarts
    pollTimer = setInterval(refreshAll, 20_000);
  });

  onDestroy(() => {
    if (pollTimer) clearInterval(pollTimer);
  });

  async function copyText(text: string | null | undefined, label: string) {
    if (!text) return;
    await navigator.clipboard.writeText(text);
    toastStore.show(`Đã sao chép ${label}`, { tone: 'ok' });
  }

  async function handleNotifyTunnel() {
    notifying = true;
    try {
      await api.notifyTunnelUrl();
      toastStore.show('Đã gửi URL Quick Tunnel tới kênh ntfy', { tone: 'ok' });
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không gửi được thông báo ntfy', {
        tone: 'danger',
      });
    } finally {
      notifying = false;
    }
  }

  async function handleRevokeDevice(device: Device) {
    try {
      await api.revokeDevice(device.id);
      devices = devices.filter((d) => d.id !== device.id);
      toastStore.show(`Đã thu hồi quyền truy cập của "${device.name}"`, { tone: 'ok' });
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Thu hồi thiết bị thất bại', {
        tone: 'danger',
      });
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header class="px-4 sm:px-5 py-3.5 border-b flex items-center justify-between gap-3" style="border-color: var(--color-border-subtle);">
    <div>
      <h1 class="text-lg font-medium">Kết nối Từ xa & Thiết bị</h1>
      <p class="text-xs" style="color: var(--color-text-secondary);">
        Quản lý Tailscale, Cloudflare Quick Tunnel, SSH và ghép thiết bị Android qua QR
      </p>
    </div>
    <button
      type="button"
      onclick={refreshAll}
      aria-label="Làm mới trạng thái kết nối"
      class="p-2 rounded-full border cursor-pointer min-w-[40px] min-h-[40px] flex items-center justify-center"
      style="border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
    >
      <Icon name="refresh" size={18} />
    </button>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-5">
    {#if loading && !connectivity}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang tải thông tin kết nối...</p>
    {:else if connectivity}
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <!-- Tailscale Card -->
        <section
          class="rounded-2xl border p-4 sm:p-5 space-y-3"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-sm font-semibold">1. Tailscale (Đường chính cố định)</h2>
            <span
              class="px-2.5 py-0.5 rounded-full text-xs font-medium border"
              style={connectivity.tailscale.running
                ? 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);'
                : 'background-color: var(--status-danger-bg); color: var(--status-danger); border-color: var(--status-danger-border);'}
            >
              {connectivity.tailscale.running ? '● Đã kết nối' : '○ Chưa chạy'}
            </span>
          </div>
          <div class="space-y-1.5">
            <div class="text-xs" style="color: var(--color-text-secondary);">Địa chỉ HTTPS cố định:</div>
            <div class="flex items-center gap-2">
              <code class="flex-1 px-3 py-2 rounded-xl border text-xs font-mono truncate" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);">
                {connectivity.tailscale.url || 'Chưa cấu hình Tailscale Serve'}
              </code>
              {#if connectivity.tailscale.url}
                <button
                  type="button"
                  onclick={() => copyText(connectivity?.tailscale.url, 'URL Tailscale')}
                  class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[36px]"
                  style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
                >
                  Sao chép
                </button>
              {/if}
            </div>
          </div>
          <p class="text-xs" style="color: var(--color-text-secondary);">
            Dùng cho Web, Android, SSH và stream/upload kích thước lớn không giới hạn.
          </p>
        </section>

        <!-- Cloudflare Quick Tunnel Card -->
        <section
          class="rounded-2xl border p-4 sm:p-5 space-y-3"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-sm font-semibold">2. Cloudflare Quick Tunnel</h2>
            <span
              class="px-2.5 py-0.5 rounded-full text-xs font-medium border"
              style={connectivity.quick_tunnel.running
                ? 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);'
                : 'background-color: var(--status-warn-bg); color: var(--status-warn); border-color: var(--status-warn-border);'}
            >
              {connectivity.quick_tunnel.running ? '● Đang chạy' : '○ Tạm ngừng'}
            </span>
          </div>
          <div class="space-y-1.5">
            <div class="flex items-center justify-between text-xs" style="color: var(--color-text-secondary);">
              <span>URL hiện tại (đổi khi reboot):</span>
              {#if connectivity.quick_tunnel.updated_at}
                <span>Cập nhật {formatRelativeTime(connectivity.quick_tunnel.updated_at)}</span>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <code class="flex-1 min-w-[180px] px-3 py-2 rounded-xl border text-xs font-mono truncate" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);">
                {connectivity.quick_tunnel.url || 'Chưa có URL Quick Tunnel'}
              </code>
              {#if connectivity.quick_tunnel.url}
                <button
                  type="button"
                  onclick={() => copyText(connectivity?.quick_tunnel.url, 'URL Quick Tunnel')}
                  class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[36px]"
                  style="background-color: var(--color-surface-container-high);"
                >
                  Sao chép
                </button>
              {/if}
              <button
                type="button"
                onclick={handleNotifyTunnel}
                disabled={notifying || !connectivity.quick_tunnel.url}
                class="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer min-h-[36px] inline-flex items-center gap-1.5 disabled:opacity-50"
                style="background-color: var(--color-primary-container); color: var(--color-on-primary-container);"
              >
                <Icon name="bell" size={14} />
                <span>{notifying ? 'Đang gửi...' : 'Gửi lại ntfy'}</span>
              </button>
            </div>
          </div>
          <p class="text-xs" style="color: var(--color-text-secondary);">
            Giới hạn Cloudflare Free: 100 MB/request · Web & Android tự chia chunk tus ≤ 50 MB.
          </p>
        </section>
      </div>

      <!-- SSH Hardening Summary -->
      <section
        class="rounded-2xl border p-4 sm:p-5 space-y-3"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <Icon name="shield" size={18} />
            <h2 class="text-sm font-semibold">3. SSH Hardening (LAN + Tailscale)</h2>
          </div>
          <span
            class="px-2.5 py-0.5 rounded-full text-xs font-medium border"
            style={connectivity.ssh.key_only
              ? 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);'
              : 'background-color: var(--status-warn-bg); color: var(--status-warn); border-color: var(--status-warn-border);'}
          >
            {connectivity.ssh.key_only ? '● key-only (ed25519)' : 'Cảnh báo: cho phép mật khẩu'} · Cổng {connectivity.ssh.port}
          </span>
        </div>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
          {#if connectivity.ssh.lan_host}
            <div class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl border" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);">
              <code class="text-xs font-mono truncate">ssh {connectivity.ssh.lan_host}</code>
              <button
                type="button"
                onclick={() => copyText(`ssh ${connectivity?.ssh.lan_host}`, 'lệnh SSH LAN')}
                class="px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer"
                style="color: var(--color-primary);"
              >
                Sao chép
              </button>
            </div>
          {/if}
          {#if connectivity.ssh.tailscale_host}
            <div class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl border" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);">
              <code class="text-xs font-mono truncate">ssh {connectivity.ssh.tailscale_host}</code>
              <button
                type="button"
                onclick={() => copyText(`ssh ${connectivity?.ssh.tailscale_host}`, 'lệnh SSH Tailscale')}
                class="px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer"
                style="color: var(--color-primary);"
              >
                Sao chép
              </button>
            </div>
          {/if}
        </div>
      </section>

      <!-- Android Pairing & Connected Devices -->
      <section
        class="rounded-2xl border p-4 sm:p-5 space-y-4"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 class="text-sm font-semibold">4. Thiết bị Android đã ghép ({devices.length})</h2>
            <p class="text-xs" style="color: var(--color-text-secondary);">
              Token ghép nối QR chỉ dùng 1 lần (hết hạn sau 5 phút). Thu hồi thiết bị sẽ vô hiệu token ngay lập tức.
            </p>
          </div>
          <button
            type="button"
            onclick={() => (showQrModal = true)}
            class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer inline-flex items-center gap-2 min-h-[42px]"
            style="background-color: var(--color-accent); color: var(--color-on-accent);"
          >
            <Icon name="qr" size={18} />
            <span>Hiện mã QR ghép điện thoại</span>
          </button>
        </div>

        {#if devices.length === 0}
          <p class="text-sm py-4" style="color: var(--color-text-secondary);">
            Chưa có thiết bị nào được ghép.
          </p>
        {:else}
          <div class="rounded-xl border overflow-x-auto" style="border-color: var(--color-border-subtle);">
            <table class="w-full text-sm text-left">
              <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
                <tr>
                  <th class="px-4 py-2.5 font-medium">Tên thiết bị</th>
                  <th class="px-4 py-2.5 font-medium">Nền tảng</th>
                  <th class="px-4 py-2.5 font-medium">Hoạt động cuối</th>
                  <th class="px-4 py-2.5 font-medium text-right">Hành động</th>
                </tr>
              </thead>
              <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
                {#each devices as dev (dev.id)}
                  <tr>
                    <td class="px-4 py-3 font-medium">{dev.name}</td>
                    <td class="px-4 py-3 text-xs uppercase">{dev.platform}</td>
                    <td class="px-4 py-3 text-xs" style="color: var(--color-text-secondary);">
                      {formatRelativeTime(dev.last_seen_at ?? dev.created_at)}
                    </td>
                    <td class="px-4 py-3 text-right">
                      <button
                        type="button"
                        onclick={() => handleRevokeDevice(dev)}
                        class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
                        style="background-color: var(--status-danger-bg); color: var(--status-danger);"
                      >
                        Thu hồi
                      </button>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {/if}
  </div>
</div>

{#if showQrModal}
  <PairQrModal onClose={() => { showQrModal = false; void refreshAll(); }} />
{/if}
