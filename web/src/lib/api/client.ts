import {
  createMockApi,
  generateMockThumbDataUri,
  MOCK_TEXT_CONTENTS,
} from './mock';
import type {
  AdminStorageSummary,
  AlertRule,
  ArchiveListResponse,
  AuthResponse,
  ConnectivityStatus,
  CopyNodeRequest,
  CreateFolderRequest,
  CreateShareRequest,
  CreateUserRequest,
  CursorPageNodes,
  Device,
  DiskInfo,
  DownloadZipRequest,
  ErrorResponse,
  ExtractArchiveRequest,
  ExtractArchiveResponse,
  HealthResponse,
  HistoryRange,
  ListChildrenParams,
  LoginRequest,
  LogoutAllResponse,
  MetricsHistoryPoint,
  Node,
  PairInitResponse,
  PublicShareInfo,
  RevokeUserSessionsResponse,
  SearchParams,
  SessionInfo,
  SetupRequest,
  Share,
  SheetsPreviewResponse,
  StorageBreakdown,
  StorageQuota,
  SystemStats,
  TrashPurgeResponse,
  UpdateAlertsRequest,
  UpdateNodeRequest,
  UpdateUserRequest,
  User,
  WellKnownInfo,
} from './types';

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly retryAfterSec: number | null;

  constructor(
    status: number,
    code: string,
    message: string,
    retryAfterSec: number | null = null
  ) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.retryAfterSec = retryAfterSec;
  }
}

const MOCK_STORAGE_KEY = 'rustdrive.mock';
const IS_DEV = import.meta.env.DEV;

let mockInstance: ReturnType<typeof createMockApi> | null = null;
let mockMode = false;

function getMock() {
  if (!mockInstance) mockInstance = createMockApi();
  return mockInstance;
}

export function isMockMode(): boolean {
  return IS_DEV && mockMode;
}

export function setMockMode(enabled: boolean): void {
  if (!IS_DEV) {
    mockMode = false;
    return;
  }
  mockMode = enabled;
  if (typeof window !== 'undefined') {
    try {
      if (enabled) window.localStorage.setItem(MOCK_STORAGE_KEY, '1');
      else window.localStorage.removeItem(MOCK_STORAGE_KEY);
    } catch {
      // ignore
    }
  }
}

export function initApiModeFromEnv(): void {
  if (!IS_DEV || typeof window === 'undefined') {
    mockMode = false;
    return;
  }
  try {
    const params = new URLSearchParams(window.location.search);
    if (params.get('mock') === '1') {
      mockMode = true;
      window.localStorage.setItem(MOCK_STORAGE_KEY, '1');
      return;
    }
    if (params.get('mock') === '0') {
      mockMode = false;
      window.localStorage.removeItem(MOCK_STORAGE_KEY);
      return;
    }
    if (window.localStorage.getItem(MOCK_STORAGE_KEY) === '1') {
      mockMode = true;
    }
  } catch {
    // ignore
  }
}

initApiModeFromEnv();

