import { api, isMockMode } from './api/client';

export const TUS_VERSION = '1.0.0';
/** Strictly <= 50 MiB for Cloudflare Quick Tunnel 100 MB/req compatibility */
export const MAX_TUS_CHUNK_BYTES = 50 * 1024 * 1024; // 52,428,800 bytes
export const DEFAULT_TUS_CHUNK_BYTES = 16 * 1024 * 1024; // 16 MiB default

export type UploadStatus =
  | 'queued'
  | 'uploading'
  | 'paused'
  | 'completed'
  | 'error'
  | 'cancelled';

export interface UploadTask {
  id: string;
  file: File;
  parentId: number | null;
  uploadUrl: string | null;
  offset: number;
  totalBytes: number;
  status: UploadStatus;
  speedBytesPerSec: number;
  etaSeconds: number | null;
  errorMessage: string | null;
  errorCode: string | null;
  nodeId: number | null;
  chunkSize: number;
}

export interface TusTransport {
  createUpload(params: {
    endpoint: string;
    totalBytes: number;
    metadataHeader: string;
  }): Promise<{ uploadUrl: string; offset: number }>;
  headUpload(uploadUrl: string): Promise<{ offset: number; length: number }>;
  patchChunk(params: {
    uploadUrl: string;
    offset: number;
    chunk: Blob;
    signal: AbortSignal;
    onProgress: (loadedBytesInChunk: number) => void;
  }): Promise<{ offset: number; nodeId: number | null }>;
  deleteUpload(uploadUrl: string): Promise<void>;
}

export function encodeBase64Utf8(input: string): string {
  const bytes = new TextEncoder().encode(input);
  let binary = '';
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary);
}

export function buildTusMetadata(params: {
  filename: string;
  mime?: string;
  parentId: number | null;
}): string {
  const pairs: string[] = [`filename ${encodeBase64Utf8(params.filename)}`];
  if (params.mime) {
    pairs.push(`mime ${encodeBase64Utf8(params.mime)}`);
  }
  if (params.parentId !== null) {
    pairs.push(`parent_id ${encodeBase64Utf8(String(params.parentId))}`);
  }
  return pairs.join(',');
}

export function clampChunkSize(requestedBytes?: number): number {
  const size = requestedBytes ?? DEFAULT_TUS_CHUNK_BYTES;
  if (!Number.isFinite(size) || size <= 0) return DEFAULT_TUS_CHUNK_BYTES;
  return Math.min(Math.floor(size), MAX_TUS_CHUNK_BYTES);
}

