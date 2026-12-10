<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { info, error, warn } from '@tauri-apps/plugin-log';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import {
    loadThemeSettings,
    applyThemeSettings,
    loadConfigFromDisk,
    saveConfigToDisk
  } from '$lib/theme';
  import type {
    ScanResult,
    ArchiveItem,
    ArchiveScanReport,
    CetPluginItem,
    Red4extPluginItem,
    RedScriptItem,
    R6TweaksItem
  } from '$lib/types';

  import HeaderBar from '$lib/components/HeaderBar.svelte';
  import ArchiveView from '$lib/components/ArchiveView.svelte';
  import CetView from '$lib/components/CetView.svelte';
  import Red4extView from '$lib/components/Red4extView.svelte';
  import RedscriptView from '$lib/components/RedScriptView.svelte';
  import R6TweaksView from '$lib/components/R6TweaksView.svelte';
  import UpdatesView from '$lib/components/UpdatesView.svelte';
  import HistoryView from '$lib/components/HistoryView.svelte';
  import SettingsView from '$lib/components/SettingsView.svelte';
  import HelpView from '$lib/components/HelpView.svelte';
  import AboutView from '$lib/components/AboutView.svelte';
  import DialogModal from '$lib/components/DialogModal.svelte';

  import {
    Folder,
    Clock,
    Camera,
    HelpCircle,
    Settings,
    Info,
    CheckCircle2,
    AlertCircle,
    AlertTriangle,
    RefreshCw,
    Check,
    Power,
    FolderSearch,
    Eye,
    EyeOff,
    Globe
  } from 'lucide-svelte';

  type TabType = 'archive' | 'cet' | 'red4ext' | 'redscript' | 'r6tweaks' | 'updates' | 'history' | 'settings' | 'help' | 'about';

  let currentTab = $state<TabType>('archive');
  let customPhotoPath = $state('');
  let customLaunchPath = $state('');
  let enableOrganizerView = $state(false);
  let showCategoryLabelsInLoadOrder = $state(true);
  let nexusApiKey = $state('');

  let heroBannerUrl = $state<string | null>(null);
  let sidebarImageUrl = $state<string | null>(null);

  let targetHelpArticle = $state<string | null>(null);

  let hideDisabled = $state<Record<string, boolean>>({
    archive: false,
    cet: false,
    red4ext: false,
    redscript: false,
    r6tweaks: false,
    updates: false
  });

  let dialogState = $state<{
    isOpen: boolean;
    title: string;
    message: string;
    mode: 'prompt' | 'confirm';
    confirmText: string;
    isDanger: boolean;
    onConfirm: () => void;
  }>({
    isOpen: false, title: '', message: '', mode: 'confirm', confirmText: 'Confirm', isDanger: false, onConfirm: () => {}
  });

  function updateHeroBanner() {
    const settings = loadThemeSettings();
    if (settings.heroBannerPath) {
      heroBannerUrl = convertFileSrc(settings.heroBannerPath);
    } else {
      heroBannerUrl = null;
    }
    if (settings.sidebarImage) {
      sidebarImageUrl = convertFileSrc(settings.sidebarImage);
    } else {
      sidebarImageUrl = null;
    }
  }

  async function setTab(tab: TabType) {
    currentTab = tab;
    info(`Navigated to tab: ${tab}`);
    try {
      const config = await loadConfigFromDisk();
      config.activeTab = tab;
      customPhotoPath = config.customPhotoPath || '';
      customLaunchPath = config.customLaunchPath || '';
      enableOrganizerView = config.enableOrganizerView || false;
      showCategoryLabelsInLoadOrder = config.showCategoryLabelsInLoadOrder ?? true;
      await saveConfigToDisk(config);
    } catch (err) {
      warn(`Failed to save active tab state: ${err}`);
    }
  }

  let gamePath = $state('');
  let isLoading = $state(false);
  let isRefreshing = $state(false);
  let refreshQueued = $state(false);

  let scanResult = $state<ScanResult | null>(null);
  let archiveReport = $state<ArchiveScanReport | null>(null);
  let archives = $state<ArchiveItem[]>([]);
  let cetPlugins = $state<CetPluginItem[]>([]);
  let red4extPlugins = $state<Red4extPluginItem[]>([]);
  let redscriptPackages = $state<RedScriptItem[]>([]);
  let r6tweaks = $state<R6TweaksItem[]>([]);

  let newModsHours = $state(6);
  let targetHighlightMod = $state<string | null>(null);

  let globalSelectedPath = $state<string>('');

  let sidebarContextMenu = $state<{
    visible: boolean;
    x: number;
    y: number;
    modType: string;
    label: string;
  }>({ visible: false, x: 0, y: 0, modType: '', label: '' });

  function openSidebarContextMenu(event: MouseEvent, modType: string, label: string) {
    event.preventDefault();
    event.stopPropagation();
    const menuWidth = 160;
    const menuHeight = 110;
    const posX = (event.clientX + menuWidth > window.innerWidth) ? (window.innerWidth - menuWidth - 10) : event.clientX;
    const posY = (event.clientY + menuHeight > window.innerHeight) ? (window.innerHeight - menuHeight - 10) : event.clientY;
    sidebarContextMenu = { visible: true, x: posX, y: posY, modType, label };
  }

  function closeSidebarContextMenu() {
    if (sidebarContextMenu.visible) {
      sidebarContextMenu.visible = false;
    }
  }

  async function handleSidebarOpenFolder() {
    if (!gamePath || !sidebarContextMenu.modType) return;
    const type = sidebarContextMenu.modType;
    closeSidebarContextMenu();
    
    let targetPath = '';
    if (type === 'archive') targetPath = `${gamePath}\\archive\\pc\\mod`;
    else if (type === 'cet') targetPath = `${gamePath}\\bin\\x64\\plugins\\cyber_engine_tweaks\\mods`;
    else if (type === 'red4ext') targetPath = `${gamePath}\\red4ext\\plugins`;
    else if (type === 'redscript') targetPath = `${gamePath}\\r6\\scripts`;
    else if (type === 'r6tweaks') targetPath = `${gamePath}\\r6\\tweaks`;
    
    if (targetPath) {
      try {
        await revealItemInDir(targetPath);
      } catch (err) {
        error(`Failed to open folder for ${type}: ${err}`);
      }
    }
  }

  function confirmGlobalBulkAction(enable: boolean, targetType?: string) {
    const type = targetType || currentTab;
    if (!gamePath || !type) return;

    const count = enable ? disabledCount : activeCount;
    const typeLabel = type === 'archive' ? 'Archive' : type === 'cet' ? 'CET' : type === 'red4ext' ? 'RED4ext' : type === 'redscript' ? 'R6\\Scripts' : 'R6\\Tweaks';

    dialogState = {
      isOpen: true,
      title: enable ? `Global Enable: ${typeLabel}` : `Global Disable: ${typeLabel}`,
      message: enable
        ? `Are you sure you want to ENABLE ALL mods in the ${typeLabel} framework? This operation will physically restore ${count} disabled files to the active directory. This may introduce severe load order conflicts or engine instability if incompatible mods are activated simultaneously.`
        : `This is an effective but potentially abrupt option that will disable all ${typeLabel} mods. It is safe to continue, though loading game saves created with these mods now disabled can potentially compromise the save file. This will also disable any mods you have associated via the Multi-Link feature.`,
      mode: 'confirm',
      confirmText: enable ? 'Execute Enable All' : 'Execute Disable All',
      isDanger: !enable,
      onConfirm: async () => {
        dialogState.isOpen = false;
        isLoading = true;
        try {
          await invoke('bulk_toggle_mod_type', { gamePath, modType: type, enable });
          await refreshAll();
        } catch (err) {
          error(`Failed to bulk toggle ${type}: ${err}`);
          isLoading = false;
        }
      }
    };
  }

  async function handleNavigateToMod(tab: string, modName: string) {
    await setTab(tab as TabType);
    targetHighlightMod = modName;
    setTimeout(() => { targetHighlightMod = null; }, 500);
  }

  function handleNavigateToHistory(modName: string) {
    setTab('history');
    targetHighlightMod = modName;
    setTimeout(() => { targetHighlightMod = null; }, 500);
  }

  function handleNavigateToSettings() {
    setTab('settings');
  }

  function handleNavigateToHelp(articleId: string) {
    setTab('help');
    targetHelpArticle = articleId;
    setTimeout(() => { targetHelpArticle = null; }, 500);
  }

  async function handleOpenPhotos() {
    if (!customPhotoPath) return;
    try {
      await invoke('open_custom_folder', { folderPath: customPhotoPath });
    } catch (err) {
      error(`Failed to open photo folder: ${err}`);
    }
  }

  async function loadTabData(tab: string) {
    if (!gamePath) return;
    try {
      if (tab === 'archive') {
        const report = await invoke<ArchiveScanReport>('get_archive_details', { gamePath });
        archiveReport = report;
        archives = report?.archives ?? [];
      } else if (tab === 'cet') {
        cetPlugins = await invoke<CetPluginItem[]>('get_cet_details', { gamePath });
      } else if (tab === 'red4ext') {
        red4extPlugins = await invoke<Red4extPluginItem[]>('get_red4ext_details', { gamePath });
      } else if (tab === 'redscript') {
        redscriptPackages = await invoke<RedScriptItem[]>('get_redscript_details', { gamePath });
      } else if (tab === 'r6tweaks') {
        r6tweaks = await invoke<R6TweaksItem[]>('get_r6tweaks_details', { gamePath });
      }
    } catch (err) {
      error(`Failed to load data for tab ${tab}: ${err}`);
    }
  }

  async function refreshAll() {
    if (!gamePath) return;
    if (isRefreshing) {
      refreshQueued = true;
      return;
    }
    isRefreshing = true;
    isLoading = true;
    info('Initiating full workspace refresh...');
    try {
      scanResult = await invoke<ScanResult>('scan_game_directory', { gamePath });
      await loadTabData('archive');
      await loadTabData('cet');
      await loadTabData('red4ext');
      await loadTabData('redscript');
      await loadTabData('r6tweaks');
      info('Workspace refresh complete.');
    } catch (err) {
      error(`Failed to scan game environment: ${err}`);
    } finally {
      isLoading = false;
      isRefreshing = false;
      if (refreshQueued) {
        refreshQueued = false;
        refreshAll();
      }
    }
  }

  async function refreshCountsOnly() {
    if (!gamePath) return;
    try {
      scanResult = await invoke<ScanResult>('scan_game_directory', { gamePath });
    } catch (err) {
      error(`Failed to refresh counts: ${err}`);
    }
  }

  onMount(() => {
    const localSettings = loadThemeSettings();
    applyThemeSettings(localSettings);
    updateHeroBanner();

    window.addEventListener('theme-updated', updateHeroBanner);

    const splashStartTime = Date.now();
    const dismissSplash = () => {
      const elapsed = Date.now() - splashStartTime;
      const remaining = Math.max(0, 800 - elapsed);
      setTimeout(() => {
        const splash = document.getElementById('app-splash');
        if (splash) {
          splash.classList.add('fade-out');
          setTimeout(() => splash.remove(), 350);
        }
      }, remaining);
    };

    loadConfigFromDisk().then(config => {
      if (config.theme) {
        applyThemeSettings(config.theme);
      }
      if (config.targetGamePath) {
        gamePath = config.targetGamePath;
        currentTab = 'archive';
      } else {
        currentTab = 'settings';
      }
      if (config.newModsHours !== undefined) {
        newModsHours = config.newModsHours;
      }
      if (config.customPhotoPath) {
        customPhotoPath = config.customPhotoPath;
      }
      if (config.customLaunchPath) {
        customLaunchPath = config.customLaunchPath;
      }
      if (config.nexusApiKey) {
        nexusApiKey = config.nexusApiKey;
      }
      enableOrganizerView = config.enableOrganizerView || false;
      showCategoryLabelsInLoadOrder = config.showCategoryLabelsInLoadOrder ?? true;
    }).catch(err => {
      error(`Config hydration error: ${err}`);
    }).finally(() => {
      if (gamePath) {
        refreshAll().finally(() => dismissSplash());
      } else {
        dismissSplash();
      }
    });

    const unlisten = listen('directory-changed', () => {
      info('Directory change detected, triggering refresh.');
      refreshAll();
    });

    return () => {
      window.removeEventListener('theme-updated', updateHeroBanner);
      unlisten.then(f => f());
    };
  });

  // Reactive watcher initialization (waits for gamePath to be populated)
  $effect(() => {
    if (gamePath) {
      invoke('start_directory_watcher', { gamePath }).catch(err => {
        warn(`Failed to start directory watcher: ${err}`);
      });
    }
  });

  let activeCount = $derived.by(() => {
    if (!scanResult) return 0;
    switch(currentTab) {
      case 'archive': return scanResult.archive_active;
      case 'cet': return scanResult.cet_active;
      case 'red4ext': return scanResult.red4ext_active;
      case 'redscript': return scanResult.redscript_active;
      case 'r6tweaks': return scanResult.r6tweaks_active;
      default: return 0;
    }
  });

  let totalCount = $derived.by(() => {
    if (!scanResult) return 0;
    switch(currentTab) {
      case 'archive': return scanResult.archive_total;
      case 'cet': return scanResult.cet_total;
      case 'red4ext': return scanResult.red4ext_total;
      case 'redscript': return scanResult.redscript_total;
      case 'r6tweaks': return scanResult.r6tweaks_total;
      default: return 0;
    }
  });

  let disabledCount = $derived(totalCount - activeCount);
