<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { accountsStore } from './lib/accounts';
  import { api } from './lib/api/client';
  import type { StorageQuota, User } from './lib/api/types';
  import { router, type RouteMatch } from './lib/router';
  import { themeStore, type ThemeMode } from './lib/theme';
  import { toastStore } from './lib/toast';
  import AccountMenu from './components/AccountMenu.svelte';
  import FileBrowser from './components/FileBrowser.svelte';
  import HeaderTempBadge from './components/HeaderTempBadge.svelte';
  import Icon, { type IconName } from './components/Icon.svelte';
  import Logo from './components/Logo.svelte';
  import StorageMeter from './components/StorageMeter.svelte';
  import ToastHost from './components/ToastHost.svelte';
  import UploadPanel from './components/UploadPanel.svelte';

  let route = $state<RouteMatch>(router.current);
  let theme = $state<ThemeMode>(themeStore.mode);
  let user = $state<User | null>(null);
  let quota = $state<StorageQuota | null>(null);
  let bootstrapping = $state(true);

  let searchInput = $state('');
  let searchEl = $state<HTMLInputElement | null>(null);
  let mobileSearchEl = $state<HTMLInputElement | null>(null);
  let mobileSearchOpen = $state(false);
  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  let mobileDrawerOpen = $state(false);
  let newMenuOpen = $state(false);
  let userMenuOpen = $state(false);
  let createFolderSignal = $state(0);
  let uploadFilesSignal = $state(0);

  const unsubRoute = router.subscribe((next) => {
    route = next;
    mobileDrawerOpen = false;
    if (next.name === 'search') {
      searchInput = next.q;
    }
  });
  const unsubTheme = themeStore.subscribe((next) => {
    theme = next;
  });

  async function refreshQuota() {
    if (!user) return;
    try {
      quota = await api.getMyStorageQuota();
    } catch {
      // ignore
    }
  }

  async function bootstrap() {
    bootstrapping = true;
    try {
      if (route.name === 'public-share') {
        bootstrapping = false;
        return;
      }
      const health = await api.getHealth();
      if (health.setup_required) {
        router.navigate('/setup', { replace: true });
        bootstrapping = false;
        return;
      }
      const me = await api.getMe();
      user = me;
      if (!me) {
        if (route.name !== 'login' && route.name !== 'setup') {
          const target = window.location.pathname + window.location.search;
          router.navigate(`/login?redirect=${encodeURIComponent(target)}`, { replace: true });
        }
      } else {
        accountsStore.remember(me);
        await refreshQuota();
        if (route.name === 'login' || route.name === 'setup') {
          router.navigate('/drive', { replace: true });
        }
      }
    } catch {
      if (route.name !== 'login' && route.name !== 'setup' && route.name !== 'public-share') {
        router.navigate('/login', { replace: true });
      }
    } finally {
      bootstrapping = false;
    }
  }

  onMount(() => {
    void bootstrap();
  });

  onDestroy(() => {
    unsubRoute();
    unsubTheme();
    if (searchTimer) clearTimeout(searchTimer);
  });

  function handleAuthenticated(authedUser: User) {
    user = authedUser;
    accountsStore.remember(authedUser);
    void refreshQuota();
    const dest = route.name === 'login' ? route.redirectTo : '/drive';
    router.navigate(dest, { replace: true });
  }

  function handleSwitchSuccess(switchedUser: User) {
    user = switchedUser;
    void refreshQuota();
    if (switchedUser.role !== 'admin' && route.name.startsWith('admin-')) {
      router.navigate('/drive', { replace: true });
    }
    toastStore.show(`Đã chuyển sang tài khoản "${switchedUser.username}"`, { tone: 'ok' });
  }

  async function handleLogout() {
    userMenuOpen = false;
    await api.logout();
    user = null;
    quota = null;
    router.navigate('/login', { replace: true });
    toastStore.show('Đã đăng xuất', { tone: 'info' });
  }

  async function handleLogoutAll() {
    userMenuOpen = false;
    try {
      await api.logoutAll(false);
    } catch {
      await api.logout().catch(() => undefined);
    }
    user = null;
    quota = null;
    router.navigate('/login', { replace: true });
    toastStore.show('Đã đăng xuất khỏi tất cả thiết bị', { tone: 'info' });
  }

  function openMobileSearch() {
    mobileSearchOpen = true;
    setTimeout(() => mobileSearchEl?.focus(), 20);
  }

  function onSearchInput(val: string) {
    searchInput = val;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      const trimmed = val.trim();
      if (trimmed) {
        router.navigate(`/search?q=${encodeURIComponent(trimmed)}`);
      } else if (route.name === 'search') {
        router.navigate('/drive');
      }
    }, 260);
  }

  function navigateTo(path: string) {
    newMenuOpen = false;
    userMenuOpen = false;
    router.navigate(path);
  }

  function triggerNewFolder() {
    newMenuOpen = false;
    if (route.name !== 'drive') {
      router.navigate('/drive');
    }
    createFolderSignal += 1;
  }

  function triggerUpload() {
    newMenuOpen = false;
    if (route.name !== 'drive') {
      router.navigate('/drive');
    }
    uploadFilesSignal += 1;
  }

  interface NavItem {
    id: string;
    label: string;
    icon: IconName;
    path: string;
    active: boolean;
  }

  let primaryNav = $derived<NavItem[]>([
    { id: 'drive', label: 'Drive của tôi', icon: 'drive', path: '/drive', active: route.name === 'drive' },
    { id: 'recent', label: 'Gần đây', icon: 'recent', path: '/recent', active: route.name === 'recent' },
    { id: 'starred', label: 'Có sao', icon: 'star', path: '/starred', active: route.name === 'starred' },
    { id: 'shared', label: 'Đã chia sẻ', icon: 'share', path: '/shared', active: route.name === 'shared' },
    { id: 'trash', label: 'Thùng rác', icon: 'trash', path: '/trash', active: route.name === 'trash' },
  ]);

  let adminNav = $derived<NavItem[]>([
    { id: 'system', label: 'Hệ thống', icon: 'system', path: '/admin/system', active: route.name === 'admin-system' },
    { id: 'connectivity', label: 'Kết nối', icon: 'connectivity', path: '/admin/connectivity', active: route.name === 'admin-connectivity' },
    { id: 'users', label: 'Người dùng', icon: 'users', path: '/admin/users', active: route.name === 'admin-users' },
  ]);

  const SetupView = () => import('./routes/Setup.svelte');
  const LoginView = () => import('./routes/Login.svelte');
  const PublicShareView = () => import('./routes/PublicShare.svelte');
  const ViewsPage = () => import('./routes/Views.svelte');
  const SearchPage = () => import('./routes/Search.svelte');
  const TrashPage = () => import('./routes/Trash.svelte');
  const SystemDashboardPage = () => import('./routes/SystemDashboard.svelte');
  const ConnectivityPage = () => import('./routes/Connectivity.svelte');
  const AdminUsersPage = () => import('./routes/AdminUsers.svelte');
  const AccountPage = () => import('./routes/Account.svelte');
