package com.rustdrive.core.data

import com.rustdrive.core.network.dto.Node

/**
 * Domain model representing a file or folder node synchronized from RustDrive.
 */
data class DriveNode(
    val id: Long,
    val name: String,
    val isFolder: Boolean,
    val sizeBytes: Long,
    val mimeType: String? = null,
    val parentId: Long? = null,
    val starred: Boolean = false,
    val hasThumbnail: Boolean = false,
    val updatedAt: String = "",
    val trashedAt: String? = null,
)

fun Node.toDriveNode(): DriveNode = DriveNode(
    id = id,
    name = name,
    isFolder = kind == "folder",
    sizeBytes = sizeBytes,
    mimeType = mime,
    parentId = parentId,
    starred = starred,
    hasThumbnail = hasThumbnail,
    updatedAt = updatedAt,
    trashedAt = trashedAt,
)
