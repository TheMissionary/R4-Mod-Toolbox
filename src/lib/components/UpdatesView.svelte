<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import type { NexusLink, ModCheckRequest, ModUpdateStatus } from '$lib/types';
  import { 
    RefreshCw, Globe, CheckCircle2, AlertCircle, Trash2, 
    ExternalLink, Key, ArrowUpCircle, Inbox, FileCode2, Clock
  } from 'lucide-svelte';
  import DialogModal from '$lib/components/DialogModal.svelte';

  let {
    gamePath = '',
    nexusApiKey = '',
    onNavigateToSettings
  }: {
    gamePath?: string;
    nexusApiKey?: string;
    onNavigateToSettings?: () => void;
  } = $props();

  let nexusLinks = $state<Record<string, NexusLink>>({});
  let isChecking = $state(false);
  let hasChecked = $state(false);
  
  type InboxItem = ModUpdateStatus & { status: 'available' | 'resolved' | 'error' };
  let inbox = $state<Record<string, InboxItem>>({});

  let dialogState = $state<{
    isOpen: boolean; title: string; message: string; mode: 'prompt' | 'confirm';
    confirmText: string; isDanger: boolean; onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', mode: 'confirm', confirmText: 'OK', isDanger: false, onConfirm: () => {} });

  onMount(() => {
    let unlisten: UnlistenFn;

    (async () => {
      await loadData();
      unlisten = await listen('directory-changed', handleDirectoryChange);
    })();

    return () => {
      if (unlisten) unlisten();
    };
  });

  async function loadData() {
    try {
      nexusLinks = await invoke<Record<string, NexusLink>>('load_nexus_links');
    } catch (err) {
      console.error('Failed to load nexus links:', err);
    }
  }

  async function handleDirectoryChange() {
    if (!gamePath || Object.keys(inbox).length === 0) return;

    // Only check mods that are currently flagged as 'available'
    const pendingMods = Object.entries(inbox)
      .filter(([_, item]) => item.status === 'available')
      .map(([name, _]) => name);

    if (pendingMods.length === 0) return;

    try {
      const newTimestamps = await invoke<Record<string, number>>('get_local_anchor_timestamps', {
        gamePath,
        modNames: pendingMods
      });

      let stateChanged = false;

      for (const modName of pendingMods) {
        const newTs = newTimestamps[modName];
        const item = inbox[modName];
        
        // If the new local timestamp is greater than or equal to the Nexus timestamp, it's resolved!
        if (newTs && newTs >= item.nexus_timestamp) {
          nexusLinks[modName].baseline_timestamp = item.nexus_timestamp;
          inbox[modName].status = 'resolved';
          inbox[modName].local_anchor_timestamp = newTs;
          stateChanged = true;
        }
      }

      if (stateChanged) {
        await invoke('save_nexus_links', { links: nexusLinks });
        nexusLinks = { ...nexusLinks };
        inbox = { ...inbox };
      }
    } catch (err) {
      console.error('Auto-resolution check failed:', err);
    }
  }

  async function checkUpdates() {
    if (!nexusApiKey) {
      dialogState = {
        isOpen: true,
        title: 'API Key Required',
        message: 'You must configure your Nexus Mods Personal API Key in the Settings tab before checking for updates.',
        mode: 'confirm',
        confirmText: 'Understood',
        isDanger: false,
        onConfirm: () => { dialogState.isOpen = false; }
      };
      return;
    }

    if (!gamePath) {
      dialogState = {
        isOpen: true,
        title: 'Game Path Required',
        message: 'A valid Cyberpunk 2077 directory must be configured to resolve physical mod files.',
        mode: 'confirm',
        confirmText: 'Understood',
        isDanger: false,
        onConfirm: () => { dialogState.isOpen = false; }
      };
      return;
    }

    const modNames = Object.keys(nexusLinks);
    if (modNames.length === 0) return;

    isChecking = true;
    inbox = {}; // Clear inbox for fresh check

    try {
      const requests: ModCheckRequest[] = modNames.map(name => ({
        mod_name: name,
        nexus_id: nexusLinks[name].nexus_id
      }));
      
      const results = await invoke<Record<string, ModUpdateStatus>>('triage_mod_updates', { 
        gamePath,
        apiKey: nexusApiKey, 
        mods: requests 
      });

      const newInbox: Record<string, InboxItem> = {};
      for (const [modName, status] of Object.entries(results)) {
        if (status.is_update_available) {
          newInbox[modName] = { ...status, status: 'available' };
        }
      }
      inbox = newInbox;
      hasChecked = true;
    } catch (err) {
      console.error('Failed to triage updates:', err);
      dialogState = {
        isOpen: true,
        title: 'Update Check Failed',
        message: 'An error occurred while communicating with the Nexus Mods API. Please check your connection and API key.',
        mode: 'confirm',
        confirmText: 'OK',
        isDanger: true,
        onConfirm: () => { dialogState.isOpen = false; }
      };
    } finally {
      isChecking = false;
    }
  }

  async function markAsUpToDate(modName: string) {
    const item = inbox[modName];
    if (!item) return;

    try {
      nexusLinks[modName].baseline_timestamp = item.nexus_timestamp;
      await invoke('save_nexus_links', { links: nexusLinks });
      nexusLinks = { ...nexusLinks };
      
      inbox[modName].status = 'resolved';
      inbox = { ...inbox };
    } catch (err) {
      console.error('Failed to update baseline timestamp:', err);
    }
  }

  function confirmUnlink(modName: string) {
    dialogState = {
      isOpen: true,
      title: 'Unlink Mod',
      message: `Are you sure you want to remove the Nexus link for "${modName}"?`,
      mode: 'confirm',
      confirmText: 'Unlink',
      isDanger: true,
      onConfirm: async () => {
        dialogState.isOpen = false;
        try {
          delete nexusLinks[modName];
          await invoke('save_nexus_links', { links: nexusLinks });
          nexusLinks = { ...nexusLinks };
          
          if (inbox[modName]) {
            delete inbox[modName];
            inbox = { ...inbox };
          }
        } catch (err) {
          console.error('Failed to unlink mod:', err);
        }
      }
    };
  }

  async function openNexusPage(nexusId: string) {
    const url = `https://www.nexusmods.com/cyberpunk2077/mods/${nexusId}`;
    try {
      await openUrl(url);
    } catch (err) {
      console.error('Failed to open URL:', err);
    }
  }

  function formatEpoch(seconds: number): string {
    if (!seconds || seconds === 0) return 'Unknown';
    const d = new Date(seconds * 1000);
    return d.toLocaleDateString(undefined, { month: 'short', day: '2-digit', year: 'numeric' });
  }

  let totalLinked = $derived(Object.keys(nexusLinks).length);
  let inboxList = $derived(Object.entries(inbox).sort((a, b) => a[0].localeCompare(b[0])));
</script>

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

<div class="flex flex-col h-full select-none" style="background-color: var(--theme-bg); color: var(--theme-text-primary);">
  
  <!-- Header -->
  <div class="p-6 pb-4 shrink-0 border-b" style="border-color: var(--theme-border); background-color: var(--theme-surface);">
    <div class="flex items-center justify-between">
      <div>
        <div class="flex items-center gap-2 text-xs font-mono mb-2" style="color: var(--color-info);">
          <Inbox class="h-4 w-4" />
          <span>ACTION INBOX</span>
        </div>
        <h2 class="text-xl font-bold mb-1" style="color: var(--theme-text-primary);">Nexus Updates</h2>
        <p class="text-xs max-w-xl" style="color: var(--theme-text-muted);">
          Tracking {totalLinked} linked {totalLinked === 1 ? 'mod' : 'mods'}. Updates are verified against physical file timestamps on your disk.
        </p>
      </div>

      <button
        type="button"
        onclick={checkUpdates}
        disabled={isChecking || totalLinked === 0}
        class="flex items-center gap-2 px-5 py-2 rounded font-bold text-xs transition shadow-sm disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer hover:brightness-110"
        style="background-color: var(--color-info); color: #000000;"
      >
        <RefreshCw class="h-4 w-4 {isChecking ? 'animate-spin' : ''}" />
        <span>{isChecking ? 'Triaging Updates...' : 'Check for Updates'}</span>
      </button>
    </div>

    {#if !nexusApiKey}
      <div class="mt-4 p-3 rounded-lg border flex items-center gap-3 shadow-sm" style="background-color: color-mix(in srgb, var(--color-warning) 10%, transparent); border-color: color-mix(in srgb, var(--color-warning) 30%, transparent);">
        <Key class="h-5 w-5 shrink-0" style="color: var(--color-warning);" />
        <div class="text-xs leading-relaxed flex-1" style="color: var(--theme-text-primary);">
          <strong style="color: var(--color-warning);">API Key Missing:</strong> You need to provide a Personal API Key in the Settings tab to communicate with Nexus Mods.
        </div>
        <button
          type="button"
          onclick={() => { if (onNavigateToSettings) onNavigateToSettings(); }}
          class="px-3 py-1.5 rounded border text-[10px] font-bold uppercase tracking-wider transition cursor-pointer shrink-0 hover:brightness-125"
          style="background-color: color-mix(in srgb, var(--color-warning) 15%, transparent); border-color: color-mix(in srgb, var(--color-warning) 40%, transparent); color: var(--color-warning);"
        >
          Go to Settings
        </button>
      </div>
    {/if}
  </div>

  <!-- Body -->
  <div class="flex-1 overflow-y-auto p-6">
    {#if totalLinked === 0}
      <!-- Empty State: No Links -->
      <div class="flex flex-col items-center justify-center h-full text-center space-y-4 opacity-60">
        <Globe class="h-12 w-12" style="color: var(--theme-text-muted);" />
        <div>
          <h3 class="text-sm font-bold" style="color: var(--theme-text-primary);">No Mods Linked</h3>
          <p class="text-xs mt-1 max-w-sm" style="color: var(--theme-text-muted);">
            Right-click any mod in your load order and select "Link to Nexus..." to start tracking updates.
          </p>
        </div>
      </div>
    {:else if !hasChecked && !isChecking}
      <!-- Empty State: Ready to Check -->
      <div class="flex flex-col items-center justify-center h-full text-center space-y-4 opacity-80">
        <Inbox class="h-12 w-12" style="color: var(--theme-text-muted);" />
        <div>
          <h3 class="text-sm font-bold" style="color: var(--theme-text-primary);">Inbox Ready</h3>
          <p class="text-xs mt-1 max-w-sm" style="color: var(--theme-text-muted);">
            Click "Check for Updates" to compare your local files against the Nexus Mods database.
          </p>
        </div>
      </div>
    {:else if hasChecked && inboxList.length === 0}
      <!-- Success State: Inbox Zero -->
      <div class="flex flex-col items-center justify-center h-full text-center space-y-4">
        <div class="h-16 w-16 rounded-full flex items-center justify-center" style="background-color: color-mix(in srgb, var(--color-success) 15%, transparent);">
          <CheckCircle2 class="h-8 w-8" style="color: var(--color-success);" />
        </div>
        <div>
          <h3 class="text-base font-bold" style="color: var(--theme-text-primary);">Inbox Zero</h3>
          <p class="text-xs mt-1 max-w-sm" style="color: var(--theme-text-muted);">
            All {totalLinked} linked mods are up to date with Nexus.
          </p>
        </div>
      </div>
    {:else if inboxList.length > 0}
      <!-- Action Inbox Table -->
      <div class="rounded-xl border overflow-hidden shadow-sm" style="background-color: var(--theme-card); border-color: var(--theme-border);">
        
        <!-- Table Header -->
        <div class="grid grid-cols-[1.5fr_1fr_1fr_120px_180px] gap-4 px-4 py-2.5 border-b text-[10px] font-bold uppercase tracking-wider" style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-muted);">
          <div>Mod & Anchor File</div>
          <div>Local File Date</div>
          <div>Nexus Update Date</div>
          <div>Status</div>
          <div class="text-right">Actions</div>
        </div>

        <!-- Table Body -->
        <div class="divide-y" style="border-color: var(--theme-border);">
          {#each inboxList as [modName, item] (modName)}
            {@const link = nexusLinks[modName]}
            <div class="grid grid-cols-[1.5fr_1fr_1fr_120px_180px] gap-4 px-4 py-3 items-center transition-colors hover:bg-[var(--theme-surface)]">
              
              <!-- Mod Name & Anchor -->
              <div class="min-w-0">
                <div class="font-mono text-xs font-semibold truncate" style="color: var(--theme-text-primary);" title={modName}>
                  {modName}
                </div>
                <div class="flex items-center gap-1 mt-1 opacity-70" title={item.anchor_path}>
                  <FileCode2 class="h-3 w-3 shrink-0" style="color: var(--theme-text-muted);" />
                  <span class="text-[9px] font-mono truncate" style="color: var(--theme-text-muted);">
                    {item.anchor_path ? item.anchor_path.split('\\').pop() : 'Anchor Missing'}
                  </span>
                </div>
              </div>

              <!-- Local Date -->
              <div class="flex items-center gap-1.5">
                <Clock class="h-3.5 w-3.5" style="color: var(--theme-text-muted);" />
                <span class="font-mono text-[11px]" style="color: var(--theme-text-muted);">
                  {formatEpoch(item.local_anchor_timestamp)}
                </span>
              </div>

              <!-- Nexus Date -->
              <div class="flex items-center gap-1.5">
                <Globe class="h-3.5 w-3.5" style="color: var(--color-info);" />
                <span class="font-mono text-[11px]" style="color: var(--theme-text-primary);">
                  {formatEpoch(item.nexus_timestamp)}
                </span>
              </div>

              <!-- Status -->
              <div class="flex items-center gap-1.5">
                {#if item.status === 'available'}
                  <ArrowUpCircle class="h-3.5 w-3.5" style="color: var(--color-warning);" />
                  <span class="text-[11px] font-bold" style="color: var(--color-warning);">Update Available</span>
                {:else if item.status === 'resolved'}
                  <CheckCircle2 class="h-3.5 w-3.5" style="color: var(--color-success);" />
                  <span class="text-[11px] font-medium" style="color: var(--color-success);">Resolved</span>
                {:else}
                  <AlertCircle class="h-3.5 w-3.5" style="color: var(--color-danger);" />
                  <span class="text-[11px] font-medium" style="color: var(--color-danger);">Error</span>
                {/if}
              </div>

              <!-- Actions -->
              <div class="flex items-center justify-end gap-2">
                {#if item.status === 'available'}
                  <button
                    type="button"
                    onclick={() => markAsUpToDate(modName)}
                    class="px-2 py-1 rounded border text-[10px] font-bold uppercase tracking-wider transition cursor-pointer hover:brightness-125"
                    style="background-color: color-mix(in srgb, var(--color-success) 15%, transparent); border-color: color-mix(in srgb, var(--color-success) 40%, transparent); color: var(--color-success);"
                    title="Mark as updated to clear from inbox"
                  >
                    Mark Updated
                  </button>
                {/if}

                <button
                  type="button"
                  onclick={() => openNexusPage(link.nexus_id)}
                  class="p-1.5 rounded transition cursor-pointer hover:bg-[var(--theme-bg)]"
                  style="color: var(--color-info);"
                  title="Open Nexus Page"
                >
                  <ExternalLink class="h-4 w-4" />
                </button>

                <button
                  type="button"
                  onclick={() => confirmUnlink(modName)}
                  class="p-1.5 rounded transition cursor-pointer hover:bg-[color-mix(in_srgb,var(--color-danger)_15%,transparent)]"
                  style="color: var(--color-danger);"
                  title="Unlink Mod"
                >
                  <Trash2 class="h-4 w-4" />
                </button>
              </div>

            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>