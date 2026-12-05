const ALLOWED_TAGS = new Set([
  'p',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'ul',
  'ol',
  'li',
  'strong',
  'em',
  'u',
  's',
  'blockquote',
  'pre',
  'code',
  'table',
  'thead',
  'tbody',
  'tr',
  'th',
  'td',
  'br',
  'hr',
  'a',
  'img',
]);

const DROP_WITH_CHILDREN = new Set([
  'script',
  'iframe',
  'style',
  'object',
  'embed',
  'svg',
  'math',
  'noscript',
  'template',
  'frame',
  'frameset',
  'applet',
  'form',
  'textarea',
  'select',
  'option',
]);

const ALLOWED_IMAGE_DATA_PREFIXES = [
  'data:image/png;base64,',
  'data:image/jpeg;base64,',
  'data:image/webp;base64,',
];

function isSafeHref(raw: string): boolean {
  const cleaned = raw.replace(/[\u0000-\u0020]+/g, '').trim().toLowerCase();
  if (!cleaned) return false;
  if (cleaned.startsWith('#')) return true;
  return (
    cleaned.startsWith('http://') ||
    cleaned.startsWith('https://') ||
    cleaned.startsWith('mailto:')
  );
}

function isSafeImageSrc(raw: string): boolean {
  const trimmed = raw.trim();
  const lower = trimmed.toLowerCase();
  return ALLOWED_IMAGE_DATA_PREFIXES.some((prefix) => lower.startsWith(prefix));
}

function sanitizeNode(node: Node, doc: Document): Node | null {
  if (node.nodeType === 3) {
    return doc.createTextNode(node.textContent ?? '');
  }
  if (node.nodeType !== 1) {
    return null;
  }

  const el = node as Element;
  const tag = el.tagName.toLowerCase();

  if (DROP_WITH_CHILDREN.has(tag)) {
    return null;
  }

  if (!ALLOWED_TAGS.has(tag)) {
    const frag = doc.createDocumentFragment();
    for (const child of Array.from(el.childNodes)) {
      const cleanChild = sanitizeNode(child, doc);
      if (cleanChild) frag.appendChild(cleanChild);
    }
    return frag;
  }

  if (tag === 'img') {
    const src = el.getAttribute('src') ?? '';
    if (!isSafeImageSrc(src)) {
      return null;
    }
    const cleanImg = doc.createElement('img');
    cleanImg.setAttribute('src', src.trim());
    const alt = el.getAttribute('alt');
    if (alt) cleanImg.setAttribute('alt', alt);
    return cleanImg;
  }

  const cleanEl = doc.createElement(tag);

  if (tag === 'a') {
    const href = el.getAttribute('href') ?? '';
    if (isSafeHref(href)) {
      cleanEl.setAttribute('href', href.trim());
      cleanEl.setAttribute('target', '_blank');
      cleanEl.setAttribute('rel', 'noopener noreferrer');
    }
    const title = el.getAttribute('title');
    if (title) cleanEl.setAttribute('title', title);
  } else if (tag === 'td' || tag === 'th') {
    for (const spanAttr of ['colspan', 'rowspan']) {
      const val = el.getAttribute(spanAttr);
      if (val && /^[1-9]\d{0,2}$/.test(val.trim())) {
        cleanEl.setAttribute(spanAttr, val.trim());
      }
    }
  }

  for (const child of Array.from(el.childNodes)) {
    const cleanChild = sanitizeNode(child, doc);
    if (cleanChild) cleanEl.appendChild(cleanChild);
  }

  return cleanEl;
}

/**
 * Strictly sanitizes HTML produced by mammoth.convertToHtml for safe rendering.
 * Strips active content (<script>, <iframe>, <style>, on* handlers, javascript:/data:text/html URLs).
 */
export function sanitizeDocxHtml(rawHtml: string): string {
  if (!rawHtml) return '';
  const parser = new DOMParser();
  const parsed = parser.parseFromString(rawHtml, 'text/html');
  const outDoc = parsed.implementation.createHTMLDocument('');
  const container = outDoc.createElement('div');

  for (const child of Array.from(parsed.body.childNodes)) {
    const clean = sanitizeNode(child, outDoc);
    if (clean) container.appendChild(clean);
  }

  return container.innerHTML;
}
