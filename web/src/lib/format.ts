/**
 * Formatting helpers for RustDrive (Vietnamese locale conventions, tabular-nums ready).
 */

const SIZE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB'] as const;

export function formatBytes(bytes: number, decimals = 1): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B';
  if (bytes === 0) return '0 B';
  const k = 1024;
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), SIZE_UNITS.length - 1);
  const value = bytes / Math.pow(k, idx);
  if (idx === 0) return `${Math.round(value)} B`;
  const formatted = value.toFixed(decimals).replace('.', ',');
  return `${formatted} ${SIZE_UNITS[idx]}`;
}

export function formatSpeed(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0 B/s';
  return `${formatBytes(bytesPerSec)}/s`;
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0s';
  const s = Math.floor(seconds);
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  const remS = s % 60;
  if (m < 60) return `${m}:${String(remS).padStart(2, '0')}`;
  const h = Math.floor(m / 60);
  const remM = m % 60;
  if (h < 24) return `${h}g ${remM}p`;
  const d = Math.floor(h / 24);
  const remH = h % 24;
  return `${d}n ${String(remH).padStart(2, '0')}g`;
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '—';
  const dd = String(d.getDate()).padStart(2, '0');
  const mm = String(d.getMonth() + 1).padStart(2, '0');
  const yyyy = d.getFullYear();
  const hh = String(d.getHours()).padStart(2, '0');
  const min = String(d.getMinutes()).padStart(2, '0');
  return `${dd}/${mm}/${yyyy} ${hh}:${min}`;
}

export function formatRelativeTime(iso: string | null | undefined, nowMs = Date.now()): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '—';
  const diffSec = Math.floor((nowMs - d.getTime()) / 1000);
  if (diffSec < 60) return 'Vừa xong';
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin} phút trước`;
  const diffHour = Math.floor(diffMin / 60);
  if (diffHour < 24) return `${diffHour} giờ trước`;
  const diffDay = Math.floor(diffHour / 24);
  if (diffDay < 7) return `${diffDay} ngày trước`;
  return formatDateTime(iso);
}

export function daysUntilTrashPurge(trashedAt: string | null, retentionDays = 30, nowMs = Date.now()): number {
  if (!trashedAt) return retentionDays;
  const t = new Date(trashedAt).getTime();
  if (Number.isNaN(t)) return retentionDays;
  const elapsedDays = Math.floor((nowMs - t) / 86_400_000);
  return Math.max(0, retentionDays - elapsedDays);
}

export type HealthTone = 'ok' | 'warn' | 'danger' | 'neutral';

export function getCpuTempTone(tempC: number | null | undefined): HealthTone {
  if (tempC == null || !Number.isFinite(tempC)) return 'neutral';
  if (tempC > 85) return 'danger';
  if (tempC >= 70) return 'warn';
  return 'ok';
}

export function getDiskTempTone(tempC: number | null | undefined, role: 'ssd' | 'hdd' | 'other'): HealthTone {
  if (tempC == null || !Number.isFinite(tempC)) return 'neutral';
  if (role === 'ssd') {
    if (tempC > 65) return 'danger';
    if (tempC >= 55) return 'warn';
    return 'ok';
  }
  if (tempC > 50) return 'danger';
  if (tempC >= 45) return 'warn';
  return 'ok';
}

export function getUsagePctTone(pct: number | null | undefined): HealthTone {
  if (pct == null || !Number.isFinite(pct)) return 'neutral';
  if (pct >= 90) return 'danger';
  if (pct >= 75) return 'warn';
  return 'ok';
}

export function formatTemp(tempC: number | null | undefined): string {
  if (tempC == null || !Number.isFinite(tempC)) return 'N/A';
  return `${Math.round(tempC)}°C`;
}

export function formatCountdownMmSs(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
}

export type PreviewCategory =
  | 'image'
  | 'video'
  | 'audio'
  | 'pdf'
  | 'docx'
  | 'spreadsheet'
  | 'archive'
  | 'text'
  | 'other';

const BLOCKED_ACTIVE_MIMES = new Set([
  'text/html',
  'application/xhtml+xml',
  'image/svg+xml',
  'application/xml',
  'text/xml',
]);

const SPREADSHEET_MIMES = new Set([
  'text/csv',
  'application/csv',
  'application/vnd.ms-excel',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
  'application/vnd.ms-excel.sheet.macroenabled.12',
  'application/vnd.ms-excel.sheet.binary.macroenabled.12',
  'application/vnd.oasis.opendocument.spreadsheet',
]);

const SPREADSHEET_EXTS = new Set(['xlsx', 'xls', 'xlsm', 'xlsb', 'ods', 'csv']);

const ARCHIVE_MIMES = new Set([
  'application/zip',
  'application/x-zip-compressed',
  'application/zip-compressed',
]);

const TEXT_EXTS = new Set([
  'txt',
  'md',
  'json',
  'ts',
  'js',
  'svelte',
  'rs',
  'py',
  'kt',
  'yaml',
  'yml',
  'toml',
  'css',
  'sh',
  'ps1',
  'log',
  'sql',
  'ini',
  'conf',
  'env',
  'gitignore',
]);

export function getPreviewCategory(mime: string | null | undefined, name: string): PreviewCategory {
  const m = (mime || '').split(';')[0].trim().toLowerCase();
  if (BLOCKED_ACTIVE_MIMES.has(m)) return 'other';
  const ext = name.split('.').pop()?.toLowerCase() ?? '';
  if (m.startsWith('image/')) return 'image';
  if (m.startsWith('video/')) return 'video';
  if (m.startsWith('audio/')) return 'audio';
  if (m === 'application/pdf' || ext === 'pdf') return 'pdf';
  if (
    m === 'application/vnd.openxmlformats-officedocument.wordprocessingml.document' ||
    ext === 'docx'
  ) {
    return 'docx';
  }
  if (SPREADSHEET_MIMES.has(m) || SPREADSHEET_EXTS.has(ext)) {
    return 'spreadsheet';
  }
  if (ARCHIVE_MIMES.has(m) || ext === 'zip') {
    return 'archive';
  }
  if (
    m.startsWith('text/') ||
    m === 'application/json' ||
    m === 'application/javascript' ||
    m === 'application/toml' ||
    m === 'application/yaml' ||
    TEXT_EXTS.has(ext)
  ) {
    return 'text';
  }
  return 'other';
}

export function evaluatePasswordStrength(password: string): {
  score: number; // 0..5
  label: string;
  tone: HealthTone;
} {
  if (!password) return { score: 0, label: 'Chưa nhập', tone: 'neutral' };
  let score = 0;
  if (password.length >= 8) score++;
  if (password.length >= 10) score++;
  if (/[a-z]/.test(password) && /[A-Z]/.test(password)) score++;
  if (/\d/.test(password)) score++;
  if (/[^A-Za-z0-9]/.test(password)) score++;

  if (password.length < 10) {
    return { score: Math.min(score, 2), label: 'Quá ngắn (tối thiểu 10 ký tự)', tone: 'danger' };
  }
  if (score <= 2) return { score, label: 'Trung bình', tone: 'warn' };
  if (score <= 4) return { score, label: 'Khá mạnh (Argon2id)', tone: 'ok' };
  return { score: 5, label: 'Rất mạnh (Argon2id)', tone: 'ok' };
}
