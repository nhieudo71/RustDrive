<script lang="ts">
  interface Props {
    compact?: boolean;
    size?: number;
  }
  let { compact = false, size = 32 }: Props = $props();
</script>

<span class="inline-flex items-center gap-2.5 select-none">
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 64 64"
    width={size}
    height={size}
    role="img"
    aria-hidden="true"
  >
    <path
      fill="#1A73E8"
      d="M 30.46,19.49 Q 31.06,20.52 30.46,21.56 L 13.46,51.01 Q 12.56,52.57 11.66,51.01 L 7.69,44.13 Q 6.79,42.57 7.69,41.01 L 24.39,12.09 Q 25.29,10.53 26.19,12.09 Z"
    />
    <path
      fill="#4C8DF6"
      d="M 46.64,42.18 Q 45.44,42.18 44.84,41.14 L 27.84,11.69 Q 26.94,10.13 28.74,10.13 L 36.68,10.13 Q 38.48,10.13 39.38,11.69 L 56.08,40.61 Q 56.98,42.17 55.18,42.17 Z"
    />
    <path
      fill="#1557B0"
      d="M 18.90,44.84 Q 19.50,43.80 20.70,43.80 L 54.70,43.80 Q 56.50,43.80 55.60,45.36 L 51.63,52.24 Q 50.73,53.80 48.93,53.80 L 15.53,53.80 Q 13.73,53.80 14.63,52.24 Z"
    />
    <path
      fill="#C85A32"
      fill-rule="evenodd"
      d="M 30.50,31.37 L 30.73,29.53 L 33.27,29.53 L 33.50,31.37 L 34.83,32.13 L 36.53,31.42 L 37.80,33.61 L 36.33,34.74 L 36.33,36.26 L 37.80,37.39 L 36.53,39.58 L 34.83,38.87 L 33.50,39.63 L 33.27,41.47 L 30.73,41.47 L 30.50,39.63 L 29.17,38.87 L 27.47,39.58 L 26.20,37.39 L 27.67,36.26 L 27.67,34.74 L 26.20,33.61 L 27.47,31.42 L 29.17,32.13 Z M 32.00,33.50 A 2.0,2.0 0 1,0 32.00,37.50 A 2.0,2.0 0 1,0 32.00,33.50 Z"
    />
  </svg>
  {#if !compact}
    <span class="text-xl tracking-tight leading-none">
      <span class="font-bold" style="color: var(--color-accent);">Rust</span><span
        class="font-semibold"
        style="color: var(--color-text-primary);">Drive</span
      >
    </span>
  {/if}
</span>
