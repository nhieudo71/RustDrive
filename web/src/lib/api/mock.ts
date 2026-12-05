import type {
  AdminStorageSummary,
  AlertRule,
  ArchiveListResponse,
  ChangePasswordRequest,
  ConnectivityStatus,
  CopyNodeRequest,
  CreateFolderRequest,
  CreateShareRequest,
  CreateUserRequest,
  CursorPageNodes,
  Device,
  DiskInfo,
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

const nowIso = (offsetMs = 0) => new Date(Date.now() + offsetMs).toISOString();

const MOCK_USERS: User[] = [
  {
    id: 1,
    username: 'admin',
    role: 'admin',
    quota_bytes: 50 * 1024 * 1024 * 1024,
    used_bytes: 21_400_000_000,
    disabled: false,
    created_at: nowIso(-86_400_000 * 30),
    updated_at: nowIso(-3_600_000),
  },
  {
    id: 2,
    username: 'lananh',
    role: 'user',
    quota_bytes: 50 * 1024 * 1024 * 1024,
    used_bytes: 46_200_000_000,
    disabled: false,
    created_at: nowIso(-86_400_000 * 20),
    updated_at: nowIso(-7_200_000),
  },
  {
    id: 3,
    username: 'khach_gia_dinh',
    role: 'user',
    quota_bytes: 10 * 1024 * 1024 * 1024,
    used_bytes: 0,
    disabled: true,
    created_at: nowIso(-86_400_000 * 10),
    updated_at: nowIso(-86_400_000 * 2),
  },
];

let MOCK_NODES: Node[] = [
  {
    id: 101,
    owner_id: 1,
    parent_id: null,
    name: 'Ảnh gia đình',
    kind: 'folder',
    blob_id: null,
    size_bytes: 0,
    mime: null,
    starred: true,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 14),
    updated_at: nowIso(-3_600_000 * 4),
    has_thumbnail: false,
  },
  {
    id: 102,
    owner_id: 1,
    parent_id: null,
    name: 'Công việc & Tài liệu',
    kind: 'folder',
    blob_id: null,
    size_bytes: 0,
    mime: null,
    starred: false,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 10),
    updated_at: nowIso(-86_400_000),
    has_thumbnail: false,
  },
  {
    id: 103,
    owner_id: 1,
    parent_id: 101,
    name: 'Đà Lạt 2026',
    kind: 'folder',
    blob_id: null,
    size_bytes: 0,
    mime: null,
    starred: true,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 5),
    updated_at: nowIso(-3_600_000 * 2),
    has_thumbnail: false,
  },
  {
    id: 104,
    owner_id: 1,
    parent_id: null,
    name: 'Báo_cáo_tài_chính_Q4.pdf',
    kind: 'file',
    blob_id: 501,
    size_bytes: 1_842_000,
    mime: 'application/pdf',
    starred: true,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 3),
    updated_at: nowIso(-1_800_000),
    has_thumbnail: false,
  },
  {
    id: 105,
    owner_id: 1,
    parent_id: null,
    name: 'Hồ_Xuân_Hương_Hoàng_Hôn.jpg',
    kind: 'file',
    blob_id: 502,
    size_bytes: 4_250_000,
    mime: 'image/jpeg',
    starred: false,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 2),
    updated_at: nowIso(-7_200_000),
    has_thumbnail: true,
  },
  {
    id: 106,
    owner_id: 1,
    parent_id: null,
    name: 'Flycam_DaLat_4K.mp4',
    kind: 'file',
    blob_id: 503,
    size_bytes: 842_000_000,
    mime: 'video/mp4',
    starred: false,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 2),
    updated_at: nowIso(-10_800_000),
    has_thumbnail: true,
  },
  {
    id: 107,
    owner_id: 1,
    parent_id: null,
    name: 'docker-compose.yml',
    kind: 'file',
    blob_id: 504,
    size_bytes: 1_248,
    mime: 'text/yaml',
    starred: false,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 4),
    updated_at: nowIso(-54_000_000),
    has_thumbnail: false,
  },
  {
    id: 108,
    owner_id: 1,
    parent_id: 103,
    name: 'Đồi_Chè_Cầu_Đất.jpg',
    kind: 'file',
    blob_id: 505,
    size_bytes: 3_620_000,
    mime: 'image/jpeg',
    starred: true,
    trashed_at: null,
    created_at: nowIso(-86_400_000 * 1),
    updated_at: nowIso(-3_600_000),
    has_thumbnail: true,
  },
  {
    id: 109,
    owner_id: 1,
    parent_id: null,
    name: 'Clip_nháp_lỗi.mp4',
    kind: 'file',
    blob_id: 506,
    size_bytes: 128_000_000,
    mime: 'video/mp4',
    starred: false,
    trashed_at: nowIso(-86_400_000 * 5),
    created_at: nowIso(-86_400_000 * 15),
    updated_at: nowIso(-86_400_000 * 5),
    has_thumbnail: true,
  },
];

