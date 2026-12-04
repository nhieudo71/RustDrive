<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type {
    AlertRule,
    HistoryRange,
    MetricsHistoryPoint,
    SystemStats,
  } from '../lib/api/types';
  import {
    formatBytes,
    formatDuration,
    formatSpeed,
    formatTemp,
    getCpuTempTone,
    getDiskTempTone,
    getUsagePctTone,
    type HealthTone,
  } from '../lib/format';
  import { toastStore } from '../lib/toast';
  import Icon from '../components/Icon.svelte';
  import SystemCharts from '../components/SystemCharts.svelte';

  let stats = $state<SystemStats | null>(null);
  let history = $state<MetricsHistoryPoint[]>([]);
  let range = $state<HistoryRange>('24h');
  let alerts = $state<AlertRule[]>([]);
  let sseState = $state<'connected' | 'reconnecting' | 'mock'>('connected');
  let loading = $state(true);

  let ntfyTopic = $state('');
  let cpuThreshold = $state(85);
  let hddThreshold = $state(50);
  let ssdThreshold = $state(65);
  let ramThreshold = $state(90);
  let batteryLowThreshold = $state(20);
  let tunnelAlertEnabled = $state(true);
  let savingAlerts = $state(false);

  let cpuTone = $derived<HealthTone>(getCpuTempTone(stats?.cpu.temp_package_c));
  let ramTone = $derived<HealthTone>(getUsagePctTone(stats?.memory.used_pct));
  let powerTone = $derived<HealthTone>(
    !stats || (stats.power.on_ac === null && !stats.power.battery_present)
      ? 'neutral'
      : stats.power.on_ac === false && (stats.power.battery_pct ?? 100) < 20
        ? 'danger'
        : stats.power.on_ac === false
          ? 'warn'
          : 'ok'
  );
  let activeAlertCount = $derived(alerts.filter((a) => a.active).length);

  let unsubSse: (() => void) | null = null;

  function toneBadgeStyle(tone: HealthTone): string {
    if (tone === 'danger') {
      return 'background-color: var(--status-danger-bg); color: var(--status-danger); border-color: var(--status-danger-border);';
    }
    if (tone === 'warn') {
      return 'background-color: var(--status-warn-bg); color: var(--status-warn); border-color: var(--status-warn-border);';
    }
    if (tone === 'ok') {
      return 'background-color: var(--status-ok-bg); color: var(--status-ok); border-color: var(--status-ok-border);';
    }
    return 'background-color: var(--color-surface-container); color: var(--color-text-secondary); border-color: var(--color-border-subtle);';
  }

  function toneTextColor(tone: HealthTone): string {
    if (tone === 'danger') return 'var(--status-danger)';
    if (tone === 'warn') return 'var(--status-warn)';
    if (tone === 'ok') return 'var(--status-ok)';
    return 'var(--color-text-secondary)';
  }

  async function loadHistory(nextRange: HistoryRange) {
    range = nextRange;
    try {
      history = await api.getSystemHistory(nextRange);
    } catch {
      // keep existing
    }
  }

  function syncAlertForm(rules: AlertRule[]) {
    ntfyTopic = rules[0]?.ntfy_topic ?? '';
    const byMetric = new Map(rules.map((r) => [r.metric, r]));
    cpuThreshold = byMetric.get('cpu_temp_c')?.threshold ?? 85;
    hddThreshold = byMetric.get('hdd_temp_c')?.threshold ?? 50;
    ssdThreshold = byMetric.get('ssd_temp_c')?.threshold ?? 65;
    ramThreshold = byMetric.get('ram_used_pct')?.threshold ?? 90;
    batteryLowThreshold = byMetric.get('battery_low_pct')?.threshold ?? 20;
    tunnelAlertEnabled = byMetric.get('tunnel_url_change')?.enabled ?? true;
  }

  async function saveAlerts(e: Event) {
    e.preventDefault();
    savingAlerts = true;
    try {
      const updated = await api.updateSystemAlerts({
        ntfy_topic: ntfyTopic.trim() || null,
        rules: [
          { metric: 'cpu_temp_c', threshold: Number(cpuThreshold) },
          { metric: 'hdd_temp_c', threshold: Number(hddThreshold) },
          { metric: 'ssd_temp_c', threshold: Number(ssdThreshold) },
          { metric: 'ram_used_pct', threshold: Number(ramThreshold) },
          { metric: 'battery_low_pct', threshold: Number(batteryLowThreshold) },
          { metric: 'tunnel_url_change', enabled: tunnelAlertEnabled },
        ],
      });
      alerts = updated;
      toastStore.show('Đã lưu cấu hình ngưỡng cảnh báo & ntfy', { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Lưu cấu hình thất bại', { tone: 'danger' });
    } finally {
      savingAlerts = false;
    }
  }

  onMount(async () => {
    try {
      const [initialStats, hist, alertRules] = await Promise.all([
        api.getSystemStats(),
        api.getSystemHistory('24h'),
        api.getSystemAlerts(),
      ]);
      stats = initialStats;
      history = hist;
      alerts = alertRules;
      syncAlertForm(alertRules);
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Không tải được dữ liệu hệ thống', {
        tone: 'danger',
      });
    } finally {
      loading = false;
    }

    unsubSse = api.subscribeSystemStream(
      (next) => {
        stats = next;
      },
      (state) => {
        sseState = state;
      }
    );
  });

  onDestroy(() => {
    unsubSse?.();
  });
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-x-hidden">
  <header
    class="px-4 sm:px-5 py-3.5 border-b flex flex-wrap items-center justify-between gap-3"
    style="border-color: var(--color-border-subtle);"
  >
    <div>
      <h1 class="text-lg font-medium">Dashboard Hệ thống</h1>
      {#if stats}
        <p class="text-xs" style="color: var(--color-text-secondary);">
          {stats.hostname} · {stats.cpu.brand} ({stats.cpu.cores_logical}T) · {stats.os}
        </p>
      {/if}
    </div>

    <div class="flex items-center gap-2">
      {#if activeAlertCount > 0}
        <span
          class="px-2.5 py-1 rounded-full border text-xs font-medium"
          style={toneBadgeStyle('danger')}
        >
          {activeAlertCount} cảnh báo đang kích hoạt
        </span>
      {/if}
      <span
        class="px-3 py-1 rounded-full border text-xs font-medium inline-flex items-center gap-1.5"
        style={sseState === 'reconnecting'
          ? toneBadgeStyle('warn')
          : toneBadgeStyle('ok')}
      >
        <span class="w-2 h-2 rounded-full bg-current"></span>
        {#if sseState === 'reconnecting'}
          Đang kết nối lại SSE...
        {:else if sseState === 'mock'}
          Live Mock 2s
        {:else}
          Live SSE 2s
        {/if}
      </span>
    </div>
  </header>

  <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-5">
    {#if loading && !stats}
      <p class="text-sm" style="color: var(--color-text-secondary);">Đang đọc cảm biến phần cứng...</p>
    {:else if stats}
      <!-- 4 Top Telemetry Cards -->
      <div class="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3.5">
        <!-- CPU Temperature -->
        <div
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between text-xs font-medium" style="color: var(--color-text-secondary);">
            <span>Nhiệt độ CPU (coretemp)</span>
            <Icon name="thermometer" size={16} />
          </div>
          <div class="text-2xl font-semibold tabular-nums" style="color: {toneTextColor(cpuTone)};">
            {stats.cpu.temp_package_c !== null ? formatTemp(stats.cpu.temp_package_c) : 'N/A'}
          </div>
          {#if stats.cpu.temp_package_c === null}
            <p class="text-xs" style="color: var(--color-text-secondary);">
              Không phát hiện cảm biến phần cứng
            </p>
          {:else}
            <div class="text-xs tabular-nums space-y-0.5" style="color: var(--color-text-secondary);">
              <div>
                {#each stats.cpu.per_core_temp_c as t, i}
                  <span class="mr-2">Nhân {i}: {Math.round(t)}°C</span>
                {/each}
              </div>
              <div>Ngưỡng cảnh báo: {cpuThreshold}°C</div>
            </div>
          {/if}
        </div>

        <!-- RAM & Swap -->
        <div
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between text-xs font-medium" style="color: var(--color-text-secondary);">
            <span>Bộ nhớ RAM ({formatBytes(stats.memory.total_bytes, 0)})</span>
            <Icon name="ram" size={16} />
          </div>
          <div class="text-2xl font-semibold tabular-nums" style="color: {toneTextColor(ramTone)};">
            {stats.memory.used_pct.toFixed(1).replace('.', ',')}%
          </div>
          <div class="text-xs tabular-nums space-y-0.5" style="color: var(--color-text-secondary);">
            <div>Đang dùng: {formatBytes(stats.memory.used_bytes)} / Khả dụng: {formatBytes(stats.memory.available_bytes)}</div>
            <div>Page cache: {formatBytes(stats.memory.cached_bytes)} · Swap: {formatBytes(stats.memory.swap_used_bytes)}/{formatBytes(stats.memory.swap_total_bytes, 0)}</div>
          </div>
        </div>

        <!-- CPU Load & RustDrive RSS -->
        <div
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between text-xs font-medium" style="color: var(--color-text-secondary);">
            <span>Tải CPU & Tiến trình</span>
            <Icon name="cpu" size={16} />
          </div>
          <div class="text-2xl font-semibold tabular-nums" style="color: var(--color-primary);">
            {stats.cpu.usage_pct.toFixed(1).replace('.', ',')}%
          </div>
          <div class="text-xs tabular-nums space-y-0.5" style="color: var(--color-text-secondary);">
            <div>Load: {stats.cpu.load_avg_1m.toFixed(2)} / {stats.cpu.load_avg_5m.toFixed(2)} · {stats.cpu.freq_mhz ? `${(stats.cpu.freq_mhz / 1000).toFixed(2)} GHz` : 'N/A'}</div>
            <div>RustDrive RSS: {formatBytes(stats.app_stats.rss_bytes)} · ↓{formatSpeed(stats.network.rx_bytes_per_sec)} ↑{formatSpeed(stats.network.tx_bytes_per_sec)}</div>
          </div>
        </div>

        <!-- Power AC/Battery & Uptime & Services -->
        <div
          class="rounded-2xl border p-4 space-y-2"
          style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
        >
          <div class="flex items-center justify-between text-xs font-medium" style="color: var(--color-text-secondary);">
            <span>Nguồn AC / Pin & Uptime</span>
            <Icon name={stats.power.on_ac ? 'ac' : 'battery'} size={16} />
          </div>
          <div class="text-xl font-semibold tabular-nums" style="color: {toneTextColor(powerTone)};">
            {stats.power.summary || 'N/A'}
          </div>
          <div class="text-xs tabular-nums space-y-1" style="color: var(--color-text-secondary);">
            <div>Uptime: {formatDuration(stats.uptime_seconds)}</div>
            <div class="flex flex-wrap gap-1">
              {#each stats.services as svc (svc.name)}
                <span
                  class="px-1.5 py-0.5 rounded text-[11px] font-medium border"
                  style={svc.active ? toneBadgeStyle('ok') : toneBadgeStyle('danger')}
                >
                  ● {svc.name}
                </span>
              {/each}
            </div>
          </div>
        </div>
      </div>

      <!-- Disks & SMART Table -->
      <section
        class="rounded-2xl border overflow-hidden"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <header class="px-4 py-3 border-b flex items-center gap-2" style="border-color: var(--color-border-subtle);">
          <Icon name="disk" size={18} />
          <h2 class="text-sm font-semibold">Ổ đĩa & Sức khỏe SMART</h2>
        </header>
        <div class="overflow-x-auto">
          <table class="w-full text-sm text-left">
            <thead class="text-xs border-b" style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle); color: var(--color-text-secondary);">
              <tr>
                <th class="px-4 py-2.5 font-medium">Điểm gắn / Thiết bị</th>
                <th class="px-4 py-2.5 font-medium">Phân loại</th>
                <th class="px-4 py-2.5 font-medium">Dung lượng</th>
                <th class="px-4 py-2.5 font-medium">Nhiệt độ</th>
                <th class="px-4 py-2.5 font-medium">SMART</th>
                <th class="px-4 py-2.5 font-medium">Giờ chạy / Bad sector</th>
              </tr>
            </thead>
            <tbody class="divide-y" style="border-color: var(--color-border-subtle);">
              {#each stats.disks as disk (disk.mount_point)}
                {@const diskUsageTone = getUsagePctTone(disk.used_pct)}
                {@const diskTempTone = getDiskTempTone(disk.smart?.temperature_c, disk.role)}
                {@const smartStatus = disk.smart?.health_status ?? 'UNKNOWN'}
                <tr>
                  <td class="px-4 py-3">
                    <div class="font-medium font-mono text-xs sm:text-sm">{disk.mount_point}</div>
                    <div class="text-xs" style="color: var(--color-text-secondary);">
                      {disk.device_name} · {disk.smart?.model ?? disk.fs_type}
                    </div>
                  </td>
                  <td class="px-4 py-3 text-xs uppercase font-semibold">
                    {disk.role}
                  </td>
                  <td class="px-4 py-3 min-w-[160px]">
                    <div class="flex items-center justify-between text-xs tabular-nums mb-1">
                      <span>{formatBytes(disk.used_bytes)} / {formatBytes(disk.total_bytes, 0)}</span>
                      <span style="color: {toneTextColor(diskUsageTone)};">{disk.used_pct.toFixed(0)}%</span>
                    </div>
                    <div class="w-full h-1.5 rounded-full overflow-hidden" style="background-color: var(--color-surface-container-highest);">
                      <div
                        class="h-full rounded-full"
                        style="width: {Math.min(100, disk.used_pct)}%; background-color: {toneTextColor(diskUsageTone)};"
                      ></div>
                    </div>
                  </td>
                  <td class="px-4 py-3 text-xs font-medium tabular-nums" style="color: {toneTextColor(diskTempTone)};">
                    {disk.smart?.temperature_c != null ? formatTemp(disk.smart.temperature_c) : 'N/A'}
                  </td>
                  <td class="px-4 py-3">
                    {#if disk.smart}
                      <span
                        class="px-2 py-0.5 rounded-full border text-xs font-medium"
                        style={smartStatus === 'PASSED'
                          ? toneBadgeStyle('ok')
                          : smartStatus === 'FAILED'
                            ? toneBadgeStyle('danger')
                            : toneBadgeStyle('neutral')}
                      >
                        {disk.smart.summary}
                      </span>
                    {:else}
                      <span class="text-xs" style="color: var(--color-text-secondary);">N/A</span>
                    {/if}
                  </td>
                  <td class="px-4 py-3 text-xs tabular-nums" style="color: var(--color-text-secondary);">
                    {#if disk.smart}
                      {disk.smart.power_on_hours != null ? `${disk.smart.power_on_hours.toLocaleString('vi-VN')} giờ` : 'N/A'}
                      · BB: {disk.smart.reallocated_sectors ?? 'N/A'}
                    {:else}
                      N/A
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>

      <!-- Lazy uPlot Historical Chart -->
      <section
        class="rounded-2xl border p-4 space-y-3"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="text-sm font-semibold">Lịch sử Nhiệt độ CPU & Tài nguyên</h2>
          <div class="inline-flex rounded-xl border p-0.5" style="border-color: var(--color-border-subtle); background-color: var(--color-surface-container);">
            {#each [['24h', '24 giờ'], ['7d', '7 ngày'], ['30d', '30 ngày']] as [id, label]}
              <button
                type="button"
                onclick={() => loadHistory(id as HistoryRange)}
                class="px-3 py-1 rounded-lg text-xs font-medium cursor-pointer"
                style={range === id
                  ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                  : 'color: var(--color-text-secondary);'}
              >
                {label}
              </button>
            {/each}
          </div>
        </div>
        <SystemCharts points={history} {cpuThreshold} />
      </section>

      <!-- Alert Rules & ntfy Configuration -->
      <section
        class="rounded-2xl border p-4 sm:p-5 space-y-4"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-1);"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <Icon name="bell" size={18} />
            <h2 class="text-sm font-semibold">Cấu hình Cảnh báo & Kênh ntfy</h2>
          </div>
          <span class="text-xs" style="color: var(--color-text-secondary);">Cooldown mặc định: 30 phút</span>
        </div>

        <form onsubmit={saveAlerts} class="space-y-4">
          <div>
            <label for="ntfy-topic" class="text-xs font-medium block mb-1" style="color: var(--color-text-secondary);">
              URL / Topic ntfy nhận cảnh báo & link Quick Tunnel
            </label>
            <input
              id="ntfy-topic"
              type="text"
              bind:value={ntfyTopic}
              placeholder="https://ntfy.sh/rustdrive-nas-..."
              class="w-full px-3.5 py-2 rounded-xl border text-sm font-mono min-h-[42px]"
              style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
            />
          </div>

          <div class="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
            <label class="space-y-1 text-xs">
              <span style="color: var(--color-text-secondary);">CPU tối đa (°C)</span>
              <input type="number" bind:value={cpuThreshold} min={40} max={105} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
            </label>
            <label class="space-y-1 text-xs">
              <span style="color: var(--color-text-secondary);">HDD tối đa (°C)</span>
              <input type="number" bind:value={hddThreshold} min={30} max={80} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
            </label>
            <label class="space-y-1 text-xs">
              <span style="color: var(--color-text-secondary);">SSD tối đa (°C)</span>
              <input type="number" bind:value={ssdThreshold} min={30} max={90} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
            </label>
            <label class="space-y-1 text-xs">
              <span style="color: var(--color-text-secondary);">RAM/Disk (%)</span>
              <input type="number" bind:value={ramThreshold} min={50} max={99} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
            </label>
            <label class="space-y-1 text-xs">
              <span style="color: var(--color-text-secondary);">Pin yếu (%)</span>
              <input type="number" bind:value={batteryLowThreshold} min={5} max={50} class="w-full px-3 py-2 rounded-xl border text-sm tabular-nums" style="background-color: var(--color-surface); border-color: var(--color-border);" />
            </label>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
            <label class="flex items-center gap-2 text-sm cursor-pointer">
              <input type="checkbox" bind:checked={tunnelAlertEnabled} class="w-4 h-4 accent-[var(--color-primary)]" />
              <span>Báo ngay qua ntfy khi URL Quick Tunnel thay đổi</span>
            </label>
            <button
              type="submit"
              disabled={savingAlerts}
              class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer min-h-[40px]"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              {savingAlerts ? 'Đang lưu...' : 'Lưu cấu hình ngưỡng'}
            </button>
          </div>
        </form>
      </section>
    {/if}
  </div>
</div>
