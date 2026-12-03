<script lang="ts">
  import { formatBytes, getUsagePctTone } from '../lib/format';
  import type { StorageQuota } from '../lib/api/types';

  interface Props {
    quota: StorageQuota | null;
    compact?: boolean;
  }

  let { quota, compact = false }: Props = $props();

  let pct = $derived.by(() => {
    if (!quota || quota.quota_bytes <= 0) return 0;
    return Math.min(100, Math.round((quota.used_bytes / quota.quota_bytes) * 1000) / 10);
  });

  let barColor = $derived.by(() => {
    const tone = getUsagePctTone(pct);
    if (tone === 'danger') return 'var(--status-danger)';
    if (tone === 'warn') return 'var(--status-warn)';
    return 'var(--color-primary)';
  });
</script>

{#if quota}
  {#if compact}
    <div
      class="px-2 py-2 flex flex-col items-center gap-1"
      title={quota.quota_bytes > 0
        ? `${formatBytes(quota.used_bytes)} / ${formatBytes(quota.quota_bytes)}`
        : `${formatBytes(quota.used_bytes)} (Không giới hạn)`}
    >
      <div
        class="w-10 h-1.5 rounded-full overflow-hidden"
        style="background-color: var(--color-surface-container-highest);"
      >
        <div
          class="h-full rounded-full transition-all"
          style="width: {quota.quota_bytes > 0 ? pct : 15}%; background-color: {barColor};"
        ></div>
      </div>
      <span class="text-[10px] tabular-nums" style="color: var(--color-text-secondary);">
        {quota.quota_bytes > 0 ? `${Math.round(pct)}%` : formatBytes(quota.used_bytes, 0)}
      </span>
    </div>
  {:else}
    <div class="px-3 py-3 rounded-xl" style="background-color: var(--color-surface-container);">
      <div class="flex items-center justify-between text-xs font-medium mb-1.5">
        <span style="color: var(--color-text-primary);">Bộ nhớ cá nhân</span>
        {#if quota.quota_bytes > 0}
          <span class="tabular-nums" style="color: var(--color-text-secondary);">
            {pct.toFixed(1).replace('.', ',')}%
          </span>
        {:else}
          <span style="color: var(--color-text-secondary);">Không giới hạn</span>
        {/if}
      </div>
      <div
        class="w-full h-2 rounded-full overflow-hidden"
        style="background-color: var(--color-surface-container-highest);"
        role="progressbar"
        aria-valuenow={quota.quota_bytes > 0 ? Math.round(pct) : 0}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-label="Dung lượng bộ nhớ đã dùng"
      >
        <div
          class="h-full rounded-full transition-all"
          style="width: {quota.quota_bytes > 0 ? pct : 12}%; background-color: {barColor};"
        ></div>
      </div>
      <div class="mt-1.5 text-xs tabular-nums" style="color: var(--color-text-secondary);">
        {#if quota.quota_bytes > 0}
          {formatBytes(quota.used_bytes)} / {formatBytes(quota.quota_bytes)}
        {:else}
          Đã dùng {formatBytes(quota.used_bytes)}
        {/if}
      </div>
    </div>
  {/if}
{/if}
