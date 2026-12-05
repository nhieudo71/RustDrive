package com.rustdrive.core.network

import com.rustdrive.core.network.dto.AlertRule
import com.rustdrive.core.network.dto.ArchiveListResponse
import com.rustdrive.core.network.dto.BackupCheckItem
import com.rustdrive.core.network.dto.BackupCheckRequest
import com.rustdrive.core.network.dto.BackupCheckResponse
import com.rustdrive.core.network.dto.ConnectivityStatus
import com.rustdrive.core.network.dto.CursorPageNodes
import com.rustdrive.core.network.dto.ExtractArchiveRequest
import com.rustdrive.core.network.dto.ExtractArchiveResponse
import com.rustdrive.core.network.dto.Node
import com.rustdrive.core.network.dto.PairCompleteRequest
import com.rustdrive.core.network.dto.PairCompleteResponse
import com.rustdrive.core.network.dto.ParsedQrPairing
import com.rustdrive.core.network.dto.SheetsPreviewResponse
import com.rustdrive.core.network.dto.SystemStats
import com.rustdrive.core.network.dto.WellKnownInfo
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenApiDtoTest {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    @Test
    fun `well known info roundtrip matches openapi contract`() {
        val raw = """
            {
              "service": "rustdrive",
              "version": "1.0.0",
              "server_name": "rustdrive-laptop",
              "endpoints": {
                "lan": "http://192.168.1.10:8080",
                "tailscale": "https://nas.tailnet.ts.net",
                "quick_tunnel": null
              },
              "tus_max_chunk_bytes": 52428800
            }
        """.trimIndent()

        val parsed = json.decodeFromString<WellKnownInfo>(raw)
        assertEquals("rustdrive", parsed.service)
        assertEquals("rustdrive-laptop", parsed.serverName)
        assertEquals("http://192.168.1.10:8080", parsed.endpoints.lan)
        assertEquals("https://nas.tailnet.ts.net", parsed.endpoints.tailscale)
        assertNull(parsed.endpoints.quickTunnel)
        assertEquals(52_428_800L, parsed.tusMaxChunkBytes)
    }

    @Test
    fun `cursor page nodes and pair complete dto decode accurately`() {
        val pageJson = """
            {
              "items": [
                {
                  "id": 42,
                  "owner_id": 1,
                  "parent_id": null,
                  "name": "Photos",
                  "kind": "folder",
                  "blob_id": null,
                  "size_bytes": 0,
                  "mime": null,
                  "starred": true,
                  "trashed_at": null,
                  "created_at": "2026-12-03T01:00:00Z",
                  "updated_at": "2026-12-03T01:05:00Z",
                  "has_thumbnail": false
                }
              ],
              "next_cursor": "cur_42",
              "has_more": true,
              "total_count": 120
            }
        """.trimIndent()

        val page = json.decodeFromString<CursorPageNodes>(pageJson)
        assertEquals(1, page.items.size)
        val node: Node = page.items.first()
        assertTrue(node.isFolder)
        assertTrue(node.starred)
        assertEquals("cur_42", page.nextCursor)
        assertTrue(page.hasMore)
        assertEquals(120L, page.totalCount)

        val req = PairCompleteRequest(
            pairingToken = "rd_pair_abc",
            deviceName = "Pixel 8 Pro",
            platform = "android",
        )
        val encodedReq = json.encodeToString(PairCompleteRequest.serializer(), req)
        assertTrue(encodedReq.contains("\"pairing_token\":\"rd_pair_abc\""))
        assertTrue(encodedReq.contains("\"device_name\":\"Pixel 8 Pro\""))

        val pairRespJson = """
            {
              "device": {
                "id": 7,
                "user_id": 1,
                "name": "Pixel 8 Pro",
                "platform": "android",
                "last_seen_at": null,
                "revoked_at": null,
                "created_at": "2026-12-03T01:10:00Z"
              },
              "device_token": "rd_dev_secret_123",
              "user": {
                "id": 1,
                "username": "admin",
                "role": "admin",
                "quota_bytes": 0,
                "used_bytes": 1024,
                "disabled": false,
                "created_at": "2026-12-01T00:00:00Z",
                "updated_at": "2026-12-01T00:00:00Z"
              },
              "well_known": {
                "service": "rustdrive",
                "version": "1.0.0",
                "server_name": "nas",
                "endpoints": {
                  "lan": "http://192.168.1.10:8080",
                  "tailscale": "https://nas.tailnet.ts.net",
                  "quick_tunnel": "https://ocean-pine-92.trycloudflare.com"
                },
                "tus_max_chunk_bytes": 52428800
              }
            }
        """.trimIndent()

        val pairResp = json.decodeFromString<PairCompleteResponse>(pairRespJson)
        assertEquals("rd_dev_secret_123", pairResp.deviceToken)
        assertEquals("admin", pairResp.user.role)
    }

    @Test
    fun `system stats handles missing coretemp and smart sensors gracefully`() {
        val statsJson = """
            {
              "collected_at": "2026-12-03T02:00:00Z",
              "hostname": "vm-ci",
              "os": "Ubuntu 24.04",
              "uptime_seconds": 3600,
              "cpu": {
                "brand": "Virtual CPU",
                "cores_logical": 4,
                "usage_pct": 12.5,
                "per_core_pct": [10.0, 15.0, 12.0, 13.0],
                "load_avg_1m": 0.4,
                "load_avg_5m": 0.3,
                "load_avg_15m": 0.2,
                "freq_mhz": null,
                "temp_package_c": null,
                "per_core_temp_c": [],
                "temp_summary": "N/A"
              },
              "memory": {
                "total_bytes": 4294967296,
                "used_bytes": 1073741824,
                "available_bytes": 3221225472,
                "cached_bytes": 536870912,
                "swap_total_bytes": 0,
                "swap_used_bytes": 0,
                "used_pct": 25.0
              },
              "disks": [
                {
                  "mount_point": "/",
                  "device_name": "/dev/sda1",
                  "fs_type": "ext4",
                  "role": "ssd",
                  "total_bytes": 128000000000,
                  "used_bytes": 48000000000,
                  "available_bytes": 80000000000,
                  "used_pct": 37.5,
                  "inodes_total": null,
                  "inodes_used": null,
                  "read_bytes_per_sec": 0,
                  "write_bytes_per_sec": 1024,
                  "smart": null
                }
              ],
              "network": {
                "rx_bytes_per_sec": 100,
                "tx_bytes_per_sec": 200,
                "total_rx_bytes": 10000,
                "total_tx_bytes": 20000
              },
              "power": {
                "on_ac": null,
                "battery_present": false,
                "battery_pct": null,
                "status": null,
                "energy_now_wh": null,
                "energy_full_wh": null,
                "summary": "N/A"
              },
              "services": [
                { "name": "rustdrive", "active": true, "state": "active" }
              ],
              "app_stats": {
                "rss_bytes": 32000000,
                "active_uploads": 0,
                "total_users": 2,
                "total_used_bytes": 1048576
              }
            }
        """.trimIndent()

        val stats = json.decodeFromString<SystemStats>(statsJson)
        assertNull(stats.cpu.tempPackageC)
        assertEquals("N/A", stats.cpu.tempSummary)
        assertNull(stats.disks.first().smart)
        assertNull(stats.power.onAc)
        assertEquals("N/A", stats.power.summary)
    }

    @Test
    fun `qr payload parser supports both backend nested and flat mockup formats`() {
        val nested = """
            {
              "service": "rustdrive",
              "pairing_token": "rd_pair_nested",
              "expires_at": "2026-12-03T02:05:00Z",
              "endpoints": {
                "lan": "http://192.168.1.10:8080",
                "tailscale": "https://nas.tailnet.ts.net",
                "quick_tunnel": "https://ocean-pine-92.trycloudflare.com"
              }
            }
        """.trimIndent()
        val parsedNested = ParsedQrPairing.parse(nested).getOrThrow()
        assertEquals("rd_pair_nested", parsedNested.token)
        assertEquals("http://192.168.1.10:8080", parsedNested.lanUrl)
        assertEquals("https://nas.tailnet.ts.net", parsedNested.tailscaleUrl)
        assertEquals("https://ocean-pine-92.trycloudflare.com", parsedNested.quickTunnelUrl)

        val flat = """
            {
              "lan_url": "http://192.168.1.22:8080",
              "tailscale_url": "https://nas.ts.net",
              "tunnel_url": "https://fresh-hill.trycloudflare.com",
              "pair_token": "rd_pair_flat"
            }
        """.trimIndent()
        val parsedFlat = ParsedQrPairing.parse(flat).getOrThrow()
        assertEquals("rd_pair_flat", parsedFlat.token)
        assertEquals("http://192.168.1.22:8080", parsedFlat.lanUrl)
        assertEquals("https://nas.ts.net", parsedFlat.tailscaleUrl)
        assertEquals("https://fresh-hill.trycloudflare.com", parsedFlat.quickTunnelUrl)
    }

    @Test
    fun `backup check, connectivity, and alert rule dtos serialize and deserialize`() {
        val req = BackupCheckRequest(
            items = listOf(BackupCheckItem(mediaId = "101", sha256 = "a".repeat(64))),
        )
        assertTrue(json.encodeToString(BackupCheckRequest.serializer(), req).contains("media_id"))

        val resp = json.decodeFromString<BackupCheckResponse>(
            """{"missing_media_ids":["101"],"existing_count":0,"missing_count":1}""",
        )
        assertEquals(listOf("101"), resp.missingMediaIds)

        val conn = json.decodeFromString<ConnectivityStatus>(
            """
            {
              "lan_url": "http://192.168.1.10:8080",
              "tailscale": { "installed": true, "running": true, "hostname": "nas.ts.net", "url": "https://nas.ts.net" },
              "quick_tunnel": { "running": false, "url": null, "updated_at": null },
              "ssh": { "running": true, "port": 22, "key_only": true, "lan_host": "192.168.1.10", "tailscale_host": "nas.ts.net" }
            }
            """.trimIndent(),
        )
        assertTrue(conn.ssh.keyOnly)
        assertFalse(conn.quickTunnel.running)

        val alert = json.decodeFromString<AlertRule>(
            """
            {
              "id": 1,
              "metric": "cpu_temp_c",
              "threshold": 85.0,
              "duration_sec": 120,
              "enabled": true,
              "ntfy_topic": "rd-test",
              "cooldown_sec": 900,
              "active": false,
              "last_triggered_at": null,
              "last_value": 58.0
            }
            """.trimIndent(),
        )
        assertEquals("cpu_temp_c", alert.metric)
        assertEquals(85.0, alert.threshold, 0.001)
    }

    @Test
    fun `phase 3 spreadsheet and archive dtos decode and encode accurately`() {
        val sheetJson = """
            {
              "sheets": ["Sheet1", "Summary"],
              "active_sheet": 0,
              "sheet_name": "Sheet1",
              "total_rows": 1500,
              "total_cols": 4,
              "offset": 0,
              "limit": 200,
              "rows": [["Name", "Age"], ["Alice", "30"]]
            }
        """.trimIndent()
        val sheet = json.decodeFromString<SheetsPreviewResponse>(sheetJson)
        assertEquals(listOf("Sheet1", "Summary"), sheet.sheets)
        assertEquals(1500, sheet.totalRows)
        assertEquals("Alice", sheet.rows[1][0])

        val archiveJson = """
            {
              "entries": [
                {
                  "path": "docs/readme.txt",
                  "name": "readme.txt",
                  "is_dir": false,
                  "size_bytes": 1024,
                  "compressed_bytes": 512,
                  "modified_at": "2026-12-05T10:00:00Z"
                }
              ]
            }
        """.trimIndent()
        val archive = json.decodeFromString<ArchiveListResponse>(archiveJson)
        assertEquals(1, archive.entries.size)
        assertEquals("docs/readme.txt", archive.entries[0].path)
        assertFalse(archive.entries[0].isDir)

        val extractReq = ExtractArchiveRequest(targetParentId = 99L, paths = listOf("docs/readme.txt"))
        val encodedReq = json.encodeToString(ExtractArchiveRequest.serializer(), extractReq)
        assertTrue(encodedReq.contains("target_parent_id"))

        val extractResp = json.decodeFromString<ExtractArchiveResponse>(
            """{"extracted_files":3,"created_folders":1,"total_bytes":4096,"target_parent_id":99}""",
        )
        assertEquals(3, extractResp.extractedFiles)
        assertEquals(99L, extractResp.targetParentId)
    }
}