let MOCK_SHARES: Share[] = [
  {
    id: 1,
    node_id: 104,
    node_name: 'Báo_cáo_tài_chính_Q4.pdf',
    node_kind: 'file',
    created_by: 1,
    token: 'k9x2p8m4q7r1v5w3',
    has_password: false,
    allow_download: true,
    expires_at: nowIso(86_400_000 * 6),
    created_at: nowIso(-86_400_000),
    share_url: `${typeof window !== 'undefined' ? window.location.origin : 'https://nas.tailnet.ts.net'}/s/k9x2p8m4q7r1v5w3`,
  },
];

let MOCK_DEVICES: Device[] = [
  {
    id: 1,
    user_id: 1,
    name: 'Pixel 7 Pro (Quân)',
    platform: 'android',
    last_seen_at: nowIso(-120_000),
    revoked_at: null,
    created_at: nowIso(-86_400_000 * 14),
  },
  {
    id: 2,
    user_id: 1,
    name: 'Galaxy Tab S8',
    platform: 'android',
    last_seen_at: nowIso(-86_400_000 * 3),
    revoked_at: null,
    created_at: nowIso(-86_400_000 * 30),
  },
];

let MOCK_SESSIONS: SessionInfo[] = [
  {
    session_id: 'sess_current_1',
    user_agent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/131.0.0.0 Safari/537.36',
    ip_hint: '192.168.1.24',
    created_at: nowIso(-86_400_000 * 2),
    last_seen_at: nowIso(-30_000),
    expires_at: nowIso(86_400_000 * 28),
    is_current: true,
  },
  {
    session_id: 'sess_mobile_2',
    user_agent: 'Mozilla/5.0 (Linux; Android 14; Pixel 7 Pro) Chrome/130.0.0.0 Mobile Safari/537.36',
    ip_hint: '100.92.14.8',
    created_at: nowIso(-86_400_000 * 5),
    last_seen_at: nowIso(-3_600_000 * 3),
    expires_at: nowIso(86_400_000 * 25),
    is_current: false,
  },
];

let MOCK_ALERTS: AlertRule[] = [
  { id: 1, metric: 'cpu_temp_c', threshold: 85, duration_sec: 120, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 1800, active: false, last_triggered_at: null, last_value: 58 },
  { id: 2, metric: 'hdd_temp_c', threshold: 50, duration_sec: 60, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 1800, active: false, last_triggered_at: null, last_value: 37 },
  { id: 3, metric: 'ssd_temp_c', threshold: 65, duration_sec: 60, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 1800, active: false, last_triggered_at: null, last_value: 39 },
  { id: 4, metric: 'ram_used_pct', threshold: 90, duration_sec: 120, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 1800, active: false, last_triggered_at: null, last_value: 28.8 },
  { id: 5, metric: 'battery_low_pct', threshold: 20, duration_sec: 0, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 1800, active: false, last_triggered_at: null, last_value: 100 },
  { id: 6, metric: 'tunnel_url_change', threshold: 1, duration_sec: 0, enabled: true, ntfy_topic: 'https://ntfy.sh/rd-9f3a8c', cooldown_sec: 60, active: false, last_triggered_at: null, last_value: 0 },
];

let nextId = 200;
let mockLoggedInUser: User | null = MOCK_USERS[0];
let mockSetupRequired = false;

export const MOCK_TEXT_CONTENTS: Record<number, string> = {
  107: `services:\n  rustdrive:\n    image: rustdrive:1.0.0\n    restart: unless-stopped\n    ports:\n      - "8080:8080"\n    volumes:\n      - /var/lib/rustdrive:/var/lib/rustdrive\n      - /mnt/data/blobs:/mnt/data/blobs\n    environment:\n      - RUSTDRIVE_DATA_SSD=/var/lib/rustdrive\n      - RUSTDRIVE_DATA_HDD=/mnt/data/blobs\n`,
};

