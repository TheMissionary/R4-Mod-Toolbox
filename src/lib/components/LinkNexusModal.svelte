<script lang="ts">
  import { tick } from 'svelte';
  import { X, Link, Check, AlertCircle } from 'lucide-svelte';

  let {
    isOpen = $bindable(false),
    modName = '',
    initialId = '',
    onConfirm,
    onCancel
  }: {
    isOpen: boolean;
    modName: string;
    initialId?: string;
    onConfirm: (nexusId: string) => void;
    onCancel: () => void;
  } = $props();

  let inputValue = $state('');
  let inputEl = $state<HTMLInputElement | null>(null);
  let errorMsg = $state<string | null>(null);

  $effect(() => {
    if (isOpen) {
      inputValue = initialId;
      errorMsg = null;
      tick().then(() => inputEl?.focus());
    }
  });

  function extractModId(input: string): string | null {
    const trimmed = input.trim();
    if (!trimmed) return null;
    
    // If the user just pasted numbers (e.g., "38729")
    if (/^\d+$/.test(trimmed)) {
      return trimmed;
    }
    
    // If the user pasted a URL, extract the ID after /mods/
    const match = trimmed.match(/\/mods\/(\d+)/);
    if (match && match[1]) {
      return match[1];
    }
    
    return null;
  }

  function handleClose() {
    isOpen = false;
    onCancel();
  }

  function handleSubmit() {
    const extractedId = extractModId(inputValue);
    if (extractedId) {
      errorMsg = null;
      onConfirm(extractedId);
      isOpen = false;
    } else {
      errorMsg = "Invalid input. Please paste a valid Nexus URL or Mod ID.";
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!isOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      handleClose();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      handleSubmit();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <div
    class="fixed inset-0 z-50 bg-black/80 backdrop-blur-xs flex items-center justify-center p-4 select-none"
    onclick={handleClose}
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
      <div class="px-5 py-3.5 border-b flex items-center justify-between shrink-0" style="background-color: var(--theme-surface); border-color: var(--theme-border);">
        <div class="flex items-center gap-2.5 min-w-0">
          <Link class="h-4 w-4 shrink-0" style="color: var(--color-info);" />
          <span class="text-xs font-bold uppercase tracking-wider truncate" style="color: var(--theme-text-primary);">
            Link to Nexus Mods
          </span>
        </div>
        <button
          type="button"
          onclick={handleClose}
          class="p-1 rounded transition cursor-pointer shrink-0 hover:bg-[var(--theme-bg)]"
          style="color: var(--theme-text-muted);"
        >
          <X class="h-4 w-4 hover:text-[var(--theme-text-primary)]" />
        </button>
      </div>

      <div class="p-5 space-y-4">
        <div class="text-xs leading-relaxed" style="color: var(--theme-text-muted);">
          Link <strong style="color: var(--theme-text-primary);">{modName}</strong> to its Nexus Mods page to enable update tracking.
        </div>
        
        <div class="space-y-2">
          <label for="nexus-url-input" class="text-xs font-semibold" style="color: var(--theme-text-primary);">Nexus URL or Mod ID</label>
          <input
            id="nexus-url-input"
            bind:this={inputEl}
            type="text"
            bind:value={inputValue}
            oninput={() => errorMsg = null}
            placeholder="e.g., https://www.nexusmods.com/cyberpunk2077/mods/38729 or just 38729"
            class="w-full px-3 py-2 border rounded text-xs focus:outline-none font-mono"
            style="background-color: var(--theme-surface); border-color: {errorMsg ? 'var(--color-danger)' : 'var(--theme-border)'}; color: var(--theme-text-primary);"
          />
          {#if errorMsg}
            <div class="flex items-center gap-1.5 text-[10px] font-semibold mt-1" style="color: var(--color-danger);">
              <AlertCircle class="h-3 w-3" />
              <span>{errorMsg}</span>
            </div>
          {/if}
        </div>
      </div>

      <div class="px-5 py-3 border-t flex items-center justify-end gap-2.5 shrink-0" style="background-color: var(--theme-surface); border-color: var(--theme-border);">
        <button
          type="button"
          onclick={handleClose}
          class="px-3.5 py-1.5 rounded text-xs transition cursor-pointer hover:bg-[var(--theme-bg)]"
          style="color: var(--theme-text-muted);"
        >
          Cancel
        </button>

        <button
          type="button"
          onclick={handleSubmit}
          disabled={!inputValue.trim()}
          class="flex items-center gap-1.5 px-4 py-1.5 rounded text-xs font-semibold transition shadow-sm cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed hover:brightness-110"
          style="background-color: var(--color-info); color: #000000;"
        >
          <Check class="h-3.5 w-3.5 stroke-[2.5]" />
          <span>Save Link</span>
        </button>
      </div>
    </div>
  </div>
{/if}
