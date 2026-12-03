import { describe, expect, it, vi } from 'vitest';
import {
  buildTusMetadata,
  clampChunkSize,
  MAX_TUS_CHUNK_BYTES,
  TusUploadManager,
  type TusTransport,
} from './uploader';

describe('tus 1.0 uploader client', () => {
  it('strictly caps chunk size to <= 50 MiB', () => {
    expect(MAX_TUS_CHUNK_BYTES).toBe(52_428_800);
    expect(clampChunkSize(100 * 1024 * 1024)).toBe(MAX_TUS_CHUNK_BYTES);
    expect(clampChunkSize(10 * 1024 * 1024)).toBe(10 * 1024 * 1024);
  });

  it('encodes Vietnamese UTF-8 filename in Upload-Metadata base64', () => {
    const header = buildTusMetadata({
      filename: 'Báo cáo Đà Lạt.pdf',
      mime: 'application/pdf',
      parentId: 42,
    });
    expect(header).toContain('filename ');
    expect(header).toContain('mime YXBwbGljYXRpb24vcGRm');
    expect(header).toContain('parent_id NDI=');
  });

  it('uploads multi-chunk file, handles retry/HEAD resume, and completes', async () => {
    let serverOffset = 0;
    let firstPatch = true;
    const chunksSeen: number[] = [];

    const transport: TusTransport = {
      async createUpload() {
        return { uploadUrl: '/api/v1/uploads/test-uuid', offset: 0 };
      },
      async headUpload() {
        return { offset: serverOffset, length: 250 };
      },
      async patchChunk({ offset, chunk, onProgress }) {
        chunksSeen.push(chunk.size);
        if (firstPatch) {
          firstPatch = false;
          throw new Error('transient network drop');
        }
        onProgress(chunk.size);
        serverOffset = offset + chunk.size;
        return { offset: serverOffset, nodeId: serverOffset >= 250 ? 999 : null };
      },
      async deleteUpload() {
        return undefined;
      },
    };

    const onCompleted = vi.fn();
    const manager = new TusUploadManager({
      chunkSize: 100,
      transport,
      onCompleted,
    });

    const blob = new File([new Uint8Array(250)], 'test-việt.bin', {
      type: 'application/octet-stream',
    });
    const [task] = manager.enqueue([blob], 7);

    await vi.waitFor(
      () => {
        const cur = manager.tasks.find((t) => t.id === task.id);
        expect(cur?.status).toBe('completed');
      },
      { timeout: 3000 }
    );

    const finished = manager.tasks.find((t) => t.id === task.id);
    expect(finished?.offset).toBe(250);
    expect(finished?.nodeId).toBe(999);
    expect(onCompleted).toHaveBeenCalledTimes(1);
    expect(chunksSeen.every((sz) => sz <= 100)).toBe(true);
  });
});
