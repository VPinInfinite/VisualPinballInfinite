<script>
  // The drop window: each download
  // dropped, the table it brings — matched to VPS — or the table its files are for, every file with
  // where it goes and what's there already, ticked or not; what nothing could place grouped by
  // folder, with a place to choose; its read-me. Nothing is copied until Add.
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import VpsFiles from './VpsFiles.svelte';
  import DropMedia from './DropMedia.svelte';
  import { app, drop, vps, loadVps, addDrop, closeDrop, chooseDropTable, removeFromDrop, unlockDrop, openTable, savePrefs, openLink, tableById, isPack, versioned, notice, playedBy } from './store.svelte.js';

  // nothing dropped yet: Pinball FX's tables, which have no files to drop, found on VPS's list of
  // them and added one by one, the ones the player owns (Steam starts each by its number)
  let fxTables = $state(null);
  let fxQuery = $state('');
  $effect(() => {
    if (!drop.downloads.length && !drop.results && fxTables === null) invoke('fx_on_vps').then((l) => (fxTables = l)).catch(() => (fxTables = []));
  });
  const fxShown = $derived.by(() => {
    const q = fxQuery.trim().toLowerCase();
    const list = fxTables || [];
    return q ? list.filter((f) => `${f.name} ${f.maker} ${f.year ?? ''} ${f.number}`.toLowerCase().includes(q)) : list;
  });
  async function addFx(f) {
    try {
      const id = await invoke('fx_add', { file: f.file });
      fxTables = fxTables.map((x) => (x.file === f.file ? { ...x, added: true } : x));
      notice(`${f.name} is in your library: PLAY starts it in Pinball FX through Steam.`, { kind: 'done', action: { label: 'Open it', run: () => { closeDrop(); openTable(id); } } });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // every table of the library, one that VPX doesn't play with what does after its name
  const tables = $derived([...app.tables].sort((a, b) => a.name.localeCompare(b.name) || playedBy(a).localeCompare(playedBy(b))));
  const inWords = (t) => `${t.name}${t.year ? ` (${t.year})` : ''}${playedBy(t) ? ` · ${playedBy(t)}` : ''}`;
  // the tables being added in the drop, not in the library yet: files can be for them too
  const adding = $derived(
    drop.downloads
      .filter((d) => d.table && !d.installedId)
      .map((d) => ({ id: `new:${d.table.stem}`, name: d.table.sure ? d.table.game || d.table.stem : d.table.ownName || d.table.stem, year: d.table.sure ? d.table.year : null }))
      .filter((t, i, all) => all.findIndex((o) => o.id.toLowerCase() === t.id.toLowerCase()) === i),
  );

  // how a download's table was found, as its tag says it
  // a page for a game VPS lists, for a download whose files say no table of yours: its game found
  // on VPS, the search shown on the download itself, starting from its file's name — and, chosen
  // from For, for a download tied to a table already (`pageFor`)
  let pageFor = $state(null);
  let pageQueries = $state({});
  const untied = (d) => !d.table && !d.forTableId && !d.error && d.rows.length > 0;
  // VPS's list read where the browser hasn't read it yet, once a download needs it
  $effect(() => {
    if (!vps.machines.length && drop.results === null && (drop.downloads || []).some(untied)) loadVps();
  });
  // what its file's name says of its game: `Name (Maker Year) …`, else its words without versions
  function named(d) {
    const file = d.rows.find((r) => r.name)?.name || d.name;
    const stem = file.replace(/\.[^.\s]{1,10}$/, '');
    const m = stem.match(/^(.*?)\s*\(([^()]*?)\s+(\d{4})\)/);
    if (m) return { name: m[1].trim(), maker: m[2].trim().toLowerCase(), year: Number(m[3]) };
    return { name: stem.replace(/_+/g, ' ').replace(/\bv?\d+(\.\d+)+\b|\bv\d+\b/gi, ' ').replace(/\.+/g, ' ').replace(/\s+/g, ' ').trim(), maker: null, year: null };
  }
  const queryOf = (i, d) => pageQueries[i] ?? named(d).name;
  const words = (t) => t.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 1 && !['the', 'and', 'of', 'a'].includes(w));
  // how many of VPS's games each word is in: a word in few says more than one in many (`tribute`)
  const wordCounts = $derived.by(() => {
    const counts = new Map();
    for (const m of vps.machines) for (const w of new Set(words(m.name))) counts.set(w, (counts.get(w) || 0) + 1);
    return counts;
  });
  // VPS's games by the words of the name looked for, the rarest found first, then its maker and year
  function matchesFor(i, d) {
    const want = words(queryOf(i, d));
    if (!want.length) return [];
    const { maker, year } = pageQueries[i] === undefined ? named(d) : { maker: null, year: null };
    const scored = [];
    for (const m of vps.machines) {
      const have = words(m.name);
      const found = want.filter((w) => have.some((h) => h === w || (w.length > 3 && h.startsWith(w))));
      if (!found.length) continue;
      const weight = found.reduce((sum, w) => sum + 1 / Math.sqrt(wordCounts.get(w) || 1), 0);
      const score = weight * 10 + (maker && m.maker?.toLowerCase() === maker ? 1 : 0) + (year && m.year === year ? 1 : 0) - have.length * 0.1;
      scored.push([score, m]);
    }
    return scored.sort((a, b) => b[0] - a[0] || a[1].name.localeCompare(b[1].name)).slice(0, 8).map(([, m]) => m);
  }
  function forChosen(i, d, e) {
    const v = e.currentTarget.value;
    if (v === '__page') {
      // a game to find on VPS for its page instead of the table it's for
      e.currentTarget.value = d.forTableId || '';
      pageFor = i;
      pageQueries = { ...pageQueries, [i]: '' };
      if (!vps.machines.length) loadVps();
    } else if (v) chooseDropTable(i, v);
  }
  const howFound = (d) => (!d.forTableId ? d.forNote : /^(by|named) /.test(d.forNote) ? `Found ${d.forNote}` : d.forNote[0].toUpperCase() + d.forNote.slice(1));

  const stateText = (r) =>
    ({
      new: 'New',
      same: 'There already, the same',
      some: 'Some there already',
      replace: 'A different one there',
      unsorted: 'Yours to place',
    })[r.state] ||
    r.note ||
    'Not copied';

  const size = (bytes) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`);

  const ticked = (i, r) => drop.choices[i]?.include[r];

  // two ticked files going to the same place: only one can be there
  const clash = $derived.by(() => {
    const first = new Map();
    const out = new Set();
    drop.downloads.forEach((d, i) =>
      d.rows.forEach((r, k) => {
        if (!r.to || !ticked(i, k)) return;
        const place = r.to.toLowerCase();
        if (first.has(place)) out.add(first.get(place)).add(`${i}/${k}`);
        else first.set(place, `${i}/${k}`);
      }),
    );
    return out;
  });
  // one left unticked as it goes where another one does
  const samePlace = (i, k, r) => !!r.to && drop.downloads.some((d, j) => d.rows.some((o, m) => (j !== i || m !== k) && o.to && o.to.toLowerCase() === r.to.toLowerCase() && ticked(j, m)));

  /** Whether what's ticked is there already, the same, so there's nothing to copy. */
  const allSame = $derived(drop.downloads.some((d, i) => d.rows.some((r, k) => ticked(i, k) && r.state === 'same')));
  /** The files the Add button copies: every ticked row's, but those there already. */
  const count = $derived(
    drop.downloads.reduce((n, d, i) => n + d.rows.reduce((m, r, k) => m + (ticked(i, k) && r.state !== 'same' ? r.files : 0), 0), 0),
  );
  // what's there already, row by row (asked each time, with Append as well)
  const there = (r) => r.state === 'replace' || r.state === 'some';
  const conflicts = $derived(drop.downloads.flatMap((d, i) => d.rows.map((r, k) => [i, k, r]).filter(([, k, r]) => there(r) && ticked(i, k))));
  // a kind kept in versions needs no choosing: another version unless chosen otherwise
  const unchosen = $derived(conflicts.filter(([i, k, r]) => !drop.choices[i]?.already?.[k] && !versioned(r)).length);
  const ALREADY = {
    version: ['Add as another version', 'The one there kept beside it and the new one played from now; Change… on the table’s page switches back'],
    replace: ['Replace it', 'The old one to the Recycle Bin'],
    keepBoth: ['Keep both', 'The new one beside it, numbered'],
    append: ['Append', 'Its new files added to the folder there; one of the same name replaced'],
    skip: ['Leave it', 'Nothing of it copied'],
  };
  const options = (r) => (versioned(r) ? (isPack(r) ? ['version', 'replace', 'append', 'skip'] : ['version', 'replace', 'skip']) : isPack(r) ? ['replace', 'append', 'skip'] : ['replace', 'keepBoth', 'skip']);
  const anyVersioned = $derived(conflicts.some(([, , r]) => versioned(r)));

  function choose(i, k, v) {
    const c = drop.choices[i];
    const next = { ...(c.already || {}) };
    if (v) next[k] = v;
    else delete next[k];
    c.already = next;
  }

  // every row there already set at once: for a kind kept in versions, keeping both is another
  // version; else a pack's is its Append, a file's Keep both
  function chooseAll(v) {
    for (const [i, k, r] of conflicts) {
      const both = v === 'version' || v === 'keepBoth';
      const w = both ? (versioned(r) ? 'version' : isPack(r) ? 'append' : 'keepBoth') : v;
      choose(i, k, w);
    }
  }

  // the downloads bringing a table the library has another release of (a table maker's collection
  // of updates): each another build of its table, played from now, unless chosen otherwise
  const releases = $derived(drop.downloads.map((d, i) => [d, i]).filter(([d]) => d.sameMachine?.length && d.table && !d.installedId));
  // all of them at once: builds, the new one played or not, or the release there replaced (where
  // there's one; with several, the one chosen on its own)
  function releaseAll(how) {
    for (const [d, i] of releases) {
      const c = drop.choices[i];
      if (!c) continue;
      const one = d.sameMachine.length === 1;
      c.replaces = how === 'replace' && one ? d.sameMachine[0][0] : null;
      c.plays = how === 'plays' || (how === 'replace' && !one) ? d.sameMachine[0][0] : null;
    }
  }

  function put(i, k, key) {
    const c = drop.choices[i];
    if (key) {
      c.put[k] = key;
      c.include[k] = true;
    } else {
      delete c.put[k];
      c.include[k] = false;
    }
  }

  function placeLabel(d, key) {
    return d.places.find((p) => p[0] === key)?.[1] || '';
  }

  // "See them": a second panel beside the downloads, inside the window, with the VPS table a download
  // is — its own, or the library's table it's for — and every file VPS lists for it, with links
  let seeing = $state(null);
  let seeOpen = $state({ tables: true });

  // the library's own folders' common root (its tables', ROMs' and PinUP packs'), said where the files go
  let root = $state('');
  invoke('folders')
    .then((fs) => {
      const parts = fs.filter((f) => ['tables', 'roms', 'pup'].includes(f.key) && f.path).map((f) => f.path.split('\\'));
      if (!parts.length) return;
      let n = parts[0].length;
      for (const p of parts) {
        let k = 0;
        while (k < n && k < p.length && p[k].toLowerCase() === parts[0][k].toLowerCase()) k++;
        n = k;
      }
      if (n > 1) root = parts[0].slice(0, n).join('\\');
    })
    .catch(() => {});

  function vpsOf(d) {
    if (d.table?.gameId && d.table.sure) return { game: d.table.gameId, file: d.table.fileId || null };
    const t = d.forTableId ? tableById(d.forTableId) : null;
    return t?.onVps?.game && !t.guess ? { game: t.onVps.game, file: t.onVps.tableFile || null } : null;
  }

  async function see(d) {
    const v = vpsOf(d);
    if (!v) return;
    if (seeing?.source === d.source) {
      seeing = null;
      return;
    }
    // the release marked: the one dropped, or the user's own the files are for
    const mine = d.table ? 'Dropped' : 'Yours';
    seeing = { source: d.source, view: null, mine };
    seeOpen = { tables: true };
    const view = await invoke('vps_game', v).catch(() => null);
    if (seeing?.source === d.source) seeing = { source: d.source, view, failed: !view, mine };
  }

  // a locked download's password as it's typed, and what was wrong with the last one, by download
  let typed = $state({});
  let wrongPassword = $state({});

  async function unlock(i, d) {
    const said = await unlockDrop(i, typed[d.source] || '');
    if (said === true) {
      delete typed[d.source];
      delete wrongPassword[d.source];
    } else {
      wrongPassword[d.source] = said;
    }
  }

  const pct = $derived(drop.progress && drop.progress.total ? Math.round((drop.progress.done / drop.progress.total) * 100) : 0);

  function close() {
    if (!drop.busy) closeDrop();
  }

  function key(e) {
    if (e.key === 'Escape') close();
  }

  const title = $derived(
    drop.results ? 'Added' : drop.downloads.length === 0 ? 'Add tables' : drop.downloads.length === 1 ? 'Adding a download' : `Adding ${drop.downloads.length} downloads`,
  );
</script>

<svelte:window onkeydown={key} />

<div class="scrim">
  <div class="win" class:seeing={!!seeing && !drop.results} role="dialog" aria-modal="true" aria-labelledby="drop-title">
    <header>
      <div>
        <h1 id="drop-title" class="display">{title}</h1>
        <p>
          {#if drop.results}What was copied, download by download.{:else if drop.downloads.length}Dropped on the window. Nothing is copied until you say so; more files dropped here join them.{:else}Drop table downloads — files, folders or archives (zip, 7-Zip, RAR) — anywhere on this window.{/if}
        </p>
      </div>
      <button type="button" class="btn icon ghost" aria-label="Close" onclick={close} disabled={drop.busy}><Icon name="x" /></button>
    </header>

    <div class="columns">
    <div class="body">
      {#if drop.error}<p class="problem">{drop.error}</p>{/if}

      {#if drop.results}
        {#each drop.results as res (res.name)}
          <article class="dl">
            <div class="dl-head"><b>{res.name}</b></div>
            {#if res.problem}
              <p class="problem">{res.problem}</p>
            {:else}
              {@const a = res.added}
              <ul class="done">
                <li>{a.copied === 0 ? 'Nothing new to copy' : a.copied === 1 ? '1 file copied' : `${a.copied} files copied`}{a.bytes ? `, ${size(a.bytes)}` : ''}</li>
                {#if a.replaced}<li>{a.replaced} replaced — the old ones are in the Recycle Bin</li>{/if}
                {#if a.keptBoth}<li>{a.keptBoth} kept beside the old ones, numbered</li>{/if}
                {#if a.versionsKept}<li>The old {a.versionsKept === 1 ? 'one' : 'ones'} kept as another version — Change… on the table’s page switches back</li>{/if}
                {#if a.keptOnce}<li>{a.keptOnce} the same as a version kept, file for file, so kept once</li>{/if}
                {#if a.same}<li>{a.same} there already, left as they were</li>{/if}
                {#if a.skipped}<li>{a.skipped} not copied, as you chose</li>{/if}
                {#if a.removed}<li>{a.removed} old {a.removed === 1 ? 'file' : 'files'} of a replaced pack that the new one hasn’t — in the Recycle Bin</li>{/if}
                {#each a.problems as p (p)}<li class="bad">{p}</li>{/each}
              </ul>
              {#each res.tables.filter((t) => !t.sure) as t (t.id)}
                <p class="check warn">
                  <Icon name="alert" size={14} width={2.4} />{t.name} isn’t surely found on VPS: confirm its match on its page.
                  {#if tableById(t.id)}<button type="button" class="btn small" onclick={() => { closeDrop(); openTable(t.id, app.tables.map((x) => x.id)); }}>Open its page</button>{/if}
                </p>
              {/each}
              {#each res.tested as [table, look, text] (table)}
                <p class="check {look}"><Icon name={look === 'good' ? 'check' : 'alert'} size={14} width={2.4} />Tested {table}: {text}</p>
              {/each}
              {#each res.layouts || [] as said (said)}
                <p class="check good"><Icon name="check" size={14} width={2.4} />{said}</p>
              {/each}
            {/if}
          </article>
        {/each}
      {:else}
        {#if drop.busy && !drop.progress}<p class="soft">Looking inside…</p>{/if}
        {#each drop.downloads as d, i (d.source)}
          <article class="dl">
            <div class="dl-head">
              <b>{d.name}</b><span>{d.what}</span>
              {#if !d.error && vpsOf(d)}
                <button type="button" class="btn small ghost see" aria-pressed={seeing?.source === d.source} onclick={() => see(d)}><Icon name="search" size={14} />{seeing?.source === d.source ? 'Hide VPS' : 'See them on VPS'}</button>
              {/if}
              <!-- out of this drop only: the file itself stays where it is -->
              <button type="button" class="btn icon ghost small out" aria-label="Take {d.name} out of this drop" title="Take it out of this drop (the file stays where it is)" disabled={drop.busy} onclick={() => { if (seeing?.source === d.source) seeing = null; removeFromDrop(i); }}><Icon name="x" size={16} /></button>
            </div>
            {#if d.error && d.locked}
              <!-- locked with a password: typed here, kept by the app once it opens it -->
              <form class="unlock" onsubmit={(e) => { e.preventDefault(); unlock(i, d); }}>
                <p class="problem">It’s locked with a password. Type it to open it: its maker gives it with the download.</p>
                <div class="unlock-row">
                  <input class="select keyin" type="password" autocomplete="off" spellcheck="false" placeholder="Its password" aria-label="{d.name}’s password" bind:value={typed[d.source]} disabled={drop.busy} />
                  <button type="submit" class="btn small" disabled={drop.busy || !typed[d.source]}>Open it</button>
                  {#if wrongPassword[d.source]}<span class="bad">{wrongPassword[d.source]}</span>{/if}
                </div>
                <p class="soft small">The app keeps a password that opens a download, to try on the next one locked.</p>
              </form>
            {:else if d.error}
              <p class="problem">{d.error}</p>
            {:else}
              {#if d.table}
                {@const t = d.table}
                <div class="match">
                  <div class="who">
                    {#if t.sure}
                      <b>{t.game || t.stem}</b>
                      <span>{[t.maker, t.year].filter(Boolean).join(' ')}{t.version ? ` · release ${t.version}` : ''}{t.authors.length ? ` by ${t.authors.slice(0, 3).join(', ')}${t.authors.length > 3 ? ` +${t.authors.length - 3}` : ''}` : ''}</span>
                    {:else}
                      <!-- only a guess on VPS: named as its own file names it -->
                      <b>{t.ownName || t.stem}</b>
                      <span>{[t.ownVersion ? `release ${t.ownVersion}` : '', t.ownAuthors ? `by ${t.ownAuthors}` : ''].filter(Boolean).join(' ') || t.file}</span>
                    {/if}
                  </div>
                  <div class="tags">
                    <span class="tag" class:guess={!t.sure}>{t.sure ? `Found on VPS ${t.how}` : t.gameId ? `Our guess on VPS: ${t.game}${t.year ? ` (${[t.maker, t.year].filter(Boolean).join(' ')})` : ''}, to confirm on its page once added` : 'Not on VPS'}</span>
                    {#if t.gameName && t.pinmame}<span class="tag">Its machine: {t.gameName}</span>{/if}
                    {#if d.installedId}<button type="button" class="tag link" onclick={() => { closeDrop(); openTable(d.installedId, app.tables.map((x) => x.id)); }}>In your library already</button>{/if}
                    {#if d.joins}<span class="tag" title="The files already there for it take the table's name, as VPX and B2S look for them">Its page is waiting for it: it joins {d.joins}</span>{/if}
                  </div>
                </div>
              {:else}
                <div class="match">
                  <label class="for">
                    <span>For</span>
                    <select class="select" value={d.forTableId || ''} onchange={(e) => forChosen(i, d, e)} disabled={drop.busy}>
                      {#if !d.forTableId}<option value="">Choose its table…</option>{/if}
                      {#if d.newPage}<option value="page:{d.newPage.game}">A new page: {d.newPage.stem}</option>{/if}
                      <option value="__page">A new page from VPS…</option>
                      {#if adding.length}
                        <optgroup label="Being added">
                          {#each adding as t (t.id)}<option value={t.id}>{t.name}{t.year ? ` (${t.year})` : ''}</option>{/each}
                        </optgroup>
                        <optgroup label="In your library">
                          {#each tables as t (t.id)}<option value={t.id}>{inWords(t)}</option>{/each}
                        </optgroup>
                      {:else}
                        {#each tables as t (t.id)}<option value={t.id}>{inWords(t)}</option>{/each}
                      {/if}
                    </select>
                  </label>
                  {#if d.forNote}<span class="tag" class:guess={!d.forTableId || d.forNote === 'being added with it' || !!d.newPage}>{howFound(d)}</span>{/if}
                </div>
                {#if untied(d) || pageFor === i}
                  <!-- the game its page is made for, found among VPS's: its file's name to start with -->
                  {@const found = vps.machines.length ? matchesFor(i, d) : []}
                  <div class="pagefind">
                    <span class="pf-label">{untied(d) ? 'Not one of your tables? Its game on VPS, for a page of its own:' : 'A page for a game on VPS instead:'}</span>
                    <input class="select" value={queryOf(i, d)} oninput={(e) => (pageQueries = { ...pageQueries, [i]: e.currentTarget.value })} placeholder="The game’s name, as VPS lists it" aria-label="The game’s name, as VPS lists it" />
                    {#if pageFor === i}<button type="button" class="btn small ghost" onclick={() => (pageFor = null)}>Cancel</button>{/if}
                    <div class="pf-games">
                      {#if !vps.machines.length}
                        <span class="soft">Reading VPS’s list…</span>
                      {:else if !found.length}
                        <span class="soft">No game on VPS by that name: try fewer words.</span>
                      {:else}
                        {#each found as m (m.id)}
                          <button type="button" class="btn small" disabled={drop.busy} onclick={() => { pageFor = null; chooseDropTable(i, `page:${m.id}`); }}>{m.name}{m.maker || m.year ? ` (${[m.maker, m.year].filter(Boolean).join(' ')})` : ''}</button>
                        {/each}
                      {/if}
                    </div>
                  </div>
                {/if}
              {/if}
              {#each d.notes as n (n)}<p class="note">{n}</p>{/each}
              {#if d.sameMachine?.length && d.table && !d.installedId}
                {@const c = drop.choices[i]}
                {@const gone = d.sameMachine.find(([id]) => id === c.replaces)}
                {@const yours = tableById(d.sameMachine[0][0])?.short || d.sameMachine[0][1]}
                <div class="release" role="radiogroup" aria-label="Your library has this machine already">
                  <span>Your library has {d.sameMachine.length === 1 ? 'another release' : 'other releases'} of this machine.</span>
                  <label><input type="radio" name="release-{i}" checked={!c.replaces && !!c.plays} onchange={() => { c.replaces = null; c.plays = d.sameMachine[0][0]; }} />Add it as a build of {yours}, and play it</label>
                  <label><input type="radio" name="release-{i}" checked={!c.replaces && !c.plays} onchange={() => { c.replaces = null; c.plays = null; }} />Add it as a build of {yours}, still playing yours</label>
                  {#each d.sameMachine as [id, stem] (id)}
                    <label><input type="radio" name="release-{i}" checked={c.replaces === id} onchange={() => { c.replaces = id; c.plays = null; }} />Replace {stem}</label>
                  {/each}
                  {#if gone}<span class="soft">{gone[1]} and its own files — its backglass, its settings file — go to the Recycle Bin once the new one is in; your plays, heart, stars and playlists carry over to it.</span>{/if}
                </div>
              {/if}

              <table class="files">
                <thead><tr><th class="tick"><span class="visually-hidden">Add</span></th><th>What</th><th>File</th><th>Goes to</th><th>Now</th></tr></thead>
                <tbody>
                  {#each d.rows as r, k (k)}
                    {#if !r.media}
                    <tr class={r.state}>
                      <td class="tick">
                        {#if r.state !== 'skip' && r.state !== 'unsorted'}
                          <input type="checkbox" aria-label="Add {r.name}" checked={ticked(i, k)} onchange={(e) => (drop.choices[i].include[k] = e.currentTarget.checked)} />
                        {/if}
                      </td>
                      <td class="what">{r.label}</td>
                      <td class="name" title={r.name}>{r.name}{#if r.files > 1}<span class="many"> · {r.files} files, {size(r.size)}</span>{/if}</td>
                      <td class="to">
                        {#if r.state === 'unsorted'}
                          <select class="select small" aria-label="Where {r.name} goes" value={drop.choices[i].put[k] || ''} onchange={(e) => put(i, k, e.currentTarget.value)}>
                            <option value="">Leave it out</option>
                            {#each d.places as [pk, label] (pk)}<option value={pk}>{label}</option>{/each}
                          </select>
                        {:else if r.to}
                          <span title={r.to}>{r.folder}</span>
                        {:else}
                          <span class="soft">—</span>
                        {/if}
                      </td>
                      <td class="now">
                        {#if there(r) && ticked(i, k)}
                          {@const v = drop.choices[i].already?.[k] || (versioned(r) ? 'version' : '')}
                          <select class="select small" class:ask={!v} aria-label="{r.name} is there already: what to do" value={v} title={v ? ALREADY[v][1] : ''} onchange={(e) => choose(i, k, e.currentTarget.value)}>
                            <option value="">{r.state === 'some' ? 'Some there: choose…' : 'There already: choose…'}</option>
                            {#each options(r) as o (o)}<option value={o}>{ALREADY[o][0]}{isPack(r) && o === 'replace' ? ' — the whole pack' : ''}</option>{/each}
                          </select>
                        {:else}
                          {r.state === 'unsorted' && drop.choices[i].put[k] ? `To ${placeLabel(d, drop.choices[i].put[k]).toLowerCase()}` : stateText(r)}
                        {/if}
                      </td>
                    </tr>
                    {#if r.check || (r.note && r.state !== 'skip' && r.state !== 'unsorted') || (r.to && samePlace(i, k, r)) || (r.windows && ticked(i, k))}
                      <tr class="sub">
                        <td></td>
                        <td colspan="4">
                          <div class="subtext">
                            {#if r.to && samePlace(i, k, r)}<span class="check {clash.has(`${i}/${k}`) ? 'bad' : 'warn'}"><Icon name="alert" size={14} width={2.4} />Another file in this drop goes to the same place, {r.to.split(/[\\/]/).pop()}: only one can be there{clash.has(`${i}/${k}`) ? ' — untick one' : ''}</span>{/if}
                            {#if r.note && r.state !== 'skip' && r.state !== 'unsorted'}<span class="rnote">{r.note[0].toUpperCase() + r.note.slice(1)}</span>{/if}
                            {#if r.check}<span class="check {r.check.look}"><Icon name={r.check.look === 'good' ? 'check' : 'alert'} size={14} width={2.4} />{r.check.text}</span>{/if}
                            {#if r.windows && ticked(i, k)}
                              <!-- a table's own settings file setting its windows: the user's screens, or the table's -->
                              <fieldset class="ownwin">
                                <legend>It sets its own windows</legend>
                                <span class="rnote">{r.windows.join('; ')}. VPX would use these for this table instead of your screens. Its other settings, like the table’s own options, come in either way.</span>
                                <span class="ownwin-choice">
                                  <label><input type="radio" name="win-{i}-{k}" checked={!drop.choices[i].keepWindows?.[k]} onchange={() => ((drop.choices[i].keepWindows ??= {})[k] = false)} />Use my screens</label>
                                  <label><input type="radio" name="win-{i}-{k}" checked={!!drop.choices[i].keepWindows?.[k]} onchange={() => ((drop.choices[i].keepWindows ??= {})[k] = true)} />Keep the table’s</label>
                                </span>
                              </fieldset>
                            {/if}
                          </div>
                        </td>
                      </tr>
                    {/if}
                    {/if}
                  {/each}
                </tbody>
              </table>
              {#if d.rows.some((r) => r.media)}<DropMedia {d} {i} />{/if}
              {#if d.readme}
                <details class="readme"><summary>Its read-me</summary><pre>{d.readme}</pre></details>
              {/if}
            {/if}
          </article>
        {/each}
        {#if !drop.downloads.length && !drop.busy}
          <!-- nothing dropped: Pinball FX's tables, which no download brings, found and added -->
          <section class="fx-add" aria-labelledby="fx-add-title">
            <h2 id="fx-add-title">Pinball FX’s tables</h2>
            <p class="soft">They play in Pinball FX through Steam, with nothing to download: find the ones you own and add them.</p>
            <input class="select fx-find" type="search" placeholder="Find a Pinball FX table" bind:value={fxQuery} aria-label="Find a Pinball FX table" />
            {#if fxTables === null}
              <p class="soft">Reading VPS’s list…</p>
            {:else if !fxTables.length}
              <p class="soft">VPS’s list isn’t read yet: try again in a moment.</p>
            {:else if !fxShown.length}
              <p class="soft">None of Pinball FX’s tables on VPS is named so.</p>
            {:else}
              <ul class="fx-list">
                {#each fxShown as f (f.file)}
                  <li>
                    {#if f.picture}<img src={f.picture} alt="" loading="lazy" />{:else}<span class="fx-pic"></span>{/if}
                    <span class="fx-name"><b>{f.name}</b><span class="soft">{[f.maker, f.year].filter(Boolean).join(' · ')}{f.maker || f.year ? ' · ' : ''}table {f.number}</span></span>
                    {#if f.added}
                      <span class="fx-in"><Icon name="check" size={14} width={2.4} />In your library</span>
                    {:else}
                      <button type="button" class="btn small" onclick={() => addFx(f)}><Icon name="plus" size={14} />Add</button>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        {/if}
      {/if}
    </div>
    {#if seeing && !drop.results}
      <aside class="see-panel" aria-label="On VPS">
        {#if !seeing.view}
          <p class="soft">{seeing.failed ? 'VPS’s list isn’t at hand just now.' : 'Looking…'}</p>
        {:else}
          {@const g = seeing.view}
          <div class="see-head">
            {#if g.picture}<img src={g.picture} alt="" />{/if}
            <div class="see-who">
              <b>{g.name}</b>
              <span>{[g.maker, g.year].filter(Boolean).join(' · ')}</span>
              <button type="button" class="btn small" onclick={() => openLink(g.link)}><Icon name="ext" size={14} />On VPS’s site</button>
            </div>
            <button type="button" class="btn icon ghost" aria-label="Hide VPS" onclick={() => (seeing = null)}><Icon name="x" size={16} /></button>
          </div>
          <VpsFiles kinds={g.kinds} bind:open={seeOpen} mine={seeing.mine} />
        {/if}
      </aside>
    {/if}
    </div>

    <footer>
      {#if drop.progress}
        <div class="progress" role="status">
          {#if drop.progress.testing}
            <span>Testing {drop.progress.testing}: running it in VPX, unseen and unheard, for about 10 seconds…</span>
          {:else}
            <span>Adding {drop.progress.name || '…'}{drop.progress.of > 1 ? ` (${drop.progress.download + 1} of ${drop.progress.of})` : ''}</span>
            <div class="bar"><div style="width: {pct}%"></div></div>
          {/if}
        </div>
      {:else if drop.results}
        <span class="where">The library is read again to show them.</span>
        <button type="button" class="btn save" onclick={closeDrop}><Icon name="check" />Done</button>
      {:else}
        {#if releases.length > 1}
          <div class="already" role="group" aria-label="Tables your library has already">
            <span>{releases.length} of these tables are in your library already. All of them:</span>
            <div class="seg">
              <button type="button" onclick={() => releaseAll('plays')} title="Each another build of your table, played from now: yours stays a tab on its page">Builds, the new ones played</button>
              <button type="button" onclick={() => releaseAll('build')} title="Each another build of your table: the one played last still plays">Builds, yours still played</button>
              <button type="button" onclick={() => releaseAll('replace')} title="Yours, and its own files, to the Recycle Bin once the new one is in: your plays, heart, stars and playlists carry over. Where you have two releases of it, choose on its own">Replace yours</button>
            </div>
          </div>
        {/if}
        {#if conflicts.length}
          <div class="already" role="group" aria-label="What is there already">
            <span>{conflicts.length === 1 ? 'One is there already' : `${conflicts.length} are there already`}{unchosen ? `, ${unchosen} still to choose for` : ''}. All of them:</span>
            <div class="seg">
              {#if anyVersioned}<button type="button" onclick={() => chooseAll('version')} title="Packs, colorings, POVs, settings and physics: the one there kept beside the new one, to switch back on the table’s page. Other files: kept beside it, numbered">Add as other versions</button>{/if}
              <button type="button" onclick={() => chooseAll('replace')}>Replace</button>
              <button type="button" onclick={() => chooseAll('keepBoth')} title={anyVersioned ? 'A pack’s new files are appended to it; a pack, coloring, POV, settings or physics kept as another version' : 'A pack’s new files are appended to it'}>Keep both / Append</button>
              <button type="button" onclick={() => chooseAll('skip')}>Leave</button>
              <button type="button" onclick={() => chooseAll(null)}>Ask each</button>
            </div>
            <span class="soft">Replaced files go to the Recycle Bin</span>
          </div>
        {/if}
        <span class="where">Into your library’s folders, the ones VPX plays from{root ? `, under ${root}` : ''}.</span>
        <label class="test-new" title="Each table added runs in VPX for about 10 seconds, unseen and unheard: its script, and its machine for a ROM table">
          <input type="checkbox" checked={!!app.prefs.testNewTables} onchange={(e) => { app.prefs.testNewTables = e.currentTarget.checked; savePrefs(); }} />Test new tables after adding them
        </label>
        <button type="button" class="btn ghost" onclick={close} disabled={drop.busy}>Cancel</button>
        <button type="button" class="btn save" onclick={addDrop} disabled={drop.busy || count === 0 || unchosen > 0 || clash.size > 0} title={unchosen ? 'Choose first what to do with each that is there already' : clash.size ? 'Two ticked files go to the same place: untick one' : count === 0 && allSame ? 'What’s ticked is there already, the same files' : undefined}><Icon name="download" />{clash.size ? 'Two go to the same place' : unchosen ? `Choose for ${unchosen} there already` : count === 0 && allSame ? 'Nothing new to add' : count === 1 ? 'Add 1 file' : `Add ${count} files`}</button>
      {/if}
    </footer>
  </div>
</div>

<style>
  /* Pinball FX's tables, found and added where nothing's dropped */
  .fx-add { display: flex; flex-direction: column; gap: 10px; margin-top: 8px; }
  .fx-add h2 { margin: 0; font-size: 18px; }
  .fx-find { max-width: 420px; }
  .fx-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 46vh; overflow-y: auto; }
  .fx-list li { display: flex; align-items: center; gap: 12px; padding: 6px 10px; border-radius: 10px; background: #161c27; border: 1px solid #222a3a; }
  .fx-list img, .fx-pic { flex: 0 0 auto; width: 34px; height: 56px; border-radius: 5px; object-fit: cover; background: var(--picture-bg); }
  .fx-name { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .fx-in { display: inline-flex; align-items: center; gap: 6px; color: var(--good); font-size: 13px; }
  .scrim {
    position: fixed; inset: 0; z-index: 40; background: rgba(5, 7, 11, 0.72);
    display: flex; align-items: center; justify-content: center; padding: 28px;
  }
  .win {
    width: min(1120px, 100%); max-height: 100%; display: flex; flex-direction: column;
    background: var(--panel); border: 1px solid var(--panel-line); border-radius: 18px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
  }
  .win.seeing { width: min(1560px, 100%); }
  .columns { flex: 1; min-height: 0; display: flex; }
  .columns > .body { flex: 1; min-width: 0; }
  .see-panel {
    flex: 0 0 420px; overflow: auto; padding: 16px 20px; border-left: 1px solid var(--line-soft);
    display: flex; flex-direction: column; gap: 12px;
  }
  .see-head { display: flex; gap: 12px; align-items: flex-start; }
  .see-head img { width: 120px; height: 90px; border-radius: 8px; object-fit: cover; background: var(--picture-bg); flex: 0 0 auto; }
  .see-who { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .see-who b { font-size: 15px; }
  .see-who span { color: var(--faint); font-size: 13px; }
  .dl-head .see { margin-left: auto; }
  .dl-head .out { align-self: center; color: var(--muted); }
  .dl-head .see + .out { margin-left: 0; }
  .dl-head .out:first-of-type { margin-left: auto; }
  .dl-head .out:hover:not(:disabled) { color: #f0a8a8; }
  header { display: flex; justify-content: space-between; gap: 16px; padding: 22px 24px 14px; border-bottom: 1px solid var(--line-soft); }
  h1 { font-size: 30px; line-height: 1.05; }
  header p { margin: 6px 0 0; color: var(--muted); }
  .body { overflow: auto; padding: 16px 24px; display: flex; flex-direction: column; gap: 14px; min-height: 120px; }
  .soft { color: var(--faint); }
  .problem { margin: 0; padding: 10px 14px; border-radius: 10px; background: #2a1820; border: 1px solid #5a2a3a; }
  .unlock { display: flex; flex-direction: column; gap: 8px; }
  .unlock-row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .unlock-row input { width: 260px; }
  .unlock-row .bad { color: var(--bad, #ff6b81); }
  .unlock .small { margin: 0; font-size: 12px; }
  .dl { border: 1px solid var(--card-line); background: var(--card); border-radius: 14px; padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
  .dl-head { display: flex; gap: 10px; align-items: baseline; flex-wrap: wrap; }
  .dl-head b { font-size: 15px; }
  .dl-head span { color: var(--faint); font-size: 13px; }
  .match { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; justify-content: space-between; }
  .who { display: flex; flex-direction: column; }
  .who b { font-size: 17px; }
  .who span { color: var(--muted); font-size: 13px; }
  .tags { display: flex; gap: 8px; flex-wrap: wrap; }
  .tag { font-size: 12px; padding: 4px 10px; border-radius: 999px; background: #143024; color: var(--good); border: 0; }
  .tag.guess { background: #2a2414; color: var(--warn); }
  .pagefind { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-top: 10px; }
  .pagefind .pf-label { color: var(--muted); font-size: 13px; flex: 1 1 100%; }
  .pagefind input { flex: 1 1 260px; min-width: 0; max-width: 480px; }
  .pf-games { display: flex; flex-wrap: wrap; gap: 6px; flex: 1 1 100%; }
  .tag.link { cursor: pointer; background: var(--accent-bg); color: #e9f6ff; }
  .for { display: flex; gap: 10px; align-items: center; }
  .for span { color: var(--fg-soft); }
  .note { margin: 0; font-size: 13px; color: var(--warn); }
  .files { width: 100%; border-collapse: collapse; font-size: 13px; table-layout: fixed; }
  .files th { text-align: left; font-weight: 600; color: var(--faint); font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; padding: 4px 6px; }
  .files td { padding: 6px; border-top: 1px solid var(--line-soft); vertical-align: middle; }
  .tick { width: 34px; }
  .what { width: 170px; color: var(--fg-soft); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .many { color: var(--faint); }
  .to { width: 210px; }
  .now { width: 190px; color: var(--muted); }
  tr.new .now { color: var(--good); }
  tr.replace .now { color: var(--warn); }
  tr.skip td { color: var(--faint); }
  tr.unsorted .now { color: var(--warn); }
  tr.sub td { border-top: 0; padding-top: 0; }
  .subtext { display: flex; flex-direction: column; gap: 3px; font-size: 12px; }
  .rnote { color: var(--faint); }
  /* a table's own settings file's windows: the user's screens, or the table's */
  .ownwin { margin: 6px 0 4px; padding: 10px 12px; border-radius: 10px; background: #101c31; border: 1px solid #36507a; display: flex; flex-direction: column; gap: 8px; font-size: 13px; }
  .ownwin legend { padding: 0 6px; font-weight: 600; color: var(--fg); }
  .ownwin .rnote { color: var(--fg-soft); line-height: 1.45; }
  .ownwin-choice { display: flex; flex-wrap: wrap; gap: 6px 22px; }
  .ownwin-choice label { display: inline-flex; align-items: center; gap: 8px; min-height: 32px; cursor: pointer; }
  .check { display: inline-flex; align-items: flex-start; gap: 6px; line-height: 1.4; }
  .check.good { color: var(--good); }
  .check.warn { color: var(--warn); }
  .check.bad { color: var(--bad); }
  p.check { margin: 6px 0 0; font-size: 13px; }
  .test-new { display: inline-flex; align-items: center; gap: 8px; font-size: 13px; color: var(--fg-soft); }
  .select.small { height: 30px; font-size: 12px; max-width: 200px; }
  .select.small.ask { border-color: var(--warn); color: var(--warn); }
  .readme summary { cursor: pointer; color: var(--accent); font-size: 13px; }
  .readme pre { margin: 8px 0 0; white-space: pre-wrap; font: inherit; font-size: 13px; color: var(--fg-soft); background: var(--bg); padding: 10px 12px; border-radius: 8px; }
  .done { margin: 0; padding-left: 18px; color: var(--fg-soft); display: flex; flex-direction: column; gap: 2px; }
  .done .bad { color: var(--bad); }
  footer { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: flex-end; padding: 14px 24px 18px; border-top: 1px solid var(--line-soft); }
  .where { flex: 1 1 320px; color: var(--faint); font-size: 12px; }
  .save { background: var(--accent-bg); border-color: var(--accent); }
  .already { flex: 1 1 100%; display: flex; gap: 10px; align-items: center; flex-wrap: wrap; font-size: 13px; color: var(--fg-soft); }
  .seg { display: inline-flex; border: 1px solid var(--control-line); border-radius: 8px; overflow: hidden; }
  .seg button { height: 30px; padding: 0 12px; border: 0; background: var(--control); color: var(--fg-soft); font-size: 13px; }
  .seg button + button { border-left: 1px solid var(--control-line); }
  .seg button[aria-pressed='true'] { background: var(--accent-bg); color: #fff; }
  .progress { flex: 1; display: flex; flex-direction: column; gap: 8px; }
  .bar { height: 8px; border-radius: 999px; background: var(--control); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 0.2s; }
  .release { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 16px; margin: 6px 0 10px; padding: 10px 12px; border-radius: 10px; background: rgba(76, 194, 255, 0.06); border: 1px solid var(--panel-line); font-size: 13px; }
  .release > span:first-child { flex: 1 1 100%; color: var(--fg-soft); }
  .release label { display: inline-flex; align-items: center; gap: 6px; cursor: pointer; }
  .release .soft { flex: 1 1 100%; }
</style>
