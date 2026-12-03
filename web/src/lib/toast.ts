export type ToastTone = 'info' | 'ok' | 'warn' | 'danger';

export interface ToastItem {
  id: string;
  message: string;
  tone: ToastTone;
  actionLabel?: string;
  onAction?: () => void | Promise<void>;
  durationMs: number;
}

class ToastStore {
  #items: ToastItem[] = [];
  #listeners = new Set<(items: ToastItem[]) => void>();
  #timers = new Map<string, ReturnType<typeof setTimeout>>();

  get items(): ToastItem[] {
    return this.#items;
  }

  subscribe(fn: (items: ToastItem[]) => void): () => void {
    this.#listeners.add(fn);
    fn(this.#items);
    return () => this.#listeners.delete(fn);
  }

  #emit(): void {
    for (const fn of this.#listeners) fn(this.#items);
  }

  show(
    message: string,
    options?: {
      tone?: ToastTone;
      actionLabel?: string;
      onAction?: () => void | Promise<void>;
      durationMs?: number;
    }
  ): string {
    const id = `t_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
    const durationMs = options?.durationMs ?? (options?.onAction ? 7000 : 4200);
    const item: ToastItem = {
      id,
      message,
      tone: options?.tone ?? 'info',
      actionLabel: options?.actionLabel,
      onAction: options?.onAction,
      durationMs,
    };

    this.#items = [...this.#items.slice(-3), item];
    this.#emit();

    if (durationMs > 0) {
      const timer = setTimeout(() => this.dismiss(id), durationMs);
      this.#timers.set(id, timer);
    }
    return id;
  }

  dismiss(id: string): void {
    const timer = this.#timers.get(id);
    if (timer) {
      clearTimeout(timer);
      this.#timers.delete(id);
    }
    this.#items = this.#items.filter((item) => item.id !== id);
    this.#emit();
  }

  async triggerAction(id: string): Promise<void> {
    const item = this.#items.find((t) => t.id === id);
    if (!item?.onAction) return;
    this.dismiss(id);
    await item.onAction();
  }
}

export const toastStore = new ToastStore();
