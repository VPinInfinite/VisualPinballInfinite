<script>
  // The settings pages' "For": every table, or one table alone — its own settings, kept in its own
  // settings file beside it, which VPX reads over every table's (`app.settingsTable`). A list to
  // search, of VPX's tables: a Future Pinball table plays with Future Pinball's own settings.
  import Icon from './Icon.svelte';
  import { app } from './store.svelte.js';

  // `table`: the one chosen, or none; `locked`: changes not saved yet, which a switch would lose
  let { table = null, locked = false } = $props();

  let open = $state(false);
  let query = $state('');
  let at = $state(0);
  let scope = $state(null);
  let input = $state(null);

  // each table by its name, its maker and year beside it, and its file where several share a name
  const tables = $derived.by(() => {
    const vpx = app.tables.filter((t) => t.format === 'vpx');
    const count = new Map();
    for (const t of vpx) count.set(t.name.toLowerCase(), (count.get(t.name.toLowerCase()) || 0) + 1);
    return vpx
      .map((t) => ({
        id: t.id,
        name: t.name,
        also: [t.maker, t.year].filter(Boolean).join(' '),
        file: count.get(t.name.toLowerCase()) > 1 ? t.file : '',
        find: `${t.name} ${t.short} ${t.file} ${t.maker ?? ''} ${t.year ?? ''}`.toLowerCase(),
      }))
      .sort((a, b) => a.name.localeCompare(b.name) || a.file.localeCompare(b.file));
  });
  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return words.length ? tables.filter((t) => words.every((w) => t.find.includes(w))) : tables;
  });
  // every table first, then the tables found
  const rows = $derived([{ id: null, name: 'All tables', also: 'Your usual settings', file: '' }, ...shown]);

  function show() {
    if (locked) return;
    query = '';
    at = Math.max(0, rows.findIndex((r) => r.id === (table?.id ?? null)));
    open = true;
    queueMicrotask(() => {
      input?.focus();
      near();
    });
  }
  function pick(id) {
    open = false;
    app.settingsTable = id;
  }
  // the row in reach of the keys kept in sight
  function near() {
    queueMicrotask(() => scope?.querySelector('[data-at="true"]')?.scrollIntoView({ block: 'nearest' }));
  }
  function keys(e) {
    if (e.key === 'Escape') {
      open = false;
      e.stopPropagation();
    } else if (e.key === 'ArrowDown') {
      at = Math.min(rows.length - 1, at + 1);
      e.preventDefault();
      near();
    } else if (e.key === 'ArrowUp') {
      at = Math.max(0, at - 1);
      e.preventDefault();
      near();
    } else if (e.key === 'Enter' && rows[at]) {
      e.preventDefault();
      pick(rows[at].id);
    }
  }
  // a click anywhere else closes the list
  $effect(() => {
    if (!open) return;
    const away = (e) => {
      if (scope && !scope.contains(e.target)) open = false;
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  });
</script>

<div class="scope" bind:this={scope}>
  <span class="for">For</span>
  <button
    type="button"
    class="pick"
    class:one={!!table}
    aria-haspopup="listbox"
    aria-expanded={open}
    disabled={locked}
    title={locked ? 'Save or undo your changes first' : 'Every table, or one table alone'}
    onclick={() => (open ? (open = false) : show())}
  >
    <span class="chosen">{table ? table.short : 'All tables'}</span><Icon name="chevD" size={16} />
  </button>
  {#if open}
    <div class="pop">
      <input bind:this={input} class="select find" type="search" placeholder="Find a table" bind:value={query} oninput={() => (at = shown.length ? 1 : 0)} onkeydown={keys} aria-label="Find a table" />
      <div class="list" role="listbox" aria-label="Tables">
        {#each rows as r, i (r.id ?? '')}
          <button type="button" role="option" class:all={r.id === null} aria-selected={(table?.id ?? null) === r.id} data-at={i === at} onclick={() => pick(r.id)} onpointermove={() => (at = i)}>
            <span class="n">{r.name}</span>
            {#if r.also || r.file}<span class="a">{[r.also, r.file].filter(Boolean).join(' · ')}</span>{/if}
          </button>
        {/each}
        {#if query && !shown.length}<p class="none">No table found by that name.</p>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .scope { position: relative; display: inline-flex; align-items: center; gap: 10px; margin-top: 14px; }
  .for { font-size: 13px; color: var(--muted); }
  .pick {
    display: inline-flex; align-items: center; gap: 8px; height: 34px; max-width: 420px; padding: 0 10px 0 12px;
    border: 1px solid var(--control-line); border-radius: 8px; background: var(--control); color: var(--fg); font-size: 14px;
  }
  .pick:hover:not(:disabled) { background: var(--hover); }
  .pick:disabled { opacity: 0.6; }
  .pick.one { border-color: var(--accent); background: var(--accent-bg); color: #fff; }
  .chosen { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pop {
    position: absolute; z-index: 40; top: calc(100% + 6px); left: 34px; width: min(440px, 80vw);
    display: flex; flex-direction: column; gap: 8px; padding: 10px;
    background: var(--side); border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 18px 40px rgba(0, 0, 0, 0.5);
  }
  .find { width: 100%; box-sizing: border-box; }
  .list { max-height: 380px; overflow-y: auto; display: flex; flex-direction: column; gap: 1px; }
  .list button {
    display: flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 7px 10px; border: 0; border-radius: 7px;
    background: transparent; color: var(--fg-soft); text-align: left;
  }
  .list button[data-at='true'] { background: var(--hover); }
  .list button[aria-selected='true'] { color: #fff; }
  .list button[aria-selected='true'] .n::after { content: ' ✓'; color: var(--accent); }
  .list button.all { border-bottom: 1px solid var(--line-soft); border-radius: 7px 7px 0 0; margin-bottom: 4px; }
  .n { font-size: 14px; }
  .a { font-size: 12px; color: var(--faint); }
  .none { margin: 6px 10px; color: var(--faint); font-size: 13px; }
</style>