export class TusHttpError extends Error {
  readonly status: number;
  readonly code: string;
  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

export function createBrowserTusTransport(): TusTransport {
  return {
    async createUpload({ endpoint, totalBytes, metadataHeader }) {
      const res = await fetch(endpoint, {
        method: 'POST',
        credentials: 'include',
        headers: {
          'Tus-Resumable': TUS_VERSION,
          'Upload-Length': String(totalBytes),
          ...(metadataHeader ? { 'Upload-Metadata': metadataHeader } : {}),
        },
      });
      if (!res.ok) {
        let code = `HTTP_${res.status}`;
        let msg = res.status === 507 ? 'Hết dung lượng lưu trữ' : 'Không thể khởi tạo phiên tải lên';
        try {
          const json = (await res.json()) as { code?: string; message?: string };
          if (json.code) code = json.code;
          if (json.message) msg = json.message;
        } catch {
          // ignore
        }
        throw new TusHttpError(res.status, code, msg);
      }
      const location = res.headers.get('Location');
      if (!location) throw new TusHttpError(500, 'MISSING_LOCATION', 'Thiếu Location từ máy chủ tus');
      const offset = Number(res.headers.get('Upload-Offset') ?? '0');
      return { uploadUrl: location, offset: Number.isFinite(offset) ? offset : 0 };
    },

    async headUpload(uploadUrl) {
      const res = await fetch(uploadUrl, {
        method: 'HEAD',
        credentials: 'include',
        headers: { 'Tus-Resumable': TUS_VERSION },
      });
      if (!res.ok) {
        throw new TusHttpError(res.status, `HTTP_${res.status}`, 'Không thể truy vấn tiến trình tải lên');
      }
      const offset = Number(res.headers.get('Upload-Offset') ?? '0');
      const length = Number(res.headers.get('Upload-Length') ?? '0');
      return { offset, length };
    },

    patchChunk({ uploadUrl, offset, chunk, signal, onProgress }) {
      return new Promise((resolve, reject) => {
        if (chunk.size > MAX_TUS_CHUNK_BYTES) {
          reject(new TusHttpError(413, 'CHUNK_TOO_LARGE', 'Chunk vượt quá giới hạn 50 MiB'));
          return;
        }
        const xhr = new XMLHttpRequest();
        xhr.open('PATCH', uploadUrl, true);
        xhr.withCredentials = true;
        xhr.setRequestHeader('Tus-Resumable', TUS_VERSION);
        xhr.setRequestHeader('Upload-Offset', String(offset));
        xhr.setRequestHeader('Content-Type', 'application/offset+octet-stream');

        const abortHandler = () => xhr.abort();
        signal.addEventListener('abort', abortHandler, { once: true });

        xhr.upload.onprogress = (ev) => {
          if (ev.lengthComputable) onProgress(ev.loaded);
        };

        xhr.onload = () => {
          signal.removeEventListener('abort', abortHandler);
          if (xhr.status >= 200 && xhr.status < 300) {
            const nextOffset = Number(xhr.getResponseHeader('Upload-Offset') ?? offset + chunk.size);
            const rawNodeId = xhr.getResponseHeader('X-Node-Id');
            const nodeId = rawNodeId ? Number(rawNodeId) : null;
            resolve({ offset: nextOffset, nodeId: Number.isFinite(nodeId) ? nodeId : null });
          } else {
            let code = `HTTP_${xhr.status}`;
            let msg = xhr.status === 507 ? 'Hết dung lượng lưu trữ' : `Lỗi tải chunk (${xhr.status})`;
            try {
              const json = JSON.parse(xhr.responseText) as { code?: string; message?: string };
              if (json.code) code = json.code;
              if (json.message) msg = json.message;
            } catch {
              // ignore
            }
            reject(new TusHttpError(xhr.status, code, msg));
          }
        };

        xhr.onerror = () => {
          signal.removeEventListener('abort', abortHandler);
          reject(new TusHttpError(0, 'NETWORK_ERROR', 'Mất kết nối mạng khi đang tải lên'));
        };

        xhr.onabort = () => {
          signal.removeEventListener('abort', abortHandler);
          reject(new DOMException('Aborted', 'AbortError'));
        };

        xhr.send(chunk);
      });
    },

    async deleteUpload(uploadUrl) {
      await fetch(uploadUrl, {
        method: 'DELETE',
        credentials: 'include',
        headers: { 'Tus-Resumable': TUS_VERSION },
      }).catch(() => undefined);
    },
  };
}

export class TusUploadManager {
  #tasks: UploadTask[] = [];
  #listeners = new Set<(tasks: UploadTask[]) => void>();
  #controllers = new Map<string, AbortController>();
  #activeCount = 0;
  #maxConcurrent: number;
  #chunkSize: number;
  #transport: TusTransport;
  #onCompleted?: (task: UploadTask) => void;

  constructor(options?: {
    maxConcurrent?: number;
    chunkSize?: number;
    transport?: TusTransport;
    onCompleted?: (task: UploadTask) => void;
  }) {
    this.#maxConcurrent = options?.maxConcurrent ?? 2;
    this.#chunkSize = clampChunkSize(options?.chunkSize);
    this.#transport = options?.transport ?? createBrowserTusTransport();
    this.#onCompleted = options?.onCompleted;
  }

  get tasks(): UploadTask[] {
    return this.#tasks;
  }

  setOnCompleted(cb: (task: UploadTask) => void): void {
    this.#onCompleted = cb;
  }

  subscribe(fn: (tasks: UploadTask[]) => void): () => void {
    this.#listeners.add(fn);
    fn(this.#tasks);
    return () => this.#listeners.delete(fn);
  }

  #emit(): void {
    for (const fn of this.#listeners) fn(this.#tasks);
  }

  #updateTask(id: string, patch: Partial<UploadTask>): void {
    this.#tasks = this.#tasks.map((t) => (t.id === id ? { ...t, ...patch } : t));
    this.#emit();
  }

