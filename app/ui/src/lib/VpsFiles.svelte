<script>
  // Every file VPS lists for a game, kind by kind — table releases, backglasses, ROMs, packs and the
  // rest — each kind opened or closed, each saying the site it's got from, a file's Get opening its
  // page in the browser (`site`: the VPS browser's site chosen, its files first, Get opening the
  // link there where a file has one): on a table's
  // page ("More on VPS") and in the drop window's "See them". `mine`: what the user's own release is
  // called (Yours, Dropped); `onget`, where a file's page opens instead (the VPS browser's panel).
  // One of Pinball FX's tables is added to the library rather than got: Steam starts it by its
  // number, nothing to download.
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import { notice, openLink, openTable } from './store.svelte.js';

  let { kinds, open = $bindable({}), mine = 'Yours', onget = openLink, site = null } = $props();

  // the link a file's Get opens: its first on `site`, where it has one, else its first
  const at = (f) => Math.max(0, site ? (f.linkSites || []).indexOf(site) : 0);
  // that link's site in words: VPUniverse and the like by name, else its address's host
  function siteSaid(f) {
    const s = f.linkSites?.[at(f)];
    if (!s || s !== 'other') return s || '';
    try {
      return new URL(f.links[at(f)]).hostname.replace(/^www\./, '');
    } catch {
      return '';
    }
  }
  // the files with a link on `site` first, the rest as they came
  const onSite = (f) => (f.linkSites || []).includes(site);
  const ordered = (files) => (site ? [...files].sort((a, b) => Number(onSite(b)) - Number(onSite(a))) : files);

  // Pinball FX's tables added from here, by their VPS file: their tables' IDs
  let added = $state({});
  async function addFx(f) {
    try {
      const id = await invoke('fx_add', { file: f.id });
      added = { ...added, [f.id]: id };
      notice(`Pinball FX’s table ${f.fx} is in your library: PLAY starts it through Steam.`, { kind: 'done', action: { label: 'Open it', run: () => openTable(id) } });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  const date = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : '');
</script>

<div class="kinds">
  {#each kinds as k (k.kind)}
    <div class="vkind" id="vps-{k.kind}">
      <button type="button" class="vhead" aria-expanded={!!open[k.kind]} onclick={() => (open = { ...open, [k.kind]: !open[k.kind] })}>
        <Icon name={open[k.kind] ? 'chevD' : 'chevR'} size={15} />
        <span class="vlabel">{k.label}</span>
        <span class="vcount">{k.files.length}</span>
      </button>
      {#if open[k.kind]}
        <div class="vfiles">
          {#each ordered(k.files) as f (f.id)}
            <div class="vfile" class:this={f.thisOne}>
              {#if f.picture}<img src={f.picture} alt="" loading="lazy" class={k.kind === 'tables' ? 'tall' : 'wide'} />{/if}
              <div class="vtext">
                <div class="vtitle">
                  {f.fx ? `Pinball FX’s table ${f.fx}` : f.version ? (k.kind === 'roms' ? f.version : `Version ${f.version}`) : 'No version given'}{f.format && k.kind === 'tables' && f.format !== 'VPX' ? ` · ${f.format}` : f.format && k.kind !== 'tables' ? ` · ${f.format}` : ''}
                  {#if f.thisOne}<span class="yours">{mine}</span>{/if}
                </div>
                <div class="vsub">{[f.authors.join(', '), siteSaid(f) ? `from ${siteSaid(f)}` : '', f.added ? `on VPS since ${date(f.added)}` : ''].filter(Boolean).join(' · ')}</div>
                {#if f.comment}<div class="vsub">{f.comment}</div>{/if}
                {#if f.features.length}<div class="vtags">{#each f.features as x (x)}<span class="tag">{x}</span>{/each}</div>{/if}
              </div>
              {#if f.fx}
                {#if f.inLibrary || added[f.id]}
                  <button type="button" class="btn small ghost" title="Its page in your library" onclick={() => openTable(f.inLibrary || added[f.id])}><Icon name="check" size={14} />In your library</button>
                {:else}
                  <button type="button" class="btn small" title="Pinball FX’s table {f.fx}, added to your library and played through Steam: add the tables you own" onclick={() => addFx(f)}><Icon name="plus" size={14} />Add to my library</button>
                {/if}
              {:else if f.links.length}
                <button type="button" class="btn small" title={f.links[at(f)]} onclick={() => onget(f.links[at(f)])}><Icon name="ext" size={14} />Get</button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .kinds { overflow-y: auto; margin: 0 -8px; padding: 0 8px; display: flex; flex-direction: column; gap: 4px; }
  .vhead { display: flex; align-items: center; gap: 8px; width: 100%; padding: 8px 6px; border: 0; border-radius: 8px; background: transparent; text-align: left; font-weight: 600; }
  .vhead:hover { background: var(--hover); }
  .vlabel { flex: 1; }
  .vcount { color: var(--faint); font-size: 12px; font-weight: 400; }
  .vfiles { display: flex; flex-direction: column; gap: 6px; padding: 4px 0 10px 22px; }
  .vfile { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 10px; background: #161c27; border: 1px solid #222a3a; }
  .vfile.this { border-color: #2f6b4d; background: #142019; }
  .vfile img { flex: 0 0 auto; border-radius: 6px; object-fit: cover; background: var(--picture-bg); }
  .vfile img.tall { width: 40px; height: 70px; }
  .vfile img.wide { width: 80px; height: 60px; }
  .vtext { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .vtitle { font-weight: 600; font-size: 13px; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .yours { padding: 1px 6px; border-radius: 5px; background: #1f4a33; color: var(--good); font-size: 11px; font-weight: 700; }
  .vsub { color: var(--faint); font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
  .vtags { display: flex; flex-wrap: wrap; gap: 4px; }
  .tag { padding: 1px 6px; border-radius: 5px; background: var(--tag-bg); color: var(--tag-fg); font-size: 10px; font-weight: 600; }
</style>
