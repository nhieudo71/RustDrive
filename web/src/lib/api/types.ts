/**
 * Canonical TypeScript API types generated from docs/openapi.yaml (RustDrive API v1.0.0)
 */

export interface ErrorResponse {
  code: string;
  message: string;
  details?: Record<string, unknown> | null;
}

export interface HealthResponse {
  status: 'ok' | 'degraded';
  version: string;
  setup_required: boolean;
}

export interface SetupRequest {
  username: string;
  password: string;
}

export interface LoginRequest {
  username: string;
  password: string;
}

export type UserRole = 'admin' | 'user';

export interface User {
  id: number;
  username: string;
  role: UserRole;
  quota_bytes: number;
  used_bytes: number;
  disabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface AuthResponse {
  user: User;
}

export type NodeKind = 'file' | 'folder';

export interface Node {
  id: number;
  owner_id: number;
  parent_id: number | null;
  name: string;
  kind: NodeKind;
  blob_id: number | null;
  size_bytes: number;
  mime: string | null;
  starred: boolean;
  trashed_at: string | null;
  created_at: string;
  updated_at: string;
  has_thumbnail: boolean;
}

export interface CursorPageNodes {
  items: Node[];
  next_cursor: string | null;
  has_more: boolean;
  total_count?: number | null;
}

export type NodeSortField = 'name' | 'updated_at' | 'size_bytes';
export type SortOrder = 'asc' | 'desc';

export interface ListChildrenParams {
  cursor?: string | null;
  limit?: number;
  sort?: NodeSortField;
  order?: SortOrder;
}

export interface CreateFolderRequest {
  parent_id?: number | null;
  name: string;
}

export interface UpdateNodeRequest {
  name?: string | null;
  parent_id?: number | null;
  move_to_root?: boolean | null;
  starred?: boolean | null;
}

export interface CopyNodeRequest {
  target_parent_id?: number | null;
  name?: string | null;
}

export interface DownloadZipRequest {
  node_ids: number[];
  filename?: string | null;
}

export interface TrashPurgeResponse {
  deleted_nodes: number;
  reclaimed_bytes: number;
}

export interface CreateUserRequest {
  username: string;
  password: string;
  role: UserRole;
  quota_bytes: number;
}

export interface UpdateUserRequest {
  password?: string | null;
  role?: UserRole | null;
  quota_bytes?: number | null;
  disabled?: boolean | null;
}

export interface StorageQuota {
  user_id: number;
  quota_bytes: number;
  used_bytes: number;
  available_bytes: number | null;
  usage_pct: number | null;
}

export type DevicePlatform = 'android' | 'web' | 'desktop' | 'cli';

export interface Device {
  id: number;
  user_id: number;
  name: string;
  platform: DevicePlatform;
  last_seen_at: string | null;
  revoked_at: string | null;
  created_at: string;
}

export interface PairInitResponse {
  pairing_token: string;
  qr_payload: string;
  expires_at: string;
  ttl_seconds: number;
}

export interface PairCompleteRequest {
  pairing_token: string;
  device_name: string;
  platform?: DevicePlatform;
}

export interface WellKnownEndpoints {
  lan: string | null;
  tailscale: string | null;
  quick_tunnel: string | null;
}

export interface WellKnownInfo {
  service: 'rustdrive';
  version: string;
  server_name: string;
  endpoints: WellKnownEndpoints;
  tus_max_chunk_bytes: number;
}

export interface PairCompleteResponse {
  device: Device;
  device_token: string;
  user: User;
  well_known: WellKnownInfo;
}

export interface Share {
  id: number;
  node_id: number;
  node_name: string;
  node_kind: NodeKind;
  created_by: number;
  token: string;
  has_password: boolean;
  allow_download: boolean;
  expires_at: string | null;
  created_at: string;
  share_url: string;
}

export interface CreateShareRequest {
  node_id: number;
  password?: string | null;
  allow_download?: boolean;
  expires_at?: string | null;
}

export interface PublicShareInfo {
  token: string;
  node_name: string;
  node_kind: NodeKind;
  size_bytes: number;
  mime: string | null;
  requires_password: boolean;
  allow_download: boolean;
  expires_at: string | null;
  download_url: string;
}

export interface SearchParams {
  q: string;
  cursor?: string | null;
  limit?: number;
  kind?: NodeKind;
  mime_prefix?: string;
}

export interface CpuInfo {
  brand: string;
  cores_logical: number;
  usage_pct: number;
  per_core_pct: number[];
  load_avg_1m: number;
  load_avg_5m: number;
  load_avg_15m: number;
  freq_mhz: number | null;
  temp_package_c: number | null;
  per_core_temp_c: number[];
  temp_summary: string;
}

export interface MemoryInfo {
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  cached_bytes: number;
  swap_total_bytes: number;
  swap_used_bytes: number;
  used_pct: number;
}

export interface SmartInfo {
  device: string;
  model: string | null;
  serial: string | null;
  health_status: 'PASSED' | 'FAILED' | 'UNKNOWN';
  temperature_c: number | null;
  reallocated_sectors: number | null;
  power_on_hours: number | null;
  wear_percent: number | null;
  collected_at: string | null;
  summary: string;
}

export interface DiskInfo {
  mount_point: string;
  device_name: string;
  fs_type: string;
  role: 'ssd' | 'hdd' | 'other';
  total_bytes: number;
  used_bytes: number;
  available_bytes: number;
  used_pct: number;
  inodes_total: number | null;
  inodes_used: number | null;
  read_bytes_per_sec: number;
  write_bytes_per_sec: number;
  smart: SmartInfo | null;
}

export interface PowerInfo {
  on_ac: boolean | null;
  battery_present: boolean;
  battery_pct: number | null;
  status: string | null;
  energy_now_wh: number | null;
  energy_full_wh: number | null;
  summary: string;
}

export interface NetworkInfo {
  rx_bytes_per_sec: number;
  tx_bytes_per_sec: number;
  total_rx_bytes: number;
  total_tx_bytes: number;
}

export interface ServiceStatus {
  name: string;
  active: boolean;
  state: string;
}

export interface AppStats {
  rss_bytes: number;
  active_uploads: number;
  total_users: number;
  total_used_bytes: number;
}

export interface SystemStats {
  collected_at: string;
  hostname: string;
  os: string;
  uptime_seconds: number;
  cpu: CpuInfo;
  memory: MemoryInfo;
  disks: DiskInfo[];
  network: NetworkInfo;
  power: PowerInfo;
  services: ServiceStatus[];
  app_stats: AppStats;
}

export interface TailscaleStatus {
  installed: boolean;
  running: boolean;
  hostname: string | null;
  url: string | null;
}

export interface QuickTunnelStatus {
  running: boolean;
  url: string | null;
  updated_at: string | null;
}

export interface SshStatus {
  running: boolean;
  port: number;
  key_only: boolean;
  lan_host: string | null;
  tailscale_host: string | null;
}

export interface ConnectivityStatus {
  lan_url: string | null;
  tailscale: TailscaleStatus;
  quick_tunnel: QuickTunnelStatus;
  ssh: SshStatus;
}

export interface AlertRule {
  id: number;
  metric: string;
  threshold: number;
  duration_sec: number;
  enabled: boolean;
  ntfy_topic: string | null;
  cooldown_sec: number;
  active: boolean;
  last_triggered_at: string | null;
  last_value: number | null;
}

export interface AlertRuleUpdate {
  metric: string;
  threshold?: number | null;
  duration_sec?: number | null;
  enabled?: boolean | null;
  cooldown_sec?: number | null;
}

export interface UpdateAlertsRequest {
  ntfy_topic?: string | null;
  rules?: AlertRuleUpdate[];
}

export type HistoryRange = '24h' | '7d' | '30d';

export interface MetricsHistoryPoint {
  ts: string;
  cpu_temp_max: number | null;
  cpu_pct_avg: number;
  ram_used_pct: number;
  disk_ssd_used_pct: number;
  disk_hdd_used_pct: number | null;
  battery_pct_min: number | null;
}

/* ==========================================================================
   Gói 1 — Account, Sessions, Storage Breakdown & Admin Storage Summary
   ========================================================================== */

export interface ChangePasswordRequest {
  current_password: string;
  new_password: string;
}

export interface SessionInfo {
  session_id: string;
  user_agent: string;
  ip_hint: string;
  created_at: string;
  last_seen_at: string;
  expires_at: string;
  is_current: boolean;
}

export interface LogoutAllRequest {
  keep_current?: boolean;
}

export interface LogoutAllResponse {
  revoked_sessions: number;
}

export interface StorageBreakdown {
  images_bytes: number;
  videos_bytes: number;
  documents_bytes: number;
  other_bytes: number;
  trash_bytes: number;
  total_used_bytes: number;
  quota_bytes: number;
}

export interface RevokeUserSessionsResponse {
  revoked_sessions: number;
}

export interface AdminStorageSummary {
  total_hdd_bytes: number;
  free_hdd_bytes: number;
  allocated_quota_bytes: number;
  total_used_bytes: number;
  user_count: number;
}

/* ==========================================================================
   Phase 2 — Document, Spreadsheet & Archive Preview
   ========================================================================== */

export interface SheetsPreviewResponse {
  sheets: string[];
  active_sheet: number;
  sheet_name: string;
  total_rows: number;
  total_cols: number;
  offset: number;
  limit: number;
  rows: string[][];
}

export interface ArchiveEntry {
  path: string;
  name: string;
  is_dir: boolean;
  size_bytes: number;
  compressed_bytes: number;
  modified_at: string | null;
}

export interface ArchiveListResponse {
  entries: ArchiveEntry[];
}

export interface ExtractArchiveRequest {
  target_parent_id?: number | null;
  paths?: string[] | null;
}

export interface ExtractArchiveResponse {
  extracted_files: number;
  created_folders: number;
  total_bytes: number;
  target_parent_id: number | null;
}