</script>

<svelte:window onclick={closeSidebarContextMenu} oncontextmenu={(e) => e.preventDefault()} onkeydown={(e) => { if (e.key === 'Escape') closeSidebarContextMenu(); }} />

<DialogModal
  bind:isOpen={dialogState.isOpen}
  title={dialogState.title}
  message={dialogState.message}
  mode={dialogState.mode}
  confirmText={dialogState.confirmText}
  isDanger={dialogState.isDanger}
  onConfirm={dialogState.onConfirm}
  onCancel={() => dialogState.isOpen = false}
/>

{#if sidebarContextMenu.visible}
  <div
    class="fixed z-50 w-48 rounded-md border py-1 shadow-2xl shadow-black/90 text-xs select-none backdrop-blur-md"
    style="left: {sidebarContextMenu.x}px; top: {sidebarContextMenu.y}px; background-color: var(--theme-card); border-color: var(--theme-border);"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
    oncontextmenu={(e) => e.preventDefault()}
    role="presentation"
  >
    <div class="px-3 py-1.5 border-b flex items-center gap-2" style="border-color: var(--theme-border); background-color: var(--theme-surface);">
      <span class="font-mono text-[11px] font-bold truncate" style="color: var(--theme-text-primary);">
        {sidebarContextMenu.label}
      </span>
    </div>
    <div class="p-1 space-y-0.5">
      <button
        type="button"
        onclick={handleSidebarOpenFolder}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <FolderSearch class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
        <span>Open Folder Location</span>
      </button>
      <div class="h-px my-1 mx-1" style="background-color: color-mix(in srgb, var(--theme-border) 50%, transparent);"></div>
      <button
        type="button"
        onclick={() => { confirmGlobalBulkAction(true, sidebarContextMenu.modType); closeSidebarContextMenu(); }}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <Check class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
        <span>Enable All</span>
      </button>
      <button
        type="button"
        onclick={() => { confirmGlobalBulkAction(false, sidebarContextMenu.modType); closeSidebarContextMenu(); }}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <Power class="h-3.5 w-3.5" style="color: var(--color-danger);" />
        <span>Disable All</span>
      </button>
    </div>
  </div>
{/if}

<div class="flex h-screen w-screen overflow-hidden font-sans" style="background-color: var(--theme-bg); color: var(--theme-text-primary);">
  
  <!-- Left Navigation Sidebar (Advanced Theme Enabled) -->
  <aside class="w-64 flex flex-col justify-between shrink-0 select-none z-20 relative overflow-hidden" style="border-right: var(--theme-border-macro, 1px) solid var(--theme-sidebar-border, var(--theme-border)); box-shadow: var(--theme-sidebar-shadow, none);">
    
    <!-- 1. Sidebar Image (Bottom Layer) -->
    {#if sidebarImageUrl}
      <div class="absolute inset-0 z-0 pointer-events-none">
        <img src={sidebarImageUrl} alt="" class="absolute top-0 left-0 w-full h-auto object-top" />
      </div>
    {/if}

    <!-- 2. Surface Color & Blur Layer (Middle Layer) -->
    <div class="absolute inset-0 z-0 pointer-events-none" style="background-color: color-mix(in srgb, var(--theme-sidebar-bg, var(--theme-surface)) var(--theme-sidebar-opacity, var(--theme-surface-opacity, 100%)), transparent); backdrop-filter: blur(var(--theme-sidebar-blur, var(--theme-backdrop-blur, 0px))); -webkit-backdrop-filter: blur(var(--theme-sidebar-blur, var(--theme-backdrop-blur, 0px)));">
      {#if sidebarImageUrl}
        <div class="absolute inset-0" style="background: linear-gradient(to bottom, transparent 0%, var(--theme-sidebar-bg, var(--theme-surface)) 95%);"></div>
      {/if}
    </div>

    <!-- 3. Content (Top Layer) -->
    <div class="relative z-10 flex flex-col h-full overflow-hidden">
      
      <!-- Branding Header -->
      <div class="h-14 border-b flex items-center px-5 gap-3 shrink-0" style="border-color: color-mix(in srgb, var(--theme-border) 50%, transparent);">
        <div class="h-7 w-7 rounded flex items-center justify-center font-black text-sm shadow-sm shrink-0" style="background-color: var(--theme-accent); color: var(--theme-accent-contrast); box-shadow: var(--theme-neon-shadow, none);">
          R4
        </div>
        <h1 class="text-xs font-bold tracking-wider uppercase truncate" style="color: var(--theme-text-primary);">R4 Mod Manager</h1>
      </div>

      <!-- Quick Access Navigation -->
      <div class="flex-1 overflow-y-auto overflow-x-hidden">
        <nav class="p-3 space-y-1.5">
          <button
            type="button"
            onclick={() => setTab('archive')}
            oncontextmenu={(e) => openSidebarContextMenu(e, 'archive', 'Archive Mods')}
            title="Right-click for options"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'archive' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'archive'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Folder class="h-4 w-4" style={currentTab === 'archive' ? 'color: var(--theme-accent);' : ''} />
              <span>Archive Mods</span>
            </div>
          </button>

          <button
            type="button"
            onclick={() => setTab('cet')}
            oncontextmenu={(e) => openSidebarContextMenu(e, 'cet', 'CET Plugins')}
            title="Right-click for options"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'cet' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'cet'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Folder class="h-4 w-4" style={currentTab === 'cet' ? 'color: var(--theme-accent);' : ''} />
              <span>CET Plugins</span>
            </div>
          </button>

          <button
            type="button"
            onclick={() => setTab('red4ext')}
            oncontextmenu={(e) => openSidebarContextMenu(e, 'red4ext', 'RED4ext Plugins')}
            title="Right-click for options"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'red4ext' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'red4ext'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Folder class="h-4 w-4" style={currentTab === 'red4ext' ? 'color: var(--theme-accent);' : ''} />
              <span>RED4ext Plugins</span>
            </div>
          </button>

          <button
            type="button"
            onclick={() => setTab('redscript')}
            oncontextmenu={(e) => openSidebarContextMenu(e, 'redscript', 'R6\\Scripts')}
            title="Right-click for options"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'redscript' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'redscript'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Folder class="h-4 w-4" style={currentTab === 'redscript' ? 'color: var(--theme-accent);' : ''} />
              <span>R6\Scripts</span>
            </div>
          </button>

          <button
            type="button"
            onclick={() => setTab('r6tweaks')}
            oncontextmenu={(e) => openSidebarContextMenu(e, 'r6tweaks', 'R6\\Tweaks')}
            title="Right-click for options"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'r6tweaks' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'r6tweaks'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Folder class="h-4 w-4" style={currentTab === 'r6tweaks' ? 'color: var(--theme-accent);' : ''} />
              <span>R6\Tweaks</span>
            </div>
          </button>

          <div class="h-px my-2 mx-3" style="background-color: color-mix(in srgb, var(--theme-border) 50%, transparent);"></div>

          <button
            type="button"
            onclick={() => setTab('updates')}
            title="Nexus Update Tracker"
            class="relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-xs font-medium transition cursor-pointer border"
            style={currentTab === 'updates' ? 'background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent); border-color: var(--theme-border); color: var(--theme-text-primary);' : 'border-color: transparent; color: var(--theme-text-muted);'}
          >
            {#if currentTab === 'updates'}
              <div class="absolute left-0 top-2 bottom-2 w-1 rounded-r-md" style="background-color: var(--theme-accent); box-shadow: var(--theme-neon-shadow, none);"></div>
            {/if}
            <div class="flex items-center gap-3">
              <Globe class="h-4 w-4" style={currentTab === 'updates' ? 'color: var(--color-info);' : ''} />
              <span>Nexus Updates</span>
            </div>
          </button>
        </nav>
      </div>

      <!-- Bottom Utility Dock -->
      <div class="px-4 pb-4 pt-3 border-t flex items-center justify-between shrink-0" style="border-color: color-mix(in srgb, var(--theme-border) 50%, transparent);">
        <button
          type="button"
          onclick={() => setTab('history')}
          title="Mod History & Ledger"
          class="p-2 rounded transition cursor-pointer hover:brightness-125"
          style={currentTab === 'history' ? 'color: var(--theme-accent); background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent);' : 'color: var(--theme-text-muted);'}
        >
          <Clock class="h-4 w-4" />
        </button>

        {#if customPhotoPath}
          <button
            type="button"
            onclick={handleOpenPhotos}
            title="Cyberpunk 2077 Photos"
            class="p-2 rounded transition cursor-pointer hover:brightness-125"
            style="color: var(--theme-text-muted);"
          >
            <Camera class="h-4 w-4" />
          </button>
        {/if}

        <button
          type="button"
          onclick={() => setTab('help')}
          title="Help & Documentation"
          class="p-2 rounded transition cursor-pointer hover:brightness-125"
          style={currentTab === 'help' ? 'color: var(--theme-accent); background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent);' : 'color: var(--theme-text-muted);'}
        >
          <HelpCircle class="h-4 w-4" />
        </button>

        <button
          type="button"
          onclick={() => setTab('settings')}
          title="Settings"
          class="p-2 rounded transition cursor-pointer hover:brightness-125"
          style={currentTab === 'settings' ? 'color: var(--theme-accent); background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent);' : 'color: var(--theme-text-muted);'}
        >
          <Settings class="h-4 w-4" />
        </button>

        <button
          type="button"
          onclick={() => setTab('about')}
          title="About R4"
          class="p-2 rounded transition cursor-pointer hover:brightness-125"
          style={currentTab === 'about' ? 'color: var(--theme-accent); background-color: color-mix(in srgb, var(--theme-card) var(--theme-surface-opacity, 100%), transparent);' : 'color: var(--theme-text-muted);'}
        >
          <Info class="h-4 w-4" />
        </button>
      </div>
    </div>
  </aside>

  <!-- Workspace Canvas -->
  <div class="flex-1 flex flex-col min-w-0 overflow-hidden relative" style="background-color: var(--theme-canvas-bg, transparent);">
    
    <!-- Full-Canvas Hero Background Layer (Enhanced Vibrancy Wash) -->
    {#if heroBannerUrl}
      <div class="absolute inset-0 z-0 pointer-events-none overflow-hidden">
        <img 
          src={heroBannerUrl} 
          alt="" 
          onerror={(e) => (e.currentTarget as HTMLImageElement).style.display = 'none'}
          class="absolute inset-0 w-full h-full object-cover object-[center_top] opacity-55 saturate-[1.15]" 
        />
        <!-- Multi-stop Gradient Protective Wash: Enhanced clarity at top transitioning to protective dark surface at bottom -->
        <div 
          class="absolute inset-0" 
          style="background: linear-gradient(to bottom, color-mix(in srgb, var(--theme-bg) 20%, transparent) 0%, color-mix(in srgb, var(--theme-bg) 65%, transparent) 40%, var(--theme-bg) 95%);"
        ></div>
      </div>
    {/if}

    <HeaderBar {gamePath} {currentTab} {customLaunchPath} {globalSelectedPath} />

    <main class="flex-1 overflow-y-auto relative z-10 {['settings', 'help', 'about', 'history', 'updates'].includes(currentTab) ? 'p-0' : 'p-6'}">
      
      <!-- Persistent Tab Views -->
      <div class={currentTab === 'archive' ? 'h-full' : 'hidden'}>
        <ArchiveView
          bind:archives
          {gamePath}
          scanReport={archiveReport}
          onScanRequested={refreshAll}
          onStateChanged={refreshCountsOnly}
          {targetHighlightMod}
          onRouteToHistory={handleNavigateToHistory}
          {enableOrganizerView}
          {showCategoryLabelsInLoadOrder}
          onLabelsToggle={async (val) => {
            showCategoryLabelsInLoadOrder = val;
            try {
              const config = await loadConfigFromDisk();
              config.showCategoryLabelsInLoadOrder = val;
              await saveConfigToDisk(config);
            } catch (err) {
              console.error('Failed to save label toggle state:', err);
            }
          }}
          {currentTab}
          bind:globalSelectedPath
          hideDisabled={hideDisabled['archive']}
        />
      </div>

      <div class={currentTab === 'cet' ? 'h-full' : 'hidden'}>
        <CetView
          bind:plugins={cetPlugins}
          {gamePath}
          onScanRequested={refreshAll}
          onStateChanged={refreshCountsOnly}
          {targetHighlightMod}
          onRouteToHistory={handleNavigateToHistory}
          {currentTab}
          bind:globalSelectedPath
          hideDisabled={hideDisabled['cet']}
        />
      </div>

      <div class={currentTab === 'red4ext' ? 'h-full' : 'hidden'}>
        <Red4extView
          bind:plugins={red4extPlugins}
          {gamePath}
          onScanRequested={refreshAll}
          onStateChanged={refreshCountsOnly}
          {targetHighlightMod}
          onRouteToHistory={handleNavigateToHistory}
          {currentTab}
          bind:globalSelectedPath
          hideDisabled={hideDisabled['red4ext']}
        />
      </div>

      <div class={currentTab === 'redscript' ? 'h-full' : 'hidden'}>
        <RedscriptView
          bind:packages={redscriptPackages}
          {gamePath}
          onScanRequested={refreshAll}
          onStateChanged={refreshCountsOnly}
          {targetHighlightMod}
          onRouteToHistory={handleNavigateToHistory}
          {currentTab}
          bind:globalSelectedPath
          hideDisabled={hideDisabled['redscript']}
        />
      </div>

      <div class={currentTab === 'r6tweaks' ? 'h-full' : 'hidden'}>
        <R6TweaksView
          bind:tweaks={r6tweaks}
          {gamePath}
          onScanRequested={refreshAll}
          onStateChanged={refreshCountsOnly}
          {targetHighlightMod}
          onRouteToHistory={handleNavigateToHistory}
          {currentTab}
          bind:globalSelectedPath
          hideDisabled={hideDisabled['r6tweaks']}
        />
      </div>

      <!-- Full-Screen Views -->
      <div class={currentTab === 'updates' ? 'h-full' : 'hidden'}>
        <UpdatesView {gamePath} {nexusApiKey} onNavigateToSettings={handleNavigateToSettings} />
      </div>

      <div class={currentTab === 'history' ? 'h-full' : 'hidden'}>
        <HistoryView
          {gamePath}
          bind:newModsHours
          {targetHighlightMod}
          onNavigateToMod={handleNavigateToMod}
          onScanRequested={refreshAll}
          {currentTab}
          {scanResult}
        />
      </div>

      <div class={currentTab === 'settings' ? 'h-full' : 'hidden'}>
        <SettingsView 
          bind:gamePath 
          bind:nexusApiKey
          onRefresh={refreshAll} 
          onSettingsSaved={async () => {
            const config = await loadConfigFromDisk();
            customPhotoPath = config.customPhotoPath || '';
            customLaunchPath = config.customLaunchPath || '';
            enableOrganizerView = config.enableOrganizerView || false;
            showCategoryLabelsInLoadOrder = config.showCategoryLabelsInLoadOrder ?? true;
          }}
          onNavigateToHelp={handleNavigateToHelp}
        />
      </div>

      <div class={currentTab === 'help' ? 'h-full' : 'hidden'}>
        <HelpView targetArticle={targetHelpArticle} />
      </div>

      <div class={currentTab === 'about' ? 'h-full' : 'hidden'}>
        <AboutView />
      </div>
    </main>

    <!-- Bottom Status Bar (Advanced Theme Enabled) -->
    <footer class="h-10 flex items-center justify-between px-4 shrink-0 text-[11px] font-mono select-none relative z-10 overflow-hidden" style="border-top: var(--theme-border-macro, 1px) solid var(--theme-footer-border, var(--theme-border)); box-shadow: var(--theme-footer-shadow, none); color: var(--theme-text-muted);">
      
      <!-- Glass Background -->
      <div class="absolute inset-0 z-0 pointer-events-none" style="background-color: color-mix(in srgb, var(--theme-footer-bg, var(--theme-surface)) var(--theme-footer-opacity, var(--theme-surface-opacity, 100%)), transparent); backdrop-filter: blur(var(--theme-footer-blur, var(--theme-backdrop-blur, 0px))); -webkit-backdrop-filter: blur(var(--theme-footer-blur, var(--theme-backdrop-blur, 0px)));"></div>

      <!-- Left: Action Buttons (Left Justified, No Outlines) -->
      <div class="relative z-10 flex items-center gap-3 flex-1 h-full">
        {#if ['archive', 'cet', 'red4ext', 'redscript', 'r6tweaks'].includes(currentTab)}
          <button
            type="button"
            onclick={() => hideDisabled[currentTab] = !hideDisabled[currentTab]}
            class="flex items-center gap-2 px-2.5 py-1.5 rounded transition cursor-pointer hover:brightness-125"
            style={hideDisabled[currentTab] ? 'background-color: color-mix(in srgb, var(--theme-accent) 15%, transparent); color: var(--theme-accent);' : 'background-color: color-mix(in srgb, var(--theme-surface) 50%, transparent); color: var(--theme-text-muted);'}
          >
            {#if hideDisabled[currentTab]}
              <EyeOff class="h-3.5 w-3.5" />
              <span class="font-bold">{disabledCount} Disabled Hidden</span>
            {:else}
              <Eye class="h-3.5 w-3.5" />
              <span>Hide Disabled</span>
            {/if}
          </button>

          <!-- Vertical Divider -->
          <div class="h-3 w-px" style="background-color: var(--theme-border);"></div>

          <button
            type="button"
            onclick={() => confirmGlobalBulkAction(true)}
            class="flex items-center gap-1.5 px-3 py-1.5 rounded transition cursor-pointer hover:brightness-125"
            style="background-color: color-mix(in srgb, var(--theme-surface) 50%, transparent); color: var(--theme-text-primary);"
          >
            <Check class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
            <span class="font-bold uppercase tracking-wider">Enable All</span>
          </button>
          
          <button
            type="button"
            onclick={() => confirmGlobalBulkAction(false)}
            class="flex items-center gap-1.5 px-3 py-1.5 rounded transition cursor-pointer hover:brightness-125"
            style="background-color: color-mix(in srgb, var(--theme-surface) 50%, transparent); color: var(--color-danger);"
          >
            <Power class="h-3.5 w-3.5" style="color: var(--color-danger);" />
            <span class="font-bold uppercase tracking-wider">Disable All</span>
          </button>
        {/if}
      </div>

      <!-- Right: Unified Telemetry Cluster -->
      <div class="relative z-10 flex items-center justify-end gap-3 shrink-0 h-full">
        <!-- Sync / Rescan Button -->
        <div class="flex items-center gap-1.5">
          {#if isLoading}
            <RefreshCw class="h-3 w-3 animate-spin" style="color: var(--theme-accent);" />
            <span style="color: var(--theme-accent);">Syncing...</span>
          {:else}
            <button type="button" onclick={refreshAll} class="hover:brightness-125 transition cursor-pointer" title="Force Rescan">
              <RefreshCw class="h-3 w-3" />
            </button>
          {/if}
        </div>

        <!-- Vertical Divider -->
        <div class="h-3 w-px" style="background-color: var(--theme-border);"></div>

        <!-- Active Mod Metrics -->
        {#if ['archive', 'cet', 'red4ext', 'redscript', 'r6tweaks'].includes(currentTab)}
          <div class="flex items-center gap-1">
            <span>Active:</span>
            <span class="font-bold" style="color: var(--theme-text-primary);">{activeCount}</span>
            <span>of {totalCount}</span>
          </div>

          <!-- Vertical Divider -->
          <div class="h-3 w-px" style="background-color: var(--theme-border);"></div>
        {/if}

        <!-- Connection Integrity -->
        <div class="flex items-center gap-1.5">
          {#if !gamePath}
            <AlertTriangle class="h-3.5 w-3.5" style="color: var(--color-warning);" />
            <span class="font-bold uppercase tracking-wider" style="color: var(--color-warning);">Setup Required</span>
          {:else if !scanResult?.is_valid_game_path}
            <AlertCircle class="h-3.5 w-3.5" style="color: var(--color-danger);" />
            <span class="font-bold uppercase tracking-wider" style="color: var(--color-danger);">Disconnected</span>
          {:else}
            <CheckCircle2 class="h-3.5 w-3.5" style="color: var(--color-success);" />
            <span class="font-bold uppercase tracking-wider" style="color: var(--color-success);">Connected</span>
          {/if}
        </div>
      </div>
    </footer>
  </div>
</div>