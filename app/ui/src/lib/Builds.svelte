<script>
  // A table's builds, at the top of What it holds: where the library shows a table with more than
  // one table file once (Settings › Library), a tab for each of its table files — picking one opens
  // its page, which follows it: its files, what PLAY plays, its plays and its achievements — the
  // one picked chosen as the table's main build (its tile shows and plays it, whichever was played
  // last), or taken out ("Not this table"), copied into a build of its own ("Duplicate it"),
  // removed (a tab's right-click: the Remove window for that table file), and a table file put in
  // by hand ("Add a build…"); and the one it plays in VR in its tile's build's place (In VR, play,
  // at the right of the tabs), each tab tagged VR where its file is made for VR alone, VR + screens
  // where for both.
  // Above them, in either view, a table file that looks like this one saved twice: which to keep.
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import { app, buildsOf, buildLabel, combined, notice, openTable, problems, shownBuild, tableById, versionOrder } from './store.svelte.js';

  let { t } = $props();

  // newest first, as their versions read; a tab's place never moves with the one picked
  const builds = $derived(
    [...buildsOf(t)].sort((a, b) => versionOrder(b.ownVersion || b.version, a.ownVersion || a.version) || b.added - a.added || a.file.localeCompare(b.file)),
  );
  const many = $derived(combined() && builds.length > 1);
  const lastPlayed = $derived(builds.reduce((best, b) => ((b.played?.last || 0) > (best?.played?.last || 0) ? b : best), null));

  // the build it plays in VR: the one chosen, else, where the build its tile plays is made for the
  // screens alone, the first by name made for VR alone, else the tile's own
  const MADE = { vr: 'VR', hybrid: 'VR + screens' };
  const shown = $derived(shownBuild(builds));
  const vrChosen = $derived(builds.find((b) => b.vrBuild) ?? null);
  const vrAuto = $derived(shown?.madeFor === 'screens' ? ([...builds].filter((b) => b.madeFor === 'vr').sort((a, b) => a.file.toLowerCase().localeCompare(b.file.toLowerCase()))[0] ?? null) : null);
  const inVr = $derived(vrChosen ?? vrAuto ?? shown);
  function setVr(id) {
    call('build_vr', id ? { id, on: true } : { id: t.id, on: false });
  }

  // what plays this build: Settings › Library's VPX, or VPX 10.8.0 beside it, chosen for this table
  // file alone; or SPIKE 2 VPX, for a build it has prepared — or one made with the user's Stern
  // card from this one, offered where SPIKE 2 VPX is on the PC and its own maps prepare the table. A Future
  // Pinball table plays in Future Pinball alone.
  const hasOlder = $derived(app.vpxInstalled.some((v) => v.line === '10.8.0') && app.vpxInstalled.some((v) => v.addons));
  const newerLine = $derived(app.vpxInstalled.find((v) => v.addons)?.line ?? app.vpxMadeForLine);
  const ownPlayer = $derived(t.format === 'vpx' && !t.waiting);
  // one of Pinball FX's tables: the game mode it starts in, Zen's own (`library::pinball_fx::MODES`)
  const FX_MODES = [['Classic', 'Classic'], ['Pro', 'Pro'], ['Practice', 'Practice'], ['Hotseat_2', 'Hotseat, 2 players'], ['Hotseat_3', 'Hotseat, 3 players'], ['Hotseat_4', 'Hotseat, 4 players'], ['Challenge_BallLimited', 'Challenge: one ball'], ['Challenge_TimeLimited', 'Challenge: against the clock'], ['Challenge_DistanceLimited', 'Challenge: the ball’s distance'], ['Challenge_FlipLimited', 'Challenge: flips counted']];
  function fxMode(mode) {
    invoke('fx_set_mode', { id: t.id, mode }).catch((e) => notice(String(e), { kind: 'problem' }));
  }
  // SPIKE 2 VPX as it is, for this build: from its 1.0 offered for a table made for VPMU, which it
  // pairs with the player's card; before, where its own maps prepare this table for a Stern game's card
  let s2 = $state(null);
  $effect(() => {
    const id = t.id;
    s2 = null;
    if (t.format === 'vpx') invoke('spike2_state', { id }).then((s) => t.id === id && (s2 = s)).catch(() => {});
  });
  const offerSpike2 = $derived(!t.spike2 && !!s2?.folder && (s2.vpmu ? !!t.vpmu : !!s2?.fits?.length));
  // made again after a choice that makes another build, so it shows what plays this one again
  let withKey = $state(0);
  async function playWith(value) {
    if (value === 'spike2') {
      withKey++;
      // a table made for VPMU: through SPIKE 2 VPX at once where it's paired there, else paired first
      if (t.vpmu) {
        try {
          if (await invoke('spike2_through', { id: t.id, on: true })) {
            notice(`${buildLabel(t)} plays through SPIKE 2 VPX from now on${s2?.card ? `, with ${s2.card}` : ''}.`, { kind: 'done' });
            return;
          }
        } catch (e) {
          notice(String(e), { kind: 'problem' });
          return;
        }
      }
      await withCard();
      return;
    }
    // back to VPX from SPIKE 2 VPX
    if (t.throughSpike2) {
      try {
        await invoke('spike2_through', { id: t.id, on: false });
      } catch (e) {
        notice(String(e), { kind: 'problem' });
        return;
      }
      if (!value) {
        withKey++;
        notice(`${buildLabel(t)} plays in VPX again, its machine in VPMU.`, { kind: 'done' });
        return;
      }
    }
    const line = value || null;
    call('set_play_with', { id: t.id, line }, () =>
      notice(line ? `${buildLabel(t)} plays with VPX ${line} from now on. Its achievements count once each game is over, as VPX ${line} takes no add-ons.` : `${buildLabel(t)} plays with the VPX Settings › Library chooses again.`, { kind: 'done' }),
    );
  }
  // the user's Stern card, chosen in Windows' picker and imported by SPIKE 2 VPX: this build
  // prepared with it (a build of its own), or another card for a build it has prepared
  async function withCard() {
    try {
      const began = await invoke('spike2_prepare', { id: t.id });
      if (began) notice(t.spike2 || (t.throughSpike2 && s2?.card) ? `Changing ${t.short}’s Stern card in SPIKE 2 VPX: the tasks list shows how it’s going.` : t.vpmu ? `Pairing ${t.short} with its game in SPIKE 2 VPX: the tasks list shows how it’s going. It plays through SPIKE 2 VPX once it’s done.` : `Preparing ${t.short} with your Stern card in SPIKE 2 VPX: the tasks list shows how it’s going. The copy it makes becomes a build of its own.`, { kind: 'info' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // a build copied, from its tab's right-click: to play it with another VPX than the first
  let menu = $state(null);
  function openMenu(e, b) {
    e.preventDefault();
    menu = { x: e.clientX, y: e.clientY, b };
  }
  async function duplicate(b) {
    menu = null;
    try {
      const path = await invoke('build_duplicate', { id: b.id });
      notice(`A copy of ${buildLabel(b)} is a build of its own now: ${path.split('\\').pop()}.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // a table file put in by hand: the library's others, by name
  let adding = $state(false);
  let addId = $state('');
  const others = $derived(adding ? app.tables.filter((x) => x.group !== t.group && x.format !== 'fx').sort((a, b) => a.name.localeCompare(b.name) || a.file.localeCompare(b.file)) : []);

  // the same build twice, asked about until kept or answered (Not now: until the app starts again)
  const twin = $derived(t.twin ? tableById(t.twin) : null);
  let notNow = $state(new Set());
  const asking = $derived(twin && !notNow.has([t.id, twin.id].sort().join('|')));
  // the one to keep: the one played (most), else the one named without a copy's mark
  const copyMark = /(\s*\(\d{1,3}\)|\s*-\s*copy(\s*\(\d+\))?|\s+copy)$/i;
  const keep = $derived.by(() => {
    if (!twin) return null;
    const plays = (x) => x.played?.count || 0;
    if (plays(t) !== plays(twin)) return plays(t) > plays(twin) ? t : twin;
    if (copyMark.test(t.file) !== copyMark.test(twin.file)) return copyMark.test(t.file) ? twin : t;
    return (t.played?.last || 0) >= (twin.played?.last || 0) ? t : twin;
  });
  const drop = $derived(keep && twin ? (keep.id === t.id ? twin : t) : null);

  const size = (b) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`);
  const day = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { month: 'long', day: 'numeric', year: 'numeric' }) : '—');
  const plays = (b) => (b.played?.count ? `${b.played.count === 1 ? 'Once' : `${b.played.count} times`}, last on ${day(b.played.last)}` : 'Never');

  async function call(cmd, args, done) {
    try {
      await invoke(cmd, args);
      if (done) done();
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  function apart() {
    const id = t.id;
    const name = buildLabel(t);
    call('build_apart', { id, apart: true }, () =>
      notice(`${name} is a table of its own now.`, { kind: 'done', action: { label: 'Undo', run: () => call('build_apart', { id, apart: false }) } }),
    );
  }

  function add() {
    if (!addId) return;
    const id = addId;
    call('build_add', { id, to: t.id }, () => {
      adding = false;
      addId = '';
      notice(`${tableById(id)?.file ?? 'The table file'} is a build of ${t.short} now.`, { kind: 'done' });
    });
  }
</script>

{#if asking}
  <div class="twice" role="group" aria-label="This table file is here twice">
    <div class="head"><Icon name="alert" size={17} width={2.4} />{t.short} is here twice</div>
    <p>{twin.file} looks like this table file saved again: the same name but for a copy’s mark{t.rom ? `, the same ROM (${t.rom})` : ''}. The app can’t tell what changed inside, so it asks which to keep.</p>
    <div class="cmp">
      <table>
        <thead><tr><th></th><th>{t.file}</th><th>{twin.file}</th></tr></thead>
        <tbody>
          <tr><td>Size</td><td>{size(t.size)}</td><td>{size(twin.size)}</td></tr>
          <tr><td>File date</td><td>{day(t.changed)}</td><td>{day(twin.changed)}</td></tr>
          <tr><td>Your plays</td><td>{plays(t)}</td><td>{plays(twin)}</td></tr>
        </tbody>
      </table>
    </div>
    <div class="actions">
      <button type="button" class="btn small primary" onclick={() => (app.removing = drop)}>Keep {keep.played?.count ? 'the one you’ve played' : keep.id === t.id ? 'this one' : 'the other one'}</button>
      <button type="button" class="btn small" onclick={() => call('builds_keep_both', { id: t.id })}>Keep both as builds</button>
      <button type="button" class="btn small ghost" onclick={() => (notNow = new Set([...notNow, [t.id, twin.id].sort().join('|')]))}>Not now</button>
    </div>
    <p class="soft">Keeping {keep.file} opens the window to remove {drop.file}: its table file, its backglass and its settings file go to the Recycle Bin, ticked as you choose there.</p>
  </div>
{/if}

{#if many || (combined() && adding)}
  <div class="tabsrow">
    <div class="tabs" role="tablist" aria-label="Its builds">
      {#each builds as b (b.id)}
        <button type="button" role="tab" class="tab" aria-selected={b.id === t.id} onclick={() => b.id !== t.id && openTable(b.id)} oncontextmenu={(e) => openMenu(e, b)}>
          <b>{#if b.mainBuild}<Icon name="star" size={13} fill />{/if}{buildLabel(b)}{#if MADE[b.madeFor]}<span class="made">{MADE[b.madeFor]}</span>{/if}{#if problems(b).length}<span class="needs" title={problems(b).map((p) => p.text).join('\n')}><Icon name="alert" size={13} width={2.4} /></span>{/if}</b>
          <small>{[b.rom, lastPlayed?.id === b.id ? 'played last' : '', b.mainBuild ? 'main build' : '', inVr && inVr.id === b.id && inVr.id !== shown?.id ? 'plays in VR' : ''].filter(Boolean).join(' · ') || b.file}</small>
        </button>
      {/each}
      <button type="button" class="tab add" aria-expanded={adding} onclick={() => (adding = !adding)}><Icon name="plus" size={14} />Add a build…</button>
    </div>
    {#if many}
      <!-- the build it plays in VR: one choice for the table, across its builds -->
      <div class="vr" title={inVr && inVr.id !== shown?.id ? `In VR, it plays in place of ${buildLabel(shown)}, the build its tile plays. A build you open on its own tab plays itself.` : 'In VR, it plays the build its tile plays, as on the screens.'}>
        <label for="builds-in-vr">In VR, play</label>
        <select id="builds-in-vr" class="select" value={vrChosen?.id ?? ''} onchange={(e) => setVr(e.currentTarget.value)}>
          <option value="">Automatic: {buildLabel(vrAuto ?? shown)}{vrAuto ? ', its VR edition' : ''}</option>
          {#each builds as b (b.id)}<option value={b.id}>{buildLabel(b)}{MADE[b.madeFor] ? ` (${MADE[b.madeFor]})` : ''}</option>{/each}
        </select>
      </div>
    {/if}
  </div>
  <div class="this">
    <span class="soft">{t.file}</span>
    {#if many}
      <button type="button" class="btn small ghost" aria-pressed={t.mainBuild} title="Its tile shows and plays this build, whichever you played last" onclick={() => call('build_main', { id: t.id, on: !t.mainBuild })}><Icon name="star" size={14} fill={t.mainBuild} />{t.mainBuild ? 'Its main build' : 'Make it the main build'}</button>
      <button type="button" class="btn small ghost" title="Show this table file as a table of its own" onclick={apart}>Not this table</button>
      {#if ownPlayer && !t.spike2}<button type="button" class="btn small ghost" title="A copy of this build's table file, a build of its own: to play it with another VPX" onclick={() => duplicate(t)}><Icon name="layers" size={14} />Duplicate it</button>{/if}
    {/if}
  </div>
{:else if combined()}
  <div class="this solo">
    <button type="button" class="btn small ghost" aria-expanded={adding} onclick={() => (adding = !adding)}><Icon name="plus" size={14} />Add a build…</button>
    {#if ownPlayer && !t.spike2}<button type="button" class="btn small ghost" title="A copy of this table file, a build of its own: to play it with another VPX" onclick={() => duplicate(t)}><Icon name="layers" size={14} />Duplicate it</button>{/if}
  </div>
{/if}

{#if t.format === 'fx' && t.fx}
  <!-- one of Pinball FX's tables: Steam starts it by its number, in the game mode chosen here -->
  <div class="with">
    <label for="fx-mode">Its game mode</label>
    <select id="fx-mode" class="select" value={t.fx.mode} onchange={(e) => fxMode(e.currentTarget.value)}>
      {#each FX_MODES as [value, label] (value)}<option {value}>{label}</option>{/each}
    </select>
    <span class="soft">Pinball FX’s table {t.fx.number}, started through Steam. A table without that mode starts in its own.</span>
  </div>
{/if}

{#if ownPlayer}
  <!-- what plays this build: its own choice, each build's -->
  <div class="with">
    <label for="play-with">Play this table with</label>
    {#key withKey}
      <select id="play-with" class="select" value={t.spike2 || t.throughSpike2 ? 'spike2' : (t.playWith ?? '')} disabled={t.spike2} onchange={(e) => playWith(e.currentTarget.value)}>
        {#if t.spike2}
          <option value="spike2">SPIKE 2 VPX</option>
        {:else}
          <option value="">VPX {newerLine}</option>
          <!-- VPMU runs in VPX 10.9 and newer alone -->
          {#if (!t.vpmu && hasOlder && !app.vpxOlder) || t.playWith === '10.8.0'}<option value="10.8.0">VPX 10.8.0</option>{/if}
          {#if offerSpike2 || t.throughSpike2}<option value="spike2">{t.vpmu ? 'SPIKE 2 VPX' : 'SPIKE 2 VPX, with your Stern card…'}</option>{/if}
        {/if}
      </select>
    {/key}
    {#if t.spike2}
      <span class="soft">{s2?.card ? `With your Stern card, ${s2.card}.` : s2 && !s2.folder ? 'SPIKE 2 VPX isn’t on this PC.' : s2 ? 'Not paired with its Stern card yet.' : ''}</span>
      {#if s2?.folder}<button type="button" class="btn small ghost" onclick={withCard}>{s2.card ? 'Change its card…' : 'Choose its card…'}</button>{/if}
    {:else if t.throughSpike2}
      <span class="soft">{s2?.card ? `Paired with ${s2.card}: SPIKE 2 VPX plays it in VPX with its own settings — the Stern LCD, a cabinet’s lights from the game, VR.` : s2 && !s2.folder ? 'SPIKE 2 VPX isn’t on this PC.' : s2 ? 'Not paired with its game in SPIKE 2 VPX any more.' : ''}</span>
      {#if s2?.folder}<button type="button" class="btn small ghost" onclick={withCard}>{s2.card ? 'Change its card…' : 'Pair it…'}</button>{/if}
    {:else}
      <span class="soft">{t.playWith ? 'For this build alone, over Settings › Library’s VPX.' : 'Settings › Library’s VPX, as every table plays.'}</span>
    {/if}
  </div>
{/if}

{#if menu}
  <!-- a build's tab right-clicked: what's done with that build (Esc closes it too) -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="shade" role="presentation" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="ctx" role="menu" style="left: {menu.x}px; top: {menu.y}px">
    <button type="button" role="menuitem" disabled={menu.b.spike2 || menu.b.format === 'fp'} title={menu.b.spike2 ? 'SPIKE 2 VPX made this build: duplicate the one it was made from' : menu.b.format === 'fp' ? 'A Future Pinball table plays in Future Pinball alone' : 'A copy of this table file, a build of its own: to play it with another VPX'} onclick={() => duplicate(menu.b)}><Icon name="layers" size={14} />Duplicate</button>
    <button type="button" role="menuitem" class="bad" title="Its table file and its own files to the Recycle Bin, ticked as you choose; the table's other builds stay" onclick={() => { const b = menu.b; menu = null; app.removing = b; }}><Icon name="trash" size={14} />Remove this build…</button>
  </div>
{/if}
<svelte:window onkeydown={(e) => menu && e.key === 'Escape' && (menu = null)} />

{#if adding}
  <form class="adding" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <label>
      <span>Another table file of {t.short}</span>
      <select class="select" bind:value={addId}>
        <option value="">Choose a table file…</option>
        {#each others as x (x.id)}<option value={x.id}>{x.name} — {x.file}</option>{/each}
      </select>
    </label>
    <button type="submit" class="btn small" disabled={!addId}>Add it as a build</button>
    <button type="button" class="btn small ghost" onclick={() => { adding = false; addId = ''; }}>Cancel</button>
  </form>
{/if}

<style>
  .twice { margin: 4px 0 14px; padding: 14px 16px; border-radius: 12px; border: 1px solid #5a4a22; background: #2a2414; display: flex; flex-direction: column; gap: 10px; }
  .twice .head { display: flex; align-items: center; gap: 8px; color: var(--warn); font-weight: 700; }
  .twice p { margin: 0; color: var(--fg-soft); font-size: 13px; }
  .cmp { overflow-x: auto; border: 1px solid #5a4a22; border-radius: 10px; background: rgba(13, 16, 22, 0.55); }
  .cmp table { border-collapse: collapse; width: 100%; font-size: 13px; }
  .cmp th, .cmp td { text-align: left; padding: 7px 10px; border-bottom: 1px solid rgba(90, 74, 34, 0.5); vertical-align: top; }
  .cmp tr:last-child td { border-bottom: 0; }
  .cmp th { font-weight: 600; color: var(--fg); word-break: break-word; }
  .cmp td:first-child { color: var(--muted); white-space: nowrap; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .soft { color: var(--muted); font-size: 13px; }
  .tabs { display: flex; flex-wrap: wrap; gap: 4px 18px; border-bottom: 1px solid var(--panel-line); margin: 2px 0 8px; }
  .tab { appearance: none; background: none; border: 0; border-bottom: 2px solid transparent; margin-bottom: -1px; padding: 6px 2px 9px; color: var(--muted); font: inherit; text-align: left; cursor: pointer; display: flex; flex-direction: column; gap: 1px; }
  .tab b { display: inline-flex; align-items: center; gap: 5px; font-size: 14px; font-weight: 600; color: inherit; }
  .tab b :global(svg) { color: #ffc65c; }
  .tab small { font-size: 12px; color: var(--muted); }
  .tab[aria-selected='true'] { color: var(--fg); border-bottom-color: var(--accent); }
  .tab:hover { color: var(--fg); }
  .tab .made { margin-left: 2px; padding: 1px 7px; border-radius: 999px; background: #242a4e; color: #cdd1fb; font-size: 11px; font-weight: 600; }
  /* a build that needs a look, as its tile's triangle */
  .tab b .needs { display: inline-flex; margin-left: 2px; }
  .tab b .needs :global(svg) { color: var(--warn); }
  /* the tabs, and at their right the one choice made across the table's builds */
  .tabsrow { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 6px 16px; border-bottom: 1px solid var(--panel-line); margin: 2px 0 8px; }
  .tabsrow .tabs { flex: 1 1 360px; min-width: 0; border-bottom: 0; margin: 0; }
  /* what plays the build open */
  .with { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; margin: -4px 0 12px; }
  .with label { font-size: 13px; color: var(--muted); }
  .with select { max-width: 360px; min-width: 0; }
  .with .soft { min-width: 0; }
  .vr { display: flex; align-items: center; gap: 8px; margin: 4px 0 6px auto; min-width: 0; }
  .vr label { font-size: 13px; color: var(--muted); white-space: nowrap; }
  .vr select { max-width: 340px; min-width: 0; }
  .shade { position: fixed; inset: 0; z-index: 40; }
  .ctx { position: fixed; z-index: 41; min-width: 170px; padding: 6px; border-radius: 10px; border: 1px solid var(--line); background: var(--panel); box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45); display: flex; flex-direction: column; }
  .ctx button { appearance: none; background: none; border: 0; border-radius: 6px; padding: 7px 10px; color: var(--fg); font: inherit; font-size: 13px; text-align: left; display: flex; align-items: center; gap: 8px; cursor: pointer; }
  .ctx button:hover:not(:disabled) { background: var(--hover, rgba(255, 255, 255, 0.06)); }
  .ctx button:disabled { color: var(--muted); cursor: default; }
  .ctx button.bad { color: #f0a8a8; }
  .tab.add { flex-direction: row; align-items: center; gap: 6px; color: var(--accent); font-size: 13px; font-weight: 600; }
  .this { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; margin: 0 0 10px; }
  .this .soft { flex: 1 1 260px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .this.solo { margin-top: -4px; }
  .adding { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 8px; margin: 0 0 12px; }
  .adding label { display: flex; flex-direction: column; gap: 4px; font-size: 13px; color: var(--muted); flex: 1 1 320px; min-width: 0; }
  .adding select { width: 100%; }
</style>