export function generateMockThumbDataUri(node: Node): string {
  const palette = node.mime?.startsWith('video/')
    ? ['#1557B0', '#4C8DF6']
    : ['#1A73E8', '#C85A32'];
  const label = node.name.slice(0, 14).replace(/[<>&"]/g, '');
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="192" viewBox="0 0 256 192"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${palette[0]}"/><stop offset="100%" stop-color="${palette[1]}"/></linearGradient></defs><rect width="256" height="192" fill="url(#g)" rx="12"/><circle cx="196" cy="52" r="22" fill="rgba(255,255,255,0.22)"/><path d="M0 145 L64 96 L124 138 L178 88 L256 150 L256 192 L0 192 Z" fill="rgba(255,255,255,0.28)"/><text x="16" y="176" fill="#fff" font-family="sans-serif" font-size="13" font-weight="600">${label}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

export function getMockSystemStats(): SystemStats {
  const jitter = (base: number, amp: number) =>
    Math.round((base + (Math.random() - 0.5) * amp) * 10) / 10;
  const cpuTemp = jitter(58, 3);
  return {
    collected_at: new Date().toISOString(),
    hostname: 'rustdrive-nas',
    os: 'Ubuntu 24.04.1 LTS (x86_64)',
    uptime_seconds: 14 * 86400 + 6 * 3600 + 18 * 60,
    cpu: {
      brand: 'Intel(R) Core(TM) i7-620M CPU @ 2.67GHz',
      cores_logical: 4,
      usage_pct: jitter(14.2, 6),
      per_core_pct: [jitter(16, 8), jitter(12, 6), jitter(15, 7), jitter(13, 6)],
      load_avg_1m: jitter(0.42, 0.14),
      load_avg_5m: 0.38,
      load_avg_15m: 0.31,
      freq_mhz: 2667,
      temp_package_c: cpuTemp,
      per_core_temp_c: [cpuTemp - 1, cpuTemp + 1],
      temp_summary: `${cpuTemp.toFixed(1)}°C`,
    },
    memory: {
      total_bytes: 4_096 * 1024 * 1024,
      used_bytes: 1_180 * 1024 * 1024,
      available_bytes: 2_916 * 1024 * 1024,
      cached_bytes: 1_940 * 1024 * 1024,
      swap_total_bytes: 2_048 * 1024 * 1024,
      swap_used_bytes: 0,
      used_pct: 28.8,
    },
    disks: getMockDisks(),
    network: {
      rx_bytes_per_sec: Math.round(220_000 + Math.random() * 140_000),
      tx_bytes_per_sec: Math.round(480_000 + Math.random() * 240_000),
      total_rx_bytes: 18_400_000_000,
      total_tx_bytes: 42_100_000_000,
    },
    power: {
      on_ac: true,
      battery_present: true,
      battery_pct: 100,
      status: 'Full',
      energy_now_wh: 48.2,
      energy_full_wh: 48.2,
      summary: 'AC · 100%',
    },
    services: [
      { name: 'rustdrive', active: true, state: 'active' },
      { name: 'tailscaled', active: true, state: 'active' },
      { name: 'cloudflared-quick', active: true, state: 'active' },
      { name: 'fail2ban', active: true, state: 'active' },
    ],
    app_stats: {
      rss_bytes: 24 * 1024 * 1024,
      active_uploads: 0,
      total_users: MOCK_USERS.length,
      total_used_bytes: MOCK_USERS.reduce((acc, u) => acc + u.used_bytes, 0),
    },
  };
}

export function getMockDisks(): DiskInfo[] {
  return [
    {
      mount_point: '/',
      device_name: '/dev/sda2',
      fs_type: 'ext4',
      role: 'ssd',
      total_bytes: 128_000_000_000,
      used_bytes: 48_640_000_000,
      available_bytes: 79_360_000_000,
      used_pct: 38.0,
      inodes_total: 7_815_168,
      inodes_used: 284_110,
      read_bytes_per_sec: 120_000,
      write_bytes_per_sec: 84_000,
      smart: {
        device: '/dev/sda',
        model: 'Samsung SSD 860 EVO 128GB',
        serial: 'S3Z9NX0K81234',
        health_status: 'PASSED',
        temperature_c: 39,
        reallocated_sectors: 0,
        power_on_hours: 11240,
        wear_percent: 4,
        collected_at: nowIso(-300_000),
        summary: 'PASSED',
      },
    },
    {
      mount_point: '/mnt/data',
      device_name: '/dev/sdb1',
      fs_type: 'ext4',
      role: 'hdd',
      total_bytes: 320_000_000_000,
      used_bytes: 236_800_000_000,
      available_bytes: 83_200_000_000,
      used_pct: 74.0,
      inodes_total: 19_537_920,
      inodes_used: 48_201,
      read_bytes_per_sec: 0,
      write_bytes_per_sec: 0,
      smart: {
        device: '/dev/sdb',
        model: 'HGST HTS725032A7E630 320GB',
        serial: 'TF655AWH1K9P',
        health_status: 'PASSED',
        temperature_c: 37,
        reallocated_sectors: 0,
        power_on_hours: 18420,
        wear_percent: null,
        collected_at: nowIso(-300_000),
        summary: 'PASSED',
      },
    },
  ];
}

export function getMockHistory(range: HistoryRange): MetricsHistoryPoint[] {
  const count = range === '24h' ? 48 : range === '7d' ? 84 : 120;
  const stepMs =
    range === '24h' ? 30 * 60_000 : range === '7d' ? 2 * 3600_000 : 6 * 3600_000;
  const now = Date.now();
  const points: MetricsHistoryPoint[] = [];
  for (let i = count - 1; i >= 0; i--) {
    const t = now - i * stepMs;
    const wave = Math.sin(i * 0.35) * 6 + Math.cos(i * 0.15) * 3;
    points.push({
      ts: new Date(t).toISOString(),
      cpu_temp_max: Math.round((57 + wave) * 10) / 10,
      cpu_pct_avg: Math.max(4, Math.round((15 + wave * 1.3) * 10) / 10),
      ram_used_pct: Math.round((28 + Math.sin(i * 0.2) * 3) * 10) / 10,
      disk_ssd_used_pct: 38,
      disk_hdd_used_pct: 74,
      battery_pct_min: 100,
    });
  }
  return points;
}

export function createMockApi() {
  return {
    async getHealth(): Promise<HealthResponse> {
      return { status: 'ok', version: '1.0.0', setup_required: mockSetupRequired };
    },
    async getWellKnown(): Promise<WellKnownInfo> {
      return {
        service: 'rustdrive',
        version: '1.0.0',
        server_name: 'RustDrive NAS',
        endpoints: {
          lan: 'http://192.168.1.50:8080',
          tailscale: 'https://nas.tailnet.ts.net',
          quick_tunnel: 'https://ocean-pine-92.trycloudflare.com',
        },
        tus_max_chunk_bytes: 52_428_800,
      };
    },
    async setupAdmin(req: SetupRequest): Promise<User> {
      mockSetupRequired = false;
      const admin: User = {
        ...MOCK_USERS[0],
        username: req.username,
      };
      MOCK_USERS[0] = admin;
      mockLoggedInUser = admin;
      return admin;
    },
    async login(req: LoginRequest): Promise<User> {
      const found = MOCK_USERS.find((u) => u.username === req.username && !u.disabled);
      if (!found || !req.password) {
        throw new Error('Tên đăng nhập hoặc mật khẩu không đúng');
      }
      mockLoggedInUser = found;
      return found;
    },
    async logout(): Promise<void> {
      mockLoggedInUser = null;
    },
    async getMe(): Promise<User | null> {
      return mockLoggedInUser;
    },
    async listNodeChildren(
      id: number | 'root',
      params?: ListChildrenParams
    ): Promise<CursorPageNodes> {
      const parentId = id === 'root' ? null : id;
      const sort = params?.sort ?? 'name';
      const order = params?.order ?? 'asc';
      const items = MOCK_NODES.filter((n) => n.parent_id === parentId && !n.trashed_at).sort(
        (a, b) => {
          if (a.kind !== b.kind) return a.kind === 'folder' ? -1 : 1;
          let cmp = 0;
          if (sort === 'size_bytes') cmp = a.size_bytes - b.size_bytes;
          else if (sort === 'updated_at') cmp = a.updated_at.localeCompare(b.updated_at);
          else cmp = a.name.localeCompare(b.name, 'vi');
          return order === 'desc' ? -cmp : cmp;
        }
      );
      return { items, next_cursor: null, has_more: false, total_count: items.length };
    },
    async createFolder(req: CreateFolderRequest): Promise<Node> {
      const folder: Node = {
        id: ++nextId,
        owner_id: mockLoggedInUser?.id ?? 1,
        parent_id: req.parent_id ?? null,
        name: req.name,
        kind: 'folder',
        blob_id: null,
        size_bytes: 0,
        mime: null,
        starred: false,
        trashed_at: null,
        created_at: nowIso(),
        updated_at: nowIso(),
        has_thumbnail: false,
      };
      MOCK_NODES = [folder, ...MOCK_NODES];
      return folder;
    },
    async getNode(id: number): Promise<Node | null> {
      return MOCK_NODES.find((n) => n.id === id) ?? null;
    },
    async updateNode(id: number, req: UpdateNodeRequest): Promise<Node> {
      const idx = MOCK_NODES.findIndex((n) => n.id === id);
      if (idx === -1) throw new Error('Không tìm thấy mục');
      const cur = MOCK_NODES[idx];
      const updated: Node = {
        ...cur,
        name: req.name ?? cur.name,
        parent_id: req.move_to_root ? null : req.parent_id !== undefined ? req.parent_id : cur.parent_id,
        starred: req.starred !== undefined && req.starred !== null ? req.starred : cur.starred,
        updated_at: nowIso(),
      };
      MOCK_NODES[idx] = updated;
      return updated;
    },
    async deleteNode(id: number, permanent = false): Promise<void> {
      if (permanent) {
        MOCK_NODES = MOCK_NODES.filter((n) => n.id !== id);
      } else {
        MOCK_NODES = MOCK_NODES.map((n) => (n.id === id ? { ...n, trashed_at: nowIso() } : n));
      }
    },
    async copyNode(id: number, req: CopyNodeRequest): Promise<Node> {
      const src = MOCK_NODES.find((n) => n.id === id);
      if (!src) throw new Error('Không tìm thấy mục');
      const copy: Node = {
        ...src,
        id: ++nextId,
        parent_id: req.target_parent_id ?? src.parent_id,
        name: req.name ?? `${src.name} (bản sao)`,
        created_at: nowIso(),
        updated_at: nowIso(),
      };
      MOCK_NODES = [copy, ...MOCK_NODES];
      return copy;
    },
    async restoreNode(id: number): Promise<Node> {
      const idx = MOCK_NODES.findIndex((n) => n.id === id);
      if (idx === -1) throw new Error('Không tìm thấy mục');
      MOCK_NODES[idx] = { ...MOCK_NODES[idx], trashed_at: null, updated_at: nowIso() };
      return MOCK_NODES[idx];
    },
    async searchNodes(params: SearchParams): Promise<CursorPageNodes> {
      const q = params.q.trim().toLowerCase();
      const items = MOCK_NODES.filter((n) => {
        if (n.trashed_at) return false;
        if (params.kind && n.kind !== params.kind) return false;
        if (params.mime_prefix && !(n.mime ?? '').startsWith(params.mime_prefix)) return false;
        return n.name.toLowerCase().includes(q);
      });
      return { items, next_cursor: null, has_more: false, total_count: items.length };
    },
    async listRecentNodes(): Promise<CursorPageNodes> {
      const items = MOCK_NODES.filter((n) => !n.trashed_at && n.kind === 'file').sort((a, b) =>
        b.updated_at.localeCompare(a.updated_at)
      );
      return { items, next_cursor: null, has_more: false, total_count: items.length };
    },
    async listStarredNodes(): Promise<CursorPageNodes> {
      const items = MOCK_NODES.filter((n) => !n.trashed_at && n.starred);
      return { items, next_cursor: null, has_more: false, total_count: items.length };
    },
    async listTrashedNodes(): Promise<CursorPageNodes> {
      const items = MOCK_NODES.filter((n) => Boolean(n.trashed_at));
      return { items, next_cursor: null, has_more: false, total_count: items.length };
    },
    async emptyTrash(): Promise<TrashPurgeResponse> {
      const trashed = MOCK_NODES.filter((n) => Boolean(n.trashed_at));
      const reclaimed = trashed.reduce((sum, n) => sum + n.size_bytes, 0);
      MOCK_NODES = MOCK_NODES.filter((n) => !n.trashed_at);
      return { deleted_nodes: trashed.length, reclaimed_bytes: reclaimed };
    },
    addMockUploadedFile(file: File, parentId: number | null): Node {
      const node: Node = {
        id: ++nextId,
        owner_id: mockLoggedInUser?.id ?? 1,
        parent_id: parentId,
        name: file.name,
        kind: 'file',
        blob_id: nextId + 400,
        size_bytes: file.size,
        mime: file.type || 'application/octet-stream',
        starred: false,
        trashed_at: null,
        created_at: nowIso(),
        updated_at: nowIso(),
        has_thumbnail: file.type.startsWith('image/'),
      };
      MOCK_NODES = [node, ...MOCK_NODES];
      return node;
    },
    async listShares(): Promise<Share[]> {
      return [...MOCK_SHARES];
    },
    async createShare(req: CreateShareRequest): Promise<Share> {
      const node = MOCK_NODES.find((n) => n.id === req.node_id);
      if (!node) throw new Error('Không tìm thấy tệp');
      const token = Math.random().toString(36).slice(2) + Math.random().toString(36).slice(2);
      const share: Share = {
        id: ++nextId,
        node_id: node.id,
        node_name: node.name,
        node_kind: node.kind,
        created_by: mockLoggedInUser?.id ?? 1,
        token: token.slice(0, 16),
        has_password: Boolean(req.password),
        allow_download: req.allow_download ?? true,
        expires_at: req.expires_at ?? null,
        created_at: nowIso(),
        share_url: `${typeof window !== 'undefined' ? window.location.origin : ''}/s/${token.slice(0, 16)}`,
      };
      MOCK_SHARES = [share, ...MOCK_SHARES.filter((s) => s.node_id !== node.id)];
      return share;
    },
    async deleteShare(id: number): Promise<void> {
      MOCK_SHARES = MOCK_SHARES.filter((s) => s.id !== id);
    },
    async getPublicShareInfo(token: string, password?: string): Promise<PublicShareInfo> {
      const share = MOCK_SHARES.find((s) => s.token === token);
      if (!share) throw new Error('Liên kết chia sẻ không tồn tại hoặc đã bị thu hồi');
      if (share.has_password && !password) {
        throw Object.assign(new Error('Yêu cầu mật khẩu'), { status: 401, code: 'PASSWORD_REQUIRED' });
      }
      const node = MOCK_NODES.find((n) => n.id === share.node_id);
      return {
        token: share.token,
        node_name: share.node_name,
        node_kind: share.node_kind,
        size_bytes: node?.size_bytes ?? 1_024_000,
        mime: node?.mime ?? 'application/pdf',
        requires_password: share.has_password,
        allow_download: share.allow_download,
        expires_at: share.expires_at,
        download_url: `/api/v1/s/${share.token}?download=true`,
      };
    },
    async listDevices(): Promise<Device[]> {
      return [...MOCK_DEVICES];
    },
    async initDevicePairing(): Promise<PairInitResponse> {
      const pairing_token = `pair_${Math.random().toString(36).slice(2, 12)}`;
      const payload = {
        service: 'rustdrive',
        pairing_token,
        endpoints: {
          lan: 'http://192.168.1.50:8080',
          tailscale: 'https://nas.tailnet.ts.net',
          quick_tunnel: 'https://ocean-pine-92.trycloudflare.com',
        },
      };
      return {
        pairing_token,
        qr_payload: JSON.stringify(payload),
        expires_at: nowIso(300_000),
        ttl_seconds: 300,
      };
    },
    async revokeDevice(id: number): Promise<void> {
      MOCK_DEVICES = MOCK_DEVICES.filter((d) => d.id !== id);
    },
    async getSystemStats(): Promise<SystemStats> {
      return getMockSystemStats();
    },
    async getSystemHistory(range: HistoryRange): Promise<MetricsHistoryPoint[]> {
      return getMockHistory(range);
    },
    async getSystemDisks(): Promise<DiskInfo[]> {
      return getMockDisks();
    },
    async getSystemAlerts(): Promise<AlertRule[]> {
      return [...MOCK_ALERTS];
    },
    async updateSystemAlerts(req: UpdateAlertsRequest): Promise<AlertRule[]> {
      MOCK_ALERTS = MOCK_ALERTS.map((rule) => {
        const patch = req.rules?.find((r) => r.metric === rule.metric);
        return {
          ...rule,
          ntfy_topic: req.ntfy_topic !== undefined ? req.ntfy_topic : rule.ntfy_topic,
          threshold: patch?.threshold ?? rule.threshold,
          duration_sec: patch?.duration_sec ?? rule.duration_sec,
          enabled: patch?.enabled ?? rule.enabled,
          cooldown_sec: patch?.cooldown_sec ?? rule.cooldown_sec,
        };
      });
      return [...MOCK_ALERTS];
    },
    async getSystemConnectivity(): Promise<ConnectivityStatus> {
      return {
        lan_url: 'http://192.168.1.50:8080',
        tailscale: {
          installed: true,
          running: true,
          hostname: 'nas.tailnet.ts.net',
          url: 'https://nas.tailnet.ts.net',
        },
        quick_tunnel: {
          running: true,
          url: 'https://ocean-pine-92.trycloudflare.com',
          updated_at: nowIso(-180_000),
        },
        ssh: {
          running: true,
          port: 22,
          key_only: true,
          lan_host: 'user@192.168.1.50',
          tailscale_host: 'user@nas-ts',
        },
      };
    },
    async listUsers(): Promise<User[]> {
      return [...MOCK_USERS];
    },
    async createUser(req: CreateUserRequest): Promise<User> {
      const user: User = {
        id: ++nextId,
        username: req.username,
        role: req.role,
        quota_bytes: req.quota_bytes,
        used_bytes: 0,
        disabled: false,
        created_at: nowIso(),
        updated_at: nowIso(),
      };
      MOCK_USERS.push(user);
      return user;
    },
    async updateUser(id: number, req: UpdateUserRequest): Promise<User> {
      const idx = MOCK_USERS.findIndex((u) => u.id === id);
      if (idx === -1) throw new Error('Không tìm thấy người dùng');
      const cur = MOCK_USERS[idx];
      const next: User = {
        ...cur,
        role: req.role ?? cur.role,
        quota_bytes: req.quota_bytes ?? cur.quota_bytes,
        disabled: req.disabled ?? cur.disabled,
        updated_at: nowIso(),
      };
      MOCK_USERS[idx] = next;
      return next;
    },
    async deleteUser(id: number): Promise<void> {
      const idx = MOCK_USERS.findIndex((u) => u.id === id);
      if (idx !== -1) MOCK_USERS.splice(idx, 1);
    },
    async getMyStorageQuota(): Promise<StorageQuota> {
      const u = mockLoggedInUser ?? MOCK_USERS[0];
      return {
        user_id: u.id,
        quota_bytes: u.quota_bytes,
        used_bytes: u.used_bytes,
        available_bytes: u.quota_bytes > 0 ? Math.max(0, u.quota_bytes - u.used_bytes) : null,
        usage_pct: u.quota_bytes > 0 ? Math.round((u.used_bytes / u.quota_bytes) * 1000) / 10 : null,
      };
    },
    async changePassword(req: ChangePasswordRequest): Promise<void> {
      if (!req.current_password) {
        throw new Error('Mật khẩu hiện tại không đúng');
      }
      if (req.new_password.length < 8) {
        throw new Error('Mật khẩu mới phải có ít nhất 8 ký tự');
      }
    },
    async listMySessions(): Promise<SessionInfo[]> {
      return [...MOCK_SESSIONS];
    },
    async revokeMySession(sessionId: string): Promise<void> {
      MOCK_SESSIONS = MOCK_SESSIONS.filter((s) => s.session_id !== sessionId);
    },
    async logoutAll(keepCurrent = false): Promise<LogoutAllResponse> {
      if (keepCurrent) {
        const before = MOCK_SESSIONS.length;
        MOCK_SESSIONS = MOCK_SESSIONS.filter((s) => s.is_current);
        return { revoked_sessions: Math.max(0, before - MOCK_SESSIONS.length) };
      }
      const count = MOCK_SESSIONS.length;
      MOCK_SESSIONS = [];
      mockLoggedInUser = null;
      return { revoked_sessions: count };
    },
    async listMyDevices(): Promise<Device[]> {
      const uid = mockLoggedInUser?.id ?? 1;
      return MOCK_DEVICES.filter((d) => d.user_id === uid || uid === 1);
    },
    async revokeMyDevice(id: number): Promise<void> {
      MOCK_DEVICES = MOCK_DEVICES.filter((d) => d.id !== id);
    },
    async getStorageBreakdown(): Promise<StorageBreakdown> {
      const u = mockLoggedInUser ?? MOCK_USERS[0];
      const files = MOCK_NODES.filter((n) => n.kind === 'file');
      const sumBytes = (list: Node[]) => list.reduce((acc, n) => acc + n.size_bytes, 0);
      const trashed = files.filter((n) => Boolean(n.trashed_at));
      const active = files.filter((n) => !n.trashed_at);
      const images = active.filter((n) => (n.mime ?? '').startsWith('image/'));
      const videos = active.filter((n) => (n.mime ?? '').startsWith('video/'));
      const documents = active.filter(
        (n) => (n.mime ?? '') === 'application/pdf' || (n.mime ?? '').startsWith('text/')
      );
      const accountedIds = new Set([...images, ...videos, ...documents].map((n) => n.id));
      const other = active.filter((n) => !accountedIds.has(n.id));
      const images_bytes = sumBytes(images);
      const videos_bytes = sumBytes(videos);
      const documents_bytes = sumBytes(documents);
      const other_bytes = sumBytes(other);
      const trash_bytes = sumBytes(trashed);
      const computedUsed =
        images_bytes + videos_bytes + documents_bytes + other_bytes + trash_bytes;
      return {
        images_bytes,
        videos_bytes,
        documents_bytes,
        other_bytes,
        trash_bytes,
        total_used_bytes: Math.max(u.used_bytes, computedUsed),
        quota_bytes: u.quota_bytes,
      };
    },
    async revokeUserSessions(_userId: number): Promise<RevokeUserSessionsResponse> {
      return { revoked_sessions: 2 };
    },
    async getAdminStorageSummary(): Promise<AdminStorageSummary> {
      const hdd = getMockDisks().find((d) => d.role === 'hdd') ?? getMockDisks()[0];
      return {
        total_hdd_bytes: hdd.total_bytes,
        free_hdd_bytes: hdd.available_bytes,
        allocated_quota_bytes: MOCK_USERS.reduce((acc, u) => acc + u.quota_bytes, 0),
        total_used_bytes: MOCK_USERS.reduce((acc, u) => acc + u.used_bytes, 0),
        user_count: MOCK_USERS.length,
      };
    },
    async fetchNodeSheetsPreview(
      _id: number,
      sheet = 0,
      offset = 0,
      limit = 200
    ): Promise<SheetsPreviewResponse> {
      const sheets = ['Doanh thu Q4', 'Chi phí NAS'];
      const active = Math.max(0, Math.min(sheet, sheets.length - 1));
      const allRows =
        active === 0
          ? [
              ['Tháng', 'Khu vực', 'Doanh thu (VND)', 'Trạng thái'],
              ['10/2026', 'Hà Nội', '125.000.000', 'Đạt'],
              ['11/2026', 'TP.HCM', '142.500.000', 'Vượt'],
              ['12/2026', 'Đà Nẵng', '98.000.000', 'Đạt'],
            ]
          : [
              ['Thiết bị', 'Số lượng', 'Đơn giá', 'Ghi chú'],
              ['HDD 8TB IronWolf', '2', '5.200.000', 'RAID-1'],
              ['NVMe 1TB', '1', '2.100.000', 'OS + Cache'],
            ];
      return {
        sheets,
        active_sheet: active,
        sheet_name: sheets[active],
        total_rows: allRows.length,
        total_cols: allRows[0]?.length ?? 0,
        offset,
        limit,
        rows: allRows.slice(offset, offset + limit),
      };
    },
    async fetchArchiveList(_id: number): Promise<ArchiveListResponse> {
      return {
        entries: [
          {
            path: 'docs/',
            name: 'docs',
            is_dir: true,
            size_bytes: 0,
            compressed_bytes: 0,
            modified_at: nowIso(-86_400_000),
          },
          {
            path: 'docs/README.txt',
            name: 'README.txt',
            is_dir: false,
            size_bytes: 420,
            compressed_bytes: 210,
            modified_at: nowIso(-86_400_000),
          },
          {
            path: 'config.yml',
            name: 'config.yml',
            is_dir: false,
            size_bytes: 850,
            compressed_bytes: 390,
            modified_at: nowIso(-3_600_000),
          },
        ],
      };
    },
    async extractArchive(
      _id: number,
      req: ExtractArchiveRequest = {}
    ): Promise<ExtractArchiveResponse> {
      return {
        extracted_files: req.paths?.length ?? 2,
        created_folders: 1,
        total_bytes: 1270,
        target_parent_id: req.target_parent_id ?? null,
      };
    },
  };
}