</script>

{#if route.name === 'public-share'}
  {#await PublicShareView() then Mod}
    <Mod.default token={route.token} />
  {/await}
{:else if bootstrapping}
  <div class="min-h-screen flex items-center justify-center text-sm" style="background-color: var(--color-background); color: var(--color-text-secondary);">
    Đang khởi động RustDrive...
  </div>
{:else if route.name === 'setup'}
  {#await SetupView() then Mod}
    <Mod.default
      onAuthenticated={handleAuthenticated}
      onAlreadySetup={() => router.navigate('/login', { replace: true })}
    />
  {/await}
{:else if route.name === 'login' || !user}
  {#await LoginView() then Mod}
    <Mod.default onAuthenticated={handleAuthenticated} />
  {/await}
{:else}
  <div class="h-screen flex flex-col overflow-hidden" style="background-color: var(--color-surface-low); color: var(--color-text-primary);">
    <!-- Top Header (56px mobile / 64px desktop) -->
    <header
      class="shrink-0"
      style="background-color: var(--color-surface-low);"
    >
      <div class="h-14 md:h-16 px-2.5 sm:px-4 flex items-center justify-between gap-2 sm:gap-4">
        <div class="flex items-center gap-1.5 sm:gap-2 lg:w-[240px] shrink-0 min-w-0">
          <button
            type="button"
            onclick={() => (mobileDrawerOpen = !mobileDrawerOpen)}
            aria-label="Mở menu điều hướng"
            aria-expanded={mobileDrawerOpen}
            class="md:hidden p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[44px] min-h-[44px] flex items-center justify-center shrink-0"
          >
            <Icon name="menu" size={22} />
          </button>
          <button
            type="button"
            onclick={() => navigateTo('/drive')}
            class="cursor-pointer py-1 px-1 rounded-lg flex items-center min-w-0"
            aria-label="Về trang chủ Drive"
          >
            <Logo size={26} />
          </button>
        </div>

        <!-- Desktop / Tablet Search Bar -->
        <div class="hidden md:block flex-1 max-w-[720px]">
          <div
            class="flex items-center gap-2 px-3.5 h-11 rounded-full border transition-colors"
            style="background-color: var(--color-surface-container); border-color: transparent;"
          >
            <span style="color: var(--color-text-secondary);">
              <Icon name="search" size={20} />
            </span>
            <input
              bind:this={searchEl}
              type="search"
              value={searchInput}
              oninput={(e) => onSearchInput((e.currentTarget as HTMLInputElement).value)}
              placeholder="Tìm trong Drive... (Ctrl+K)"
              aria-label="Tìm kiếm tệp và thư mục"
              class="flex-1 bg-transparent text-sm outline-none min-w-0"
              style="color: var(--color-text-primary);"
            />
            {#if searchInput}
              <button
                type="button"
                onclick={() => onSearchInput('')}
                aria-label="Xóa từ khóa tìm kiếm"
                class="p-1 rounded-full hover:bg-black/10 cursor-pointer"
                style="color: var(--color-text-secondary);"
              >
                <Icon name="close" size={16} />
              </button>
            {/if}
          </div>
        </div>

        <!-- Right Controls -->
        <div class="flex items-center gap-1 sm:gap-2 shrink-0">
          <button
            type="button"
            onclick={() => (mobileSearchOpen ? (mobileSearchOpen = false) : openMobileSearch())}
            aria-label="Tìm kiếm"
            aria-expanded={mobileSearchOpen}
            class="md:hidden p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[44px] min-h-[44px] flex items-center justify-center"
            style="color: var(--color-text-secondary);"
          >
            <Icon name={mobileSearchOpen ? 'close' : 'search'} size={20} />
          </button>

          {#if user.role === 'admin'}
            <HeaderTempBadge onclick={() => navigateTo('/admin/system')} />
          {/if}

          <button
            type="button"
            onclick={() => themeStore.cycle()}
            aria-label="Chuyển chế độ giao diện ({theme})"
            title="Chế độ: {theme === 'light' ? 'Sáng' : theme === 'dark' ? 'Tối' : 'Hệ thống'}"
            class="p-2 rounded-full cursor-pointer hover:bg-black/5 dark:hover:bg-white/5 min-w-[44px] min-h-[44px] sm:min-w-[40px] sm:min-h-[40px] flex items-center justify-center"
            style="color: var(--color-text-secondary);"
          >
            <Icon name={theme === 'dark' ? 'moon' : theme === 'light' ? 'sun' : 'monitor'} size={20} />
          </button>

          <div class="relative">
            <button
              type="button"
              onclick={() => (userMenuOpen = !userMenuOpen)}
              aria-label="Tài khoản {user.username}"
              aria-expanded={userMenuOpen}
              class="w-10 h-10 sm:w-9 sm:h-9 rounded-full font-semibold text-xs uppercase flex items-center justify-center cursor-pointer"
              style="background-color: var(--color-primary); color: var(--color-on-primary);"
            >
              {user.username.slice(0, 2)}
            </button>

            <AccountMenu
              {user}
              {quota}
              open={userMenuOpen}
              onClose={() => (userMenuOpen = false)}
              onNavigate={navigateTo}
              onLogout={handleLogout}
              onLogoutAll={handleLogoutAll}
              onSwitchSuccess={handleSwitchSuccess}
            />
          </div>
        </div>
      </div>

      <!-- Expandable Mobile Search Bar (< 768px) -->
      {#if mobileSearchOpen}
        <div class="md:hidden px-3 pb-2.5">
          <div
            class="flex items-center gap-2 px-3.5 h-11 rounded-full border"
            style="background-color: var(--color-surface-container); border-color: var(--color-border-subtle);"
          >
            <span style="color: var(--color-text-secondary);">
              <Icon name="search" size={18} />
            </span>
            <input
              bind:this={mobileSearchEl}
              type="search"
              value={searchInput}
              oninput={(e) => onSearchInput((e.currentTarget as HTMLInputElement).value)}
              placeholder="Tìm tệp và thư mục..."
              aria-label="Tìm kiếm tệp và thư mục trên di động"
              class="flex-1 bg-transparent text-sm outline-none min-w-0"
              style="color: var(--color-text-primary);"
            />
            {#if searchInput}
              <button
                type="button"
                onclick={() => onSearchInput('')}
                aria-label="Xóa từ khóa tìm kiếm"
                class="p-1.5 rounded-full hover:bg-black/10 cursor-pointer"
                style="color: var(--color-text-secondary);"
              >
                <Icon name="close" size={16} />
              </button>
            {/if}
          </div>
        </div>
      {/if}
    </header>

    <!-- Body: Sidebar + Main Workspace -->
    <div class="flex-1 flex min-h-0 overflow-hidden">
      <!-- Desktop / Tablet Navigation Rail -->
      <aside
        aria-label="Điều hướng chính"
        class="hidden md:flex md:w-[76px] lg:w-[248px] flex-col justify-between px-2.5 lg:px-3 pb-3 shrink-0 overflow-y-auto"
      >
        <div class="space-y-3">
          <!-- + Mới Button -->
          <div class="relative">
            <button
              type="button"
              onclick={() => (newMenuOpen = !newMenuOpen)}
              aria-expanded={newMenuOpen}
              class="w-full lg:w-auto px-3.5 py-3 rounded-2xl font-medium text-sm flex items-center justify-center lg:justify-start gap-2.5 cursor-pointer transition-shadow hover:shadow-md min-h-[48px]"
              style="background-color: var(--color-surface); color: var(--color-text-primary); box-shadow: var(--shadow-1);"
            >
              <Icon name="plus" size={20} />
              <span class="hidden lg:inline">Mới</span>
            </button>

            {#if newMenuOpen}
              <div
                class="absolute left-0 mt-1.5 w-52 rounded-2xl border p-1.5 space-y-0.5"
                style="z-index: var(--z-dropdown); background-color: var(--color-surface); border-color: var(--color-border-subtle); box-shadow: var(--shadow-4);"
                role="menu"
              >
                <button
                  type="button"
                  role="menuitem"
                  onclick={triggerNewFolder}
                  class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm cursor-pointer hover:bg-black/5 dark:hover:bg-white/5"
                >
                  <Icon name="folder-plus" size={18} />
                  <span>Thư mục mới</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onclick={triggerUpload}
                  class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm cursor-pointer hover:bg-black/5 dark:hover:bg-white/5"
                >
                  <Icon name="upload" size={18} />
                  <span>Tải tệp lên</span>
                </button>
              </div>
            {/if}
          </div>

          <nav class="space-y-0.5">
            {#each primaryNav as item (item.id)}
              <button
                type="button"
                onclick={() => navigateTo(item.path)}
                title={item.label}
                aria-current={item.active ? 'page' : undefined}
                class="w-full flex items-center justify-center lg:justify-start gap-3 px-3 py-2.5 rounded-full text-sm font-medium cursor-pointer transition-colors min-h-[42px]"
                style={item.active
                  ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                  : 'color: var(--color-text-secondary);'}
              >
                <Icon name={item.icon} size={20} />
                <span class="hidden lg:inline truncate">{item.label}</span>
              </button>
            {/each}
          </nav>

          {#if user.role === 'admin'}
            <div class="pt-3 border-t space-y-1" style="border-color: var(--color-border-subtle);">
              <div class="hidden lg:block px-3 pb-1 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--color-text-secondary);">
                Quản trị
              </div>
              {#each adminNav as item (item.id)}
                <button
                  type="button"
                  onclick={() => navigateTo(item.path)}
                  title={item.label}
                  aria-current={item.active ? 'page' : undefined}
                  class="w-full flex items-center justify-center lg:justify-start gap-3 px-3 py-2.5 rounded-full text-sm font-medium cursor-pointer transition-colors min-h-[42px]"
                  style={item.active
                    ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                    : 'color: var(--color-text-secondary);'}
                >
                  <Icon name={item.icon} size={20} />
                  <span class="hidden lg:inline truncate">{item.label}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <div class="pt-3">
          <div class="hidden lg:block">
            <StorageMeter {quota} />
          </div>
          <div class="lg:hidden">
            <StorageMeter {quota} compact />
          </div>
        </div>
      </aside>

      <!-- Mobile Slide-Over Drawer -->
      {#if mobileDrawerOpen}
        <div
          class="fixed inset-0 md:hidden"
          style="background-color: var(--color-scrim); z-index: var(--z-drawer);"
          onclick={() => (mobileDrawerOpen = false)}
          aria-hidden="true"
        ></div>
        <aside
          aria-label="Menu di động"
          class="fixed inset-y-0 left-0 w-72 md:hidden flex flex-col justify-between p-4 overflow-y-auto"
          style="z-index: var(--z-drawer); background-color: var(--color-surface); box-shadow: var(--shadow-5);"
        >
          <div class="space-y-4">
            <div class="flex items-center justify-between">
              <Logo size={28} />
              <button
                type="button"
                onclick={() => (mobileDrawerOpen = false)}
                aria-label="Đóng menu"
                class="p-2 rounded-full min-w-[44px] min-h-[44px] flex items-center justify-center"
              >
                <Icon name="close" size={20} />
              </button>
            </div>

            <nav class="space-y-1">
              {#each primaryNav as item (item.id)}
                <button
                  type="button"
                  onclick={() => navigateTo(item.path)}
                  class="w-full flex items-center gap-3 px-3.5 py-3 rounded-full text-sm font-medium min-h-[44px]"
                  style={item.active
                    ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                    : 'color: var(--color-text-secondary);'}
                >
                  <Icon name={item.icon} size={20} />
                  <span>{item.label}</span>
                </button>
              {/each}
            </nav>

            {#if user.role === 'admin'}
              <div class="pt-3 border-t space-y-1" style="border-color: var(--color-border-subtle);">
                <div class="px-3 text-xs font-semibold uppercase" style="color: var(--color-text-secondary);">
                  Quản trị
                </div>
                {#each adminNav as item (item.id)}
                  <button
                    type="button"
                    onclick={() => navigateTo(item.path)}
                    class="w-full flex items-center gap-3 px-3.5 py-3 rounded-full text-sm font-medium min-h-[44px]"
                    style={item.active
                      ? 'background-color: var(--color-primary-container); color: var(--color-on-primary-container);'
                      : 'color: var(--color-text-secondary);'}
                  >
                    <Icon name={item.icon} size={20} />
                    <span>{item.label}</span>
                  </button>
                {/each}
              </div>
            {/if}
          </div>

          <div class="pt-4">
            <StorageMeter {quota} />
          </div>
        </aside>
      {/if}

      <!-- Workspace Surface -->
      <main
        class="flex-1 flex flex-col min-w-0 min-h-0 pb-16 md:pb-0 md:rounded-tl-2xl md:border-t md:border-l overflow-hidden"
        style="background-color: var(--color-surface); border-color: var(--color-border-subtle);"
      >
        {#if route.name === 'drive'}
          <FileBrowser
            folderId={route.folderId}
            onOpenFolder={(id) => navigateTo(id === null ? '/drive' : `/drive/folder/${id}`)}
            onQuotaChange={refreshQuota}
            onFocusSearch={() => (window.innerWidth < 768 ? openMobileSearch() : searchEl?.focus())}
            triggerCreateFolder={createFolderSignal}
            triggerUploadFiles={uploadFilesSignal}
          />
        {:else if route.name === 'recent' || route.name === 'starred' || route.name === 'shared'}
          {#await ViewsPage() then Mod}
            <Mod.default
              mode={route.name}
              onOpenFolder={(id) => navigateTo(id === null ? '/drive' : `/drive/folder/${id}`)}
            />
          {/await}
        {:else if route.name === 'search'}
          {#await SearchPage() then Mod}
            <Mod.default
              query={route.q}
              onOpenFolder={(id) => navigateTo(id === null ? '/drive' : `/drive/folder/${id}`)}
            />
          {/await}
        {:else if route.name === 'trash'}
          {#await TrashPage() then Mod}
            <Mod.default onQuotaChange={refreshQuota} />
          {/await}
        {:else if route.name === 'admin-system'}
          {#if user.role === 'admin'}
            {#await SystemDashboardPage() then Mod}
              <Mod.default />
            {/await}
          {:else}
            <div class="p-8 text-sm" style="color: var(--status-danger);">
              HTTP 403: Chỉ quản trị viên mới có quyền truy cập Dashboard Hệ thống.
            </div>
          {/if}
        {:else if route.name === 'admin-connectivity'}
          {#if user.role === 'admin'}
            {#await ConnectivityPage() then Mod}
              <Mod.default />
            {/await}
          {:else}
            <div class="p-8 text-sm" style="color: var(--status-danger);">
              HTTP 403: Chỉ quản trị viên mới có quyền truy cập trang Kết nối.
            </div>
          {/if}
        {:else if route.name === 'admin-users'}
          {#if user.role === 'admin'}
            {#await AdminUsersPage() then Mod}
              <Mod.default currentUser={user} />
            {/await}
          {:else}
            <div class="p-8 text-sm" style="color: var(--status-danger);">
              HTTP 403: Chỉ quản trị viên mới có quyền quản lý người dùng.
            </div>
          {/if}
        {:else if route.name === 'account'}
          {#await AccountPage() then Mod}
            <Mod.default currentUser={user} />
          {/await}
        {/if}
      </main>
    </div>

    <!-- Mobile FAB for + Mới (above bottom nav) -->
    {#if route.name === 'drive'}
      <button
        type="button"
        onclick={triggerUpload}
        aria-label="Tải tệp lên"
        class="md:hidden fixed right-4 bottom-20 w-14 h-14 rounded-2xl flex items-center justify-center cursor-pointer"
        style="
          z-index: var(--z-sticky);
          background-color: var(--color-primary-container);
          color: var(--color-on-primary-container);
          box-shadow: var(--shadow-3);
        "
      >
        <Icon name="plus" size={26} />
      </button>
    {/if}

    <!-- Mobile Bottom Navigation Bar (< 768px) -->
    <nav
      aria-label="Thanh điều hướng di động"
      class="md:hidden fixed bottom-0 inset-x-0 border-t grid grid-cols-5 items-center pb-[env(safe-area-inset-bottom)]"
      style="
        z-index: var(--z-sticky);
        background-color: var(--color-surface-low);
        border-color: var(--color-border-subtle);
      "
    >
      <button
        type="button"
        onclick={() => navigateTo('/drive')}
        aria-current={route.name === 'drive' ? 'page' : undefined}
        class="flex flex-col items-center justify-center py-1.5 gap-0.5 text-[11px] font-medium cursor-pointer min-h-[56px]"
        style="color: {route.name === 'drive' ? 'var(--color-primary)' : 'var(--color-text-secondary)'};"
      >
        <Icon name="drive" size={20} />
        <span>Drive</span>
      </button>

      <button
        type="button"
        onclick={() => navigateTo('/recent')}
        aria-current={route.name === 'recent' ? 'page' : undefined}
        class="flex flex-col items-center justify-center py-1.5 gap-0.5 text-[11px] font-medium cursor-pointer min-h-[56px]"
        style="color: {route.name === 'recent' ? 'var(--color-primary)' : 'var(--color-text-secondary)'};"
      >
        <Icon name="recent" size={20} />
        <span>Gần đây</span>
      </button>

      <button
        type="button"
        onclick={() => navigateTo('/starred')}
        aria-current={route.name === 'starred' ? 'page' : undefined}
        class="flex flex-col items-center justify-center py-1.5 gap-0.5 text-[11px] font-medium cursor-pointer min-h-[56px]"
        style="color: {route.name === 'starred' ? 'var(--color-primary)' : 'var(--color-text-secondary)'};"
      >
        <Icon name="star" size={20} />
        <span>Có sao</span>
      </button>

      <button
        type="button"
        onclick={() => {
          openMobileSearch();
          if (route.name !== 'search') navigateTo('/search');
        }}
        aria-current={route.name === 'search' ? 'page' : undefined}
        class="flex flex-col items-center justify-center py-1.5 gap-0.5 text-[11px] font-medium cursor-pointer min-h-[56px]"
        style="color: {route.name === 'search' ? 'var(--color-primary)' : 'var(--color-text-secondary)'};"
      >
        <Icon name="search" size={20} />
        <span>Tìm kiếm</span>
      </button>

      <button
        type="button"
        onclick={() => (mobileDrawerOpen = true)}
        aria-label="Mở thêm menu"
        class="flex flex-col items-center justify-center py-1.5 gap-0.5 text-[11px] font-medium cursor-pointer min-h-[56px]"
        style="color: {mobileDrawerOpen ? 'var(--color-primary)' : 'var(--color-text-secondary)'};"
      >
        <Icon name="menu" size={20} />
        <span>Thêm</span>
      </button>
    </nav>
  </div>

  <UploadPanel onNavigateTrash={() => navigateTo('/trash')} />
{/if}

<ToastHost />
