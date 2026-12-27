<script>
  // Settings › Library: the library's own choices, kept as they change, as the
  // library's controls keep them — the same preferences, so either place changes both. The order
  // and the groups are changed in the library itself only. One page that
  // scrolls, its parts each under a thin line and their names: the library; the user's playlists —
  // named, ordered and deleted here — and which of the playlists made from VPS's tags show; and the
  // folders, what's
  // done with a file that's there already when files are added, and where each kind of file lives.
  import { onMount, onDestroy, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import Icon from './Icon.svelte';
  import FolderLayout from './FolderLayout.svelte';
  import GetVpx from './GetVpx.svelte';
  import ForTag from './ForTag.svelte';
  import WebPanel from './WebPanel.svelte';
  import { app, savePrefs, savePlaylists, newPlaylist, tagPlaylists, notice, setHidden, answerRatings, openWeb, closeWeb, openLink, vps as browser } from './store.svelte.js';

  function set(name, value) {
    app.prefs[name] = value;
    savePrefs();
  }

  // ratings put in the front ends' lists too, or kept here: switched on, every rating given here
  // goes in them now
  const toFronts = (on) => answerRatings(on);

  const PICTURES = [
    ['playfield', 'Playfield'],
    ['backglass', 'Backglass'],
    ['wheel', 'Wheel'],
  ];
  const BUILDS = [
    ['combined', 'One tile for each table', 'A table shows once, however many table files you have for it. Its page has a tab for each — its builds — and follows the one you pick: its files, what PLAY plays, your plays and its achievements.'],
    ['each', 'Each table file on its own', 'Every table file has its own tile and page.'],
  ];
  const VIEWS = [
    ['tiles', 'Tiles'],
    ['list', 'A list'],
  ];
  // what's done with a file that's there already as files are added: asked each time unless chosen
  const ALREADY = [
    ['ask', 'Ask each time', 'Each file there already waits for your choice in the drop window'],
    ['replace', 'Replace it', 'The old one to the Recycle Bin; a pack replaced whole'],
    ['keepBoth', 'Keep both', 'The new one beside it, numbered; a pack’s new files added to it'],
    ['append', 'Append', 'A pack’s new files added to it, one of the same name replaced; a single file replaced'],
    ['skip', 'Leave it', 'Nothing of it copied'],
  ];

  // the playlists made from VPS's tags; those shown, the five biggest until the user chooses
  const tags = $derived(tagPlaylists(app.tables.filter((t) => !t.hiddenTable)).filter((g) => g.kind !== 'format'));
  const hiddenTables = $derived(app.tables.filter((t) => t.hiddenTable));
  const shown = $derived(app.prefs.tagLists ?? tags.slice(0, 5).map((g) => g.id));
  // listed by name, A to Z
  const byName = $derived([...tags].sort((a, b) => a.label.localeCompare(b.label, undefined, { sensitivity: 'base' })));

  function showTag(id, on) {
    set('tagLists', on ? [...shown, id] : shown.filter((x) => x !== id));
  }

  let newName = $state('');
  let deleting = $state(null);

  function move(i, by) {
    const list = [...app.playlists];
    const [p] = list.splice(i, 1);
    list.splice(i + by, 0, p);
    app.playlists = list;
    savePlaylists();
  }

  function rename(p, name) {
    p.name = name.trim() || p.name;
    savePlaylists();
  }

  function remove(p) {
    app.playlists = app.playlists.filter((x) => x.id !== p.id);
    if (app.pick === `pl:${p.id}`) app.pick = 'all';
    deleting = null;
    savePlaylists();
  }

  // where each kind of file lives
  let folders = $state(null);
  onMount(async () => {
    folders = await invoke('folders').catch(() => []);
    // opened at a part (Settings › Library › Playlists, from elsewhere in the app)
    if (app.settingsTab) {
      await tick();
      document.getElementById(`lib-${app.settingsTab}`)?.scrollIntoView({ block: 'start' });
      app.settingsTab = null;
    }
  });

  const showFolder = (key) => invoke('show_folder', { key }).catch((e) => notice(String(e), { kind: 'problem' }));

  // the VPX the library plays its tables in, its folder chosen, VPX 10.8.1 got, the one before put back
  let vpx = $state(null);
  let addons = $state([]);
  let toBring = $state(0);
  const readVpx = async () => {
    vpx = await invoke('vpx_status').catch(() => ({}));
    app.vpxOlder = !!vpx?.found && !vpx.found.addons;
    app.vpxInstalled = vpx?.installed || [];
    app.vpxMadeForLine = vpx?.madeForLine || app.vpxMadeForLine;
    addons = await invoke('addons').catch(() => []);
    toBring = await invoke('vpx_settings_to_bring').catch(() => 0);
  };
  // the lines found, the one that plays, and whether a newer VPX (10.8.1 or later) is among them
  const lines = $derived(vpx?.installed || []);
  const hasNewer = $derived(lines.some((f) => f.addons));
  // the newer line: the one here, else the one Get VPX brings
  const newerLine = $derived(lines.find((f) => f.addons)?.line ?? vpx?.madeForLine ?? app.vpxMadeForLine);
  const compare = (choosing = null) => (app.vpxChoice = { choosing, current: vpx?.found?.line ?? null, onchosen: () => readVpx() });
  const bringSettings = () =>
    invoke('vpx_bring_settings')
      .then((n) => {
        notice(`${n === 1 ? '1 setting' : `${n} settings`} brought to VPX. VPX’s file before is kept beside it.`, { kind: 'done' });
        readVpx();
      })
      .catch((e) => notice(String(e), { kind: 'problem' }));
  async function setAddon(a, own) {
    try {
      await invoke('addon_set', { id: a.id, own });
      addons = await invoke('addons');
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  onMount(() => {
    readVpx();
    const off = listen('vpx-changed', (e) => {
      if (typeof e.payload === 'string') notice(e.payload, { kind: 'problem' });
      readVpx();
    });
    return () => off.then((u) => u());
  });
  async function chooseVpx() {
    const folder = await invoke('pick_folder', { title: 'VPX’s folder', start: vpx?.found?.program ?? null }).catch((e) => {
      notice(String(e), { kind: 'problem' });
      return null;
    });
    if (!folder) return;
    try {
      await invoke('vpx_set_folder', { folder });
      notice('VPX’s folder kept.', { kind: 'done' });
      readVpx();
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  // Get VPX's choice between its standalone build and the one with its Windows editor (`GetVpx`)
  let choosing = $state(false);
  // the choice where there's a folder to put VPX in; else asked at once, so its notice says why not
  const choose = () => (vpx?.getInto ? (choosing = true) : getVpx('regular'));
  const getVpx = (kind) =>
    invoke('vpx_get', { kind })
      .then(() => notice(`Getting VPX ${vpx?.madeFor ?? app.vpxMadeForLine}, ${kind === 'standalone' ? 'standalone' : 'with its Windows editor'}: the tasks bar shows how it’s going.`, { kind: 'info' }))
      .catch((e) => notice(String(e), { kind: 'problem' }));
  const putBackVpx = () => invoke('vpx_put_back').then(() => { notice('The VPX before is back.', { kind: 'done' }); readVpx(); }).catch((e) => notice(String(e), { kind: 'problem' }));

  // Future Pinball as the app finds it — beside VPX's folder, where its installer put it, or where
  // the settings name it — and where it isn't found, its makers' download pages in the app's
  // browser (BAM's has the installer of both), looked for again once it's installed; Windows'
  // fullscreen optimizations off for its games where chosen (its guides' advice against stutters)
  const FP_SITE = 'https://futurepinball.com/';
  const BAM_DOWNLOADS = 'https://www.ravarcade.pl/download';
  let fp = $state(null);
  let fpProblem = $state('');
  async function readFp() {
    try {
      fp = await invoke('fp_state');
      app.fp = fp;
      fpProblem = '';
    } catch (e) {
      fpProblem = String(e);
    }
  }
  onMount(readFp);
  onDestroy(() => {
    if (browser.web?.from === 'fp') closeWeb();
  });
  // its folder chosen in Windows' picker, where the one found isn't yours: kept over it, the library
  // read again with that install's tables
  async function chooseFp() {
    const folder = await invoke('pick_folder', { title: 'Future Pinball’s folder', start: fp?.folder ?? null }).catch((e) => {
      notice(String(e), { kind: 'problem' });
      return null;
    });
    if (!folder) return;
    try {
      fp = await invoke('fp_set_folder', { folder });
      app.fp = fp;
      fpProblem = '';
      notice(`Future Pinball’s folder kept: ${fp.folder}. Its tables are read again.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // Pinball FX as the app finds it, through Steam — Steam's own record of itself, its libraries, the
  // game's install there — its tables added by the player, each played through Steam; where it isn't
  // found, its store page in the user's browser, looked for again once it's installed
  const FX_STORE = 'https://store.steampowered.com/app/2328760/';
  let fx = $state(null);
  async function readFx() {
    fx = await invoke('fx_state').catch(() => ({ steam: null, folder: null }));
  }
  onMount(readFx);
  const fxCount = $derived(app.tables.filter((t) => t.format === 'fx').length);

  // VPMU, VPX's add-on for the machines PinMAME doesn't run: where it is in the library's VPX, its
  // sets and the library's tables made for it; Get VPMU (and Update, where a newer release is out),
  // its sets made from the player's own game software, its own window
  let vpmu = $state(null);
  let vpmuLatest = $state(null);
  let vpmuBusy = $state(false);
  const readVpmu = () => invoke('vpmu_state').then((s) => (vpmu = s)).catch(() => {});
  // its newest release asked of GitHub only where it's installed, for Update
  onMount(() =>
    readVpmu().then(() => {
      if (vpmu?.version) invoke('vpmu_latest').then((v) => (vpmuLatest = v)).catch(() => {});
    }),
  );
  const newerVpmu = (latest, installed) => {
    const nums = (v) => String(v).replace(/^v/, '').split('.').map((n) => parseInt(n, 10) || 0);
    const [a, b] = [nums(latest), nums(installed)];
    for (let i = 0; i < Math.max(a.length, b.length); i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
    return false;
  };
  async function getVpmu() {
    vpmuBusy = true;
    try {
      const v = await invoke('vpmu_get');
      notice(`VPMU ${v} is in VPX, turned on: tables made for it play once their sets are made.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    vpmuBusy = false;
    readVpmu();
  }
  async function makeVpmuSets(folder) {
    try {
      if (await invoke('vpmu_build', { folder })) notice('VPMU is making the sets from your game software: the bar at the top shows how it goes.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  const openVpmu = () => invoke('vpmu_open').catch((e) => notice(String(e), { kind: 'problem' }));
  $effect(() => {
    // read again as the library changes (a set made, VPMU put in)
    void app.tables;
    readVpmu();
  });

  // SPIKE 2 VPX as the app finds it — where its installer put it — and the library's tables it has
  // prepared; where it isn't found, its releases' page in the user's browser, looked for again once
  // it's installed
  let spike2 = $state(null);
  const readSpike2 = () => invoke('spike2_state', { id: null }).then((s) => (spike2 = s)).catch(() => {});
  onMount(readSpike2);
  const openSpike2 = () => invoke('spike2_open').catch((e) => notice(String(e), { kind: 'problem' }));
  // Stern's screen where Settings › Screens puts the score display, or where SPIKE 2 VPX's own
  // settings place it
  function setSpike2Screen(follow) {
    invoke('spike2_set_screen', { follow })
      .then(readSpike2)
      .catch((e) => notice(String(e), { kind: 'problem' }));
  }
  // DMD Extensions' mirror of its tables' score display, where it's set up beside Future Pinball
  async function setDmd(on) {
    try {
      await invoke('fp_set_dmd', { on });
      fp = { ...fp, dmd: on };
      notice(on ? 'Future Pinball’s score display shows through DMD Extensions from its next game.' : 'DMD Extensions isn’t started for Future Pinball’s games any more.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  async function setOptimizations(off) {
    try {
      await invoke('fp_set_no_optimizations', { on: off });
      fp = { ...fp, noOptimizations: off };
      notice(off ? 'Windows’ fullscreen optimizations are off for Future Pinball’s games from the next one.' : 'Windows’ fullscreen optimizations stay on for Future Pinball’s games.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  // BAM's keys and screenshot folders, as its own settings file has them: a key changed by pressing
  // it (Esc leaves it as it was), a folder chosen in Windows' picker
  let bam = $state(null);
  let capturing = $state(null);
  const readBam = () => invoke('bam_settings').then((s) => (bam = s)).catch(() => (bam = null));
  $effect(() => {
    if (fp?.bam && bam === null) readBam();
  });
  async function setBam(name, key, folder = null) {
    try {
      bam = await invoke('bam_set', { name, key, folder });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  // the key pressed while one is being changed: its Windows key code, left and right told apart for
  // Shift, Ctrl and Alt; Print Screen comes only as it's let go
  const SIDES = { ShiftLeft: 160, ShiftRight: 161, ControlLeft: 162, ControlRight: 163, AltLeft: 164, AltRight: 165 };
  function pressed(e) {
    if (!capturing) return;
    if (e.type === 'keyup' && e.keyCode !== 44) return;
    e.preventDefault();
    e.stopPropagation();
    const name = capturing;
    capturing = null;
    if (e.key === 'Escape') return;
    setBam(name, SIDES[e.code] ?? e.keyCode);
  }
  async function chooseBamFolder(f) {
    const folder = await invoke('pick_folder', { title: f.label, start: f.shown ?? null }).catch((e) => {
      notice(String(e), { kind: 'problem' });
      return null;
    });
    if (folder) setBam(f.name, null, folder);
  }

  let innerWidth = $state(1600);
  const drawer = $derived(Math.round(Math.min(760, Math.max(420, innerWidth * 0.45))));
</script>

<div class="page">
  <header>
    <h1 class="display">Library<ForTag which="both" /></h1>
    <p>How the library shows your tables, your playlists, and where your tables’ files go. The library’s own controls change the same choices, and each is kept as soon as it changes.</p>
  </header>

  <section class="part" aria-labelledby="lib-vpx">
    <h2 id="lib-vpx" class="partname">VPX<ForTag which="vpx" /></h2>
    <div class="block">
      <h3 class="section-title">What plays your tables</h3>
      {#if vpx === null}
        <p class="what" data-loading>Looking…</p>
      {:else if lines.length > 1}
        <!-- both lines beside each other: which plays, switched only once the window comparing them says what changes -->
        <div class="row">
          <div class="seg" role="radiogroup" aria-label="Which VPX plays your tables">
            {#each lines as f (f.line)}
              <button type="button" role="radio" aria-checked={vpx.found?.line === f.line} title={f.program} onclick={() => vpx.found?.line !== f.line && compare(f.line)}>VPX {f.version}</button>
            {/each}
          </div>
          <button type="button" class="btn small ghost" onclick={() => compare()}><Icon name="help" size={14} />How they differ</button>
        </div>
        <p class="what">{vpx.found?.addons ? `VPX ${vpx.found.line} plays your tables, with its own add-ons and achievements as you play.` : 'VPX 10.8.0 plays your tables, with the classic programs; achievements are counted after each game, and it keeps its own settings.'} Choosing the other shows what changes first.</p>
      {:else if vpx.found}
        <div class="folder">
          <span class="flabel">VPX {vpx.found.version}</span>
          <span class="fpath" title={vpx.found.program}>{vpx.found.program}</span>
          {#if vpx.found.plays}<span class="ok">Plays your tables</span>{:else}<span class="none">Tables play in VPX 10.8.0 or newer</span>{/if}
        </div>
      {:else}
        <p class="what">No VPX was found beside your tables. Choose its folder, or get VPX {app.vpxMadeForLine}.</p>
      {/if}
      {#if vpx}
        <div class="row">
          <button type="button" class="btn small" onclick={chooseVpx}><Icon name="folder" size={14} />Choose VPX’s folder…</button>
          {#if (!hasNewer || vpx.older) && !choosing}<button type="button" class="btn small" onclick={choose}>{hasNewer ? `Get VPX ${vpx.madeFor}…` : `Get VPX ${vpx.madeForLine ?? app.vpxMadeForLine}…`}</button>{/if}
          {#if vpx.madeForHere && !choosing}<button type="button" class="btn small ghost" onclick={choose}>{vpx.madeForHere === 'standalone' ? 'Get the build with the Windows editor…' : 'Get the standalone build…'}</button>{/if}
          {#if lines.length <= 1}<button type="button" class="btn small ghost" onclick={() => compare()}><Icon name="help" size={14} />VPX {newerLine} or 10.8.0?</button>{/if}
          {#if vpx.putBack}<button type="button" class="btn small ghost" title={vpx.putBack === 'none' ? 'Takes out what Get VPX brought, to the Recycle Bin: the folder as it was.' : `Takes out what Get VPX brought, to the Recycle Bin, and puts back the files of VPX ${vpx.putBack} it replaced.`} onclick={putBackVpx}>Undo Get VPX</button>{/if}
        </div>
        {#if vpx.emptiesFolders}
          <p class="what warn">Your VPX {vpx.emptiesFolders} has a bug in its editor: saving a table as a folder deletes everything already in the folder you pick. Playing your tables is safe. VPX {vpx.madeFor} fixes it.</p>
        {/if}
        {#if choosing && vpx.getInto}
          <GetVpx {vpx} onget={(kind) => { choosing = false; getVpx(kind); }} oncancel={() => (choosing = false)} />
        {/if}
        {#if (!hasNewer || vpx.older || choosing) && vpx.getInto}
          <p class="what">{vpx.older ? `Your VPX ${newerLine} is older than the build this app is made for, VPX ${vpx.madeFor}. ` : ''}Get VPX downloads VPX {vpx.madeFor}, the build this app is made for, from VPX’s releases on GitHub. It checks it against the checksum GitHub keeps of it and puts it in {vpx.getInto}. Each file it replaces is kept, so the VPX before can be put back{vpx.found?.plays && !hasNewer ? '; VPX 10.8.0 stays, and you choose which plays your tables' : ''}.</p>
        {/if}
      {/if}
    </div>
    {#if vpx?.found?.addons && toBring}
      <div class="block">
        <h3 class="section-title">Your settings</h3>
        <p class="what">{toBring === 1 ? '1 setting' : `${toBring} settings`} you made in this app — your screens, sound, controls, picture — {toBring === 1 ? 'isn’t' : 'aren’t'} in VPX’s settings yet. Bring them over once, and VPX plays with them. VPX’s file before is kept beside it.</p>
        <div class="row"><button type="button" class="btn small" onclick={bringSettings}>Bring them to VPX</button></div>
      </div>
    {/if}
    {#if vpx?.found?.plays && !vpx.found.addons}
      <div class="block">
        <h3 class="section-title">Its add-ons</h3>
        <p class="what">VPX 10.8.0 takes no add-ons: it plays with the classic programs installed — VPinMAME, B2S Server, PinUP Player, FlexDMD, DOF — each set in its own settings. Achievements are counted once a game is over.</p>
      </div>
    {/if}
    {#if vpx?.found?.addons && addons.length}
      <div class="block">
        <h3 class="section-title">Its add-ons</h3>
        {#if addons.some((a) => a.standalone)}
          <p class="what">VPX’s standalone build plays your tables, and it runs VPX’s own add-ons only: the classic programs can’t be chosen here. VPX with its Windows editor runs them (Get VPX, above).</p>
        {:else}
          <p class="what">VPX {vpx.found.line} carries its own add-ons. Each part uses VPX’s own, or the classic program installed for it.</p>
        {/if}
        {#each addons as a (a.id)}
          <div class="row">
            <span class="name">{a.name}</span>
            <div class="seg" role="radiogroup" aria-label={a.name}>
              <button type="button" role="radio" aria-checked={a.own} onclick={() => setAddon(a, true)}>VPX’s own</button>
              {#if a.classic}
                <button type="button" role="radio" aria-checked={!a.own} disabled={a.standalone || ((!a.classicInstalled || a.needs) && a.own)} title={a.standalone ? `${a.classic} doesn’t run in VPX’s standalone build` : !a.classicInstalled ? `${a.classic} isn’t installed` : a.needs ? `${a.classic} goes with ${a.needs}, which isn’t installed` : ''} onclick={() => setAddon(a, false)}>{a.classic}</button>
              {:else}
                <button type="button" role="radio" aria-checked={!a.own} onclick={() => setAddon(a, false)}>Off</button>
              {/if}
            </div>
            {#if a.standalone}{:else if a.classic && !a.classicInstalled}<span class="what">{a.classic} isn’t installed</span>{:else if a.classic && a.needs}<span class="what">{a.classic} goes with {a.needs}, which isn’t installed</span>{/if}
          </div>
        {/each}
        <p class="what">Machines’ ROMs and Backglasses switch together: VPX’s own backglass add-on runs a table’s machine only with VPX’s own PinMAME, and B2S Server only with VPinMAME.</p>
        <p class="what">Achievements are followed as you play by an add-on of VPI’s own, put in VPX’s plugins folder (vpi-achievements) the first time a table with achievements plays: it hears the game from VPX’s own PinMAME and B2S add-ons, and VPX shows each one earned. It does nothing unless VPI starts the game. With the classic programs, only scores and games count, once the game is over.</p>
      </div>
    {/if}
  </section>

  <section class="part" aria-labelledby="lib-fp">
    <h2 id="lib-fp" class="partname">Future Pinball<ForTag which="fp" /></h2>
    <div class="block">
      <h3 class="section-title">Where it is</h3>
      {#if fpProblem}
        <p class="what">{fpProblem}</p>
      {:else if !fp}
        <p class="what" data-loading>Looking…</p>
      {:else if fp.folder}
        <div class="folder">
          <span class="flabel">Future Pinball</span>
          <span class="fpath" title={fp.folder}>{fp.folder}</span>
          {#if fp.bam}<span class="ok">With BAM</span>{:else}<span class="none">Without BAM</span>{/if}
        </div>
        <div class="row">
          <button type="button" class="btn small" onclick={chooseFp}><Icon name="folder" size={14} />Choose Future Pinball’s folder…</button>
        </div>
        <p class="what">{fp.tables === 1 ? 'Its table is' : `Its ${fp.tables} tables are`} in your library beside VPX’s, tagged FP, each played in Future Pinball{fp.bam ? ' through BAM, as other front ends play them' : ''}. The pages tagged VPX + FP set its games too: Screens, Sound’s outputs, Controls. BAM’s own options are in its menu during a game: press Q or ~.</p>
      {:else}
        <p class="what">Future Pinball isn’t found on this PC: the app looks beside VPX’s folder (as the Baller Installer puts it), where its installer puts it, and where the settings name it. Installed somewhere else? Choose its folder. Its tables play in Future Pinball itself, the app their front end; it isn’t part of the app.</p>
        <div class="row">
          <button type="button" class="btn small" onclick={() => openWeb(BAM_DOWNLOADS, null, 'fp')}><Icon name="download" size={14} />Get Future Pinball with BAM</button>
          <button type="button" class="btn small ghost" onclick={chooseFp}><Icon name="folder" size={14} />Choose its folder…</button>
          <button type="button" class="btn small ghost" onclick={() => openWeb(FP_SITE, null, 'fp')}>Future Pinball’s site</button>
          <button type="button" class="btn small ghost" onclick={readFp}><Icon name="refresh" size={14} />Look again</button>
        </div>
        <p class="what">Download its installer (Future Pinball with BAM): it lands in Downloads › Visual Pinball Infinite. Run it from there, then Look again. Future Pinball and BAM are their makers’ own, free, installed by you.</p>
      {/if}
    </div>
    {#if fp?.folder}
      <div class="block">
        <h3 class="section-title">Its games</h3>
        <label class="fpcheck">
          <input type="checkbox" checked={!!fp.noOptimizations} onchange={(e) => setOptimizations(e.currentTarget.checked)} />
          <span><b>Turn off fullscreen optimizations</b><span class="what">Windows’ own compatibility setting, for Future Pinball and BAM’s loader, during its games. Future Pinball’s guides set it against stutters in its full screen; leave it off unless you see them.</span></span>
        </label>
        {#if fp.dmd !== null && fp.dmd !== undefined}
          <label class="fpcheck">
            <input type="checkbox" checked={!!fp.dmd} onchange={(e) => setDmd(e.currentTarget.checked)} />
            <span><b>Its score display through DMD Extensions</b><span class="what">DMD Extensions, beside Future Pinball, started with each game: its virtual DMD shows where Settings › Screens puts the score display, and a real DMD panel shows it as DMD Extensions’ own settings say.</span></span>
          </label>
        {/if}
      </div>
    {/if}
    {#if fp?.folder && fp.bam && bam?.keys?.length}
      <div class="block">
        <h3 class="section-title">BAM’s keys</h3>
        <p class="what">The keys BAM listens for during a game, kept in its own settings file, which its menu’s Redefine keys changes too. Change, then press the key you want (Esc leaves it as it was). Future Pinball reads them as it starts. Its other settings — the view, lights, physics — are set in BAM’s menu during a game, kept in files of its own.</p>
        <div class="bamkeys">
          {#each bam.keys as k (k.name)}
            <div class="bamkey" class:waiting={capturing === k.name}>
              <span class="bname">{k.label}</span>
              <span class="kcap" class:nokey={!k.key} title={!k.key && k.own ? 'BAM’s own, with no key set' : undefined}>{capturing === k.name ? 'Press a key…' : (k.shown ?? k.own ?? 'None')}</span>
              <button type="button" class="btn small ghost" onclick={() => (capturing = capturing === k.name ? null : k.name)}>{capturing === k.name ? 'Cancel' : 'Change'}</button>
              <button type="button" class="btn small ghost" disabled={!k.key} title={k.own ? `BAM’s own: ${k.own}` : 'No key for it'} onclick={() => setBam(k.name, null)}>{k.own ? 'BAM’s own' : 'None'}</button>
            </div>
          {/each}
        </div>
        <h3 class="section-title">BAM’s screenshots</h3>
        {#each bam.folders as f (f.name)}
          <div class="folder">
            <span class="flabel">{f.label}</span>
            <span class="fpath" title={f.shown ?? ''}>{f.shown ?? 'Where BAM puts them'}</span>
            <button type="button" class="btn small ghost" onclick={() => chooseBamFolder(f)}>Choose…</button>
            {#if f.shown}<button type="button" class="btn small ghost" onclick={() => setBam(f.name, null, '')}>BAM’s own</button>{/if}
          </div>
        {/each}
        <p class="what">BAM’s screenshot key saves a picture of the playfield and one of the backbox into these. Keep them in two folders: in the same one, the backbox’s pictures take the playfield’s place.</p>
      </div>
    {/if}
  </section>

  <section class="part" aria-labelledby="lib-fx">
    <h2 id="lib-fx" class="partname">Pinball FX</h2>
    <div class="block">
      <h3 class="section-title">Where it is</h3>
      {#if !fx}
        <p class="what" data-loading>Looking…</p>
      {:else if fx.folder}
        <div class="folder">
          <span class="flabel">Pinball FX</span>
          <span class="fpath" title={fx.folder}>{fx.folder}</span>
          <span class="ok">Through Steam</span>
        </div>
        <p class="what">{fxCount ? `${fxCount === 1 ? 'Its table you added is' : `The ${fxCount} tables you added are`} in your library, tagged FX` : 'None of its tables is in your library yet'}: Steam starts each one by its number, signed in as you. Steam’s copy holds every table, owned or not, so add the ones you own: Add tables, at the top, finds them, as does the VPS browser with Pinball FX tables chosen. Quit a game from Pinball FX’s own menu to come back.</p>
      {:else}
        <p class="what">{fx.steam ? 'Steam is on this PC, but Pinball FX isn’t installed in it.' : 'Steam isn’t found on this PC.'} Pinball FX’s tables play in Pinball FX itself, through Steam, the app their front end; it isn’t part of the app.</p>
        <div class="row">
          <button type="button" class="btn small" onclick={() => openLink(FX_STORE)}><Icon name="ext" size={14} />Pinball FX on Steam</button>
          <button type="button" class="btn small ghost" onclick={readFx}><Icon name="refresh" size={14} />Look again</button>
        </div>
      {/if}
    </div>
  </section>

  <section class="part" aria-labelledby="lib-vpmu">
    <h2 id="lib-vpmu" class="partname">VPMU</h2>
    <div class="block">
      <h3 class="section-title">Where it is</h3>
      {#if !vpmu}
        <p class="what" data-loading>Looking…</p>
      {:else if !vpmu.vpx}
        <p class="what">VPMU runs in VPX 10.9 or newer: get VPX first, above.</p>
      {:else if vpmu.version}
        <div class="folder">
          <span class="flabel">VPMU</span>
          <span class="fpath" title={vpmu.folder}>{vpmu.folder}</span>
          <span class="ok">{vpmu.version}</span>
        </div>
        {#if !vpmu.enabled}<p class="what warn">VPX’s settings have it turned off: Get VPMU again turns it on.</p>{/if}
        <p class="what">{vpmu.sets ? `${vpmu.ready} of the ${vpmu.sets} sets it runs are made here` : 'Its app, which lists its sets, isn’t on this PC: Get VPMU again brings it'}{vpmu.tables ? `; ${vpmu.tablesReady} of your ${vpmu.tables} ${vpmu.tables === 1 ? 'table' : 'tables'} made for it ${vpmu.tablesReady === 1 ? 'has its set' : 'have their sets'}, tagged VPMU` : '; no table in your library is made for it yet'}. A set is made from your own game software — a Stern card’s image, for a SPIKE 2 game — by VPMU itself, in a minute or so.</p>
        <div class="row">
          <button type="button" class="btn small" disabled={!vpmu.app} onclick={() => makeVpmuSets(true)}>Make sets from a folder…</button>
          <button type="button" class="btn small ghost" disabled={!vpmu.app} onclick={() => makeVpmuSets(false)}>From one file…</button>
          <button type="button" class="btn small ghost" disabled={!vpmu.app} onclick={openVpmu}>Open VPMU</button>
          {#if vpmuLatest && newerVpmu(vpmuLatest, vpmu.version)}<button type="button" class="btn small ghost" disabled={vpmuBusy} onclick={getVpmu}><Icon name="download" size={14} />{vpmuBusy ? 'Getting it…' : `Update to ${vpmuLatest}`}</button>{/if}
        </div>
      {:else}
        <p class="what">VPMU isn’t in VPX yet. It’s an add-on for VPX that runs the machines PinMAME doesn’t — Stern’s SPIKE 2 games, Chicago Gaming’s remakes, and newer machines from Spooky, American Pinball and others — inside VPX, for tables made for it. Each machine plays from a set VPMU makes from your own game software. It isn’t part of the app: Get VPMU fetches it from its makers’ page on GitHub, checks it, and puts it in VPX.</p>
        <div class="row">
          <button type="button" class="btn small" disabled={vpmuBusy} onclick={getVpmu}><Icon name="download" size={14} />{vpmuBusy ? 'Getting it…' : 'Get VPMU'}</button>
          <button type="button" class="btn small ghost" onclick={() => openLink(vpmu.page)}>Its page</button>
        </div>
      {/if}
    </div>
  </section>

  <section class="part" aria-labelledby="lib-spike2">
    <h2 id="lib-spike2" class="partname">SPIKE 2 VPX</h2>
    <div class="block">
      <h3 class="section-title">Where it is</h3>
      {#if !spike2}
        <p class="what" data-loading>Looking…</p>
      {:else if spike2.folder}
        <div class="folder">
          <span class="flabel">SPIKE 2 VPX</span>
          <span class="fpath" title={spike2.folder}>{spike2.folder}</span>
          {#if spike2.version}<span class="ok">{spike2.version}</span>{/if}
        </div>
        {#if spike2.vpmu}
          <!-- its 1.0 and newer: tables made for VPMU, paired with the player's card or its set -->
          {#if spike2.paired}
            <p class="what">{spike2.paired} of your {spike2.tables} {spike2.tables === 1 ? 'table' : 'tables'} made for VPMU {spike2.paired === 1 ? 'is' : 'are'} paired with {spike2.paired === 1 ? 'its' : 'their'} game in it. Choose SPIKE 2 VPX in Play this table with, on a table’s page, and PLAY plays it through it, tagged SPIKE 2, as its own settings have it: the set made from your card, the Stern LCD (below), a cabinet’s lights from the game, VR.</p>
          {:else if spike2.tables}
            <p class="what">None of your {spike2.tables} {spike2.tables === 1 ? 'table' : 'tables'} made for VPMU is paired with its game in it yet. On a table’s page, choose SPIKE 2 VPX in Play this table with: it pairs the table with its VPMU set, where that’s made, else with your Stern card, from which it makes the set. Without it, the tables play in VPX through VPMU, as every table plays.</p>
          {:else}
            <p class="what">No table in your library is made for VPMU yet: SPIKE 2 VPX plays those. VPS lists them, among a game’s Table files.</p>
          {/if}
          {#if spike2.older}
            <p class="what warn">{spike2.older === 1 ? 'One table' : `${spike2.older} tables`} prepared by SPIKE 2 VPX before its 1.0 no longer {spike2.older === 1 ? 'plays' : 'play'} in it: the game’s table made for VPMU does.</p>
          {/if}
        {:else if spike2.tables}
          <p class="what">{spike2.tables === 1 ? 'One table in your library is' : `${spike2.tables} tables in your library are`} prepared for it, tagged SPIKE 2, {spike2.paired === spike2.tables ? (spike2.tables === 1 ? 'paired with its Stern card' : 'each paired with its Stern card') : `${spike2.paired} of them paired with ${spike2.paired === 1 ? 'its' : 'their'} Stern card`}. PLAY plays them through it, as its own settings have them: its sound and VR, set in its own window; Stern’s screen as below. Its 1.0 and newer play tables made for VPMU in their place: its download page has it.</p>
        {:else}
          <p class="what">No table in your library is prepared for it yet. On the page of a table it supports, choose SPIKE 2 VPX in Play this table with, then your Stern card (its download’s zip, or its image): the copy it makes of the table is a build of its own, and plays from here.</p>
        {/if}
        {#if spike2.vpx}
          <div class="folder">
            <span class="flabel">The VPX it starts</span>
            <span class="fpath" title={spike2.vpx}>{spike2.vpx}</span>
            {#if !spike2.vpxDiffers}<span class="ok">The app’s own</span>{/if}
          </div>
          {#if spike2.vpxDiffers}
            <p class="what warn">That isn’t the VPX this app plays tables with: SPIKE 2 games start in the one SPIKE 2 VPX’s own settings choose. Choose it there, in Open SPIKE 2 VPX.</p>
          {/if}
        {/if}
        <div class="row">
          <button type="button" class="btn small" onclick={openSpike2}>Open SPIKE 2 VPX</button>
          <button type="button" class="btn small ghost" onclick={readSpike2}><Icon name="refresh" size={14} />Look again</button>
        </div>
      {:else}
        <p class="what">SPIKE 2 VPX isn’t found on this PC. It plays Stern’s SPIKE 2 games in VPX through VPMU, pairing a table made for VPMU with your own copy of the game’s card or its VPMU set: it makes the set from the card, places the Stern LCD and lights a cabinet’s toys from the game. The app is its front end. It isn’t part of the app, nor needed: without it, those tables play in VPX through VPMU.</p>
        <div class="row">
          <button type="button" class="btn small" onclick={() => openLink(spike2.downloads)}><Icon name="download" size={14} />Its download page</button>
          <button type="button" class="btn small ghost" onclick={readSpike2}><Icon name="refresh" size={14} />Look again</button>
        </div>
        <p class="what">Its installer needs no administrator rights. It isn’t signed: its release page gives its checksum, to check before you run it. SPIKE 2 VPX is its makers’ own, free, installed by you.</p>
      {/if}
    </div>
    {#if spike2?.folder}
      <div class="block">
        <h3 class="section-title">Stern’s screen</h3>
        <div class="seg" role="radiogroup" aria-label="Stern’s screen">
          <button type="button" role="radio" aria-checked={spike2.screenFollows} onclick={() => setSpike2Screen(true)}>Where the score display shows</button>
          <button type="button" role="radio" aria-checked={!spike2.screenFollows} onclick={() => setSpike2Screen(false)}>As SPIKE 2 VPX places it</button>
        </div>
        <p class="what">A SPIKE 2 game shows Stern’s own screen beside VPX. Where the score display shows: before each game, the app sets it in SPIKE 2 VPX where Settings › Screens puts the score display in a window of its own. With the score display inside the table’s window, or off, SPIKE 2 VPX places it, as its own Cabinet Setup says (Open SPIKE 2 VPX). From VPX’s build 7092 on, SPIKE 2 VPX can draw it inside VPX’s own window instead.</p>
      </div>
    {/if}
  </section>

  <section class="part" aria-labelledby="lib-library">
    <h2 id="lib-library" class="partname">The library<ForTag which="both" /></h2>
    <div class="block">
      <h3 class="section-title">It opens as</h3>
      <div class="row">
        <div class="seg" role="radiogroup" aria-label="It opens as">
          {#each VIEWS as [v, l] (v)}<button type="button" role="radio" aria-checked={app.prefs.view === v} onclick={() => set('view', v)}>{l}</button>{/each}
        </div>
      </div>
    </div>
    <div class="block">
      <h3 class="section-title">Tiles</h3>
      <div class="row">
        <span class="name">What they show</span>
        <div class="seg" role="radiogroup" aria-label="What tiles show">
          {#each PICTURES as [v, l] (v)}<button type="button" role="radio" aria-checked={app.prefs.picture === v} onclick={() => set('picture', v)}>{l}</button>{/each}
        </div>
      </div>
      <div class="row">
        <span class="name">Their size</span>
        <input type="range" min="150" max="380" step="10" value={app.prefs.tile} oninput={(e) => set('tile', Number(e.currentTarget.value))} aria-label="Tile size" />
        <span class="what">{app.prefs.tile} pixels wide, at least; the window fits as many as it can</span>
      </div>
      <div class="preview" style="--tile: {app.prefs.tile}px">
        {#each app.tables.filter((t) => t.picture[app.prefs.picture]).slice(0, 3) as t (t.id)}
          <div class="tile {app.prefs.picture}"><img src={t.picture[app.prefs.picture]} alt="" /><span>{t.name}</span></div>
        {/each}
      </div>
      <label class="check"><input type="checkbox" checked={app.prefs.dropOnTiles !== false} onchange={(e) => set('dropOnTiles', e.currentTarget.checked)} />Files dropped onto a table’s tile are added to that table</label>
      <p class="what">Off, files dropped anywhere in the library open the drop window, which works out which table each is for.</p>
    </div>
    <div class="block">
      <h3 class="section-title">Tables with more than one table file</h3>
      <p class="what">Most tables have one table file. For those with more — another release, a mod, a copy — how the library shows them. Table files are one table’s where VPS matches them to the same machine.</p>
      <div class="choices" role="radiogroup" aria-label="Tables with more than one table file">
        {#each BUILDS as [v, l, what] (v)}
          <label class="choice" class:on={(app.prefs.tableBuilds || 'each') === v}>
            <input type="radio" name="builds" value={v} checked={(app.prefs.tableBuilds || 'each') === v} onchange={() => set('tableBuilds', v)} />
            <span><b>{l}</b><span class="what">{what}</span></span>
          </label>
        {/each}
      </div>
    </div>
    <div class="block">
      <h3 class="section-title">Ratings</h3>
      <p class="what">Give a table one to five stars on its page. Ratings you gave in {app.ratingFronts.length ? app.ratingFronts.join(' and ') : 'PinUP Popper, PinballX or PinballY'} show here until you rate the table here yourself.</p>
      {#if app.ratingFronts.length}
        <label class="check"><input type="checkbox" checked={!!app.prefs.ratingsToFronts} onchange={(e) => toFronts(e.currentTarget.checked)} />Put my ratings in {app.ratingFronts.join(' and ')}’s list too</label>
        <p class="what">On, the stars you give here show there too, and a rating you change there shows here. Off, they stay in this app.</p>
      {/if}
    </div>
  </section>

  <section class="part" aria-labelledby="lib-playlists">
    <h2 id="lib-playlists" class="partname">Playlists</h2>
    <div class="block">
      <h3 class="section-title">Your playlists</h3>
      {#each app.playlists as p, i (p.id)}
        <div class="pl">
          <span class="arrows">
            <button type="button" class="btn small ghost" aria-label="Move {p.name} up" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="chevD" size={14} /></button>
            <button type="button" class="btn small ghost" aria-label="Move {p.name} down" disabled={i === app.playlists.length - 1} onclick={() => move(i, 1)}><Icon name="chevD" size={14} /></button>
          </span>
          <input class="select" value={p.name} aria-label="{p.name}’s name" onchange={(e) => rename(p, e.currentTarget.value)} />
          <span class="what">{p.tables.length} {p.tables.length === 1 ? 'table' : 'tables'}</span>
          {#if deleting === p.id}
            <span class="ask">Delete it? Its tables stay in the library.</span>
            <button type="button" class="btn small danger" onclick={() => remove(p)}>Delete</button>
            <button type="button" class="btn small ghost" onclick={() => (deleting = null)}>Cancel</button>
          {:else}
            <button type="button" class="btn small ghost" onclick={() => (deleting = p.id)}><Icon name="x" size={14} />Delete</button>
          {/if}
        </div>
      {:else}
        <p class="what">None yet. Make one here, or from a table’s page: its … menu, Add to a playlist.</p>
      {/each}
      <form class="row" onsubmit={(e) => { e.preventDefault(); if (newName.trim()) { newPlaylist(newName); newName = ''; } }}>
        <input class="select" bind:value={newName} placeholder="A new playlist’s name" aria-label="A new playlist’s name" />
        <button type="submit" class="btn small"><Icon name="plus" size={14} />New playlist</button>
      </form>
    </div>
    <div class="block">
      <h3 class="section-title">Smart playlists from VPS’s tags</h3>
      <p class="what">Made by themselves from what VPS says of each table: a release’s features (SSF, VR, FastFlips …) and a machine’s themes, A to Z. Ticked ones show in the library.</p>
      <div class="tagrid">
        {#each byName as g (g.id)}
          <label class="check"><input type="checkbox" checked={shown.includes(g.id)} onchange={(e) => showTag(g.id, e.currentTarget.checked)} />{g.label}<span class="n">{g.list.length}</span><span class="kind">{g.kind === 'feature' ? 'feature' : 'theme'}</span></label>
        {/each}
      </div>
    </div>
    <div class="block">
      <h3 class="section-title">Hidden tables</h3>
      <p class="what">Tables you hide with a right-click on their tile. They show only in the Hidden playlist.</p>
      <label class="check"><input type="checkbox" checked={!!app.prefs.showHidden} onchange={(e) => set('showHidden', e.currentTarget.checked)} />Show the Hidden playlist in the library</label>
      {#each hiddenTables as t (t.id)}
        <div class="pl">
          <span class="hname">{t.name}</span>
          <span class="what">{t.file}</span>
          <button type="button" class="btn small ghost" onclick={() => setHidden(t, false)}>Unhide</button>
        </div>
      {:else}
        <p class="what">None hidden.</p>
      {/each}
    </div>
  </section>

  <section class="part" aria-labelledby="lib-folders">
    <h2 id="lib-folders" class="partname">Folders</h2>
    <div class="block">
      <h3 class="section-title">When a file is there already</h3>
      <p class="what">What the drop window picks when a file you add is already there. You can still pick something else for any file in the drop window, before anything is copied.</p>
      <div class="choices" role="radiogroup" aria-label="When a file is there already">
        {#each ALREADY as [v, l, what] (v)}
          <label class="choice" class:on={(app.prefs.alreadyDefault || 'ask') === v}>
            <input type="radio" name="already" value={v} checked={(app.prefs.alreadyDefault || 'ask') === v} onchange={() => set('alreadyDefault', v)} />
            <span><b>{l}</b><span class="what">{what}</span></span>
          </label>
        {/each}
      </div>
    </div>
    <div class="block">
      <h3 class="section-title">Your Downloads folder</h3>
      <label class="check"><input type="checkbox" checked={app.prefs.watchDownloads !== false} onchange={(e) => set('watchDownloads', e.currentTarget.checked)} />Offer what you download for your tables</label>
      <p class="what">On, a table, backglass, PinUP pack, AltSound pack, coloring or ROM you download in your own browser shows under “to import” in the top bar, as the VPS browser’s downloads do. Imported or put aside, it stays in your Downloads folder and isn’t offered again.</p>
    </div>
    <FolderLayout />
    <div class="block">
      <h3 class="section-title">Where each kind of file lives</h3>
      {#if folders === null}
        <p class="what" data-loading>Looking…</p>
      {:else}
        <div class="folders">
          {#each folders as f (f.key)}
            <div class="folder">
              <span class="flabel">{f.label}</span>
              <span class="fpath" title={f.path}>{f.path}</span>
              {#if f.there}
                <button type="button" class="btn small ghost" onclick={() => showFolder(f.key)}><Icon name="folder" size={14} />Open</button>
              {:else}
                <span class="none">Not made yet</span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </section>
</div>

<svelte:window bind:innerWidth onkeydowncapture={pressed} onkeyupcapture={pressed} />
{#if browser.web?.from === 'fp'}
  <aside class="webdrawer" style="width: {drawer}px" aria-label="Future Pinball’s download">
    <WebPanel back="Close" onback={() => { closeWeb(); readFp(); }} edge={drawer} />
  </aside>
{/if}

<style>
  .webdrawer {
    position: fixed; right: 0; top: 61px; bottom: 0; z-index: 30; display: flex;
    background: var(--side); border-left: 1px solid var(--line); box-shadow: -12px 0 30px rgba(0, 0, 0, 0.45);
  }
  .fpcheck { display: flex; align-items: flex-start; gap: 10px; font-size: 14px; color: var(--fg-soft); max-width: 760px; cursor: pointer; }
  .fpcheck input { margin-top: 3px; }
  .fpcheck > span { display: flex; flex-direction: column; gap: 3px; }
  /* BAM's keys: each its name, its key as a keyboard shows it, Change and None */
  .bamkeys { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 6px 18px; max-width: 980px; }
  .bamkey { display: flex; align-items: center; gap: 10px; padding: 4px 8px; border-radius: 8px; }
  .bamkey.waiting { background: var(--accent-bg); }
  .bname { flex: 1; min-width: 0; font-size: 14px; color: var(--fg-soft); }
  .kcap { min-width: 92px; padding: 3px 9px; border-radius: 6px; border: 1px solid var(--control-line); background: var(--control); color: var(--fg); font-size: 13px; text-align: center; }
  .kcap.nokey { color: var(--faint); }
  .page { padding: 28px 32px 48px; display: flex; flex-direction: column; gap: 26px; max-width: 1240px; }
  header h1 { font-size: 38px; line-height: 1; }
  header p { margin: 8px 0 0; color: var(--muted); max-width: 680px; }
  /* each part under a thin line, with its name (as the side panel's divider) */
  .part { display: flex; flex-direction: column; gap: 20px; padding-top: 22px; border-top: 1px solid var(--line); }
  .partname { margin: 0; font-size: 20px; font-weight: 700; color: var(--fg); }
  .block { display: flex; flex-direction: column; gap: 10px; }
  .block h3 { margin: 0; display: flex; align-items: center; gap: 10px; }
  .row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .name { min-width: 190px; color: var(--fg-soft); font-size: 14px; }
  .what { color: var(--faint); font-size: 13px; margin: 0; }
  .what.warn { color: var(--warn); }
  input[type='range'] { width: 280px; accent-color: var(--accent); }
  .seg { display: inline-flex; border: 1px solid var(--control-line); border-radius: 8px; overflow: hidden; }
  .seg button { height: 34px; padding: 0 14px; border: 0; background: var(--control); color: var(--fg-soft); font-size: 13px; }
  .seg button + button { border-left: 1px solid var(--control-line); }
  .seg button[aria-checked='true'] { background: var(--accent-bg); color: #fff; }
  .preview { display: flex; gap: 16px; align-items: flex-start; overflow: hidden; }
  .tile { flex: 0 0 var(--tile); border-radius: 12px; overflow: hidden; background: var(--card); border: 1px solid var(--card-line); }
  .tile img { display: block; width: 100%; object-fit: cover; aspect-ratio: 9 / 16; }
  .tile.backglass { flex-basis: calc(var(--tile) * 1.3); }
  .tile.backglass img { aspect-ratio: 4 / 3; }
  .tile.wheel { flex-basis: calc(var(--tile) * 0.8); }
  .tile.wheel img { aspect-ratio: 1 / 1; object-fit: contain; padding: 10%; }
  .tile span { display: block; padding: 10px 12px; font-size: 14px; font-weight: 600; }
  .pl { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; padding: 6px 8px; border-radius: 10px; background: var(--card); border: 1px solid var(--card-line); }
  .pl input { flex: 0 1 320px; height: 34px; }
  .pl .hname { font-weight: 600; }
  .pl .hname + .what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .arrows { display: inline-flex; }
  .arrows .btn { width: 30px; padding: 0; }
  .arrows .btn:first-child :global(svg) { transform: rotate(180deg); }
  .ask { color: var(--fg-soft); font-size: 13px; }
  .danger { background: #4a1d26; border-color: #7a2c3a; }
  .tagrid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 6px 16px; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 14px; color: var(--fg-soft); padding: 4px 0; }
  .check .n { color: var(--faint); font-size: 12px; }
  .check .kind { margin-left: auto; color: var(--faint); font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; }
  .choices { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 8px; }
  .choice { display: flex; align-items: flex-start; gap: 10px; padding: 10px 12px; border-radius: 10px; border: 1px solid var(--card-line); background: var(--card); cursor: pointer; }
  .choice.on { border-color: var(--accent); background: var(--accent-bg); }
  .choice input { margin-top: 3px; }
  .choice > span { display: flex; flex-direction: column; gap: 3px; font-size: 14px; }
  .tobuild { padding: 2px 8px; border-radius: 999px; background: #2a2414; color: #ffd27a; font-size: 11px; font-weight: 600; letter-spacing: 0; text-transform: none; }
  .folders { display: flex; flex-direction: column; }
  .folder { display: grid; grid-template-columns: minmax(200px, 300px) minmax(0, 1fr) auto; gap: 14px; align-items: center; padding: 8px 2px; border-top: 1px solid var(--line-soft); font-size: 13px; }
  .flabel { color: var(--fg-soft); }
  .fpath { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: ui-monospace, Consolas, monospace; font-size: 12px; }
  .none { color: var(--faint); font-size: 12px; }
  .ok { color: var(--good); font-size: 12px; }
</style>
