-- RustDrive Initial SQLite Schema (Migration 0001)
-- Target runtime PRAGMAs (configured by sqlx SqliteConnectOptions on pool init):
--   PRAGMA journal_mode = WAL;
--   PRAGMA synchronous = NORMAL;
--   PRAGMA foreign_keys = ON;
--   PRAGMA busy_timeout = 5000;
--   PRAGMA temp_store = MEMORY;
--
-- Note: WAL mode is intentionally configured at connection setup rather than inside
-- this migration so `sqlx migrate run` can execute cleanly inside a transaction.

-- ---------------------------------------------------------------------------
-- 1. Users & Authentication
-- ---------------------------------------------------------------------------
CREATE TABLE users (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT    NOT NULL UNIQUE COLLATE NOCASE
                          CHECK (length(trim(username)) BETWEEN 1 AND 64),
    password_hash TEXT    NOT NULL CHECK (length(password_hash) > 0),
    role          TEXT    NOT NULL DEFAULT 'user'
                          CHECK (role IN ('admin', 'user')),
    quota_bytes   INTEGER NOT NULL DEFAULT 0 CHECK (quota_bytes >= 0),
    used_bytes    INTEGER NOT NULL DEFAULT 0 CHECK (used_bytes >= 0),
    disabled      INTEGER NOT NULL DEFAULT 0 CHECK (disabled IN (0, 1)),
    created_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE sessions (
    token       TEXT    PRIMARY KEY CHECK (length(token) >= 32),
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at  TEXT    NOT NULL,
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_sessions_user_id ON sessions(user_id);
CREATE INDEX idx_sessions_expires_at ON sessions(expires_at);

-- ---------------------------------------------------------------------------
-- 2. Paired Mobile / Client Devices & Single-Use QR Pairing
-- ---------------------------------------------------------------------------
CREATE TABLE devices (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name         TEXT    NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 128),
    platform     TEXT    NOT NULL DEFAULT 'android'
                         CHECK (platform IN ('android', 'web', 'desktop', 'cli')),
    token_hash   TEXT    NOT NULL UNIQUE CHECK (length(token_hash) = 64),
    last_seen_at TEXT,
    revoked_at   TEXT,
    created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_devices_user_id ON devices(user_id);

-- Single-use, 5-minute TTL pairing tokens encoded in web admin QR codes
CREATE TABLE pairing_tokens (
    token_hash  TEXT    PRIMARY KEY CHECK (length(token_hash) = 64),
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_name TEXT,
    expires_at  TEXT    NOT NULL,
    used_at     TEXT,
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_pairing_tokens_expires_at ON pairing_tokens(expires_at);

-- ---------------------------------------------------------------------------
-- 3. Content-Addressed HDD Blobs & SSD Tree Nodes
-- ---------------------------------------------------------------------------
CREATE TABLE blobs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid        TEXT    NOT NULL UNIQUE CHECK (length(uuid) = 36),
    sha256      TEXT    NOT NULL CHECK (length(sha256) = 64),
    size_bytes  INTEGER NOT NULL CHECK (size_bytes >= 0),
    ref_count   INTEGER NOT NULL DEFAULT 1 CHECK (ref_count >= 0),
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_blobs_sha256 ON blobs(sha256);
CREATE INDEX idx_blobs_orphan ON blobs(ref_count) WHERE ref_count = 0;

CREATE TABLE nodes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    parent_id   INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    name        TEXT    NOT NULL CHECK (
                            length(name) BETWEEN 1 AND 255
                            AND name NOT IN ('.', '..')
                            AND instr(name, '/') = 0
                            AND instr(name, '\') = 0
                            AND instr(name, char(0)) = 0
                        ),
    kind        TEXT    NOT NULL CHECK (kind IN ('file', 'folder')),
    blob_id     INTEGER REFERENCES blobs(id) ON DELETE SET NULL,
    size_bytes  INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
    mime        TEXT,
    starred     INTEGER NOT NULL DEFAULT 0 CHECK (starred IN (0, 1)),
    trashed_at  TEXT,
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((kind = 'folder' AND blob_id IS NULL) OR (kind = 'file'))
);

-- Enforce unique active sibling names in both NULL-parent root and nested folders.
-- SQLite treats NULL as distinct in standard UNIQUE(owner_id, parent_id, name),
-- so partial unique indexes prevent root-level name collisions while still
-- allowing multiple historically trashed items with the same name.
CREATE UNIQUE INDEX idx_nodes_unique_root_name
    ON nodes(owner_id, name)
    WHERE parent_id IS NULL AND trashed_at IS NULL;

CREATE UNIQUE INDEX idx_nodes_unique_child_name
    ON nodes(owner_id, parent_id, name)
    WHERE parent_id IS NOT NULL AND trashed_at IS NULL;

-- Performance indexes for cursor pagination (50,000+ nodes), views, and trash GC
CREATE INDEX idx_nodes_parent_cursor
    ON nodes(owner_id, parent_id, trashed_at, kind, name, id);

CREATE INDEX idx_nodes_starred
    ON nodes(owner_id, starred, trashed_at, updated_at);

CREATE INDEX idx_nodes_recent
    ON nodes(owner_id, trashed_at, updated_at DESC);

CREATE INDEX idx_nodes_trashed
    ON nodes(trashed_at)
    WHERE trashed_at IS NOT NULL;

CREATE INDEX idx_nodes_blob_id
    ON nodes(blob_id)
    WHERE blob_id IS NOT NULL;

-- Full-text search index supporting Vietnamese diacritic-insensitive matching
CREATE VIRTUAL TABLE nodes_fts USING fts5(
    name,
    content='nodes',
    content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER nodes_ai AFTER INSERT ON nodes BEGIN
    INSERT INTO nodes_fts(rowid, name) VALUES (new.id, new.name);
END;

CREATE TRIGGER nodes_ad AFTER DELETE ON nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, name) VALUES ('delete', old.id, old.name);
END;

CREATE TRIGGER nodes_au AFTER UPDATE OF name ON nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, name) VALUES ('delete', old.id, old.name);
    INSERT INTO nodes_fts(rowid, name) VALUES (new.id, new.name);
END;

-- ---------------------------------------------------------------------------
-- 4. Public Share Links
-- ---------------------------------------------------------------------------
CREATE TABLE shares (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id        INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    created_by     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token          TEXT    NOT NULL UNIQUE CHECK (length(token) >= 16),
    password_hash  TEXT,
    allow_download INTEGER NOT NULL DEFAULT 1 CHECK (allow_download IN (0, 1)),
    expires_at     TEXT,
    created_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_shares_token ON shares(token);
CREATE INDEX idx_shares_node_id ON shares(node_id);

-- ---------------------------------------------------------------------------
-- 5. Resumable tus 1.0 Uploads (Chunk staging on SSD tmp/)
-- ---------------------------------------------------------------------------
CREATE TABLE uploads (
    id             TEXT    PRIMARY KEY CHECK (length(id) >= 16),
    user_id        INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    parent_id      INTEGER REFERENCES nodes(id) ON DELETE SET NULL,
    filename       TEXT    NOT NULL CHECK (
                               length(filename) BETWEEN 1 AND 255
                               AND filename NOT IN ('.', '..')
                               AND instr(filename, '/') = 0
                               AND instr(filename, '\') = 0
                               AND instr(filename, char(0)) = 0
                           ),
    mime           TEXT    NOT NULL DEFAULT 'application/octet-stream',
    total_size     INTEGER NOT NULL CHECK (total_size >= 0),
    received_bytes INTEGER NOT NULL DEFAULT 0 CHECK (received_bytes >= 0 AND received_bytes <= total_size),
    sha256         TEXT,
    temp_path      TEXT    NOT NULL CHECK (length(temp_path) > 0),
    expires_at     TEXT    NOT NULL,
    created_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_uploads_user_id ON uploads(user_id);
CREATE INDEX idx_uploads_expires_at ON uploads(expires_at);

-- ---------------------------------------------------------------------------
-- 6. Android Media Backup Deduplication
-- ---------------------------------------------------------------------------
CREATE TABLE backup_items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id    INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    media_id     TEXT    NOT NULL CHECK (length(media_id) > 0),
    sha256       TEXT    NOT NULL CHECK (length(sha256) = 64),
    node_id      INTEGER REFERENCES nodes(id) ON DELETE SET NULL,
    backed_up_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE(device_id, media_id)
);

CREATE INDEX idx_backup_device_sha ON backup_items(device_id, sha256);

-- ---------------------------------------------------------------------------
-- 7. Hardware Monitoring History (30-day hourly retention) & Alert Engine
-- ---------------------------------------------------------------------------
CREATE TABLE metrics_hourly (
    ts                TEXT PRIMARY KEY,
    cpu_temp_max      REAL,
    cpu_pct_avg       REAL NOT NULL DEFAULT 0.0,
    ram_used_pct      REAL NOT NULL DEFAULT 0.0,
    disk_ssd_used_pct REAL NOT NULL DEFAULT 0.0,
    disk_hdd_used_pct REAL,
    battery_pct_min   REAL
);

CREATE TABLE alert_rules (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    metric       TEXT    NOT NULL UNIQUE,
    threshold    REAL    NOT NULL,
    duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
    enabled      INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    ntfy_topic   TEXT,
    cooldown_sec INTEGER NOT NULL DEFAULT 1800 CHECK (cooldown_sec >= 0)
);

CREATE TABLE alert_state (
    metric             TEXT    PRIMARY KEY REFERENCES alert_rules(metric) ON DELETE CASCADE,
    active             INTEGER NOT NULL DEFAULT 0 CHECK (active IN (0, 1)),
    first_triggered_at TEXT,
    last_notified_at   TEXT,
    last_value         REAL
);

-- Seed default alert rules tuned for Intel Core i7-620M (TjMax 105°C, 24/7 laptop)
INSERT INTO alert_rules (metric, threshold, duration_sec, enabled, ntfy_topic, cooldown_sec) VALUES
    ('cpu_temp_c',      85.0, 120, 1, NULL, 1800),
    ('hdd_temp_c',      50.0, 120, 1, NULL, 1800),
    ('ssd_temp_c',      65.0, 120, 1, NULL, 1800),
    ('ram_used_pct',    90.0, 120, 1, NULL, 1800),
    ('disk_used_pct',   90.0,  60, 1, NULL, 1800),
    ('battery_pct_low', 20.0,   0, 1, NULL, 1800),
    ('ac_lost',          1.0,   0, 1, NULL, 1800);
