<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import { formatTemp, getCpuTempTone } from '../lib/format';
  import Icon from './Icon.svelte';

  interface Props {
    onclick?: () => void;
  }
  let { onclick }: Props = $props();

  let tempC = $state<number | null>(null);
  let summary = $state<string>('N/A');
  let timer: ReturnType<typeof setInterval> | null = null;

  async function refreshTemp() {
    try {
      const stats = await api.getSystemStats();
      tempC = stats.cpu.temp_package_c;
      summary = stats.cpu.temp_summary || formatTemp(tempC);
    } catch {
      // Keep last known or N/A silently
    }
  }

  onMount(() => {
    void refreshTemp();
    timer = setInterval(refreshTemp, 15_000);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
  });

  let badgeStyle = $derived.by(() => {
    const tone = getCpuTempTone(tempC);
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
  });
</script>

<button
  type="button"
  onclick={onclick}
  class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-full border text-xs font-medium tabular-nums cursor-pointer min-h-[36px] sm:min-h-[34px] transition-opacity hover:opacity-90"
  style={badgeStyle}
  title="Nhiệt độ CPU máy chủ NAS — Nhấn để mở Dashboard Hệ thống"
  aria-label="Nhiệt độ CPU: {tempC !== null ? formatTemp(tempC) : summary}. Mở Dashboard Hệ thống"
>
  <Icon name="thermometer" size={15} />
  <span>{tempC !== null ? formatTemp(tempC) : summary}</span>
</button>