async function requestJson<T>(
  path: string,
  init?: RequestInit & { allowMockFallback?: boolean }
): Promise<T> {
  if (IS_DEV && mockMode) {
    throw new Error('MOCK_ACTIVE');
  }

  const canMockFallback = IS_DEV && Boolean(init?.allowMockFallback);

  let res: Response;
  try {
    res = await fetch(path, {
      credentials: 'include',
      ...init,
      headers: {
        ...(init?.body instanceof FormData || typeof init?.body !== 'string'
          ? {}
          : { 'Content-Type': 'application/json' }),
        ...init?.headers,
      },
    });
  } catch (err) {
    if (canMockFallback) {
      mockMode = true;
      throw new Error('MOCK_ACTIVE');
    }
    throw new ApiError(0, 'NETWORK_ERROR', err instanceof Error ? err.message : 'Lỗi kết nối mạng');
  }

  if (!res.ok) {
    const retryAfterHeader = res.headers.get('Retry-After');
    const retryAfter = retryAfterHeader ? Number(retryAfterHeader) : null;
    let body: ErrorResponse | null = null;
    try {
      const contentType = res.headers.get('content-type') || '';
      if (contentType.includes('application/json')) {
        body = (await res.json()) as ErrorResponse;
      }
    } catch {
      // ignore
    }
    if (
      canMockFallback &&
      res.status >= 404 &&
      !body
    ) {
      mockMode = true;
      throw new Error('MOCK_ACTIVE');
    }
    throw new ApiError(
      res.status,
      body?.code ?? `HTTP_${res.status}`,
      body?.message ?? res.statusText ?? 'Yêu cầu thất bại',
      Number.isFinite(retryAfter) ? retryAfter : null
    );
  }

  if (res.status === 204) {
    return undefined as T;
  }
  const contentType = res.headers.get('content-type') || '';
  if (canMockFallback && !contentType.includes('application/json')) {
    mockMode = true;
    throw new Error('MOCK_ACTIVE');
  }
  return (await res.json()) as T;
}