  enqueue(files: File[] | FileList, parentId: number | null): UploadTask[] {
    const list = Array.from(files);
    const created: UploadTask[] = list.map((file) => ({
      id: `up_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`,
      file,
      parentId,
      uploadUrl: null,
      offset: 0,
      totalBytes: file.size,
      status: 'queued',
      speedBytesPerSec: 0,
      etaSeconds: null,
      errorMessage: null,
      errorCode: null,
      nodeId: null,
      chunkSize: this.#chunkSize,
    }));

    this.#tasks = [...created, ...this.#tasks];
    this.#emit();
    this.#pumpQueue();
    return created;
  }

  pause(id: string): void {
    const task = this.#tasks.find((t) => t.id === id);
    if (!task || (task.status !== 'uploading' && task.status !== 'queued')) return;
    this.#controllers.get(id)?.abort();
    this.#controllers.delete(id);
    this.#updateTask(id, { status: 'paused', speedBytesPerSec: 0, etaSeconds: null });
  }

  resume(id: string): void {
    const task = this.#tasks.find((t) => t.id === id);
    if (!task || (task.status !== 'paused' && task.status !== 'error')) return;
    this.#updateTask(id, { status: 'queued', errorMessage: null, errorCode: null });
    this.#pumpQueue();
  }

  async cancel(id: string): Promise<void> {
    const task = this.#tasks.find((t) => t.id === id);
    if (!task) return;
    this.#controllers.get(id)?.abort();
    this.#controllers.delete(id);
    this.#updateTask(id, { status: 'cancelled', speedBytesPerSec: 0, etaSeconds: null });
    if (task.uploadUrl && !isMockMode()) {
      await this.#transport.deleteUpload(task.uploadUrl);
    }
    this.#tasks = this.#tasks.filter((t) => t.id !== id);
    this.#emit();
  }

  clearCompleted(): void {
    this.#tasks = this.#tasks.filter((t) => t.status !== 'completed');
    this.#emit();
  }

