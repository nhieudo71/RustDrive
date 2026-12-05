<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { api } from '../lib/api/client';
  import type { Node, NodeSortField, SortOrder } from '../lib/api/types';
  import { formatBytes, formatDateTime, getPreviewCategory } from '../lib/format';
  import { attachShortcuts } from '../lib/shortcuts';
  import { toastStore } from '../lib/toast';
  import { uploadManager } from '../lib/uploader';
  import ContextMenu from './ContextMenu.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import PreviewModal from './PreviewModal.svelte';
  import ShareDialog from './ShareDialog.svelte';
  import VirtualList from './VirtualList.svelte';

  interface Props {
    folderId: number | null;
    onOpenFolder: (folderId: number | null) => void;
    onQuotaChange?: () => void;
    onFocusSearch?: () => void;
    triggerCreateFolder?: number;
    triggerUploadFiles?: number;
  }

  let {
    folderId,
    onOpenFolder,
    onQuotaChange,
    onFocusSearch,
    triggerCreateFolder = 0,
    triggerUploadFiles = 0,
  }: Props = $props();

  let items = $state<Node[]>([]);
  let loading = $state(true);
  let loadingMore = $state(false);
  let nextCursor = $state<string | null>(null);
  let hasMore = $state(false);
  let breadcrumbs = $state<{ id: number | null; name: string }[]>([{ id: null, name: 'Drive của tôi' }]);

  let viewMode = $state<'grid' | 'list'>('grid');
  let sortField = $state<NodeSortField>('name');
  let sortOrder = $state<SortOrder>('asc');
  let showDetailPanel = $state(false);

  let selectedIds = $state<Set<number>>(new Set());
  let lastSelectedIdx = $state<number | null>(null);

  let contextMenu = $state<{ node: Node; x: number; y: number } | null>(null);
  let previewIndex = $state<number | null>(null);
  let shareNode = $state<Node | null>(null);

  let showNewFolderModal = $state(false);
  let newFolderName = $state('');
  let renameTarget = $state<Node | null>(null);
  let renameValue = $state('');
  let moveTargets = $state<Node[] | null>(null);
  let moveFolders = $state<Node[]>([]);
  let moveDestId = $state<number | null>(null);

  let osDragDepth = $state(0);
  let draggedNodeIds = $state<number[]>([]);
  let dropFolderId = $state<number | null>(null);
  let fileInputEl = $state<HTMLInputElement | null>(null);

  let fileItems = $derived(items.filter((n) => n.kind === 'file'));
  let activeDetailNode = $derived.by(() => {
    if (selectedIds.size === 1) {
      const id = Array.from(selectedIds)[0];
      return items.find((n) => n.id === id) ?? null;
    }
    return null;
  });

  async function buildBreadcrumbs(id: number | null) {
    if (id === null) {
      breadcrumbs = [{ id: null, name: 'Drive của tôi' }];
      return;
    }
    const chain: { id: number | null; name: string }[] = [];
    let curId: number | null = id;
    let guard = 0;
    while (curId !== null && guard < 12) {
      guard++;
      try {
        const node = await api.getNode(curId);
        chain.unshift({ id: node.id, name: node.name });
        curId = node.parent_id;
      } catch {
        break;
      }
    }
    breadcrumbs = [{ id: null, name: 'Drive của tôi' }, ...chain];
  }

  async function loadFolder(reset = true) {
    if (reset) {
      loading = true;
      selectedIds = new Set();
      lastSelectedIdx = null;
    } else {
      loadingMore = true;
    }
    try {
      const page = await api.listNodeChildren(folderId ?? 'root', {
        cursor: reset ? undefined : nextCursor,
        limit: 100,
        sort: sortField,
        order: sortOrder,
      });
      items = reset ? page.items : [...items, ...page.items];
      nextCursor = page.next_cursor;
      hasMore = page.has_more;
    } catch (e) {
      toastStore.show(e instanceof Error ? e.message : 'Không tải được danh sách tệp', {
        tone: 'danger',
      });
    } finally {
      loading = false;
      loadingMore = false;
    }
  }

  $effect(() => {
    void folderId;
    void sortField;
    void sortOrder;
    void loadFolder(true);
    void buildBreadcrumbs(folderId);
  });

  let prevCreateTrigger = 0;
  $effect(() => {
    if (triggerCreateFolder > prevCreateTrigger) {
      prevCreateTrigger = triggerCreateFolder;
      newFolderName = '';
      showNewFolderModal = true;
    }
  });

  let prevUploadTrigger = 0;
  $effect(() => {
    if (triggerUploadFiles > prevUploadTrigger) {
      prevUploadTrigger = triggerUploadFiles;
      fileInputEl?.click();
    }
  });

  function nodeIcon(node: Node): { icon: IconName; color: string } {
    if (node.kind === 'folder') {
      return { icon: 'folder', color: 'var(--color-text-secondary)' };
    }
    const cat = getPreviewCategory(node.mime, node.name);
    if (cat === 'image') return { icon: 'image', color: 'var(--color-primary)' };
    if (cat === 'video') return { icon: 'video', color: 'var(--color-primary)' };
    if (cat === 'audio') return { icon: 'audio', color: 'var(--color-primary)' };
    if (cat === 'pdf') return { icon: 'pdf', color: 'var(--status-danger)' };
    if (cat === 'text') return { icon: 'code', color: 'var(--color-accent)' };
    return { icon: 'file', color: 'var(--color-text-secondary)' };
  }

  function toggleSelect(node: Node, index: number, event: MouseEvent | KeyboardEvent) {
    const next = new Set(selectedIds);
    if (event.shiftKey && lastSelectedIdx !== null) {
      const start = Math.min(lastSelectedIdx, index);
      const end = Math.max(lastSelectedIdx, index);
      for (let i = start; i <= end; i++) {
        if (items[i]) next.add(items[i].id);
      }
    } else if (event.ctrlKey || event.metaKey) {
      if (next.has(node.id)) next.delete(node.id);
      else next.add(node.id);
      lastSelectedIdx = index;
    } else {
      if (next.has(node.id)) next.delete(node.id);
      else next.add(node.id);
      lastSelectedIdx = index;
    }
    selectedIds = next;
  }

  function openNode(node: Node) {
    if (node.kind === 'folder') {
      onOpenFolder(node.id);
      return;
    }
    const idx = fileItems.findIndex((f) => f.id === node.id);
    if (idx !== -1) previewIndex = idx;
  }

  async function handleCreateFolder(e: Event) {
    e.preventDefault();
    const name = newFolderName.trim();
    if (!name) return;
    try {
      const created = await api.createFolder({ parent_id: folderId, name });
      items = [created, ...items];
      showNewFolderModal = false;
      newFolderName = '';
      toastStore.show(`Đã tạo thư mục "${created.name}"`, { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Không tạo được thư mục', { tone: 'danger' });
    }
  }

  async function handleRenameSubmit(e: Event) {
    e.preventDefault();
    if (!renameTarget) return;
    const nextName = renameValue.trim();
    if (!nextName || nextName === renameTarget.name) {
      renameTarget = null;
      return;
    }
    try {
      const updated = await api.updateNode(renameTarget.id, { name: nextName });
      items = items.map((n) => (n.id === updated.id ? updated : n));
      toastStore.show(`Đã đổi tên thành "${updated.name}"`, { tone: 'ok' });
      renameTarget = null;
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Đổi tên thất bại', { tone: 'danger' });
    }
  }

  async function toggleStar(node: Node) {
    try {
      const updated = await api.updateNode(node.id, { starred: !node.starred });
      items = items.map((n) => (n.id === updated.id ? updated : n));
      toastStore.show(updated.starred ? 'Đã gắn sao' : 'Đã bỏ gắn sao', { tone: 'info' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Không cập nhật được gắn sao', { tone: 'danger' });
    }
  }

  async function trashNodes(nodesToTrash: Node[]) {
    if (nodesToTrash.length === 0) return;
    const ids = new Set(nodesToTrash.map((n) => n.id));
    try {
      await Promise.all(nodesToTrash.map((n) => api.deleteNode(n.id, false)));
      items = items.filter((n) => !ids.has(n.id));
      selectedIds = new Set();
      onQuotaChange?.();
      toastStore.show(
        nodesToTrash.length === 1
          ? `Đã chuyển "${nodesToTrash[0].name}" vào Thùng rác`
          : `Đã chuyển ${nodesToTrash.length} mục vào Thùng rác`,
        {
          tone: 'info',
          actionLabel: 'Hoàn tác',
          onAction: async () => {
            await Promise.all(nodesToTrash.map((n) => api.restoreNode(n.id)));
            await loadFolder(true);
            onQuotaChange?.();
            toastStore.show('Đã khôi phục mục vừa xóa', { tone: 'ok' });
          },
        }
      );
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Không xóa được mục', { tone: 'danger' });
    }
  }

  async function downloadNodes(nodesToDownload: Node[]) {
    if (nodesToDownload.length === 1 && nodesToDownload[0].kind === 'file') {
      const target = nodesToDownload[0];
      const url = api.getNodeContentUrl(target.id, true);
      if (url.startsWith('#mock-')) {
        await api.downloadZip({ node_ids: [target.id], filename: target.name });
      } else {
        const a = document.createElement('a');
        a.href = url;
        a.download = target.name;
        document.body.appendChild(a);
        a.click();
        a.remove();
      }
      return;
    }
    await api.downloadZip({
      node_ids: nodesToDownload.map((n) => n.id),
      filename: 'rustdrive-archive.zip',
    });
  }

  async function openMoveDialog(targets: Node[]) {
    moveTargets = targets;
    moveDestId = null;
    try {
      const rootPage = await api.listNodeChildren('root', { limit: 200 });
      const targetIds = new Set(targets.map((t) => t.id));
      moveFolders = rootPage.items.filter((n) => n.kind === 'folder' && !targetIds.has(n.id));
    } catch {
      moveFolders = [];
    }
  }

  async function confirmMove() {
    if (!moveTargets) return;
    try {
      const movedIds = new Set(moveTargets.map((n) => n.id));
      await Promise.all(
        moveTargets.map((n) =>
          api.updateNode(
            n.id,
            moveDestId === null ? { move_to_root: true } : { parent_id: moveDestId }
          )
        )
      );
      if (moveDestId !== folderId) {
        items = items.filter((n) => !movedIds.has(n.id));
      }
      selectedIds = new Set();
      moveTargets = null;
      toastStore.show('Đã di chuyển thành công', { tone: 'ok' });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Di chuyển thất bại', { tone: 'danger' });
    }
  }

  function handleFilesSelected(files: FileList | File[]) {
    if (!files || files.length === 0) return;
    uploadManager.enqueue(files, folderId);
  }

  function handleOsDragEnter(e: DragEvent) {
    if (e.dataTransfer?.types.includes('Files')) {
      e.preventDefault();
      osDragDepth++;
    }
  }

  function handleOsDragLeave(e: DragEvent) {
    if (e.dataTransfer?.types.includes('Files')) {
      e.preventDefault();
      osDragDepth = Math.max(0, osDragDepth - 1);
    }
  }

  function handleOsDrop(e: DragEvent) {
    if (e.dataTransfer?.files?.length) {
      e.preventDefault();
      osDragDepth = 0;
      handleFilesSelected(e.dataTransfer.files);
    } else {
      osDragDepth = 0;
    }
  }

  function onNodeDragStart(node: Node, e: DragEvent) {
    const ids = selectedIds.has(node.id) ? Array.from(selectedIds) : [node.id];
    draggedNodeIds = ids;
    e.dataTransfer?.setData('text/plain', ids.join(','));
  }

  async function onFolderDrop(targetFolder: Node, e: DragEvent) {
    if (e.dataTransfer?.files?.length) return; // let OS drop handle
    e.preventDefault();
    e.stopPropagation();
    dropFolderId = null;
    if (targetFolder.kind !== 'folder' || draggedNodeIds.length === 0) return;
    const idsToMove = draggedNodeIds.filter((id) => id !== targetFolder.id);
    if (idsToMove.length === 0) return;
    try {
      await Promise.all(
        idsToMove.map((id) => api.updateNode(id, { parent_id: targetFolder.id }))
      );
      const movedSet = new Set(idsToMove);
      items = items.filter((n) => !movedSet.has(n.id));
      selectedIds = new Set();
      toastStore.show(`Đã di chuyển ${idsToMove.length} mục vào "${targetFolder.name}"`, {
        tone: 'ok',
      });
    } catch (err) {
      toastStore.show(err instanceof Error ? err.message : 'Không di chuyển được', { tone: 'danger' });
    } finally {
      draggedNodeIds = [];
    }
  }

  let detachShortcuts: (() => void) | null = null;
  onMount(() => {
    uploadManager.setOnCompleted((task) => {
      if (task.parentId === folderId) {
        void loadFolder(true);
      }
      onQuotaChange?.();
    });

    detachShortcuts = attachShortcuts({
      onSearch: () => onFocusSearch?.(),
      onSelectAll: () => {
        selectedIds = new Set(items.map((n) => n.id));
      },
      onEscape: () => {
        if (contextMenu) contextMenu = null;
        else if (previewIndex !== null) previewIndex = null;
        else if (shareNode) shareNode = null;
        else if (showNewFolderModal) showNewFolderModal = false;
        else if (renameTarget) renameTarget = null;
        else if (moveTargets) moveTargets = null;
        else selectedIds = new Set();
      },
      onRename: () => {
        if (selectedIds.size === 1) {
          const target = items.find((n) => n.id === Array.from(selectedIds)[0]);
          if (target) {
            renameTarget = target;
            renameValue = target.name;
          }
        }
      },
      onDelete: () => {
        if (selectedIds.size > 0) {
          const targets = items.filter((n) => selectedIds.has(n.id));
          void trashNodes(targets);
        }
      },
      onPreview: () => {
        if (selectedIds.size === 1) {
          const target = items.find((n) => n.id === Array.from(selectedIds)[0]);
          if (target?.kind === 'file') openNode(target);
        }
      },
      onStar: () => {
        if (selectedIds.size === 1) {
          const target = items.find((n) => n.id === Array.from(selectedIds)[0]);
          if (target) void toggleStar(target);
        }
      },
    });
  });

  onDestroy(() => {
    detachShortcuts?.();
  });

  let selectedNodes = $derived(items.filter((n) => selectedIds.has(n.id)));
</script>

<input
  bind:this={fileInputEl}
  type="file"
  multiple
  class="hidden"
  onchange={(e) => {
    const input = e.currentTarget as HTMLInputElement;
    if (input.files) handleFilesSelected(input.files);
    input.value = '';
  }}
/>

<div
  class="flex-1 flex flex-col h-full min-h-0 relative overflow-x-hidden"
  role="region"
  aria-label="Trình duyệt tệp Drive"
  ondragenter={handleOsDragEnter}
  ondragover={(e) => {
    if (e.dataTransfer?.types.includes('Files')) e.preventDefault();
  }}
  ondragleave={handleOsDragLeave}
  ondrop={handleOsDrop}
>
  <!-- Top Workspace Toolbar -->
  <div
    class="px-3 sm:px-4 py-2.5 border-b flex flex-wrap items-center justify-between gap-2 shrink-0"
    style="border-color: var(--color-border-subtle);"
  >
    <nav aria-label="Đường dẫn thư mục" class="flex items-center gap-1 min-w-0 overflow-x-auto">
      {#each breadcrumbs as crumb, idx}
        {#if idx > 0}
          <span style="color: var(--color-text-disabled);">
            <Icon name="chevron-right" size={16} />
          </span>
        {/if}
        <button
          type="button"
          onclick={() => onOpenFolder(crumb.id)}
          class="px-2.5 py-1.5 rounded-lg text-sm font-medium whitespace-nowrap cursor-pointer min-h-[36px] hover:bg-black/5 dark:hover:bg-white/5"
          style="color: {idx === breadcrumbs.length - 1
            ? 'var(--color-text-primary)'
            : 'var(--color-text-secondary)'};"
        >
          {crumb.name}
        </button>
      {/each}
    </nav>

    <div class="flex items-center gap-1.5">
      <div class="inline-flex items-center rounded-lg border p-0.5" style="border-color: var(--color-border-subtle); background-color: var(--color-surface-container);">
        <button
          type="button"
          onclick={() => (viewMode = 'grid')}
          aria-label="Chế độ lưới"
          aria-pressed={viewMode === 'grid'}
          class="p-1.5 rounded-md cursor-pointer min-w-[34px] min-h-[32px] flex items-center justify-center"
          style={viewMode === 'grid'
            ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
            : 'color: var(--color-text-secondary);'}
        >
          <Icon name="grid" size={17} />
        </button>
        <button
          type="button"
          onclick={() => (viewMode = 'list')}
          aria-label="Chế độ danh sách"
          aria-pressed={viewMode === 'list'}
          class="p-1.5 rounded-md cursor-pointer min-w-[34px] min-h-[32px] flex items-center justify-center"
          style={viewMode === 'list'
            ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
            : 'color: var(--color-text-secondary);'}
        >
          <Icon name="list" size={17} />
        </button>
      </div>

      <select
        aria-label="Sắp xếp theo"
        bind:value={sortField}
        class="px-2.5 py-1.5 rounded-lg border text-xs font-medium cursor-pointer min-h-[34px]"
        style="
          background-color: var(--color-surface);
          border-color: var(--color-border-subtle);
          color: var(--color-text-primary);
        "
      >
        <option value="name">Tên</option>
        <option value="updated_at">Ngày sửa</option>
        <option value="size_bytes">Kích thước</option>
      </select>

      <button
        type="button"
        onclick={() => (sortOrder = sortOrder === 'asc' ? 'desc' : 'asc')}
        aria-label="Đảo thứ tự sắp xếp"
        class="px-2 py-1.5 rounded-lg border text-xs font-medium cursor-pointer min-h-[34px]"
        style="
          background-color: var(--color-surface);
          border-color: var(--color-border-subtle);
          color: var(--color-text-secondary);
        "
      >
        {sortOrder === 'asc' ? '↑ Tăng' : '↓ Giảm'}
      </button>

      <button
        type="button"
        onclick={() => (showDetailPanel = !showDetailPanel)}
        aria-label="Bật/tắt bảng chi tiết"
        aria-pressed={showDetailPanel}
        class="hidden lg:flex p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[36px] min-h-[36px] items-center justify-center"
        style={showDetailPanel
          ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
          : 'color: var(--color-text-secondary);'}
      >
        <Icon name="info" size={18} />
      </button>
    </div>
  </div>

  <!-- Bulk Action Bar when >= 1 item selected -->
  {#if selectedIds.size > 0}
    <div
      class="px-4 py-2 border-b flex flex-wrap items-center justify-between gap-2 shrink-0"
      style="
        background-color: var(--color-primary-container);
        color: var(--color-on-primary-container);
        border-color: var(--color-border-subtle);
      "
    >
      <div class="flex items-center gap-2 text-sm font-medium">
        <button
          type="button"
          onclick={() => (selectedIds = new Set())}
          aria-label="Bỏ chọn tất cả"
          class="p-1.5 rounded-full hover:bg-black/10 cursor-pointer"
        >
          <Icon name="close" size={16} />
        </button>
        <span class="tabular-nums">Đã chọn {selectedIds.size} mục</span>
      </div>

      <div class="flex items-center gap-1.5 flex-wrap">
        <button
          type="button"
          onclick={() => downloadNodes(selectedNodes)}
          class="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/60 dark:bg-black/25 hover:bg-white/80 cursor-pointer flex items-center gap-1.5 min-h-[34px]"
        >
          <Icon name="download" size={15} />
          <span>Tải xuống</span>
        </button>
        <button
          type="button"
          onclick={() => openMoveDialog(selectedNodes)}
          class="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/60 dark:bg-black/25 hover:bg-white/80 cursor-pointer flex items-center gap-1.5 min-h-[34px]"
        >
          <Icon name="move" size={15} />
          <span>Di chuyển</span>
        </button>
        <button
          type="button"
          onclick={() => trashNodes(selectedNodes)}
          class="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer flex items-center gap-1.5 min-h-[34px]"
          style="background-color: var(--status-danger-bg); color: var(--status-danger);"
        >
          <Icon name="trash" size={15} />
          <span>Xóa</span>
        </button>
      </div>
    </div>
  {/if}

  <!-- Main Content + Optional Detail Panel -->
  <div class="flex-1 flex min-h-0 overflow-hidden">
    <div class="flex-1 flex flex-col min-w-0 min-h-0">
      {#if loading}
        <div class="p-8 text-sm" style="color: var(--color-text-secondary);">
          Đang tải danh sách tệp...
        </div>
      {:else if items.length === 0}
        <div class="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-3">
          <div
            class="w-16 h-16 rounded-2xl flex items-center justify-center"
            style="background-color: var(--color-surface-container); color: var(--color-text-secondary);"
          >
            <Icon name="folder" size={32} />
          </div>
          <div class="text-base font-medium">Thư mục này chưa có tệp nào</div>
          <p class="text-sm max-w-sm" style="color: var(--color-text-secondary);">
            Kéo thả tệp từ máy tính vào đây hoặc nhấn nút bên dưới để tải lên với tus resumable (chunk ≤ 50 MB).
          </p>
          <div class="flex gap-2 pt-1">
            <button
              type="button"
              onclick={() => fileInputEl?.click()}
              class="px-4 py-2.5 rounded-xl text-sm font-medium cursor-pointer flex items-center gap-2 min-h-[42px]"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              <Icon name="upload" size={18} />
              <span>Tải tệp lên</span>
            </button>
            <button
              type="button"
              onclick={() => {
                newFolderName = '';
                showNewFolderModal = true;
              }}
              class="px-4 py-2.5 rounded-xl text-sm font-medium border cursor-pointer flex items-center gap-2 min-h-[42px]"
              style="border-color: var(--color-border); color: var(--color-text-primary);"
            >
              <Icon name="folder-plus" size={18} />
              <span>Thư mục mới</span>
            </button>
          </div>
        </div>
      {:else}
        {#if viewMode === 'list'}
          <div
            class="grid grid-cols-[auto_1fr_76px_44px] sm:grid-cols-[auto_1fr_140px_96px_44px] items-center gap-2 sm:gap-3 px-3 sm:px-4 py-2 border-b text-xs font-semibold shrink-0"
            style="border-color: var(--color-border-subtle); color: var(--color-text-secondary);"
          >
            <input
              type="checkbox"
              aria-label="Chọn tất cả"
              checked={items.length > 0 && selectedIds.size === items.length}
              onchange={(e) => {
                const checked = (e.currentTarget as HTMLInputElement).checked;
                selectedIds = checked ? new Set(items.map((n) => n.id)) : new Set();
              }}
              class="w-4 h-4 accent-[var(--color-primary)]"
            />
            <span>Tên</span>
            <span class="hidden sm:block">Sửa đổi</span>
            <span class="text-right">Kích thước</span>
            <span></span>
          </div>
        {/if}

        <VirtualList
          {items}
          mode={viewMode}
          rowHeight={48}
          gridRowHeight={212}
          gridColumns={4}
          {hasMore}
          {loadingMore}
          onLoadMore={() => loadFolder(false)}
        >
          {#snippet children(node: Node, idx: number)}
            {@const isSelected = selectedIds.has(node.id)}
            {@const meta = nodeIcon(node)}
            {#if viewMode === 'list'}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                draggable="true"
                ondragstart={(e) => onNodeDragStart(node, e)}
                ondragover={(e) => {
                  if (node.kind === 'folder') {
                    e.preventDefault();
                    dropFolderId = node.id;
                  }
                }}
                ondragleave={() => {
                  if (dropFolderId === node.id) dropFolderId = null;
                }}
                ondrop={(e) => onFolderDrop(node, e)}
                ondblclick={() => openNode(node)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  contextMenu = { node, x: e.clientX, y: e.clientY };
                }}
                class="h-[48px] grid grid-cols-[auto_1fr_76px_44px] sm:grid-cols-[auto_1fr_140px_96px_44px] items-center gap-2 sm:gap-3 px-3 sm:px-4 border-b transition-colors select-none"
                style="
                  border-color: var(--color-border-subtle);
                  background-color: {dropFolderId === node.id
                    ? 'var(--color-primary-container)'
                    : isSelected
                      ? 'var(--color-surface-container-high)'
                      : 'transparent'};
                "
              >
                <input
                  type="checkbox"
                  checked={isSelected}
                  onclick={(e) => {
                    e.stopPropagation();
                    toggleSelect(node, idx, e);
                  }}
                  aria-label="Chọn {node.name}"
                  class="w-4 h-4 accent-[var(--color-primary)] cursor-pointer"
                />

                <button
                  type="button"
                  onclick={() => openNode(node)}
                  class="flex items-center gap-2.5 min-w-0 text-left cursor-pointer"
                >
                  <span style="color: {meta.color};">
                    <Icon name={meta.icon} size={20} />
                  </span>
                  <span class="text-sm truncate" style="color: var(--color-text-primary);">
                    {node.name}
                  </span>
                  {#if node.starred}
                    <span style="color: var(--status-warn);" title="Có sao">
                      <Icon name="star-filled" size={14} />
                    </span>
                  {/if}
                </button>

                <span class="hidden sm:block text-xs tabular-nums truncate" style="color: var(--color-text-secondary);">
                  {formatDateTime(node.updated_at)}
                </span>

                <span class="text-xs tabular-nums text-right" style="color: var(--color-text-secondary);">
                  {node.kind === 'folder' ? '—' : formatBytes(node.size_bytes)}
                </span>

                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
                    contextMenu = { node, x: rect.left - 180, y: rect.bottom + 4 };
                  }}
                  aria-label="Tùy chọn cho {node.name}"
                  class="p-2 rounded-full hover:bg-black/5 dark:hover:bg-white/5 cursor-pointer flex items-center justify-center min-w-[36px] min-h-[36px]"
                  style="color: var(--color-text-secondary);"
                >
                  <Icon name="more" size={18} />
                </button>
              </div>
            {:else}
              <!-- Grid Card -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                draggable="true"
                ondragstart={(e) => onNodeDragStart(node, e)}
                ondragover={(e) => {
                  if (node.kind === 'folder') {
                    e.preventDefault();
                    dropFolderId = node.id;
                  }
                }}
                ondragleave={() => {
                  if (dropFolderId === node.id) dropFolderId = null;
                }}
                ondrop={(e) => onFolderDrop(node, e)}
                ondblclick={() => openNode(node)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  contextMenu = { node, x: e.clientX, y: e.clientY };
                }}
                class="h-[200px] rounded-2xl border p-2.5 flex flex-col justify-between transition-colors select-none"
                style="
                  background-color: {dropFolderId === node.id || isSelected
                    ? 'var(--color-primary-container)'
                    : 'var(--color-surface-container)'};
                  border-color: {isSelected ? 'var(--color-primary)' : 'var(--color-border-subtle)'};
                "
              >
                <div class="flex items-center justify-between gap-1">
                  <input
                    type="checkbox"
                    checked={isSelected}
                    onclick={(e) => {
                      e.stopPropagation();
                      toggleSelect(node, idx, e);
                    }}
                    aria-label="Chọn {node.name}"
                    class="w-4 h-4 accent-[var(--color-primary)] cursor-pointer"
                  />
                  <div class="flex items-center gap-0.5">
                    {#if node.starred}
                      <span style="color: var(--status-warn);">
                        <Icon name="star-filled" size={14} />
                      </span>
                    {/if}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
                        contextMenu = { node, x: rect.left - 180, y: rect.bottom + 4 };
                      }}
                      aria-label="Tùy chọn cho {node.name}"
                      class="p-1.5 rounded-full hover:bg-black/10 cursor-pointer flex items-center justify-center min-w-[32px] min-h-[32px]"
                      style="color: var(--color-text-secondary);"
                    >
                      <Icon name="more" size={16} />
                    </button>
                  </div>
                </div>

                <button
                  type="button"
                  onclick={() => openNode(node)}
                  class="flex-1 my-1 rounded-xl overflow-hidden flex items-center justify-center cursor-pointer"
                  style="background-color: var(--color-surface);"
                >
                  {#if node.kind === 'file' && node.has_thumbnail}
                    <img
                      src={api.getNodeThumbUrl(node, 256)}
                      alt={node.name}
                      loading="lazy"
                      class="w-full h-full object-cover"
                    />
                  {:else}
                    <span style="color: {meta.color};">
                      <Icon name={meta.icon} size={40} />
                    </span>
                  {/if}
                </button>

                <button
                  type="button"
                  onclick={() => openNode(node)}
                  class="text-left cursor-pointer"
                >
                  <div class="text-sm font-medium truncate" style="color: var(--color-text-primary);">
                    {node.name}
                  </div>
                  <div class="text-xs tabular-nums truncate" style="color: var(--color-text-secondary);">
                    {node.kind === 'folder' ? 'Thư mục' : formatBytes(node.size_bytes)}
                  </div>
                </button>
              </div>
            {/if}
          {/snippet}
        </VirtualList>

        {#if hasMore}
          <div class="px-4 py-2 border-t flex justify-center" style="border-color: var(--color-border-subtle);">
            <button
              type="button"
              onclick={() => loadFolder(false)}
              disabled={loadingMore}
              class="px-4 py-1.5 rounded-xl text-xs font-medium cursor-pointer"
              style="background-color: var(--color-surface-container); color: var(--color-primary);"
            >
              {loadingMore ? 'Đang tải thêm...' : 'Tải thêm mục'}
            </button>
          </div>
        {/if}
      {/if}
    </div>

    {#if showDetailPanel}
      <aside
        class="hidden lg:flex w-[300px] border-l p-4 flex-col gap-3 shrink-0 overflow-y-auto"
        style="border-color: var(--color-border-subtle); background-color: var(--color-surface-low);"
      >
        <div class="flex items-center justify-between">
          <h3 class="text-sm font-semibold">Chi tiết</h3>
          <button
            type="button"
            onclick={() => (showDetailPanel = false)}
            aria-label="Đóng chi tiết"
            class="p-1 rounded-full hover:bg-black/5 cursor-pointer"
          >
            <Icon name="close" size={16} />
          </button>
        </div>
        {#if activeDetailNode}
          <div class="rounded-xl overflow-hidden border p-4 flex items-center justify-center h-36" style="background-color: var(--color-surface); border-color: var(--color-border-subtle);">
            {#if activeDetailNode.has_thumbnail}
              <img src={api.getNodeThumbUrl(activeDetailNode, 256)} alt={activeDetailNode.name} class="max-h-full object-contain" />
            {:else}
              <span style="color: {nodeIcon(activeDetailNode).color};">
                <Icon name={nodeIcon(activeDetailNode).icon} size={44} />
              </span>
            {/if}
          </div>
          <div class="text-sm font-medium break-words">{activeDetailNode.name}</div>
          <dl class="text-xs space-y-2 pt-2 border-t" style="border-color: var(--color-border-subtle);">
            <div class="flex justify-between gap-2">
              <dt style="color: var(--color-text-secondary);">Loại</dt>
              <dd class="font-mono">{activeDetailNode.kind === 'folder' ? 'Thư mục' : activeDetailNode.mime || 'Tệp'}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt style="color: var(--color-text-secondary);">Kích thước</dt>
              <dd class="tabular-nums">{activeDetailNode.kind === 'folder' ? '—' : formatBytes(activeDetailNode.size_bytes)}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt style="color: var(--color-text-secondary);">Tạo lúc</dt>
              <dd class="tabular-nums">{formatDateTime(activeDetailNode.created_at)}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt style="color: var(--color-text-secondary);">Cập nhật</dt>
              <dd class="tabular-nums">{formatDateTime(activeDetailNode.updated_at)}</dd>
            </div>
          </dl>
        {:else}
          <p class="text-xs" style="color: var(--color-text-secondary);">
            Chọn 1 tệp hoặc thư mục để xem thông tin chi tiết.
          </p>
        {/if}
      </aside>
    {/if}
  </div>

  <!-- OS File Drop Overlay -->
  {#if osDragDepth > 0}
    <div
      class="absolute inset-3 rounded-2xl border-2 border-dashed flex flex-col items-center justify-center gap-2 pointer-events-none"
      style="
        z-index: var(--z-sticky);
        border-color: var(--color-primary);
        background-color: var(--color-primary-container);
        color: var(--color-on-primary-container);
        opacity: 0.94;
      "
    >
      <Icon name="upload" size={36} />
      <p class="text-base font-semibold">
        Thả tệp để tải lên "{breadcrumbs[breadcrumbs.length - 1]?.name}"
      </p>
      <p class="text-xs">Hỗ trợ tus resumable (chunk ≤ 50 MB)</p>
    </div>
  {/if}
</div>

{#if contextMenu}
  <ContextMenu
    node={contextMenu.node}
    x={contextMenu.x}
    y={contextMenu.y}
    onClose={() => (contextMenu = null)}
    onPreview={(n) => openNode(n)}
    onDownload={(n) => downloadNodes([n])}
    onShare={(n) => (shareNode = n)}
    onToggleStar={(n) => toggleStar(n)}
    onRename={(n) => {
      renameTarget = n;
      renameValue = n.name;
    }}
    onMove={(n) => openMoveDialog([n])}
    onTrash={(n) => trashNodes([n])}
  />
{/if}

{#if previewIndex !== null}
  <PreviewModal
    items={fileItems}
    currentIndex={previewIndex}
    onChangeIndex={(next) => (previewIndex = next)}
    onClose={() => (previewIndex = null)}
    onDownload={(n) => downloadNodes([n])}
    onShare={(n) => (shareNode = n)}
    onToggleStar={(n) => toggleStar(n)}
    onExtracted={() => void loadFolder(true)}
  />
{/if}

{#if shareNode}
  <ShareDialog node={shareNode} onClose={() => (shareNode = null)} />
{/if}

{#if showNewFolderModal}
  <div
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Tạo thư mục mới"
  >
    <form
      onsubmit={handleCreateFolder}
      class="w-full max-w-sm rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Thư mục mới</h2>
      <input
        type="text"
        bind:value={newFolderName}
        placeholder="Nhập tên thư mục..."
        required
        class="w-full px-3 py-2.5 rounded-xl border text-sm"
        style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
      />
      <div class="flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (showNewFolderModal = false)}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="color: var(--color-text-secondary);"
        >
          Hủy
        </button>
        <button
          type="submit"
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          Tạo
        </button>
      </div>
    </form>
  </div>
{/if}

{#if renameTarget}
  <div
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Đổi tên mục"
  >
    <form
      onsubmit={handleRenameSubmit}
      class="w-full max-w-sm rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Đổi tên</h2>
      <input
        type="text"
        bind:value={renameValue}
        required
        class="w-full px-3 py-2.5 rounded-xl border text-sm"
        style="background-color: var(--color-surface); border-color: var(--color-border); color: var(--color-text-primary);"
      />
      <div class="flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (renameTarget = null)}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="color: var(--color-text-secondary);"
        >
          Hủy
        </button>
        <button
          type="submit"
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          Lưu
        </button>
      </div>
    </form>
  </div>
{/if}

{#if moveTargets}
  <div
    class="fixed inset-0 flex items-center justify-center p-4"
    style="background-color: var(--color-scrim); z-index: var(--z-modal);"
    role="dialog"
    aria-modal="true"
    aria-label="Di chuyển tới thư mục"
  >
    <div
      class="w-full max-w-md rounded-2xl border p-5 space-y-4"
      style="background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-5);"
    >
      <h2 class="text-base font-semibold">Di chuyển {moveTargets.length} mục tới...</h2>
      <div class="max-h-60 overflow-y-auto space-y-1">
        <button
          type="button"
          onclick={() => (moveDestId = null)}
          class="w-full px-3 py-2.5 rounded-xl text-sm flex items-center gap-2.5 cursor-pointer text-left"
          style={moveDestId === null
            ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
            : ''}
        >
          <Icon name="drive" size={18} />
          <span>Drive của tôi (Thư mục gốc)</span>
        </button>
        {#each moveFolders as folder (folder.id)}
          <button
            type="button"
            onclick={() => (moveDestId = folder.id)}
            class="w-full px-3 py-2.5 rounded-xl text-sm flex items-center gap-2.5 cursor-pointer text-left"
            style={moveDestId === folder.id
              ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
              : ''}
          >
            <Icon name="folder" size={18} />
            <span class="truncate">{folder.name}</span>
          </button>
        {/each}
      </div>
      <div class="flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (moveTargets = null)}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="color: var(--color-text-secondary);"
        >
          Hủy
        </button>
        <button
          type="button"
          onclick={confirmMove}
          class="px-4 py-2 rounded-xl text-sm font-medium cursor-pointer"
          style="background-color: var(--color-primary); color: var(--color-on-primary);"
        >
          Di chuyển tới đây
        </button>
      </div>
    </div>
  </div>
{/if}