export const api = {
  async getHealth(): Promise<HealthResponse> {
    try {
      return await requestJson<HealthResponse>('/health', { allowMockFallback: true });
    } catch (e) {
      if (IS_DEV && (mockMode || (e instanceof Error && e.message === 'MOCK_ACTIVE'))) {
        return getMock().getHealth();
      }
      throw e;
    }
  },

  async getWellKnown(): Promise<WellKnownInfo> {
    if (mockMode) return getMock().getWellKnown();
    return requestJson<WellKnownInfo>('/.well-known/rustdrive');
  },

  async setupAdmin(req: SetupRequest): Promise<AuthResponse> {
    if (mockMode) return { user: await getMock().setupAdmin(req) };
    return requestJson<AuthResponse>('/api/v1/auth/setup', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async login(req: LoginRequest): Promise<AuthResponse> {
    if (mockMode) return { user: await getMock().login(req) };
    return requestJson<AuthResponse>('/api/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async logout(): Promise<void> {
    if (mockMode) return getMock().logout();
    return requestJson<void>('/api/v1/auth/logout', { method: 'POST' });
  },

  async getMe(): Promise<User | null> {
    if (mockMode) return getMock().getMe();
    try {
      return await requestJson<User>('/api/v1/auth/me');
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) return null;
      throw err;
    }
  },

  async listNodeChildren(
    id: number | 'root',
    params?: ListChildrenParams
  ): Promise<CursorPageNodes> {
    if (mockMode) return getMock().listNodeChildren(id, params);
    const qs = new URLSearchParams();
    if (params?.cursor) qs.set('cursor', params.cursor);
    if (params?.limit) qs.set('limit', String(params.limit));
    if (params?.sort) qs.set('sort', params.sort);
    if (params?.order) qs.set('order', params.order);
    const suffix = qs.toString() ? `?${qs.toString()}` : '';
    return requestJson<CursorPageNodes>(`/api/v1/nodes/${id}/children${suffix}`);
  },

  async createFolder(req: CreateFolderRequest): Promise<Node> {
    if (mockMode) return getMock().createFolder(req);
    return requestJson<Node>('/api/v1/nodes/folder', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async getNode(id: number): Promise<Node> {
    if (mockMode) {
      const node = await getMock().getNode(id);
      if (!node) throw new ApiError(404, 'NOT_FOUND', 'Không tìm thấy mục');
      return node;
    }
    return requestJson<Node>(`/api/v1/nodes/${id}`);
  },

  async updateNode(id: number, req: UpdateNodeRequest): Promise<Node> {
    if (mockMode) return getMock().updateNode(id, req);
    return requestJson<Node>(`/api/v1/nodes/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(req),
    });
  },

  async deleteNode(id: number, permanent = false): Promise<void> {
    if (mockMode) return getMock().deleteNode(id, permanent);
    const qs = permanent ? '?permanent=true' : '';
    return requestJson<void>(`/api/v1/nodes/${id}${qs}`, { method: 'DELETE' });
  },

  async copyNode(id: number, req: CopyNodeRequest): Promise<Node> {
    if (mockMode) return getMock().copyNode(id, req);
    return requestJson<Node>(`/api/v1/nodes/${id}/copy`, {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async restoreNode(id: number): Promise<Node> {
    if (mockMode) return getMock().restoreNode(id);
    return requestJson<Node>(`/api/v1/nodes/${id}/restore`, { method: 'POST' });
  },

  getNodeContentUrl(id: number, download = false): string {
    if (mockMode) return `#mock-download-${id}`;
    return `/api/v1/nodes/${id}/content${download ? '?download=true' : ''}`;
  },

  getNodeThumbUrl(node: Node, size: 256 | 512 = 256): string {
    if (mockMode) return generateMockThumbDataUri(node);
    return `/api/v1/nodes/${node.id}/thumb?size=${size}`;
  },

  async fetchNodeTextPreview(node: Node): Promise<string> {
    if (mockMode) {
      return (
        MOCK_TEXT_CONTENTS[node.id] ??
        `// Xem trước nội dung: ${node.name}\n// Kích thước: ${node.size_bytes} bytes\n// Chế độ Mock đang hoạt động.\n`
      );
    }
    const res = await fetch(`/api/v1/nodes/${node.id}/content`, {
      credentials: 'include',
      headers: { Range: 'bytes=0-262143' },
    });
    if (!res.ok && res.status !== 206) {
      throw new ApiError(res.status, 'PREVIEW_FAILED', 'Không thể đọc nội dung tệp');
    }
    return await res.text();
  },

  async fetchNodeSheetsPreview(
    id: number,
    sheet = 0,
    offset = 0,
    limit = 200
  ): Promise<SheetsPreviewResponse> {
    if (mockMode) return getMock().fetchNodeSheetsPreview(id, sheet, offset, limit);
    const qs = new URLSearchParams({
      sheet: String(sheet),
      offset: String(offset),
      limit: String(limit),
    });
    return requestJson<SheetsPreviewResponse>(`/api/v1/nodes/${id}/preview/sheets?${qs.toString()}`);
  },

  async fetchArchiveList(id: number): Promise<ArchiveListResponse> {
    if (mockMode) return getMock().fetchArchiveList(id);
    return requestJson<ArchiveListResponse>(`/api/v1/nodes/${id}/archive/list`);
  },

  archiveEntryUrl(id: number, path: string, download = false): string {
    if (mockMode) return `#mock-archive-entry-${id}?path=${encodeURIComponent(path)}`;
    const qs = new URLSearchParams({
      path,
      download: download ? 'true' : 'false',
    });
    return `/api/v1/nodes/${id}/archive/entry?${qs.toString()}`;
  },

  async fetchArchiveEntryText(id: number, path: string): Promise<string> {
    if (mockMode) {
      return `# Mock archive entry preview\n# Archive node ID: ${id}\n# Entry path: ${path}\n\nNội dung mẫu khi chạy chế độ Mock.\n`;
    }
    const res = await fetch(this.archiveEntryUrl(id, path, false), {
      credentials: 'include',
    });
    if (!res.ok) {
      throw new ApiError(res.status, 'ARCHIVE_ENTRY_FAILED', 'Không thể đọc tệp trong file nén');
    }
    return await res.text();
  },

  async extractArchive(
    id: number,
    req: ExtractArchiveRequest = {}
  ): Promise<ExtractArchiveResponse> {
    if (mockMode) return getMock().extractArchive(id, req);
    return requestJson<ExtractArchiveResponse>(`/api/v1/nodes/${id}/archive/extract`, {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async downloadZip(req: DownloadZipRequest): Promise<void> {
    if (mockMode) {
      const blob = new Blob(
        [`Mock ZIP archive for nodes: ${req.node_ids.join(', ')}`],
        { type: 'application/zip' }
      );
      triggerBlobDownload(blob, req.filename ?? 'rustdrive-download.zip');
      return;
    }
    const res = await fetch('/api/v1/download/zip', {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(req),
    });
    if (!res.ok) {
      throw new ApiError(res.status, 'ZIP_FAILED', 'Không thể tạo tệp ZIP');
    }
    const blob = await res.blob();
    triggerBlobDownload(blob, req.filename ?? 'rustdrive-download.zip');
  },

  async searchNodes(params: SearchParams): Promise<CursorPageNodes> {
    if (mockMode) return getMock().searchNodes(params);
    const qs = new URLSearchParams({ q: params.q });
    if (params.cursor) qs.set('cursor', params.cursor);
    if (params.limit) qs.set('limit', String(params.limit));
    if (params.kind) qs.set('kind', params.kind);
    if (params.mime_prefix) qs.set('mime_prefix', params.mime_prefix);
    return requestJson<CursorPageNodes>(`/api/v1/search?${qs.toString()}`);
  },

  async listRecentNodes(cursor?: string | null, limit = 100): Promise<CursorPageNodes> {
    if (mockMode) return getMock().listRecentNodes();
    const qs = new URLSearchParams({ limit: String(limit) });
    if (cursor) qs.set('cursor', cursor);
    return requestJson<CursorPageNodes>(`/api/v1/recent?${qs.toString()}`);
  },

  async listStarredNodes(cursor?: string | null, limit = 100): Promise<CursorPageNodes> {
    if (mockMode) return getMock().listStarredNodes();
    const qs = new URLSearchParams({ limit: String(limit) });
    if (cursor) qs.set('cursor', cursor);
    return requestJson<CursorPageNodes>(`/api/v1/starred?${qs.toString()}`);
  },

  async listTrashedNodes(cursor?: string | null, limit = 100): Promise<CursorPageNodes> {
    if (mockMode) return getMock().listTrashedNodes();
    const qs = new URLSearchParams({ limit: String(limit) });
    if (cursor) qs.set('cursor', cursor);
    return requestJson<CursorPageNodes>(`/api/v1/trash?${qs.toString()}`);
  },

  async emptyTrash(): Promise<TrashPurgeResponse> {
    if (mockMode) return getMock().emptyTrash();
    return requestJson<TrashPurgeResponse>('/api/v1/trash', { method: 'DELETE' });
  },

  async listShares(): Promise<Share[]> {
    if (mockMode) return getMock().listShares();
    return requestJson<Share[]>('/api/v1/shares');
  },

  async createShare(req: CreateShareRequest): Promise<Share> {
    if (mockMode) return getMock().createShare(req);
    return requestJson<Share>('/api/v1/shares', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async deleteShare(id: number): Promise<void> {
    if (mockMode) return getMock().deleteShare(id);
    return requestJson<void>(`/api/v1/shares/${id}`, { method: 'DELETE' });
  },

  async getPublicShareInfo(token: string, password?: string): Promise<PublicShareInfo> {
    if (mockMode) {
      try {
        return await getMock().getPublicShareInfo(token, password);
      } catch (e: unknown) {
        const status = (e as { status?: number })?.status ?? 404;
        const code = (e as { code?: string })?.code ?? 'NOT_FOUND';
        throw new ApiError(status, code, e instanceof Error ? e.message : 'Lỗi');
      }
    }
    return requestJson<PublicShareInfo>(`/api/v1/s/${encodeURIComponent(token)}`, {
      headers: password ? { 'X-Share-Password': password } : undefined,
    });
  },

  async downloadPublicShare(token: string, filename: string, password?: string): Promise<void> {
    if (mockMode) {
      const blob = new Blob([`Mock shared content for ${filename}`], {
        type: 'application/octet-stream',
      });
      triggerBlobDownload(blob, filename);
      return;
    }
    const res = await fetch(`/api/v1/s/${encodeURIComponent(token)}?download=true`, {
      headers: password ? { 'X-Share-Password': password } : undefined,
    });
    if (!res.ok) {
      const retry = res.headers.get('Retry-After');
      throw new ApiError(
        res.status,
        'DOWNLOAD_FAILED',
        res.status === 401 || res.status === 403
          ? 'Mật khẩu không đúng'
          : 'Không thể tải xuống liên kết chia sẻ',
        retry ? Number(retry) : null
      );
    }
    const blob = await res.blob();
    triggerBlobDownload(blob, filename);
  },

  async listDevices(): Promise<Device[]> {
    if (mockMode) return getMock().listDevices();
    return requestJson<Device[]>('/api/v1/devices');
  },

  async initDevicePairing(): Promise<PairInitResponse> {
    if (mockMode) return getMock().initDevicePairing();
    return requestJson<PairInitResponse>('/api/v1/devices/pair/init', { method: 'POST' });
  },

  async revokeDevice(id: number): Promise<void> {
    if (mockMode) return getMock().revokeDevice(id);
    return requestJson<void>(`/api/v1/devices/${id}`, { method: 'DELETE' });
  },

  async getSystemStats(): Promise<SystemStats> {
    if (mockMode) return getMock().getSystemStats();
    return requestJson<SystemStats>('/api/v1/system/stats');
  },

  subscribeSystemStream(
    onStats: (stats: SystemStats) => void,
    onStateChange?: (state: 'connected' | 'reconnecting' | 'mock') => void
  ): () => void {
    if (IS_DEV && (mockMode || typeof EventSource === 'undefined')) {
      onStateChange?.('mock');
      const timer = setInterval(async () => {
        onStats(await getMock().getSystemStats());
      }, 2000);
      return () => clearInterval(timer);
    }

    let closed = false;
    let source: EventSource | null = null;
    let retryMs = 1500;
    let retryTimer: ReturnType<typeof setTimeout> | null = null;

    const connect = () => {
      if (closed) return;
      source = new EventSource('/api/v1/system/stream', { withCredentials: true });
      source.onopen = () => {
        retryMs = 1500;
        onStateChange?.('connected');
      };
      const handlePayload = (ev: MessageEvent) => {
        try {
          const parsed = JSON.parse(ev.data) as SystemStats;
          onStats(parsed);
        } catch {
          // ignore malformed chunk
        }
      };
      source.addEventListener('stats', handlePayload);
      source.onmessage = handlePayload;
      source.onerror = () => {
        source?.close();
        source = null;
        if (closed) return;
        onStateChange?.('reconnecting');
        retryTimer = setTimeout(() => {
          retryMs = Math.min(retryMs * 1.5, 15_000);
          connect();
        }, retryMs);
      };
    };

    connect();
    return () => {
      closed = true;
      if (retryTimer) clearTimeout(retryTimer);
      source?.close();
    };
  },

  async getSystemHistory(range: HistoryRange = '24h'): Promise<MetricsHistoryPoint[]> {
    if (mockMode) return getMock().getSystemHistory(range);
    return requestJson<MetricsHistoryPoint[]>(`/api/v1/system/history?range=${range}`);
  },

  async getSystemDisks(): Promise<DiskInfo[]> {
    if (mockMode) return getMock().getSystemDisks();
    return requestJson<DiskInfo[]>('/api/v1/system/disks');
  },

  async getSystemAlerts(): Promise<AlertRule[]> {
    if (mockMode) return getMock().getSystemAlerts();
    return requestJson<AlertRule[]>('/api/v1/system/alerts');
  },

  async updateSystemAlerts(req: UpdateAlertsRequest): Promise<AlertRule[]> {
    if (mockMode) return getMock().updateSystemAlerts(req);
    return requestJson<AlertRule[]>('/api/v1/system/alerts', {
      method: 'PUT',
      body: JSON.stringify(req),
    });
  },

  async getSystemConnectivity(): Promise<ConnectivityStatus> {
    if (mockMode) return getMock().getSystemConnectivity();
    return requestJson<ConnectivityStatus>('/api/v1/system/connectivity');
  },

  async notifyTunnelUrl(): Promise<void> {
    if (mockMode) return;
    return requestJson<void>('/api/v1/system/connectivity/notify-tunnel', { method: 'POST' });
  },

  async listUsers(): Promise<User[]> {
    if (mockMode) return getMock().listUsers();
    return requestJson<User[]>('/api/v1/admin/users');
  },

  async createUser(req: CreateUserRequest): Promise<User> {
    if (mockMode) return getMock().createUser(req);
    return requestJson<User>('/api/v1/admin/users', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async updateUser(id: number, req: UpdateUserRequest): Promise<User> {
    if (mockMode) return getMock().updateUser(id, req);
    return requestJson<User>(`/api/v1/admin/users/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(req),
    });
  },

  async deleteUser(id: number): Promise<void> {
    if (mockMode) return getMock().deleteUser(id);
    return requestJson<void>(`/api/v1/admin/users/${id}`, { method: 'DELETE' });
  },

  async getMyStorageQuota(): Promise<StorageQuota> {
    if (mockMode) return getMock().getMyStorageQuota();
    return requestJson<StorageQuota>('/api/v1/me/storage');
  },

  async changePassword(current_password: string, new_password: string): Promise<void> {
    if (mockMode) return getMock().changePassword({ current_password, new_password });
    return requestJson<void>('/api/v1/account/password', {
      method: 'POST',
      body: JSON.stringify({ current_password, new_password }),
    });
  },

  async listMySessions(): Promise<SessionInfo[]> {
    if (mockMode) return getMock().listMySessions();
    return requestJson<SessionInfo[]>('/api/v1/account/sessions');
  },

  async revokeMySession(sessionId: string): Promise<void> {
    if (mockMode) return getMock().revokeMySession(sessionId);
    return requestJson<void>(`/api/v1/account/sessions/${encodeURIComponent(sessionId)}`, {
      method: 'DELETE',
    });
  },

  async logoutAll(keepCurrent = false): Promise<LogoutAllResponse> {
    if (mockMode) return getMock().logoutAll(keepCurrent);
    return requestJson<LogoutAllResponse>('/api/v1/auth/logout-all', {
      method: 'POST',
      body: JSON.stringify({ keep_current: keepCurrent }),
    });
  },

  async listMyDevices(): Promise<Device[]> {
    if (mockMode) return getMock().listMyDevices();
    return requestJson<Device[]>('/api/v1/account/devices');
  },

  async revokeMyDevice(id: number): Promise<void> {
    if (mockMode) return getMock().revokeMyDevice(id);
    return requestJson<void>(`/api/v1/account/devices/${id}`, { method: 'DELETE' });
  },

  async getStorageBreakdown(): Promise<StorageBreakdown> {
    if (mockMode) return getMock().getStorageBreakdown();
    return requestJson<StorageBreakdown>('/api/v1/account/storage-breakdown');
  },

  async revokeUserSessions(userId: number): Promise<RevokeUserSessionsResponse> {
    if (mockMode) return getMock().revokeUserSessions(userId);
    return requestJson<RevokeUserSessionsResponse>(
      `/api/v1/admin/users/${userId}/revoke-sessions`,
      { method: 'POST' }
    );
  },

  async getAdminStorageSummary(): Promise<AdminStorageSummary> {
    if (mockMode) return getMock().getAdminStorageSummary();
    return requestJson<AdminStorageSummary>('/api/v1/admin/storage-summary');
  },

  registerMockUpload(file: File, parentId: number | null): Node {
    return getMock().addMockUploadedFile(file, parentId);
  },
};

export function triggerBlobDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
