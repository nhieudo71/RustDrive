<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { MetricsHistoryPoint } from '../lib/api/types';

  interface Props {
    points: MetricsHistoryPoint[];
    cpuThreshold?: number;
  }

  let { points, cpuThreshold = 85 }: Props = $props();

  let hostEl = $state<HTMLDivElement | null>(null);
  let chartInstance: { destroy: () => void; setData: (data: unknown) => void; setSize: (s: { width: number; height: number }) => void } | null = null;
  let uPlotCtor: (new (opts: unknown, data: unknown, targ: HTMLElement) => typeof chartInstance) | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let loadError = $state<string | null>(null);

  function buildSeriesData(list: MetricsHistoryPoint[]) {
    const ts = list.map((p) => Math.floor(new Date(p.ts).getTime() / 1000));
    const temps = list.map((p) => p.cpu_temp_max);
    const rams = list.map((p) => p.ram_used_pct);
    const cpus = list.map((p) => p.cpu_pct_avg);
    return [ts, temps, rams, cpus];
  }

  function renderChart() {
    if (!hostEl || !uPlotCtor || points.length === 0) return;
    const width = Math.max(280, hostEl.clientWidth || 640);
    const height = 240;
    const data = buildSeriesData(points);

    if (chartInstance) {
      chartInstance.setData(data);
      return;
    }

    const styles = getComputedStyle(document.documentElement);
    const textColor = styles.getPropertyValue('--color-text-secondary').trim() || '#444746';
    const gridColor = styles.getPropertyValue('--color-border-subtle').trim() || '#E1E3E1';
    const primaryColor = styles.getPropertyValue('--color-primary').trim() || '#1A73E8';
    const accentColor = styles.getPropertyValue('--color-accent').trim() || '#C85A32';
    const okColor = styles.getPropertyValue('--status-ok').trim() || '#146C2E';

    const opts = {
      width,
      height,
      scales: {
        x: { time: true },
        y: { range: [0, 105] },
      },
      axes: [
        {
          stroke: textColor,
          grid: { stroke: gridColor, width: 1 },
        },
        {
          stroke: textColor,
          grid: { stroke: gridColor, width: 1 },
          values: (_u: unknown, vals: number[]) => vals.map((v) => `${v}`),
        },
      ],
      series: [
        {},
        {
          label: 'Nhiệt CPU (°C)',
          stroke: accentColor,
          width: 2,
          value: (_u: unknown, v: number | null) => (v == null ? 'N/A' : `${v.toFixed(1)}°C`),
        },
        {
          label: 'RAM (%)',
          stroke: primaryColor,
          width: 2,
          value: (_u: unknown, v: number | null) => (v == null ? 'N/A' : `${v.toFixed(1)}%`),
        },
        {
          label: 'CPU (%)',
          stroke: okColor,
          width: 1.5,
          dash: [4, 3],
          value: (_u: unknown, v: number | null) => (v == null ? 'N/A' : `${v.toFixed(1)}%`),
        },
      ],
      hooks: {
        draw: [
          (u: { ctx: CanvasRenderingContext2D; bbox: { left: number; width: number }; valToPos: (v: number, scale: string, canvas?: boolean) => number }) => {
            const y = u.valToPos(cpuThreshold, 'y', true);
            const ctx = u.ctx;
            ctx.save();
            ctx.strokeStyle = '#B3261E';
            ctx.lineWidth = 1;
            ctx.setLineDash([5, 4]);
            ctx.beginPath();
            ctx.moveTo(u.bbox.left, y);
            ctx.lineTo(u.bbox.left + u.bbox.width, y);
            ctx.stroke();
            ctx.restore();
          },
        ],
      },
    };

    chartInstance = new uPlotCtor(opts, data, hostEl);
  }

  $effect(() => {
    // Re-render when points or threshold change
    void points;
    void cpuThreshold;
    renderChart();
  });

  onMount(async () => {
    try {
      const [{ default: uPlot }] = await Promise.all([
        import('uplot'),
        import('uplot/dist/uPlot.min.css'),
      ]);
      uPlotCtor = uPlot as unknown as typeof uPlotCtor;
      renderChart();

      if (hostEl && typeof ResizeObserver !== 'undefined') {
        resizeObserver = new ResizeObserver((entries) => {
          const w = entries[0]?.contentRect.width;
          if (w && chartInstance) {
            chartInstance.setSize({ width: Math.max(280, Math.floor(w)), height: 240 });
          }
        });
        resizeObserver.observe(hostEl);
      }
    } catch (e) {
      loadError = e instanceof Error ? e.message : 'Không tải được thư viện biểu đồ uPlot';
    }
  });

  onDestroy(() => {
    resizeObserver?.disconnect();
    chartInstance?.destroy();
    chartInstance = null;
  });
</script>

{#if loadError}
  <div class="p-4 text-sm" style="color: var(--status-danger);">{loadError}</div>
{:else if points.length === 0}
  <div class="h-60 flex items-center justify-center text-sm" style="color: var(--color-text-secondary);">
    Chưa có dữ liệu lịch sử hệ thống.
  </div>
{:else}
  <div bind:this={hostEl} class="w-full overflow-x-auto"></div>
{/if}
