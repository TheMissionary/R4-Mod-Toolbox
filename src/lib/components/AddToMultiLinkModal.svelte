<script lang="ts">
  import { tick } from 'svelte';
  import { X, Search, Link } from 'lucide-svelte';
  import type { MultiLinkCluster } from '$lib/types';

  let {
    isOpen = $bindable(false),
    clusters = [],
    onConfirm,
    onCancel
  }: {
    isOpen: boolean;
    clusters: MultiLinkCluster[];
    onConfirm: (clusterId: string) => void;
    onCancel: () => void;
  } = $props();

  let searchQuery = $state('');
  let inputEl = $state<HTMLInputElement | null>(null);
  let selectedIndex = $state(-1);

  let filtered = $derived(
    clusters.filter(c => c.name.toLowerCase().includes(searchQuery.toLowerCase()))
  );

  $effect(() => {
    if (isOpen) {
      searchQuery = '';
      selectedIndex = -1;
      tick().then(() => inputEl?.focus());
    }
  });

  function handleKeydown(e: KeyboardEvent) {
    if (!isOpen) return;
    
    if (e.key === 'Escape') {
      e.preventDefault();
      isOpen = false;
      onCancel();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (selectedIndex < filtered.length - 1) selectedIndex++;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (selectedIndex > -1) selectedIndex--;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (selectedIndex >= 0 && selectedIndex < filtered.length) {
        onConfirm(filtered[selectedIndex].id);
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <div
    class="fixed inset-0 z-50 bg-black/80 backdrop-blur-xs flex items-center justify-center p-4 select-none"
    onclick={() => { isOpen = false; onCancel(); }}
    role="presentation"
  >
    <div
      class="w-full max-w-md rounded-xl border shadow-2xl overflow-hidden flex flex-col"
      style="background-color: var(--theme-card); border-color: var(--theme-border);"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <div class="px-5 py-3.5 border-b flex items-center justify-between" style="background-color: var(--theme-surface); border-color: var(--theme-border);">
        <div class="flex items-center gap-2.5">
          <Link class="h-4 w-4" style="color: var(--color-info);" />
          <span class="text-xs font-bold uppercase tracking-wider" style="color: var(--theme-text-primary);">Add to Existing Link</span>
        </div>
        <button
          type="button"
          onclick={() => { isOpen = false; onCancel(); }}
          class="p-1 rounded transition cursor-pointer hover:bg-[var(--theme-bg)]"
          style="color: var(--theme-text-muted);"
        >
          <X class="h-4 w-4 hover:text-[var(--theme-text-primary)]" />
        </button>
      </div>

      <div class="p-3 border-b relative" style="background-color: color-mix(in srgb, var(--theme-surface) 50%, transparent); border-color: var(--theme-border);">
        <Search class="absolute left-5 top-1/2 -translate-y-1/2 h-4 w-4" style="color: var(--theme-text-muted);" />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={searchQuery}
          oninput={() => selectedIndex = -1}
          placeholder="Search clusters..."
          aria-label="Search clusters"
          class="w-full pl-9 pr-3 py-2 border rounded text-xs focus:outline-none font-sans"
          style="background-color: var(--theme-surface); border-color: var(--theme-border); color: var(--theme-text-primary);"
        />
      </div>

      <div class="max-h-64 overflow-y-auto p-2 space-y-1">
        {#each filtered as cluster, i}
          <button
            type="button"
            onclick={() => onConfirm(cluster.id)}
            class="w-full text-left px-3 py-2 rounded text-xs font-medium transition flex items-center justify-between gap-2.5 cursor-pointer border"
            style="color: var(--theme-text-primary); border-color: {i === selectedIndex ? 'var(--theme-border)' : 'transparent'}; background-color: {i === selectedIndex ? 'var(--theme-surface)' : 'transparent'};"
          >
            <div class="flex items-center gap-2.5 truncate">
              <Link class="h-3.5 w-3.5 shrink-0" style="color: var(--color-info);" />
              <span class="truncate font-bold">{cluster.name}</span>
            </div>
            <span class="text-[10px] font-mono shrink-0" style="color: var(--theme-text-muted);">
              {cluster.members.length} mods
            </span>
          </button>
        {/each}

        {#if filtered.length === 0}
          <div class="p-4 text-center text-xs" style="color: var(--theme-text-muted);">
            No clusters match your search.
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
