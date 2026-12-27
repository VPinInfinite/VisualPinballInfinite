<script>
  // Tools › Media: the pictures, videos and sound a front end shows while you browse — each
  // table's playfield, backglass, score display, topper, wheel, flyer and instruction card (PinUP
  // packs, which a table plays in the game, are their own page). Making what's missing for every
  // table at once, the kinds ticked, in the background, one table at a time, with how long it
  // takes; PinUP Popper's part (the media used put in its folders); and every table's media, kind
  // by kind, those it lacks as empty squares — media files dropped onto a table's row are for that
  // table.
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import SearchBox from './SearchBox.svelte';
  import { app, drop, makePictures, notice, openTable, savePrefs } from './store.svelte.js';

  // the kinds a front end shows, each: its words, whether our player makes it (and its Make kind)
  const KINDS = [
    ['playfield', 'Playfield', 'playfield'],
    ['playfield-video', 'Playfield video', 'video'],
    ['backglass', 'Backglass', 'backglass'],
    ['dmd', 'Score display', 'dmd'],
    ['topper', 'Topper', null],
    ['wheel', 'Wheel', 'wheel'],
    ['gameinfo', 'Flyer', null],
    ['gamehelp', 'Instruction card', null],
    ['sound', 'Sound', 'video'],
  ];
  // a kind it has: a picture or a video of it (a playfield picture, which a video isn't)
  const has = (t, k) => (k === 'sound' ? !!t.audio : t.media.some((m) => m.kind === k || (k !== 'playfield' && m.kind === `${k}-video`)));
  // a kind our player found it has none of when last made (no backglass file, no score display)
  const none = (t, make) => !!make && (t.none || []).includes(make);
  // what our player can make of what it lacks: of a Future Pinball table's, the wheel alone, which
  // the screens draw (our player draws VPX's tables); nothing of a page waiting for its table file
  const canMake = (t, make) => !!make && !t.waiting && t.format !== 'fx' && (t.format === 'vpx' || make === 'wheel');
  // why one it lacks can't be made
  const whyNot = (t) => (t.waiting ? 'No table file yet: made once its table is added' : t.format === 'fx' ? 'Pinball FX’s come from VPS or PinUP Popper' : 'The app draws this for VPX’s tables: this one plays in Future Pinball');
  const toMake = (t) => [...new Set(KINDS.filter(([k, , make]) => canMake(t, make) && !has(t, k) && !none(t, make)).map(([, , make]) => make))];
  const NONE = { backglass: 'No backglass file to draw it from', dmd: 'It has no score display' };

  const tables = $derived([...app.tables].filter((t) => !t.hiddenTable).sort((a, b) => a.name.localeCompare(b.name)));
  const wanting = $derived(tables.filter((t) => toMake(t).length));

  // what the app makes, named as a table's Make media names them: each kind, its words for many,
  // and a table lacking one
  const MAKES = [
    ['playfield', 'Playfield picture', 'playfield pictures', 'a playfield picture'],
    ['video', 'Playfield video, with its sound', 'playfield videos with their sound', 'a playfield video with its sound'],
    ['backglass', 'Backglass picture', 'backglass pictures', 'a backglass picture'],
    ['dmd', 'Score display picture', 'score display pictures', 'a score display picture'],
    ['wheel', 'Wheel', 'wheels', 'a wheel'],
  ];
  // what's made for every table: each kind ticked, all of them to begin with; one no table lacks
  // can't be ticked
  let ticked = $state(Object.fromEntries(MAKES.map(([k]) => [k, true])));
  const counts = $derived(Object.fromEntries(MAKES.map(([k]) => [k, tables.filter((t) => toMake(t).includes(k)).length])));
  const chosen = $derived(MAKES.filter(([k]) => ticked[k] && counts[k]).map(([k]) => k));
  const everything = $derived(chosen.length === MAKES.filter(([k]) => counts[k]).length);
  const toMakeNow = (t) => toMake(t).filter((k) => chosen.includes(k));
  const queued = $derived(wanting.filter((t) => toMakeNow(t).length));
  // the kinds ticked in words, where they aren't all those some table lacks
  const listed = (words) => (words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`);
  const what = $derived(everything ? null : listed(MAKES.filter(([k]) => chosen.includes(k)).map(([, , many]) => many)));
  const lack = $derived(everything ? 'some' : chosen.length === 1 ? MAKES.find(([k]) => k === chosen[0])[3] : 'some of these');
  // a quarter of a minute a table our player draws, thirty-five seconds more with its video and its
  // sound; half a second a wheel, which the screens draw
  const cost = (kinds) => (kinds.some((k) => k !== 'wheel') ? 15 : 0) + (kinds.includes('video') ? 35 : 0) + (kinds.includes('wheel') ? 0.5 : 0);
  const seconds = $derived(queued.reduce((n, t) => n + cost(toMakeNow(t)), 0));
  const roughly = (s) => (s < 45 ? 'under a minute' : s < 90 ? 'about 1 minute' : s < 5400 ? `about ${Math.round(s / 60)} minutes` : `about ${(s / 3600).toFixed(1)} hours`);

  let asking = $state(false);
  async function makeAll() {
    asking = false;
    const queue = queued.map((t) => [t.id, toMakeNow(t)]);
    const missing = what;
    const tablesWord = `${queue.length} ${queue.length === 1 ? 'table' : 'tables'}`;
    notice(`Making ${missing ? `the missing ${missing}` : 'what’s missing'} for ${tablesWord}, one at a time: the bar at the top shows how far it’s got.`, { kind: 'done' });
    // all asked at once; the app makes them one table at a time, the rest waiting their turn; what
    // couldn't be made said once at the end, each table's reason in the app's log
    const problems = await Promise.all(queue.map(([id, kinds]) => makePictures(id, { kinds }, { quiet: true, gather: true })));
    const failed = queue.map(([id], n) => problems[n] && (app.tables.find((t) => t.id === id)?.short ?? 'a table')).filter(Boolean);
    const made = queue.length - failed.length;
    notice(`${missing ? `The missing ${missing} are` : 'What was missing is'} made for ${made} ${made === 1 ? 'table' : 'tables'}.`, { kind: 'done' });
    if (failed.length) {
      const named = failed.length <= 5 ? listed(failed) : `${failed.slice(0, 4).join(', ')} and ${failed.length - 4} more`;
      notice(failed.length === 1 ? `${named}’s media couldn’t be made: its row’s Make missing says why.` : `The media of ${failed.length} tables couldn’t be made: ${named}. Each one’s Make missing, on its row, says why.`, { kind: 'problem' });
    }
  }

  // VPinMediaDB: media made for VPS's games, fetched as asked — each kind it has for a table that the
  // table lacks, or has only the app's own of (replaced on the user's word, the app's own kept), a
  // table matched to VPS for sure (its media are named by VPS's games)
  const MDB = [
    ['wheel', 'Wheel', 'wheels'],
    ['backglass', 'Backglass picture', 'backglass pictures'],
    ['playfield', 'Playfield picture', 'playfield pictures'],
    ['playfield-video', 'Playfield video', 'playfield videos'],
    ['dmd', 'Score display picture', 'score display pictures'],
    ['dmd-video', 'Score display video', 'score display videos'],
    ['gameinfo', 'Flyer', 'flyers'],
    ['audio', 'Music', 'music'],
  ];
  const lacks = (t, k) => (k === 'audio' ? !t.audio : k.endsWith('-video') ? !t.media.some((m) => m.kind === k) : !has(t, k));
  const mdbFor = (t) => (t.waiting ? [] : MDB.filter(([k]) => (t.mdb || []).includes(k) && lacks(t, k)).map(([k]) => k));
  // the kinds it has only the app's own of, which VPinMediaDB's replace when the user says so
  const mdbMadeFor = (t) => (t.waiting ? [] : MDB.filter(([k]) => (t.mdbMade || []).includes(k)).map(([k]) => k));
  // a file's usual size, in MB, as VPinMediaDB's were measured: a flyer from 1 to 9, a video's most
  const MB = { wheel: 1, backglass: 2.5, playfield: 3.5, 'playfield-video': 8, dmd: 0.5, 'dmd-video': 3, gameinfo: 4, audio: 1 };
  const sizeSaid = (mb) => (mb < 950 ? `about ${Math.max(10, Math.round(mb / 10) * 10)} MB` : `about ${(mb / 1000).toFixed(1)} GB`);
  const tablesSaid = (n) => `${n} ${n === 1 ? 'table' : 'tables'}`;
  const mdbKnown = $derived(tables.some((t) => (t.mdb || []).length));
  let mdbTicked = $state(Object.fromEntries(MDB.map(([k]) => [k, true])));
  const mdbCounts = $derived(Object.fromEntries(MDB.map(([k]) => [k, tables.filter((t) => mdbFor(t).includes(k)).length])));
  const mdbMadeCounts = $derived(Object.fromEntries(MDB.map(([k]) => [k, tables.filter((t) => mdbMadeFor(t).includes(k)).length])));
  const mdbAny = (k) => mdbCounts[k] + mdbMadeCounts[k];
  // a kind's count in words: how many tables lack it, how many have only the app's own
  const mdbCountSaid = (k) => [mdbCounts[k] && `${mdbCounts[k]} missing`, mdbMadeCounts[k] && `${mdbMadeCounts[k]} made by the app`].filter(Boolean).join(' · ') || 'none to get';
  const mdbChosen = $derived(MDB.filter(([k]) => mdbTicked[k] && mdbAny(k)).map(([k]) => k));
  // each table's kinds ticked: what it lacks; what it has only the app's own of; both
  const queueOf = (kinds) => tables.map((t) => [t, kinds(t).filter((k) => mdbChosen.includes(k))]).filter(([, ks]) => ks.length);
  const mdbQueue = $derived(queueOf(mdbFor));
  const mdbMadeQueue = $derived(queueOf(mdbMadeFor));
  const mdbBoth = $derived(queueOf((t) => [...mdbFor(t), ...mdbMadeFor(t)]));
  const sizeOf = (queue) => queue.reduce((n, [, ks]) => n + ks.reduce((m, k) => m + (MB[k] || 1), 0), 0);
  const mdbWhat = $derived.by(() => {
    const lacking = mdbChosen.filter((k) => mdbCounts[k]);
    return lacking.length === MDB.filter(([k]) => mdbCounts[k]).length ? 'what it has that they lack' : listed(MDB.filter(([k]) => lacking.includes(k)).map(([, , many]) => many));
  });
  const mdbMadeWhat = $derived(listed(MDB.filter(([k]) => mdbChosen.includes(k) && mdbMadeCounts[k]).map(([, , many]) => many)));
  let mdbAsking = $state(false);
  let mdbBusy = $state(false);
  // what's ticked got for each table in the queue; with `replace`, VPinMediaDB's used in place of the
  // app's own
  async function getFromMdb(queue, replace) {
    mdbAsking = false;
    if (!queue.length) return;
    mdbBusy = true;
    const items = queue.map(([t, ks]) => [t.id, ks]);
    notice(`Getting ${replace ? 'media' : mdbWhat} from VPinMediaDB for ${tablesSaid(items.length)}, one at a time: the bar at the top shows how far it’s got.`, { kind: 'done' });
    try {
      const r = await invoke('mediadb_get', { items, replace });
      const kept = r.replaced ? ` ${r.replaced} of them took the place of the app’s own, which ${r.replaced === 1 ? 'is' : 'are'} kept, to switch back to on a table’s page.` : '';
      notice(r.files ? `${r.files} ${r.files === 1 ? 'file' : 'files'} came from VPinMediaDB for ${tablesSaid(r.tables)}: they’re on their pages.${kept}` : 'Nothing came from VPinMediaDB.', { kind: r.files ? 'done' : 'problem' });
      if (r.problems.length) notice(`${r.problems.length === 1 ? 'One file' : `${r.problems.length} files`} couldn’t be fetched: ${r.problems.slice(0, 3).join('; ')}${r.problems.length > 3 ? `; and ${r.problems.length - 3} more, in the app’s log` : ''}.`, { kind: 'problem' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    mdbBusy = false;
  }

  // a row's tables: all, those lacking some kind the app can make, those lacking none
  let showing = $state('all');
  // the search: a table's name
  let query = $state('');
  const rows = $derived((showing === 'missing' ? wanting : showing === 'complete' ? tables.filter((t) => !toMake(t).length) : tables).filter((t) => !query.trim() || t.name.toLowerCase().includes(query.trim().toLowerCase())));

  // PinUP Popper: the media used put in its folders, off unless turned on; every table's on a word
  const popperOn = $derived(!!app.prefs.popperMedia);
  function setPopper(on) {
    app.prefs.popperMedia = on;
    savePrefs();
  }
  let popperAsking = $state(false);
  let busy = $state(false);
  const plural = (w, n) => (n === 1 ? w : w.endsWith('s') ? `${w}es` : `${w}s`);
  // the media a table uses put in PinballX's and PinballY's folders too
  const frontsOn = $derived(!!app.prefs.frontsMedia);
  let frontsAsking = $state(false);
  function setFronts(on) {
    app.prefs.frontsMedia = on;
    savePrefs();
    frontsAsking = false;
  }
  async function askFronts() {
    plan = null;
    frontsAsking = true;
    plan = await invoke('popper_media_plan').catch(() => []);
  }

  const FROM = { VPS: 'from VPS', VPinMediaDB: 'from VPinMediaDB', ours: 'made by the app', Popper: 'of Popper’s own, brought to the front', PinballX: 'of PinballX’s', PinballY: 'of PinballY’s' };

  // the front ends there for the library, and the one a drop's media go in: the user's choice
  // where there's more than one
  let fronts = $state([]);
  let target = $state(null);
  invoke('front_ends').then(([there, into]) => {
    fronts = there;
    target = into;
  }).catch(() => {});
  const others = $derived(fronts.filter((f) => f.key !== 'Popper'));
  function setTarget(key) {
    app.prefs.mediaFrontEnd = key;
    target = key;
    savePrefs();
  }
  let plan = $state(null);
  async function ask() {
    popperAsking = true;
    plan = null;
    plan = await invoke('popper_media_plan').catch(() => []);
  }
  async function putAllIn() {
    popperAsking = false;
    busy = true;
    try {
      const n = await invoke('popper_media_all');
      notice(n ? `${n} ${n === 1 ? 'picture or video' : 'pictures and videos'} put in the front ends’ folders; their own ones kept beside them, numbered.` : 'The front ends show each table’s chosen media already.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    busy = false;
  }
</script>

<div class="page">
  <header>
    <div class="title">
      <h1 class="display">Media</h1>
      <p>The pictures, videos and sound a front end shows while you browse: each table’s playfield, backglass, score display, topper, wheel, flyer and instruction card. A table’s PinUP pack, which it plays in the game, is under PinUP packs.</p>
    </div>
  </header>

  <section class="part" aria-label="Get from VPinMediaDB">
    <h2 class="partname">Get from VPinMediaDB</h2>
    <p class="note">VPinMediaDB is a free collection of front-end media made for the games on VPS: real wheels, backglasses, playfields and their videos, score displays, flyers and music. They’re fetched from it as you ask, checked, and kept on this PC, for tables matched to VPS. Where the app made its own, you’re asked whether to replace them. Get these first: Make what’s missing then draws only what’s left.</p>
    {#if !mdbKnown}
      <p class="soft">VPinMediaDB’s list isn’t here yet: it’s fetched with the Internet as the library is read.</p>
    {:else if !MDB.some(([k]) => mdbAny(k))}
      <p class="soft">VPinMediaDB has nothing your tables lack.</p>
    {:else}
      <div class="makes" role="group" aria-label="What to get">
        {#each MDB as [k, label] (k)}
          <label class="make" class:none={!mdbAny(k)}>
            <input type="checkbox" checked={!!mdbAny(k) && mdbTicked[k]} disabled={!mdbAny(k)} onchange={(e) => (mdbTicked[k] = e.currentTarget.checked)} />
            <span>{label}</span>
            <span class="n">{mdbCountSaid(k)}</span>
          </label>
        {/each}
      </div>
      {#if mdbAsking && mdbMadeQueue.length}
        <!-- where the app made its own: replace them, or leave them (getting only what's missing) -->
        <div class="ask">
          <span>VPinMediaDB has real ones for {tablesSaid(mdbMadeQueue.length)} where the app made its own: {mdbMadeWhat}. Replace the app’s own with them, or leave them? {mdbQueue.length ? `Replacing them: ${sizeSaid(sizeOf(mdbBoth))} to download. Leaving them: ${sizeSaid(sizeOf(mdbQueue))}, for what ${tablesSaid(mdbQueue.length)} lack.` : `${sizeSaid(sizeOf(mdbBoth))} to download.`} One table at a time in the background; the app’s own are kept, to switch back to on a table’s page.</span>
          <button type="button" class="btn small" onclick={() => getFromMdb(mdbBoth, true)}>Replace them</button>
          <button type="button" class="btn small" onclick={() => getFromMdb(mdbQueue, false)}>Leave them</button>
          {#if mdbQueue.length}<button type="button" class="btn small ghost" onclick={() => (mdbAsking = false)}>Cancel</button>{/if}
        </div>
      {:else if mdbAsking && mdbQueue.length}
        <div class="ask">
          <span>Get {mdbWhat} from VPinMediaDB for {tablesSaid(mdbQueue.length)}? {sizeSaid(sizeOf(mdbQueue))} to download, one table at a time in the background; you can use the app meanwhile.</span>
          <button type="button" class="btn small" onclick={() => getFromMdb(mdbQueue, false)}>Get them</button>
          <button type="button" class="btn small ghost" onclick={() => (mdbAsking = false)}>Cancel</button>
        </div>
      {:else}
        <div class="row-line">
          <button type="button" class="btn" disabled={mdbBusy || !mdbBoth.length} onclick={() => (mdbAsking = true)}><Icon name="download" size={16} />{mdbBusy ? 'Getting them…' : 'Get them for all tables'}</button>
          <span class="soft">{mdbBoth.length ? `${tablesSaid(mdbBoth.length)} it has something for · ${mdbMadeQueue.length ? 'up to ' : ''}${sizeSaid(sizeOf(mdbBoth))}` : 'Tick what to get.'}</span>
        </div>
      {/if}
    {/if}
  </section>

  <section class="part" aria-label="Make what’s missing">
    <h2 class="partname">Make what’s missing</h2>
    <p class="note">The app draws a table’s playfield, backglass and score display, films a preview with its sound and draws its wheel, with no window, for every table lacking them. Toppers, flyers and instruction cards come from VPS or PinUP Popper.</p>
    {#if !wanting.length}
      <p class="soft">Every table has all the app can make.</p>
    {:else}
      <div class="makes" role="group" aria-label="What to make">
        {#each MAKES as [k, label] (k)}
          <label class="make" class:none={!counts[k]}>
            <input type="checkbox" checked={!!counts[k] && ticked[k]} disabled={!counts[k]} onchange={(e) => (ticked[k] = e.currentTarget.checked)} />
            <span>{label}</span>
            <span class="n">{counts[k] ? `${counts[k]} missing` : 'none missing'}</span>
          </label>
        {/each}
      </div>
      {#if asking && queued.length}
        <div class="ask">
          <span>Make {what ? `the missing ${what}` : 'what’s missing'} for {queued.length} {queued.length === 1 ? 'table' : 'tables'}? It takes {roughly(seconds)}, one table at a time in the background; you can use the app meanwhile.</span>
          <button type="button" class="btn small" onclick={makeAll}>Make them</button>
          <button type="button" class="btn small ghost" onclick={() => (asking = false)}>Cancel</button>
        </div>
      {:else}
        <div class="row-line">
          <button type="button" class="btn" disabled={app.makingIds.length > 0 || !queued.length} onclick={() => (asking = true)}><Icon name="image" size={16} />Make missing media for all tables</button>
          <span class="soft">{#if !queued.length}Tick what to make.{:else}{queued.length} {queued.length === 1 ? 'table lacks' : 'tables lack'} {lack} · {roughly(seconds)}{/if}{app.makingIds.length ? ` · ${app.makingIds.length} being made now` : ''}</span>
        </div>
      {/if}
    {/if}
  </section>

  {#if app.popper}
  <section class="part" aria-label="PinUP Popper">
    <h2 class="partname">PinUP Popper</h2>
    <p class="note">PinUP Popper shows the pictures and videos kept in its own folders. The ones the app makes, and VPS’s, are kept in the app’s own folders, so Popper doesn’t see them unless they’re copied over.</p>
    <label class="switch"><input type="checkbox" checked={popperOn} onchange={(e) => setPopper(e.currentTarget.checked)} /><span><b>Show the same media in PinUP Popper</b></span></label>
    <ul class="what plain">
      <li><b>On:</b> whichever picture or video you pick on a table’s page (the one with the blue check) is copied into Popper’s folder, so Popper shows the same one. Media you make go in too, where Popper has none.</li>
      <li><b>Nothing of Popper’s is lost:</b> the one Popper had is kept beside it with a number (Name01.png), never deleted. Pick it again and they swap back. A copy put in before goes to the Recycle Bin instead: the picture it copied is still here.</li>
      <li><b>Off:</b> Popper’s folders are left alone. You can still copy one picture over from its own window.</li>
    </ul>
    {#if popperOn}
      {#if popperAsking}
        <div class="ask">
          <span>
            {#if plan === null}Counting what would go in…{:else if !plan.length}Nothing to put in: Popper shows what each table uses already.{:else}Put {plan.reduce((n, [, , k]) => n + k, 0)} in Popper’s folders now — {plan.map(([label, from, n]) => `${n} ${plural(label.toLowerCase(), n)} ${FROM[from]}`).join(', ')}? What you chose goes in front, Popper’s own kept beside it, numbered; where Popper shows nothing on a screen, the one used there fills it.{/if}
          </span>
          <button type="button" class="btn small" disabled={!plan?.length} onclick={putAllIn}>Put them in</button>
          <button type="button" class="btn small ghost" onclick={() => (popperAsking = false)}>Cancel</button>
        </div>
      {:else}
        <div class="row-line"><button type="button" class="btn small" disabled={busy} onclick={ask}><Icon name="download" size={14} />{busy ? 'Putting them in…' : 'Put them in for every table now'}</button></div>
      {/if}
    {/if}
  </section>
  {/if}

  {#if others.length}
    <section class="part" aria-label="Other front ends">
      <h2 class="partname">{others.map((f) => f.name).join(' and ')}</h2>
      {#each others as f (f.key)}
        <p class="note">{f.name}’s media for these tables are in {f.folder}: they show on each table’s page beside the rest, its own marked “{f.name} shows this one”.</p>
      {/each}
      <label class="switch"><input type="checkbox" checked={frontsOn} onchange={(e) => setFronts(e.currentTarget.checked)} /><span><b>Put the media a table uses in {others.map((f) => f.name).join(' and ')}’s folders too</b></span></label>
      <p class="what">When it’s on, the one with the blue check of each kind on a table’s page is put in front in {others.length === 1 ? 'its' : 'their'} folder for that screen, named as {others.length === 1 ? 'it names' : 'each names'} the game’s media, whenever you choose another. Their own one there before is kept beside it, numbered (Name 1.png), never deleted; a copy put in before goes to the Recycle Bin. VPS’s pictures go in as PNGs.</p>
      {#if frontsOn}
        {#if frontsAsking}
          <div class="ask">
            <span>{#if plan === null}Counting what would go in…{:else if !plan.length}Nothing to put in: they show what each table uses already.{:else}Put {plan.reduce((n, [, , k]) => n + k, 0)} in now — {plan.map(([label, from, n]) => `${n} ${plural(label.toLowerCase(), n)} ${FROM[from]}`).join(', ')}? What you chose goes in front, their own one there before kept beside it, numbered.{/if}</span>
            <button type="button" class="btn small" disabled={!plan?.length} onclick={() => { frontsAsking = false; putAllIn(); }}>Put them in</button>
            <button type="button" class="btn small ghost" onclick={() => (frontsAsking = false)}>Cancel</button>
          </div>
        {:else}
          <div class="row-line"><button type="button" class="btn small" disabled={busy} onclick={askFronts}><Icon name="download" size={14} />{busy ? 'Putting them in…' : 'Put them in for every table now'}</button></div>
        {/if}
      {/if}
      {#if fronts.length > 1}
        <label class="choose">
          <span><b>Media you drop in go in</b></span>
          <select class="select" value={target} onchange={(e) => setTarget(e.currentTarget.value)}>
            {#each fronts as f (f.key)}<option value={f.key}>{f.name}’s folders</option>{/each}
          </select>
        </label>
        <p class="what">Each is named as that front end names a table’s media: for its own name for the game, else the table file’s name. The others’ folders aren’t touched.</p>
      {:else}
        <p class="what">Media you drop in go in {others[0].name}’s folders, named as it names each table’s media: for its description of the game, else the table file’s name.</p>
      {/if}
    </section>
  {/if}

  <section class="part" aria-label="Your media">
    <h2 class="partname">Your media</h2>
    <p class="note">The pictures, videos and sound each table shows while you browse, in the library and in cabinet mode (never what it plays with), kind by kind: an empty square is one it hasn’t yet, a dash one it has none to make from. Missing some counts what the app can make; toppers, flyers and instruction cards come from VPS or PinUP Popper. Drop media files onto a table’s row to add them for it.</p>
    <div class="bar">
      <div class="seg" role="radiogroup" aria-label="Which tables show">
        {#each [['all', 'All', tables.length], ['missing', 'Missing some', wanting.length], ['complete', 'Complete', tables.length - wanting.length]] as [key, label, n] (key)}
          <button type="button" role="radio" aria-checked={showing === key} onclick={() => (showing = key)}>{label} <span class="n">{n}</span></button>
        {/each}
      </div>
      <SearchBox bind:value={query} placeholder="Search by table" />
    </div>
    <div class="scroll">
      <div class="grid head" aria-hidden="true">
        <span>Table</span>
        {#each KINDS as [k, label] (k)}<span class="k">{label}</span>{/each}
        <span></span>
      </div>
      {#each rows as t (t.id)}
        {@const make = toMake(t)}
        <div class="grid trow" class:over={drop.dragging && drop.over === t.id} data-drop-table={t.id}>
          <button type="button" class="link" onclick={() => openTable(t.id)}>{t.name}</button>
          {#each KINDS as [k, label, made] (k)}
            {#if has(t, k)}<span class="k" title={label}><Icon name="check" size={15} width={2.4} /></span>
            {:else if none(t, made)}<span class="k dash" title={NONE[made]}>–</span>
            {:else if made && !canMake(t, made)}<span class="k dash" title={whyNot(t)}>–</span>
            {:else}<span class="k" title={`No ${label.toLowerCase()} yet`}><span class="empty"></span></span>{/if}
          {/each}
          <span class="act">{#if make.length}<button type="button" class="btn small ghost" disabled={app.makingIds.includes(t.id)} onclick={() => makePictures(t.id, { kinds: make })}>{app.makingIds.includes(t.id) ? 'Making…' : 'Make missing'}</button>{/if}</span>
        </div>
      {/each}
    </div>
  </section>
</div>

<style>
  .page { padding: 28px 32px 48px; display: flex; flex-direction: column; gap: 26px; max-width: 2200px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px 16px; }
  header { display: flex; flex-wrap: wrap; gap: 16px; align-items: flex-end; justify-content: space-between; }
  .title h1 { font-size: 38px; line-height: 1; }
  .title p { margin: 8px 0 0; color: var(--muted); max-width: 680px; }
  .part { display: flex; flex-direction: column; gap: 10px; padding-top: 22px; border-top: 1px solid var(--line); }
  .partname { margin: 0 0 4px; font-size: 20px; font-weight: 700; color: var(--fg); }
  .note { margin: -4px 0 0; color: var(--faint); font-size: 13px; max-width: 860px; line-height: 1.5; }
  .soft { margin: 0; color: var(--faint); font-size: 13px; }
  .what { margin: 0; color: var(--faint); font-size: 13px; line-height: 1.5; max-width: 860px; }
  .what.plain { padding-left: 18px; display: flex; flex-direction: column; gap: 4px; }
  .what.plain b { color: var(--fg-soft); }
  .row-line { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 14px; }
  .makes { display: flex; flex-wrap: wrap; gap: 8px; }
  .make { display: inline-flex; align-items: center; gap: 8px; height: 34px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--control-line); background: var(--control); color: var(--fg-soft); font-size: 13px; cursor: pointer; }
  .make:has(input:checked) { border-color: var(--accent); color: var(--fg); }
  .make input { margin: 0; accent-color: var(--accent); }
  .make .n { color: var(--faint); font-size: 12px; }
  .make.none { opacity: 0.55; cursor: default; }
  .ask { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 12px; border-radius: 10px; background: var(--control); border: 1px solid var(--control-line); max-width: 960px; }
  .ask span { flex: 1 1 300px; font-size: 13px; color: var(--fg-soft); }
  .switch { display: inline-flex; align-items: center; gap: 8px; font-size: 14px; color: var(--fg); }
  .switch input { accent-color: var(--accent); }
  .choose { display: inline-flex; align-items: center; gap: 10px; font-size: 14px; color: var(--fg); }
  .choose select { height: 32px; }
  .seg { display: inline-flex; align-self: flex-start; border: 1px solid var(--control-line); border-radius: 8px; overflow: hidden; }
  .seg button { height: 32px; padding: 0 14px; border: 0; background: var(--control); color: var(--fg-soft); font-size: 13px; }
  .seg button + button { border-left: 1px solid var(--control-line); }
  .seg button[aria-checked='true'] { background: var(--accent-bg); color: #fff; }
  .seg .n { margin-left: 4px; color: var(--faint); font-size: 12px; }
  .seg button[aria-checked='true'] .n { color: inherit; opacity: 0.75; }
  .scroll { max-height: max(360px, calc(100vh - 300px)); overflow: auto; border-radius: 12px; }
  :global(html[data-whole]) .scroll { max-height: none; }
  .grid { display: grid; grid-template-columns: minmax(200px, 1.6fr) repeat(9, minmax(60px, 0.5fr)) 120px; gap: 6px 10px; align-items: center; }
  .head { position: sticky; top: 0; z-index: 1; padding: 8px 12px; background: var(--bg); font-size: 11px; font-weight: 700; color: var(--faint); text-transform: uppercase; letter-spacing: 0.04em; }
  .trow { padding: 8px 12px; border-radius: 10px; background: var(--card); border: 1px solid var(--card-line); margin-top: 4px; }
  .trow.over { border-color: var(--accent); background: var(--accent-bg); }
  .k { display: flex; justify-content: center; color: var(--good); }
  .head .k { justify-content: center; text-align: center; }
  .empty { width: 22px; height: 16px; border-radius: 4px; outline: 1px dashed var(--control-line); }
  .k.dash { color: var(--faint); }
  .act { display: flex; justify-content: flex-end; }
  .link { padding: 0; border: 0; background: none; color: var(--fg); font: inherit; font-size: 14px; text-align: left; cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .link:hover { color: var(--accent); }
</style>
