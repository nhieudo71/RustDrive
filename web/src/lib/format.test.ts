import { describe, expect, it } from 'vitest';
import {
  daysUntilTrashPurge,
  evaluatePasswordStrength,
  formatBytes,
  formatCountdownMmSs,
  formatDuration,
  formatTemp,
  getCpuTempTone,
  getDiskTempTone,
  getPreviewCategory,
  getUsagePctTone,
} from './format';

describe('format helpers', () => {
  it('formats byte sizes with Vietnamese comma decimal', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024)).toBe('1,0 KB');
    expect(formatBytes(1_572_864)).toBe('1,5 MB');
    expect(formatBytes(5 * 1024 * 1024 * 1024)).toBe('5,0 GB');
  });

  it('formats durations and countdowns', () => {
    expect(formatDuration(45)).toBe('45s');
    expect(formatDuration(125)).toBe('2:05');
    expect(formatDuration(3660)).toBe('1g 1p');
    expect(formatDuration(2 * 86400 + 6 * 3600)).toBe('2n 06g');
    expect(formatCountdownMmSs(300)).toBe('05:00');
    expect(formatCountdownMmSs(0)).toBe('00:00');
  });

  it('evaluates health tones and N/A fallback', () => {
    expect(formatTemp(null)).toBe('N/A');
    expect(formatTemp(58.4)).toBe('58°C');
    expect(getCpuTempTone(null)).toBe('neutral');
    expect(getCpuTempTone(58)).toBe('ok');
    expect(getCpuTempTone(75)).toBe('warn');
    expect(getCpuTempTone(88)).toBe('danger');
    expect(getDiskTempTone(48, 'hdd')).toBe('warn');
    expect(getDiskTempTone(52, 'hdd')).toBe('danger');
    expect(getDiskTempTone(60, 'ssd')).toBe('warn');
    expect(getUsagePctTone(92)).toBe('danger');
  });

  it('categorizes preview MIME and extensions accurately', () => {
    expect(getPreviewCategory('image/webp', 'photo.webp')).toBe('image');
    expect(getPreviewCategory('video/mp4', 'clip.mp4')).toBe('video');
    expect(getPreviewCategory('audio/mpeg', 'song.mp3')).toBe('audio');
    expect(getPreviewCategory('application/pdf', 'doc.pdf')).toBe('pdf');
    expect(
      getPreviewCategory(
        'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
        'report.docx'
      )
    ).toBe('docx');
    expect(getPreviewCategory(null, 'notes.docx')).toBe('docx');
    expect(
      getPreviewCategory(
        'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
        'budget.xlsx'
      )
    ).toBe('spreadsheet');
    expect(getPreviewCategory('text/csv', 'data.csv')).toBe('spreadsheet');
    expect(getPreviewCategory(null, 'legacy.xls')).toBe('spreadsheet');
    expect(getPreviewCategory(null, 'sheet.ods')).toBe('spreadsheet');
    expect(getPreviewCategory('application/zip', 'archive.zip')).toBe('archive');
    expect(getPreviewCategory('application/x-zip-compressed', 'backup.zip')).toBe('archive');
    expect(getPreviewCategory(null, 'docker-compose.yml')).toBe('text');
    expect(getPreviewCategory('text/plain', 'app.log')).toBe('text');
    expect(getPreviewCategory('application/octet-stream', 'firmware.bin')).toBe('other');
  });

  it('blocks scriptable/active MIME types from pdf/image/inline preview even with .pdf filename', () => {
    expect(getPreviewCategory('text/html', 'evil.pdf')).toBe('other');
    expect(getPreviewCategory('text/html; charset=utf-8', 'page.html')).toBe('other');
    expect(getPreviewCategory('application/xhtml+xml', 'evil.pdf')).toBe('other');
    expect(getPreviewCategory('image/svg+xml', 'vector.svg')).toBe('other');
    expect(getPreviewCategory('image/svg+xml', 'spoof.pdf')).toBe('other');
    expect(getPreviewCategory('application/xml', 'feed.xml')).toBe('other');
    expect(getPreviewCategory('text/xml', 'evil.pdf')).toBe('other');
  });

  it('calculates trash purge days and password strength', () => {
    const now = Date.UTC(2026, 11, 3, 12, 0, 0);
    const fiveDaysAgo = new Date(now - 5 * 86_400_000).toISOString();
    expect(daysUntilTrashPurge(fiveDaysAgo, 30, now)).toBe(25);
    expect(evaluatePasswordStrength('short').tone).toBe('danger');
    expect(evaluatePasswordStrength('StrongPass123!').tone).toBe('ok');
  });
});
