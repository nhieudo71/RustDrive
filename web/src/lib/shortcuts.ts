export interface ShortcutHandlers {
  onSearch?: () => void;
  onRename?: () => void;
  onDelete?: () => void;
  onSelectAll?: () => void;
  onPreview?: () => void;
  onEscape?: () => void;
  onStar?: () => void;
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  return (
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    tag === 'SELECT' ||
    target.isContentEditable
  );
}

export function attachShortcuts(handlers: ShortcutHandlers): () => void {
  const onKeyDown = (event: KeyboardEvent) => {
    const mod = event.ctrlKey || event.metaKey;

    if (event.key === 'Escape') {
      handlers.onEscape?.();
      return;
    }

    if (mod && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      handlers.onSearch?.();
      return;
    }

    if (isEditableTarget(event.target)) {
      return;
    }

    if (mod && event.key.toLowerCase() === 'a') {
      if (handlers.onSelectAll) {
        event.preventDefault();
        handlers.onSelectAll();
      }
      return;
    }

    if (event.key === 'F2') {
      if (handlers.onRename) {
        event.preventDefault();
        handlers.onRename();
      }
      return;
    }

    if (event.key === 'Delete' || event.key === 'Backspace') {
      if (event.key === 'Delete' && handlers.onDelete) {
        event.preventDefault();
        handlers.onDelete();
      }
      return;
    }

    if (event.key === ' ' && handlers.onPreview) {
      event.preventDefault();
      handlers.onPreview();
      return;
    }

    if (event.key.toLowerCase() === 's' && !mod && handlers.onStar) {
      event.preventDefault();
      handlers.onStar();
    }
  };

  window.addEventListener('keydown', onKeyDown);
  return () => window.removeEventListener('keydown', onKeyDown);
}
