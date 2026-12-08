<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { loadConfigFromDisk } from '$lib/theme';
  import type { NexusLink } from '$lib/types';
  import { 
    RefreshCw, Globe, CheckCircle2, AlertCircle, Trash2, 
    ExternalLink, Key, ArrowUpCircle, Info 
  } from 'lucide-svelte';
  import DialogModal from '$lib/components/DialogModal.svelte';

  let nexusLinks = $state<Record<string, NexusLink>>({});
  let apiKey = $state('');
  let isChecking = $state(false);
  
  type UpdateStatus = 'idle' | 'checking' | 'available' | 'up_to_date' | 'error';
  
  let updateResults = $state<Record<string, { status: UpdateStatus, latest?: number }>>({});

  let dialogState = $state<{
    isOpen: boolean; title: string; message: string; mode: 'prompt' | 'confirm';
    confirmText: string; isDanger: boolean; onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', mode: 'confirm', confirmText: 'OK', isDanger: false, onConfirm: () => {} });

  onMount(async () => {
    await loadData();
  });

  async function loadData() {
    try {
      const config = await loadConfigFromDisk();
      apiKey = config.nexusApiKey || '';
      nexusLinks = await invoke<Record<string, NexusLink>>('load_nexus_links');
      
      // Initialize status map
      const newResults: Record<string, { status: UpdateStatus, latest?: number }> = {};
      for (const modName of Object.keys(nexusLinks)) {
        newResults[modName] = updateResults[modName] || { status: 'idle' };
      }
      updateResults = newResults;
    } catch (err) {
      console.error('Failed to load update tracker data:', err);
    }
  }

  async function checkUpdates() {
    if (!apiKey) {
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

    const modNames = Object.keys(nexusLinks);
    if (modNames.length === 0) return;

    isChecking = true;
    
    // Set all to checking
    for (const name of modNames) {
      updateResults[name] = { ...updateResults[name], status: 'checking' };
    }
    updateResults = { ...updateResults };

    try {
      // Extract unique Nexus IDs
      const uniqueIds = Array.from(new Set(modNames.map(name => nexusLinks[name].nexus_id)));
      
      const results = await invoke<Record<string, number>>('check_nexus_updates', { 
        apiKey, 
        modIds: uniqueIds 
      });

      for (const name of modNames) {
        const link = nexusLinks[name];
        const latestTimestamp = results[link.nexus_id];
        
        if (latestTimestamp) {
          if (latestTimestamp > link.baseline_timestamp) {
            updateResults[name] = { status: 'available', latest: latestTimestamp };
          } else {
            updateResults[name] = { status: 'up_to_date', latest: latestTimestamp };
          }
        } else {
          updateResults[name] = { status: 'error' };
        }
      }
    } catch (err) {
      console.error('Failed to check updates:', err);
      for (const name of modNames) {
        updateResults[name] = { status: 'error' };
      }
    } finally {
      updateResults = { ...updateResults };
      isChecking = false;
    }
  }

  async function markAsUpToDate(modName: string) {
    const result = updateResults[modName];
    if (!result || !result.latest) return;

    try {
      nexusLinks[modName].baseline_timestamp = result.latest;
      await invoke('save_nexus_links', { links: nexusLinks });
      nexusLinks = { ...nexusLinks };
      updateResults[modName] = { status: 'up_to_date', latest: result.latest };
      updateResults = { ...updateResults };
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
          delete updateResults[modName];
          updateResults = { ...updateResults };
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

  let linkedModsList = $derived(Object.entries(nexusLinks).sort((a, b) => a[0].localeCompare(b[0])));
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
          <Globe class="h-4 w-4" />
          <span>NEXUS UPDATE TRACKER</span>
        </div>
        <h2 class="text-xl font-bold mb-1" style="color: var(--theme-text-primary);">Mod Updates</h2>
        <p class="text-xs max-w-xl" style="color: var(--theme-text-muted);">
          Track updates for your linked mods via the Nexus Mods API.
        </p>
      </div>

      <button
        type="button"
        onclick={checkUpdates}
        disabled={isChecking || linkedModsList.length === 0}
        class="flex items-center gap-2 px-5 py-2 rounded font-bold text-xs transition shadow-sm disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer hover:brightness-110"
        style="background-color: var(--color-info); color: #000000;"
      >
        <RefreshCw class="h-4 w-4 {isChecking ? 'animate-spin' : ''}" />
        <span>{isChecking ? 'Checking Nexus...' : 'Check for Updates'}</span>
      </button>
    </div>

    {#if !apiKey}
      <div class="mt-4 p-3 rounded-lg border flex items-start gap-3 shadow-sm" style="background-color: color-mix(in srgb, var(--color-warning) 10%, transparent); border-color: color-mix(in srgb, var(--color-warning) 30%, transparent);">
        <Key class="h-5 w-5 shrink-0 mt-0.5" style="color: var(--color-warning);" />
        <div class="text-xs leading-relaxed" style="color: var(--theme-text-primary);">
          <strong style="color: var(--color-warning);">API Key Missing:</strong> You need to provide a Personal API Key in the Settings tab to communicate with Nexus Mods.
        </div>
      </div>
    {/if}
  </div>

  <!-- List -->
  <div class="flex-1 overflow-y-auto p-6">
    {#if linkedModsList.length === 0}
      <div class="flex flex-col items-center justify-center h-full text-center space-y-4 opacity-60">
        <Globe class="h-12 w-12" style="color: var(--theme-text-muted);" />
        <div>
          <h3 class="text-sm font-bold" style="color: var(--theme-text-primary);">No Mods Linked</h3>
          <p class="text-xs mt-1 max-w-sm" style="color: var(--theme-text-muted);">
            Right-click any mod in your load order and select "Link to Nexus..." to start tracking updates.
          </p>
        </div>
      </div>
    {:else}
      <div class="rounded-xl border overflow-hidden shadow-sm" style="background-color: var(--theme-card); border-color: var(--theme-border);">
        
        <!-- Table Header -->
        <div class="grid grid-cols-[1fr_120px_140px_180px] gap-4 px-4 py-2.5 border-b text-[10px] font-bold uppercase tracking-wider" style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-muted);">
          <div>Mod Name</div>
          <div>Nexus ID</div>
          <div>Status</div>
          <div class="text-right">Actions</div>
        </div>

        <!-- Table Body -->
        <div class="divide-y" style="border-color: var(--theme-border);">
          {#each linkedModsList as [modName, link] (modName)}
            {@const status = updateResults[modName]?.status || 'idle'}
            <div class="grid grid-cols-[1fr_120px_140px_180px] gap-4 px-4 py-3 items-center transition-colors hover:bg-[var(--theme-surface)]">
              
              <!-- Mod Name -->
              <div class="font-mono text-xs truncate font-semibold" style="color: var(--theme-text-primary);" title={modName}>
                {modName}
              </div>

              <!-- Nexus ID -->
              <div class="font-mono text-xs" style="color: var(--theme-text-muted);">
                {link.nexus_id}
              </div>

              <!-- Status -->
              <div class="flex items-center gap-1.5">
                {#if status === 'idle'}
                  <div class="h-2 w-2 rounded-full" style="background-color: var(--theme-text-muted);"></div>
                  <span class="text-[11px] font-medium" style="color: var(--theme-text-muted);">Not Checked</span>
                {:else if status === 'checking'}
                  <RefreshCw class="h-3.5 w-3.5 animate-spin" style="color: var(--color-info);" />
                  <span class="text-[11px] font-medium" style="color: var(--color-info);">Checking...</span>
                {:else if status === 'up_to_date'}
                  <CheckCircle2 class="h-3.5 w-3.5" style="color: var(--color-success);" />
                  <span class="text-[11px] font-medium" style="color: var(--color-success);">Up to Date</span>
                {:else if status === 'available'}
                  <ArrowUpCircle class="h-3.5 w-3.5" style="color: var(--color-warning);" />
                  <span class="text-[11px] font-bold" style="color: var(--color-warning);">Update Available</span>
                {:else if status === 'error'}
                  <AlertCircle class="h-3.5 w-3.5" style="color: var(--color-danger);" />
                  <span class="text-[11px] font-medium" style="color: var(--color-danger);">Check Failed</span>
                {/if}
              </div>

              <!-- Actions -->
              <div class="flex items-center justify-end gap-2">
                {#if status === 'available'}
                  <button
                    type="button"
                    onclick={() => markAsUpToDate(modName)}
                    class="px-2 py-1 rounded border text-[10px] font-bold uppercase tracking-wider transition cursor-pointer hover:brightness-125"
                    style="background-color: color-mix(in srgb, var(--color-success) 15%, transparent); border-color: color-mix(in srgb, var(--color-success) 40%, transparent); color: var(--color-success);"
                    title="Mark as updated to clear the notification"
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
