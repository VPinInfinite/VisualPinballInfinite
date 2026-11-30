<script>
  // Its versions of one kind of file: its PinUP pack, AltSound pack, color DMD, POV, settings or
  // physics. The one that plays is under the name what plays it reads; the others wait in a kept
  // folder beside it, where nothing lists or plays them, and a switch is a rename.
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import { notice } from './store.svelte.js';

  let { t, kind, onclose } = $props();

  const KINDS = {
    pupPack: { title: 'Its PinUP pack', one: 'pack', where: (n) => `The one you pick goes under the name its script asks PinUP for, ${n}. The others wait in a kept folder beside PinUP’s packs, where PinUP Popper doesn’t list them.` },
    altSound: { title: 'Its AltSound pack', one: 'pack', where: (n) => `The one you pick goes under the ROM’s name, ${n}, where PinMAME looks for it. The others wait in a kept folder beside the AltSound packs.` },
    colour: { title: 'Its color DMD', one: 'coloring', where: (n) => `The one you pick goes in the ROM’s coloring folder, ${n}, where VPX looks for it. The others wait in a kept folder beside the colorings.` },
    pov: { title: 'Its POV', one: 'file', where: (n) => `The one you pick is the file named as the table, ${n}, which VPX reads. The others wait in a kept folder beside the tables.` },
    settings: { title: 'Its settings', one: 'file', where: (n) => `The one you pick is the file named as the table, ${n}, which VPX reads. The others wait in a kept folder beside the tables.` },
    physics: { title: 'Its physics', one: 'file', where: (n) => `The one you pick is the file named as the table, ${n}, which VPX reads before it plays. The others wait in a kept folder beside the tables.` },
  };
  const k = $derived(KINDS[kind]);

  let list = $state(null);
  let problem = $state('');
  let busy = $state(false);
  let picked = $state(null);
  let asking = $state(false);

  function load() {
    invoke('versions_list', { id: t.id, kind })
      .then((v) => {
        list = v;
        picked = v.versions.find((x) => !x.playing)?.id ?? null;
      })
      .catch((e) => (problem = String(e)));
  }
  $effect(load);

  const date = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: new Date(ms).getFullYear() === new Date().getFullYear() ? undefined : 'numeric' }) : '');
  const size = (b) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
  const name = (v) => v.label || (v.had ? 'The one you had' : `Added ${date(v.added)}`);
  const files = (n) => (n === 1 ? '1 file' : `${n} files`);
  const facts = (v) => [v.from ? `From ${v.from}` : '', v.had ? `there since ${date(v.added)}` : `added ${date(v.added)}`, kind === 'pupPack' || kind === 'altSound' || kind === 'colour' ? files(v.files) : ''].filter(Boolean).join(' · ');
  const choice = $derived(list?.versions.find((v) => v.id === picked && !v.playing));

  async function play() {
    if (!choice) return;
    busy = true;
    try {
      await invoke('version_play', { id: t.id, kind, version: choice.id });
      notice(`${t.short} plays with ${name(choice)} now; the other is kept.`, { kind: 'done' });
      onclose();
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    busy = false;
  }

  async function remove() {
    if (!choice) return;
    busy = true;
    try {
      await invoke('version_remove', { id: t.id, kind, version: choice.id });
      notice(`${name(choice)} is in the Recycle Bin.`, { kind: 'done' });
      asking = false;
      list = null;
      load();
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    busy = false;
  }
</script>

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="ver-title" data-loading={list || problem ? undefined : ''}>
    <header>
      <h2 id="ver-title">{k.title}: which one plays</h2>
      <button type="button" class="btn icon ghost" aria-label="Close" onclick={onclose}><Icon name="x" /></button>
    </header>

    {#if problem}
      <p class="problem">{problem}</p>
    {:else if !list}
      <p class="soft">Looking…</p>
    {:else}
      <p class="soft">{k.where(list.name)} Switching is instant.</p>
      <div class="list" role="radiogroup" aria-label="{k.title}: its versions">
        {#each list.versions as v (v.id ?? 'playing')}
          <label class:on={v.playing} class:picked={!v.playing && v.id === picked}>
            <input type="radio" name="version" checked={v.playing ? picked === null : v.id === picked} disabled={v.playing} onchange={() => { picked = v.id; asking = false; }} />
            <span class="what">
              <b>{name(v)}{#if v.playing}<span class="now"> · plays now</span>{/if}</b>
              <span class="soft">{facts(v)}</span>
            </span>
            <span class="soft size">{size(v.bytes)}</span>
          </label>
        {/each}
      </div>
      <p class="faint">The same {k.one} added twice, file for file, is kept once.</p>
      {#if asking && choice}
        <div class="ask" role="alertdialog" aria-label="Remove {name(choice)}">
          <span>Remove {name(choice)}? It goes to the Recycle Bin, where you can bring it back.</span>
          <button type="button" class="btn small danger" disabled={busy} onclick={remove}>Remove</button>
          <button type="button" class="btn small ghost" disabled={busy} onclick={() => (asking = false)}>Keep it</button>
        </div>
      {/if}
      <footer>
        <button type="button" class="btn go" disabled={busy || !choice} onclick={play}>{choice ? `Play with ${name(choice)}` : 'Play with…'}</button>
        <button type="button" class="btn ghost" disabled={busy || !choice} onclick={() => (asking = true)}>{choice ? `Remove ${name(choice)}…` : 'Remove…'}</button>
        <span class="gap"></span>
        <button type="button" class="btn ghost" onclick={onclose}>Close</button>
      </footer>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; background: rgba(5, 7, 10, 0.6); display: flex; align-items: center; justify-content: center; padding: 20px; }
  .dialog { width: min(600px, 100%); max-height: calc(100vh - 40px); overflow: auto; padding: 20px 22px; border-radius: 16px; background: #131822; border: 1px solid var(--control-line); box-shadow: 0 30px 70px rgba(0, 0, 0, 0.6); display: flex; flex-direction: column; gap: 12px; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  h2 { margin: 0; font-size: 20px; }
  .soft { margin: 0; color: var(--muted); font-size: 13px; line-height: 1.5; }
  .faint { margin: 0; color: var(--faint); font-size: 12px; }
  .problem { margin: 0; padding: 12px; border-radius: 10px; background: #2a1820; border: 1px solid #5a2a3a; }
  .list { display: flex; flex-direction: column; gap: 8px; }
  label { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; gap: 12px; align-items: center; padding: 12px 14px; border-radius: 10px; border: 1px solid var(--card-line); background: var(--card); cursor: pointer; }
  label.on { cursor: default; }
  label.picked { border-color: var(--accent); background: var(--accent-soft, #1f2a3c); }
  input { width: 17px; height: 17px; accent-color: var(--accent); }
  .what { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .what .soft { overflow-wrap: anywhere; }
  .now { color: var(--good, #9ff0c2); font-weight: 600; }
  .size { white-space: nowrap; }
  .ask { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 12px; border-radius: 10px; background: #2a1820; border: 1px solid #5a2a3a; font-size: 13px; }
  .ask span { flex: 1 1 240px; }
  footer { display: flex; flex-wrap: wrap; gap: 8px; padding-top: 4px; }
  .gap { flex: 1; }
  .go { background: var(--accent-bg); border-color: var(--accent); }
  .danger { background: #4a1d26; border-color: #7a2c3a; }
</style>
