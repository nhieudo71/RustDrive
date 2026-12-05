// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { sanitizeDocxHtml } from './sanitizeHtml';

describe('sanitizeDocxHtml', () => {
  it('preserves safe formatting, headings, lists, and tables', () => {
    const input =
      '<h1>Báo cáo</h1><p>Đoạn <strong>đậm</strong>, <em>nghiêng</em>, <u>gạch chân</u>, <s>gạch ngang</s>.</p>' +
      '<ul><li>Mục 1</li></ul><table><thead><tr><th colspan="2">Tiêu đề</th></tr></thead><tbody><tr><td>A</td><td>B</td></tr></tbody></table>';
    const out = sanitizeDocxHtml(input);
    expect(out).toContain('<h1>Báo cáo</h1>');
    expect(out).toContain('<strong>đậm</strong>');
    expect(out).toContain('<th colspan="2">Tiêu đề</th>');
    expect(out).toContain('<td>A</td>');
  });

  it('strips script, iframe, style, and event handlers', () => {
    const input =
      '<p onclick="alert(1)" onmouseover="evil()">Hello</p>' +
      '<script>alert("xss")</script>' +
      '<iframe src="https://evil.example"></iframe>' +
      '<style>body{display:none}</style>';
    const out = sanitizeDocxHtml(input);
    expect(out).toBe('<p>Hello</p>');
    expect(out).not.toContain('onclick');
    expect(out).not.toContain('script');
    expect(out).not.toContain('iframe');
    expect(out).not.toContain('style');
  });

  it('blocks javascript: and data:text/html links while allowing https/mailto', () => {
    const input =
      '<a href="javascript:alert(1)">Bad</a>' +
      '<a href="data:text/html,<script>alert(1)</script>">Bad2</a>' +
      '<a href="https://example.com/doc">Good</a>';
    const out = sanitizeDocxHtml(input);
    expect(out).not.toContain('javascript:');
    expect(out).not.toContain('data:text/html');
    expect(out).toContain('href="https://example.com/doc"');
    expect(out).toContain('rel="noopener noreferrer"');
  });

  it('allows only png/jpeg/webp base64 data images and strips svg/remote/html images', () => {
    const input =
      '<img src="data:image/png;base64,iVBORw0KGgo=" alt="ok">' +
      '<img src="data:image/svg+xml;base64,PHN2Zz4=" alt="svg">' +
      '<img src="https://tracker.evil/pixel.png" alt="remote">';
    const out = sanitizeDocxHtml(input);
    expect(out).toContain('data:image/png;base64,iVBORw0KGgo=');
    expect(out).not.toContain('svg+xml');
    expect(out).not.toContain('tracker.evil');
  });
});