  #pumpQueue(): void {
    while (this.#activeCount < this.#maxConcurrent) {
      const next = this.#tasks.find((t) => t.status === 'queued');
      if (!next) break;
      this.#activeCount++;
      void this.#runTask(next.id).finally(() => {
        this.#activeCount--;
        this.#pumpQueue();
      });
    }
  }

  async #runTask(id: string): Promise<void> {
    const getTask = () => this.#tasks.find((t) => t.id === id);
    let task = getTask();
    if (!task || task.status !== 'queued') return;

    const controller = new AbortController();
    this.#controllers.set(id, controller);
    this.#updateTask(id, { status: 'uploading', errorMessage: null, errorCode: null });

    try {
      if (isMockMode()) {
        await this.#runMockUpload(id, controller.signal);
        return;
      }

      task = getTask();
      if (!task) return;

      let uploadUrl = task.uploadUrl;
      let offset = task.offset;

      if (!uploadUrl) {
        const metadataHeader = buildTusMetadata({
          filename: task.file.name,
          mime: task.file.type || 'application/octet-stream',
          parentId: task.parentId,
        });
        const created = await this.#transport.createUpload({
          endpoint: '/api/v1/uploads',
          totalBytes: task.totalBytes,
          metadataHeader,
        });
        uploadUrl = created.uploadUrl;
        offset = created.offset;
        this.#updateTask(id, { uploadUrl, offset });
      } else {
        const head = await this.#transport.headUpload(uploadUrl);
        offset = head.offset;
        this.#updateTask(id, { offset });
      }

      let lastSampleTime = Date.now();
      let lastSampleBytes = offset;
      let createdNodeId: number | null = null;

      // Support 0-byte file completion via single empty PATCH if offset === 0 && totalBytes === 0
      if (task.totalBytes === 0) {
        const res = await this.#transport.patchChunk({
          uploadUrl,
          offset: 0,
          chunk: task.file.slice(0, 0),
          signal: controller.signal,
          onProgress: () => undefined,
        });
        createdNodeId = res.nodeId;
        offset = res.offset;
      }

      while (offset < task.totalBytes) {
        if (controller.signal.aborted) return;
        const end = Math.min(offset + task.chunkSize, task.totalBytes);
        const chunk = task.file.slice(offset, end);
        const chunkBaseOffset = offset;

        const res = await this.#patchWithRetry({
          uploadUrl,
          offset: chunkBaseOffset,
          chunk,
          signal: controller.signal,
          onProgress: (loadedInChunk) => {
            const currentBytes = Math.min(chunkBaseOffset + loadedInChunk, task!.totalBytes);
            const now = Date.now();
            const dtSec = (now - lastSampleTime) / 1000;
            let speed = getTask()?.speedBytesPerSec ?? 0;
            if (dtSec >= 0.4) {
              speed = Math.max(0, (currentBytes - lastSampleBytes) / dtSec);
              lastSampleTime = now;
              lastSampleBytes = currentBytes;
            }
            const remaining = Math.max(0, task!.totalBytes - currentBytes);
            const eta = speed > 0 ? Math.ceil(remaining / speed) : null;
            this.#updateTask(id, {
              offset: currentBytes,
              speedBytesPerSec: speed,
              etaSeconds: eta,
            });
          },
        });

        offset = res.offset;
        if (res.nodeId !== null) createdNodeId = res.nodeId;
        this.#updateTask(id, { offset });
      }

      this.#updateTask(id, {
        status: 'completed',
        offset: task.totalBytes,
        speedBytesPerSec: 0,
        etaSeconds: 0,
        nodeId: createdNodeId,
      });
      const done = getTask();
      if (done) this.#onCompleted?.(done);
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') {
        return;
      }
      const cur = getTask();
      if (cur && (cur.status === 'paused' || cur.status === 'cancelled')) {
        return;
      }
      const code = err instanceof TusHttpError ? err.code : 'UPLOAD_FAILED';
      const message =
        err instanceof TusHttpError && err.status === 507
          ? 'Hết dung lượng lưu trữ'
          : err instanceof Error
            ? err.message
            : 'Tải lên thất bại';
      this.#updateTask(id, {
        status: 'error',
        speedBytesPerSec: 0,
        etaSeconds: null,
        errorMessage: message,
        errorCode: code,
      });
    } finally {
      this.#controllers.delete(id);
    }
  }

  async #patchWithRetry(params: {
    uploadUrl: string;
    offset: number;
    chunk: Blob;
    signal: AbortSignal;
    onProgress: (loaded: number) => void;
  }): Promise<{ offset: number; nodeId: number | null }> {
    let attempt = 0;
    const maxRetries = 3;
    while (true) {
      try {
        return await this.#transport.patchChunk(params);
      } catch (err) {
        if (err instanceof DOMException && err.name === 'AbortError') throw err;
        if (err instanceof TusHttpError && err.status >= 400 && err.status < 500 && err.status !== 409) {
          throw err;
        }
        attempt++;
        if (attempt > maxRetries) throw err;
        // Re-sync server offset on retry or 409 conflict
        await new Promise((r) => setTimeout(r, 400 * attempt));
        if (params.signal.aborted) throw new DOMException('Aborted', 'AbortError');
        try {
          const head = await this.#transport.headUpload(params.uploadUrl);
          if (head.offset > params.offset) {
            return { offset: head.offset, nodeId: null };
          }
        } catch {
          // retry chunk as-is
        }
      }
    }
  }

  async #runMockUpload(id: string, signal: AbortSignal): Promise<void> {
    const task = this.#tasks.find((t) => t.id === id);
    if (!task) return;
    const total = Math.max(task.totalBytes, 1024);
    let offset = task.offset;
    const step = Math.max(Math.ceil(total / 10), 65_536);

    while (offset < task.totalBytes) {
      if (signal.aborted) return;
      await new Promise((r) => setTimeout(r, 120));
      if (signal.aborted) return;
      offset = Math.min(offset + step, task.totalBytes);
      const speed = step / 0.12;
      const eta = Math.ceil((task.totalBytes - offset) / speed);
      this.#updateTask(id, {
        offset,
        speedBytesPerSec: speed,
        etaSeconds: eta,
      });
    }

    const node = api.registerMockUpload(task.file, task.parentId);
    this.#updateTask(id, {
      status: 'completed',
      offset: task.totalBytes,
      speedBytesPerSec: 0,
      etaSeconds: 0,
      nodeId: node.id,
    });
    const done = this.#tasks.find((t) => t.id === id);
    if (done) this.#onCompleted?.(done);
  }
}

export const uploadManager = new TusUploadManager();
