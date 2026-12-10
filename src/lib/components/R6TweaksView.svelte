<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { R6TweaksItem, FileNode, MultiLinkCluster, NexusLink } from '$lib/types';
  import { Search, X, FolderSearch, Power, Copy, Check, Folder, FileCode, ChevronDown, ChevronRight, FileEdit, MoreVertical, FolderOpen, EyeOff, Clock, MessageSquare, Link, Unlink, Pencil, Trash2, Globe } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { tick } from 'svelte';
  import { loadConfigFromDisk, isModNew } from '$lib/theme';
  import NoteModal from '$lib/components/NoteModal.svelte';
  import DialogModal from '$lib/components/DialogModal.svelte';
  import LinkNexusModal from '$lib/components/LinkNexusModal.svelte';

  let {
    tweaks = $bindable([]),
    gamePath = '',
    onScanRequested,
    onStateChanged,
    targetHighlightMod = null,
    newModsHours = $bindable(6),
    showNewMods = $bindable(false),
    onNewModsConfigChanged,
    onRouteToHistory,
    currentTab = 'r6tweaks',
    globalSelectedPath = $bindable(''),
    hideDisabled = false
  }: {
    tweaks: R6TweaksItem[];
    gamePath: string;
    onScanRequested?: () => void;
    onStateChanged?: () => void;
    targetHighlightMod?: string | null;
    newModsHours?: number;
    showNewMods?: boolean;
    onNewModsConfigChanged?: () => void;
    onRouteToHistory?: (modName: string) => void;
    currentTab?: string;
    globalSelectedPath?: string;
    hideDisabled?: boolean;
  } = $props();

  let searchQuery = $state('');
  let copiedFeedback = $state(false);
  let customEditorPath = $state('');

  let highlightedModName = $state<string | null>(null);
  let selectedMod = $state<string | null>(null);
  let highlightTimeoutId: number | null = null;
  const modNodeMap = new Map<string, HTMLElement>();

  let expandedFolders = $state<Record<string, boolean>>({});
  let folderContents = $state<Record<string, FileNode[]>>({});
  let loadingFolders = $state<Record<string, boolean>>({});

  let notesConfig = $state<Record<string, string>>({});
  let multiLinks = $state<MultiLinkCluster[]>([]);
  let nexusLinks = $state<Record<string, NexusLink>>({});
  let expandedMultiLinks = $state<Record<string, boolean>>({});

  let isNoteModalOpen = $state(false);
  let targetNoteModName = $state('');

  let isNexusLinkModalOpen = $state(false);
  let targetNexusModName = $state('');

  let dialogState = $state<{
    isOpen: boolean; title: string; message: string; mode: 'prompt' | 'confirm';
    initialValue: string; confirmText: string; isDanger: boolean;
    onConfirm: (val: string) => void;
  }>({ isOpen: false, title: '', message: '', mode: 'confirm', initialValue: '', confirmText: 'OK', isDanger: false, onConfirm: () => {} });

  let contextMenu = $state<{
    visible: boolean;
    x: number;
    y: number;
    tweak: R6TweaksItem | null;
    fileNode: FileNode | null;
    targetType: 'tweak' | 'file';
  }>({
    visible: false,
    x: 0,
    y: 0,
    tweak: null,
    fileNode: null,
    targetType: 'tweak'
  });

  const EDITABLE_EXTS = ['ini', 'reds', 'yaml', 'tweak', 'xl', 'log', 'txt', 'md', 'lua', 'preset', 'json'];
  
  let isEditable = $derived.by(() => {
    if (contextMenu.targetType === 'file' && contextMenu.fileNode && !contextMenu.fileNode.is_dir) {
      return EDITABLE_EXTS.includes(contextMenu.fileNode.extension);
    }
    if (contextMenu.targetType === 'tweak' && contextMenu.tweak && !contextMenu.tweak.is_dir) {
      const ext = contextMenu.tweak.name.split('.').pop()?.toLowerCase() || '';
      return EDITABLE_EXTS.includes(ext);
    }
    return false;
  });

  onMount(() => {
    loadConfigFromDisk().then(config => {
      customEditorPath = config.customTextEditorPath || '';
    });
  });

  $effect(() => {
    if (gamePath) {
      invoke<Record<string, string>>('load_notes_config').then(res => {
        notesConfig = res;
      }).catch(err => console.error('Failed to load notes config:', err));
      invoke<MultiLinkCluster[]>('load_multilinks_config').then(res => {
        multiLinks = res;
      }).catch(err => console.error('Failed to load multilinks config:', err));
      invoke<Record<string, NexusLink>>('load_nexus_links').then(res => {
        nexusLinks = res;
      }).catch(err => console.error('Failed to load nexus links:', err));
    }
  });

  // Tab Exit Effect: Clears Search, Selections, and Highlights
  $effect(() => {
    if (currentTab !== 'r6tweaks') {
      untrack(() => {
        if (searchQuery !== '') searchQuery = '';
        if (selectedMod !== null) selectedMod = null;
        if (highlightedModName !== null) highlightedModName = null;
      });
    }
  });

  function watchVisibility(node: HTMLElement) {
    const observer = new IntersectionObserver((entries) => {
      if (!entries[0].isIntersecting) {
        expandedFolders = {};
        selectedMod = null;
      }
    }, { threshold: 0 });
    observer.observe(node);
    return {
      destroy() { observer.disconnect(); }
    };
  }

  function registerModNode(node: HTMLElement, modName: string) {
    modNodeMap.set(modName, node);
    return {
      update(newName: string) {
        if (newName !== modName) {
          modNodeMap.delete(modName);
          modName = newName;
          modNodeMap.set(modName, node);
        }
      },
      destroy() {
        modNodeMap.delete(modName);
      }
    };
  }

  async function focusModInMainList(modName: string) {
    if (searchQuery !== '') {
      searchQuery = '';
    }

    await tick();

    let targetElement = modNodeMap.get(modName);

    if (!targetElement) {
      await new Promise(r => setTimeout(r, 60));
      targetElement = modNodeMap.get(modName);
    }

    if (targetElement) {
      targetElement.scrollIntoView({ behavior: 'smooth', block: 'center' });

      highlightedModName = modName;
      if (highlightTimeoutId) clearTimeout(highlightTimeoutId);
      highlightTimeoutId = window.setTimeout(() => {
        highlightedModName = null;
      }, 2500);
    }
  }

  $effect(() => {
    if (targetHighlightMod) {
      focusModInMainList(targetHighlightMod);
    }
  });

  function formatBytes(number: number): string {
    if (!number || number === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(number) / Math.log(k));
    return parseFloat((number / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  }

  function getClusterForMod(modName: string): MultiLinkCluster | undefined {
    return multiLinks.find(c => c.members.some(m => m.name === modName));
  }

  function toggleMultiLink(fileName: string) {
    expandedMultiLinks[fileName] = !expandedMultiLinks[fileName];
  }

  let toggleDebounceTimer: number | null = null;

  async function handleToggle(tweak: R6TweaksItem) {
    if (!gamePath) return;
    const nextState = !tweak.enabled;
    
    tweak.enabled = nextState;
    tweaks = [...tweaks];

    (async () => {
      try {
        const cluster = getClusterForMod(tweak.name);
        if (cluster) {
          await invoke('toggle_multilink_cluster', { gamePath, cluster, enable: nextState });
        } else {
          await invoke('toggle_plugin_state', {
            gamePath,
            modType: 'r6tweaks',
            modName: tweak.name,
            enable: nextState
          });
        }
        
        if (toggleDebounceTimer) clearTimeout(toggleDebounceTimer);
        toggleDebounceTimer = window.setTimeout(() => {
          if (onStateChanged) onStateChanged();
          if (cluster && onScanRequested) onScanRequested();
        }, 600);
      } catch (err) {
        console.error(`Failed to toggle R6 Tweak ${tweak.name}:`, err);
        tweak.enabled = !nextState;
        tweaks = [...tweaks];
      }
    })();
  }

  async function toggleFolder(path: string) {
    expandedFolders[path] = !expandedFolders[path];
    if (expandedFolders[path] && !folderContents[path]) {
      loadingFolders[path] = true;
      try {
        folderContents[path] = await invoke<FileNode[]>('get_folder_contents', { folderPath: path });
      } catch (err) {
        console.error('Failed to load folder contents:', err);
      } finally {
        loadingFolders[path] = false;
      }
    }
  }

  let topLevelFolders = $derived(tweaks.filter(p => p.is_dir));
  let isAllExpanded = $derived(topLevelFolders.length > 0 && topLevelFolders.every(p => expandedFolders[p.path]));

  async function toggleAllFolders() {
    if (isAllExpanded) {
      expandedFolders = {};
    } else {
      for (const p of topLevelFolders) {
        expandedFolders[p.path] = true;
        if (!folderContents[p.path]) {
          loadingFolders[p.path] = true;
          try {
            folderContents[p.path] = await invoke<FileNode[]>('get_folder_contents', { folderPath: p.path });
          } catch (err) {}
          loadingFolders[p.path] = false;
        }
      }
    }
  }

  function openContextMenu(event: MouseEvent, target: R6TweaksItem | FileNode, type: 'tweak' | 'file') {
    event.preventDefault();
    event.stopPropagation();
    copiedFeedback = false;

    const menuWidth = 230;
    const menuHeight = 240;
    const posX = (event.clientX + menuWidth > window.innerWidth) ? (window.innerWidth - menuWidth - 10) : event.clientX;
    const posY = (event.clientY + menuHeight > window.innerHeight) ? (window.innerHeight - menuHeight - 10) : event.clientY;

    if (type === 'tweak') {
      contextMenu = { visible: true, x: posX, y: posY, tweak: target as R6TweaksItem, fileNode: null, targetType: 'tweak' };
    } else {
      contextMenu = { visible: true, x: posX, y: posY, tweak: null, fileNode: target as FileNode, targetType: 'file' };
    }
  }

  function closeContextMenu() {
    if (contextMenu.visible) {
      contextMenu.visible = false;
      contextMenu.tweak = null;
      contextMenu.fileNode = null;
      copiedFeedback = false;
    }
  }

  function handleContextMenuToggle() {
    if (contextMenu.tweak) {
      handleToggle(contextMenu.tweak);
    }
    closeContextMenu();
  }

  async function handleContextMenuShowInExplorer() {
    const path = contextMenu.targetType === 'tweak' ? contextMenu.tweak?.path : contextMenu.fileNode?.path;
    if (!path) return;
    try {
      await revealItemInDir(path);
    } catch (err) {
      console.error('Failed to reveal file in explorer:', err);
    }
    closeContextMenu();
  }

  async function handleOpenInEditor() {
    let filePath = '';
    if (contextMenu.targetType === 'file' && contextMenu.fileNode) {
      filePath = contextMenu.fileNode.path;
    } else if (contextMenu.targetType === 'tweak' && contextMenu.tweak && !contextMenu.tweak.is_dir) {
      filePath = contextMenu.tweak.path;
    }
    
    if (filePath) {
      try {
        await invoke('open_in_text_editor', { 
          filePath, 
          editorPath: customEditorPath 
        });
      } catch (err) {
        console.error('Failed to open editor:', err);
      }
    }
    closeContextMenu();
  }

  async function handleContextMenuCopyName() {
    const name = contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name;
    if (!name) return;
    try {
      await navigator.clipboard.writeText(name);
      copiedFeedback = true;
      setTimeout(() => {
        closeContextMenu();
      }, 400);
    } catch (err) {
      console.error('Failed to copy name:', err);
      closeContextMenu();
    }
  }

  async function handleNoteConfirm(note: string) {
    if (!targetNoteModName) return;
    const targetName = targetNoteModName;
    
    if (note.trim() === '') {
      delete notesConfig[targetName];
    } else {
      notesConfig[targetName] = note.trim();
    }
    notesConfig = { ...notesConfig };
    try {
      await invoke('save_notes_config', { notes: notesConfig });
    } catch (err) {
      console.error('Failed to save notes:', err);
    }
  }

  async function handleNexusLinkConfirm(nexusId: string) {
    if (!targetNexusModName) return;
    const modName = targetNexusModName;
    try {
      const config = await loadConfigFromDisk();
      const apiKey = config.nexusApiKey;
      let baseline = 0;
      if (apiKey) {
        const results = await invoke<Record<string, number>>('check_nexus_updates', { apiKey, modIds: [nexusId] });
        if (results[nexusId]) {
          baseline = results[nexusId];
        }
      }
      nexusLinks[modName] = { nexus_id: nexusId, baseline_timestamp: baseline };
      nexusLinks = { ...nexusLinks };
      await invoke('save_nexus_links', { links: nexusLinks });
    } catch (err) {
      console.error('Failed to save Nexus link:', err);
    }
  }

  async function handleUnlinkMultiLink(clusterId: string, modName: string) {
    const clusterIdx = multiLinks.findIndex(c => c.id === clusterId);
    if (clusterIdx === -1) return;
    
    let cluster = multiLinks[clusterIdx];
    cluster.members = cluster.members.filter(m => m.name !== modName);
    
    if (cluster.members.length < 2) {
      multiLinks.splice(clusterIdx, 1);
    } else {
      multiLinks[clusterIdx] = cluster;
    }
    
    multiLinks = [...multiLinks];
    try {
      await invoke('save_multilinks_config', { clusters: multiLinks });
    } catch (e) { console.error(e); }
    closeContextMenu();
  }

  function promptRenameCluster(cluster: MultiLinkCluster) {
    dialogState = {
      isOpen: true, title: 'Rename Cluster', message: 'Enter a new name for this Multi-Link cluster:',
      mode: 'prompt', initialValue: cluster.name, confirmText: 'Rename', isDanger: false,
      onConfirm: async (newName: string) => {
        dialogState.isOpen = false;
        if (!newName.trim() || newName.trim() === cluster.name) return;
        const idx = multiLinks.findIndex(c => c.id === cluster.id);
        if (idx !== -1) {
          multiLinks[idx].name = newName.trim();
          multiLinks = [...multiLinks];
          try { await invoke('save_multilinks_config', { clusters: multiLinks }); } catch (e) { console.error(e); }
        }
      }
    };
  }

  function promptDissolveCluster(cluster: MultiLinkCluster) {
    dialogState = {
      isOpen: true, title: 'Dissolve Cluster', message: `Are you sure you want to dissolve the "${cluster.name}" cluster? The mods will remain installed but will no longer toggle together.`,
      mode: 'confirm', initialValue: '', confirmText: 'Dissolve', isDanger: true,
      onConfirm: async () => {
        dialogState.isOpen = false;
        multiLinks = multiLinks.filter(c => c.id !== cluster.id);
        try { await invoke('save_multilinks_config', { clusters: multiLinks }); } catch (e) { console.error(e); }
      }
    };
  }

  let filteredTweaks = $derived.by(() => {
    let arr = tweaks;
    if (hideDisabled) {
      arr = arr.filter(p => p.enabled);
    }
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      arr = arr.filter(p => p.name.toLowerCase().includes(q));
    }
    return arr;
  });
</script>

<svelte:window onclick={closeContextMenu} onkeydown={(e) => { if (e.key === 'Escape') closeContextMenu(); }} />

<DialogModal
  bind:isOpen={dialogState.isOpen}
  title={dialogState.title}
  message={dialogState.message}
  mode={dialogState.mode}
  initialValue={dialogState.initialValue}
  confirmText={dialogState.confirmText}
  isDanger={dialogState.isDanger}
  onConfirm={dialogState.onConfirm}
  onCancel={() => dialogState.isOpen = false}
/>

<!-- Custom Context Menu -->
{#if contextMenu.visible && (contextMenu.tweak || contextMenu.fileNode)}
  {@const activeCluster = contextMenu.targetType === 'tweak' && contextMenu.tweak ? getClusterForMod(contextMenu.tweak.name) : null}
  <div
    class="fixed z-50 w-56 rounded-md border py-1 shadow-2xl shadow-black/90 text-xs select-none backdrop-blur-md"
    style="left: {contextMenu.x}px; top: {contextMenu.y}px; background-color: var(--theme-card); border-color: var(--theme-border);"
    onclick={(e) => e.stopPropagation()}
    oncontextmenu={(e) => e.preventDefault()}
    role="presentation"
  >
    <div class="px-3 py-1.5 border-b flex items-center justify-between gap-2" style="border-color: var(--theme-border); background-color: var(--theme-surface);">
      <div class="flex items-center gap-1.5 min-w-0 flex-1">
        {#if contextMenu.targetType === 'tweak'}
          {#if contextMenu.tweak?.is_dir}
            <Folder class="h-3.5 w-3.5 shrink-0" style="color: var(--theme-text-muted);" />
          {:else}
            <FileCode class="h-3.5 w-3.5 shrink-0" style="color: var(--theme-text-muted);" />
          {/if}
          <span class="font-mono text-[11px] font-bold truncate" style="color: var(--theme-text-primary);" title={contextMenu.tweak?.name}>
            {contextMenu.tweak?.name}
          </span>
        {:else}
          {#if contextMenu.fileNode?.is_dir}
            <Folder class="h-3.5 w-3.5 shrink-0" style="color: var(--theme-text-muted);" />
          {:else}
            <FileCode class="h-3.5 w-3.5 shrink-0" style="color: var(--theme-text-muted);" />
          {/if}
          <span class="font-mono text-[11px] font-bold truncate" style="color: var(--theme-text-primary);" title={contextMenu.fileNode?.name}>
            {contextMenu.fileNode?.name}
          </span>
        {/if}
      </div>
      {#if contextMenu.targetType === 'tweak' && contextMenu.tweak}
        <span class="text-[9px] font-mono uppercase px-1 py-0.2 rounded border shrink-0" style="{contextMenu.tweak.enabled ? 'background-color: color-mix(in srgb, var(--theme-accent) 15%, transparent); border-color: color-mix(in srgb, var(--theme-accent) 40%, transparent); color: var(--theme-accent);' : 'background-color: color-mix(in srgb, var(--color-danger) 15%, transparent); border-color: color-mix(in srgb, var(--color-danger) 40%, transparent); color: var(--color-danger);'}">
          {contextMenu.tweak.enabled ? 'Active' : 'Disabled'}
        </span>
      {/if}
    </div>

    <div class="p-1 space-y-0.5">
      <button
        type="button"
        onclick={handleContextMenuShowInExplorer}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <FolderSearch class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
        <span>Show in Explorer</span>
      </button>

      <button
        type="button"
        onclick={() => {
          const name = contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name;
          if (name && onRouteToHistory) onRouteToHistory(name);
          closeContextMenu();
        }}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <Clock class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
        <span>Show in History</span>
      </button>

      {#if contextMenu.targetType === 'tweak' && contextMenu.tweak}
        <button
          type="button"
          onclick={handleContextMenuToggle}
          class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
          style="color: var(--theme-text-primary);"
        >
          <Power class="h-3.5 w-3.5" style="color: {contextMenu.tweak.enabled ? 'var(--color-warning)' : 'var(--theme-accent)'};" />
          <span>{contextMenu.tweak.enabled ? 'Disable Mod' : 'Enable Mod'}</span>
        </button>
      {/if}

      {#if isEditable}
        <button
          type="button"
          onclick={handleOpenInEditor}
          class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
          style="color: var(--theme-text-primary);"
        >
          <FileEdit class="h-3.5 w-3.5" style="color: var(--color-info);" />
          <span>Open in Editor</span>
        </button>
      {/if}

      <div class="h-px my-1 mx-1" style="background-color: color-mix(in srgb, var(--theme-border) 50%, transparent);"></div>

      <button
        type="button"
        onclick={() => { 
          targetNoteModName = (contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name) || ''; 
          closeContextMenu(); 
          isNoteModalOpen = true; 
        }}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <MessageSquare class="h-3.5 w-3.5" style="color: var(--color-warning);" />
        <span>{notesConfig[(contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name) || ''] ? 'Edit Note...' : 'Add Note...'}</span>
      </button>

      <button
        type="button"
        onclick={() => { 
          targetNexusModName = (contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name) || ''; 
          closeContextMenu(); 
          isNexusLinkModalOpen = true; 
        }}
        class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <Globe class="h-3.5 w-3.5" style="color: var(--color-info);" />
        <span>{nexusLinks[(contextMenu.targetType === 'tweak' ? contextMenu.tweak?.name : contextMenu.fileNode?.name) || ''] ? 'Edit Nexus Link...' : 'Link to Nexus...'}</span>
      </button>

      {#if activeCluster}
        <div class="h-px my-1 mx-1" style="background-color: color-mix(in srgb, var(--theme-border) 50%, transparent);"></div>
        <button
          type="button"
          onclick={() => handleUnlinkMultiLink(activeCluster.id, contextMenu.tweak!.name)}
          class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
          style="color: var(--theme-text-primary);"
        >
          <Unlink class="h-3.5 w-3.5" style="color: var(--color-warning);" />
          <span class="truncate">Unlink from {activeCluster.name}</span>
        </button>
      {/if}

      <div class="h-px my-1 mx-1" style="background-color: color-mix(in srgb, var(--theme-border) 50%, transparent);"></div>

      <button
        type="button"
        onclick={handleContextMenuCopyName}
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded transition text-left cursor-pointer group hover:brightness-110"
        style="color: var(--theme-text-primary);"
      >
        <div class="flex items-center gap-2.5">
          {#if copiedFeedback}
            <Check class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
            <span class="font-medium" style="color: var(--theme-accent);">Copied!</span>
          {:else}
            <Copy class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
            <span>Copy Name</span>
          {/if}
        </div>
      </button>
    </div>
  </div>
{/if}

<!-- Recursive Folder Snippet -->
{#snippet folderTree(parentPath: string, depth: number, parentEnabled: boolean)}
  {#if loadingFolders[parentPath]}
    <div class="flex items-center pr-3 py-1 text-[10px] font-mono {parentEnabled ? 'opacity-100' : 'opacity-50'}" style="padding-left: {4.5 + (depth - 1) * 1.375}rem; color: var(--theme-text-muted);">
      <div class="h-3 w-3 rounded-full border-2 animate-spin mr-2" style="border-color: var(--theme-surface); border-top-color: var(--theme-accent);"></div>
      Loading contents...
    </div>
  {:else if folderContents[parentPath]}
    {#each folderContents[parentPath] as node}
      <div
        role="button"
        aria-label="File item: {node.name}"
        tabindex="0"
        onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openContextMenu(e as any, node, 'file'); } }}
        oncontextmenu={(e) => openContextMenu(e, node, 'file')}
        onpointerenter={() => globalSelectedPath = node.path}
        onpointerleave={() => globalSelectedPath = ''}
        class="group flex items-center justify-between px-2 border-b transition density-row cursor-context-menu hover:bg-[var(--theme-surface)] {parentEnabled ? 'opacity-100' : 'opacity-50'}"
        style="padding-left: {4.5 + (depth - 1) * 1.375}rem; border-color: var(--theme-border);"
      >
        <div class="flex items-center gap-1 min-w-0 flex-1">
          <!-- Slot 1: Chevron (w-6) -->
          <div class="w-6 flex justify-center shrink-0">
            {#if node.is_dir}
              <button
                type="button"
                onclick={(e) => { e.stopPropagation(); toggleFolder(node.path); }}
                class="p-0.5 rounded transition cursor-pointer hover:bg-[var(--theme-card)]"
                style="color: var(--theme-text-muted);"
              >
                {#if expandedFolders[node.path]}
                  <ChevronDown class="h-3.5 w-3.5" />
                {:else}
                  <ChevronRight class="h-3.5 w-3.5" />
                {/if}
              </button>
            {/if}
          </div>

          <!-- Slot 2: Type Icon (w-6) -->
          <div class="w-6 flex justify-center shrink-0">
            {#if node.is_dir}
              {#if expandedFolders[node.path]}
                <FolderOpen class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
              {:else}
                <Folder class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
              {/if}
            {:else}
              <FileCode class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
            {/if}
          </div>

          <!-- Slot 3: File Name -->
          <div class="flex items-center min-w-0">
            <span class="font-mono truncate text-[11px]" style="color: var(--theme-text-primary);">
              {node.name}
            </span>
          </div>
        </div>
        
        <!-- STRICT SLOT ARCHITECTURE: RIGHT ZONE (Folder Tree) -->
        <div class="flex items-center gap-1 shrink-0">
          <div class="w-6"></div> <!-- Note -->
          <div class="w-10"></div> <!-- Multi-Link -->
          <div class="w-20 hidden lg:block"></div> <!-- File Count -->
          <div class="w-16 flex justify-end text-[10px] font-mono hidden lg:flex" style="color: var(--theme-text-muted);">
            {#if !node.is_dir}{formatBytes(node.size_bytes)}{/if}
          </div>
          <div class="w-6 flex justify-end shrink-0">
            <button
              type="button"
              onclick={(e) => { e.stopPropagation(); openContextMenu(e, node, 'file'); }}
              class="p-1 rounded transition cursor-pointer opacity-0 group-hover:opacity-100 hover:bg-[var(--theme-card)]"
              style="color: var(--theme-text-muted);"
              title="More options"
            >
              <MoreVertical class="h-3.5 w-3.5 hover:text-[var(--theme-text-primary)]" />
            </button>
          </div>
        </div>
      </div>
      {#if node.is_dir && expandedFolders[node.path]}
        {@render folderTree(node.path, depth + 1, parentEnabled)}
      {/if}
    {/each}
  {/if}
{/snippet}

<div use:watchVisibility class="flex flex-col h-full select-none" oncontextmenu={(e) => e.preventDefault()} role="presentation">
  
  <div class="flex items-center justify-between gap-3 mb-3 shrink-0">
    <div class="flex items-center gap-3 flex-1 max-w-md">
      <div class="relative flex-1">
        <Search class="absolute left-3 top-1/2 -translate-y-1/2 h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
        <input
          type="text"
          bind:value={searchQuery}
          placeholder="Filter R6 Tweaks..."
          class="w-full pl-9 pr-8 py-1.5 rounded text-xs focus:outline-none border font-sans"
          style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-primary);"
        />
        {#if searchQuery !== ''}
          <button
            type="button"
            onclick={() => searchQuery = ''}
            class="absolute right-2 top-1/2 -translate-y-1/2 p-1 transition cursor-pointer hover:brightness-125"
            style="color: var(--theme-text-muted);"
            title="Clear search"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        {/if}
      </div>
    </div>
    
    <div class="flex items-center gap-2.5 shrink-0">
      {#if showNewMods}
        <button
          type="button"
          onclick={() => { showNewMods = false; }}
          class="h-8 flex items-center gap-2 px-3 rounded border transition cursor-pointer shadow-sm hover:brightness-125"
          style="background-color: color-mix(in srgb, var(--theme-accent) 10%, transparent); border-color: color-mix(in srgb, var(--theme-accent) 60%, transparent);"
          title="Clear new mod highlights"
        >
          <span
            class="inline-flex items-center justify-center px-1.5 py-0.2 rounded text-[9px] font-mono font-bold tracking-wider uppercase shrink-0 shadow-xs"
            style="background-color: var(--theme-accent); color: var(--theme-accent-contrast);"
          >
            NEW
          </span>
          <EyeOff class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
        </button>
      {/if}

      <button
        type="button"
        onclick={toggleAllFolders}
        disabled={topLevelFolders.length === 0}
        class="h-8 flex items-center gap-1.5 px-3 rounded border text-xs font-medium transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed hover:brightness-125"
        style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-primary);"
      >
        {#if isAllExpanded}
          <Folder class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
          <span>Collapse All</span>
        {:else}
          <FolderOpen class="h-3.5 w-3.5" style="color: var(--theme-accent);" />
          <span>Expand All</span>
        {/if}
      </button>
    </div>
  </div>

  <div class="flex-1 overflow-y-auto space-y-0 pr-1">
    {#if filteredTweaks.length === 0}
      <div class="p-6 text-center text-xs border rounded" style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-muted);">
        No R6 Tweaks detected.
      </div>
    {:else}
      {#each filteredTweaks as tweak (tweak.name)}
        {@const isHighlighted = highlightedModName === tweak.name}
        {@const isSelected = selectedMod === tweak.name}
        {@const activeCluster = getClusterForMod(tweak.name)}
        {@const isMultiLinkExpanded = !!expandedMultiLinks[tweak.name]}
        <div class="flex flex-col">
          <div
            role="button"
            aria-label="R6 Tweak item: {tweak.name}"
            tabindex="0"
            use:registerModNode={tweak.name}
            onclick={() => selectedMod = tweak.name}
            onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectedMod = tweak.name; } }}
            onpointerenter={() => globalSelectedPath = tweak.path}
            onpointerleave={() => globalSelectedPath = ''}
            data-mod-item="true"
            data-mod-name={tweak.name}
            data-mod-path={tweak.path}
            data-mod-type="r6tweaks"
            data-is-file={!tweak.is_dir}
            oncontextmenu={(e) => openContextMenu(e, tweak, 'tweak')}
            class="group flex items-center justify-between px-2 rounded-none border-b transition-all duration-200 density-row cursor-context-menu
              {isHighlighted ? 'ring-1 z-10 relative bg-[color-mix(in_srgb,var(--theme-accent)_15%,transparent)] border-[var(--theme-accent)] shadow-[0_0_15px_color-mix(in_srgb,var(--theme-accent)_35%,transparent)]' : 
              (isSelected ? 'bg-[color-mix(in_srgb,var(--theme-accent)_10%,transparent)] border-[color-mix(in_srgb,var(--theme-accent)_60%,transparent)]' : 
              'bg-transparent border-[var(--theme-border)] hover:bg-[color-mix(in_srgb,var(--theme-accent)_12%,transparent)]')}
              {tweak.enabled ? 'opacity-100' : 'opacity-50'}"
          >
            <!-- STRICT SLOT ARCHITECTURE: LEFT ZONE -->
            <div class="flex items-center gap-1 min-w-0 flex-1 pl-1">
              
              <!-- Slot 1: Checkbox (w-6) -->
              <div class="w-6 flex justify-center shrink-0">
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); handleToggle(tweak); }}
                  aria-label={tweak.enabled ? "Disable tweak " + tweak.name : "Enable tweak " + tweak.name}
                  class="w-3.5 h-3.5 rounded-sm border flex items-center justify-center transition-colors cursor-pointer"
                  style="border-color: {tweak.enabled ? 'var(--theme-accent)' : 'var(--theme-border)'}; background-color: {tweak.enabled ? 'var(--theme-accent)' : 'transparent'};"
                >
                  {#if tweak.enabled}
                    <Check class="h-2.5 w-2.5" style="color: var(--theme-accent-contrast);" strokeWidth={3} />
                  {/if}
                </button>
              </div>

              <!-- Slot 2: Chevron (w-6) -->
              <div class="w-6 flex justify-center shrink-0">
                {#if tweak.is_dir}
                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); toggleFolder(tweak.path); }}
                    class="p-0.5 rounded transition cursor-pointer hover:bg-[var(--theme-card)]"
                    style="color: var(--theme-text-muted);"
                  >
                    {#if expandedFolders[tweak.path]}
                      <ChevronDown class="h-3.5 w-3.5" />
                    {:else}
                      <ChevronRight class="h-3.5 w-3.5" />
                    {/if}
                  </button>
                {/if}
              </div>

              <!-- Slot 3: Type Icon (w-6) -->
              <div class="w-6 flex justify-center shrink-0">
                {#if tweak.is_dir}
                  {#if expandedFolders[tweak.path]}
                    <FolderOpen class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
                  {:else}
                    <Folder class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
                  {/if}
                {:else}
                  <FileCode class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
                {/if}
              </div>

              <!-- Slot 4: Mod File Name -->
              <div class="flex items-center min-w-0">
                <span class="font-mono truncate text-[11px]" style="color: {tweak.enabled ? 'var(--theme-text-primary)' : 'var(--theme-text-muted)'};">
                  {tweak.name}
                </span>
                
                {#if showNewMods && isModNew(tweak.created_at_ms, newModsHours)}
                  <span
                    class="inline-flex items-center justify-center px-1.5 py-0.2 rounded text-[9px] font-mono font-bold tracking-wider uppercase shrink-0 shadow-xs ml-1"
                    style="background-color: var(--theme-accent); color: var(--theme-accent-contrast);"
                    title="Installed/modified in the last {newModsHours} hours"
                  >
                    NEW
                  </span>
                {/if}
              </div>
            </div>

            <!-- STRICT SLOT ARCHITECTURE: RIGHT ZONE -->
            <div class="flex items-center gap-1 shrink-0">
              
              <!-- Slot 1: Note Icon (w-6) -->
              <div class="w-6 flex justify-center shrink-0">
                {#if notesConfig[tweak.name]}
                  <button 
                    type="button"
                    onclick={(e) => { e.stopPropagation(); targetNoteModName = tweak.name; isNoteModalOpen = true; }}
                    class="hover:scale-110 transition-transform cursor-pointer"
                    title={notesConfig[tweak.name]}
                  >
                    <MessageSquare class="h-3.5 w-3.5" style="color: var(--color-warning);" />
                  </button>
                {/if}
              </div>

              <!-- Slot 2: Multi-Link Icon + Chevron (w-10) -->
              <div class="w-10 flex items-center justify-center gap-0.5 shrink-0">
                {#if activeCluster}
                  <span title="Part of Multi-Link Cluster: {activeCluster.name}" class="flex items-center">
                    <Link class="h-3.5 w-3.5" style="color: var(--color-warning);" />
                  </span>
                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); toggleMultiLink(tweak.name); }}
                    class="p-0.5 rounded transition cursor-pointer hover:bg-[var(--theme-card)]"
                    style="color: var(--color-warning);"
                    title="Toggle Multi-Link details"
                  >
                    {#if isMultiLinkExpanded}
                      <ChevronDown class="h-3.5 w-3.5" />
                    {:else}
                      <ChevronRight class="h-3.5 w-3.5" />
                    {/if}
                  </button>
                {/if}
              </div>

              <!-- Slot 3: File Count (w-20) -->
              <div class="w-20 flex justify-end hidden lg:flex">
                {#if tweak.is_dir}
                  <span class="px-1.5 py-0.2 rounded border text-[10px] font-semibold truncate" style="background-color: color-mix(in srgb, var(--theme-accent) 15%, transparent); border-color: color-mix(in srgb, var(--theme-accent) 30%, transparent); color: var(--theme-accent);">
                    {tweak.file_count} {tweak.file_count === 1 ? 'file' : 'files'}
                  </span>
                {/if}
              </div>

              <!-- Slot 4: File Size (w-16) -->
              <div class="w-16 flex justify-end text-[10px] font-mono hidden lg:flex" style="color: var(--theme-text-muted);">
                {formatBytes(tweak.size_bytes)}
              </div>

              <!-- Slot 5: Context Menu (w-6) -->
              <div class="w-6 flex justify-end shrink-0">
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); openContextMenu(e, tweak, 'tweak'); }}
                  class="p-1 rounded transition cursor-pointer opacity-0 group-hover:opacity-100 hover:bg-[var(--theme-surface)]"
                  style="color: var(--theme-text-muted);"
                  title="More options"
                >
                  <MoreVertical class="h-3.5 w-3.5 hover:text-[var(--theme-text-primary)]" />
                </button>
              </div>
            </div>
          </div>

          <!-- Inline Drawer: Multi-Link -->
          {#if isMultiLinkExpanded && activeCluster}
            <div class="px-4 py-2 border-t space-y-2 text-xs" style="border-color: color-mix(in srgb, var(--theme-border) 60%, transparent); background-color: color-mix(in srgb, var(--theme-card) 30%, transparent);">
              <div>
                <div class="flex items-center justify-between mb-1.5">
                  <span class="text-[10px] font-semibold uppercase tracking-wider" style="color: var(--color-warning);">Multi-Link Cluster: {activeCluster.name}</span>
                  <div class="flex items-center gap-1">
                    <button type="button" onclick={(e) => { e.stopPropagation(); promptRenameCluster(activeCluster); }} class="p-1 rounded hover:bg-[var(--theme-surface)] transition-colors cursor-pointer" title="Rename Cluster">
                      <Pencil class="h-3 w-3" style="color: var(--theme-text-muted);" />
                    </button>
                    <button type="button" onclick={(e) => { e.stopPropagation(); promptDissolveCluster(activeCluster); }} class="p-1 rounded hover:bg-[color-mix(in_srgb,var(--color-danger)_15%,transparent)] transition-colors cursor-pointer" title="Dissolve Cluster">
                      <Trash2 class="h-3 w-3" style="color: var(--color-danger);" />
                    </button>
                  </div>
                </div>
                <div class="flex flex-wrap gap-1">
                  {#each activeCluster.members as member}
                    <button type="button" onclick={(e) => { e.stopPropagation(); if(onRouteToHistory) onRouteToHistory(member.name); }} class="px-1.5 py-0.2 rounded border text-[10px] font-mono cursor-pointer hover:brightness-125 transition-all" style="background-color: color-mix(in srgb, var(--color-warning) 15%, transparent); border-color: color-mix(in srgb, var(--color-warning) 40%, transparent); color: var(--color-warning);" title="Jump to mod">
                      {member.name}
                    </button>
                  {/each}
                </div>
              </div>
            </div>
          {/if}

          {#if tweak.is_dir && expandedFolders[tweak.path]}
            {@render folderTree(tweak.path, 1, tweak.enabled)}
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>

<NoteModal
  bind:isOpen={isNoteModalOpen}
  modName={targetNoteModName}
  initialNote={notesConfig[targetNoteModName] || ''}
  onConfirm={handleNoteConfirm}
  onCancel={() => isNoteModalOpen = false}
/>

<LinkNexusModal
  bind:isOpen={isNexusLinkModalOpen}
  modName={targetNexusModName}
  initialId={nexusLinks[targetNexusModName]?.nexus_id || ''}
  onConfirm={handleNexusLinkConfirm}
  onCancel={() => isNexusLinkModalOpen = false}
/>
