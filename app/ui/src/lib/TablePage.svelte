<script>
  // A table's own page (a full page): its picture large with its other media, PLAY and the
  // small tools, VPS's facts, what it holds, and every file VPS lists for it; the previous and next
  // table by the arrows, the arrow keys, or a controller's LB and RB: a video's own first picture
  // in the strip; a picture or video deleted, or one of VPS's hidden, on a right-click; the user's
  // plays — a play log and their own details under the links; and in a wide window, the high
  // scores, the play log and VPS's files up the right-hand side; each kind of picture or video one
  // stack, the one used (a blue check) on top; the play log under the links; the high scores to the right of the table, What it holds and
  // More on VPS beside each other below, their tops in line, with no gap under the pictures.
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import Icon from './Icon.svelte';
  import VpsFiles from './VpsFiles.svelte';
  import TableSettings from './TableSettings.svelte';
  import HighScores from './HighScores.svelte';
  import PlayLog, { lasted } from './PlayLog.svelte';
  import MakeMedia from './MakeMedia.svelte';
  import VpsPick from './VpsPick.svelte';
  import ChangeRom from './ChangeRom.svelte';
  import BackglassPick from './BackglassPick.svelte';
  import Versions from './Versions.svelte';
  import DmdPlace from './DmdPlace.svelte';
  import MakeAltSound from './MakeAltSound.svelte';
  import ColourIt from './ColourIt.svelte';
  import ScriptEditor from './ScriptEditor.svelte';
  import PupLayout from './PupLayout.svelte';
  import Screenshots from './Screenshots.svelte';
  import Reader from './Reader.svelte';
  import EditDetails from './EditDetails.svelte';
  import Stars from './Stars.svelte';
  import { onDestroy, tick, untrack } from 'svelte';
  import MediaStack from './MediaStack.svelte';
  import ScreensPage from './Screens.svelte';
  import PicturePage from './Picture.svelte';
  import CabinetPage from './Cabinet.svelte';
  import { app, savePrefs, tableById, goLibrary, openTable, play, setFavourite, setRating, showFile, openLink, notice, problems, chooseVps, testTable, renamePacks, togglePlaylist, newPlaylist, inspect, combined, isFavourite, ratingOf, inPlaylist, openWeb, closeWeb, colorsNot, mediaWord, ownMediaOf, vps as browser, newerSaid } from './store.svelte.js';
  import Builds from './Builds.svelte';
  import WebPanel from './WebPanel.svelte';

  // its achievement packs, for What it holds' Achievements row: each with how many of its
  // achievements are earned, and a bin that deletes it for good, asked first
  let achPacks = $state([]);
  let askingPack = $state(null);
  async function loadPacks(id) {
    achPacks = (await invoke('achievements_for', { id }).catch(() => ({ packs: [] }))).packs;
  }
  $effect(() => {
    const id = app.tableId;
    if (!id) return;
    loadPacks(id);
    const off = listen('library-changed', () => loadPacks(id));
    return () => off.then((f) => f());
  });
  async function deletePack() {
    const p = askingPack;
    askingPack = null;
    try {
      await invoke('achievements_remove', { id: p.id });
      notice(`${p.name} is deleted. What you earned with it stays earned.`, { kind: 'done' });
      await loadPacks(app.tableId);
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  async function addPack() {
    try {
      const name = await invoke('achievements_add');
      if (name) notice(`${name} is added.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // the front ends a rating can come from, by the key the library gives
  const FRONT_NAMES = { Popper: 'PinUP Popper', PinballX: 'PinballX', PinballY: 'PinballY' };

  const t = $derived(tableById(app.tableId));
  // a Future Pinball table: played in Future Pinball, through BAM, so what VPX alone does for a
  // table — its settings file, its script, a test, the pictures our player draws, its high scores,
  // achievements — isn't offered on its page
  const fp = $derived(t?.format === 'fp');
  // one of Pinball FX's tables: played in Pinball FX through Steam, no file of it here, so neither
  // what VPX alone does for a table nor its files are offered on its page
  const fx = $derived(t?.format === 'fx');
  // a page made for its game before its table file: its files here, the table file not yet
  const waiting = $derived(!!t?.waiting);
  // the front ends a picture can be from, in words
  const FRONT_END = { Popper: 'PinUP Popper', PinballX: 'PinballX', PinballY: 'PinballY' };
  const order = $derived(app.order.filter((id) => tableById(id)));
  // a build of a table shown once: the place of its table's tile
  const at = $derived(Math.max(0, order.findIndex((id) => id === app.tableId || (combined() && t && tableById(id)?.group === t.group))));
  const prev = $derived(order.length > 1 ? tableById(order[(at + order.length - 1) % order.length]) : null);
  const next = $derived(order.length > 1 ? tableById(order[(at + 1) % order.length]) : null);

  let shown = $state(0);
  let failed = $state({});
  let vps = $state([]);
  let vpsRead = $state(false);
  // opened from a manager to find one kind of file on VPS: that kind's list, once VPS's are read
  $effect(() => {
    const kind = app.findOnOpen;
    if (!kind || !vpsRead) return;
    app.findOnOpen = null;
    tick().then(() => find(kind));
  });
  let openKinds = $state({});
  let settingsOpen = $state(false);
  // Settings › Picture or Cabinet for this table alone, in a panel beside the page: 'picture', 'cabinet'
  let pageOpen = $state(null);
  // its script edited: its options and its whole script
  let scriptOpen = $state(false);
  // the make-media window (offered on every table)
  let mediaOpen = $state(false);
  // its VPS entry chosen by hand (after Not this one, or any time)
  let pickOpen = $state(false);
  // its ROM changed
  let romOpen = $state(false);
  let backglassOpen = $state(false);
  // its versions of one kind of file, the one that plays chosen: the kind's key (`pupPack`, `pov`…)
  let versionsOpen = $state(null);
  // how many versions of a kind are kept beside the one that plays; Change… where there are some
  const keptOf = (k) => t?.kept?.[k] || 0;
  const changeVersions = (k) => (keptOf(k) ? [['Change…', () => (versionsOpen = k)]] : []);
  const withVersions = (detail, k) => (keptOf(k) ? `${detail} · ${keptOf(k) + 1} versions` : detail);
  // none plays, versions kept: Change… brings one back
  const nonePlays = (icon, kind, k) => ({ icon, kind, detail: `None plays; ${keptOf(k)} kept`, state: 'None plays', look: 'none', actions: changeVersions(k) });
  // its score display placed over its backglass picture by hand, where the VPX that plays keeps the
  // place in the backglass file (asked once)
  let dmdOpen = $state(false);
  let dmdByHand = $state(false);
  invoke('dmd_placeable')
    .then((v) => (dmdByHand = v))
    .catch(() => {});
  // and over its PinUP pack's backglass, where VPX's own PinUP add-on draws it where the pack's
  // displays file places it
  let pupDmdOpen = $state(false);
  let pupPlaceable = $state(false);
  invoke('pup_placeable')
    .then((v) => (pupPlaceable = v))
    .catch(() => {});
  // an AltSound pack made from its ROM: whether one can be, asked as the page opens, and the window
  // asking first
  let altOffer = $state(null);
  let altMakeOpen = $state(false);
  // its display coloured: the Colour it… window
  let colourOpen = $state(false);
  $effect(() => {
    const id = t?.id;
    altOffer = null;
    if (!id || !t.rom || t.vpmu || t.holds.altsound) return;
    invoke('altsound_offer', { id })
      .then((o) => {
        if (t?.id === id) altOffer = o;
      })
      .catch(() => {});
  });
  // its screenshots
  let shotsOpen = $state(false);
  // a read-me or a manual read in the app: its row's files
  let reader = $state(null);
  // a sound of its own media heard here, one at a time, stopped as the page shows another table
  // or closes
  let hearing = $state(null);
  let hearer = null;
  function hear(s) {
    hearer?.pause();
    hearer = null;
    if (hearing === s.url) {
      hearing = null;
      return;
    }
    const a = new Audio(s.url);
    hearer = a;
    hearing = s.url;
    a.onended = () => {
      if (hearer === a) {
        hearer = null;
        hearing = null;
      }
    };
    a.play().catch((e) => {
      if (hearer === a) {
        hearer = null;
        hearing = null;
      }
      notice(`${s.name} couldn’t be played: ${e?.message || e}`, { kind: 'problem' });
    });
  }
  $effect(() => {
    void t?.id;
    return () => {
      hearer?.pause();
      hearer = null;
      hearing = null;
    };
  });
  let detailsOpen = $state(false);
  // one kind of its media opened, where it has several (a stack, the one used on top)
  let stackOpen = $state(null);
  // its own screens, the Screens page for it alone (its settings' View, Custom)
  let screensOpen = $state(false);
  // its ROM checked file by file as the page opens: [look, what it says]
  let romCheck = $state(null);
  let more = $state(false);
  // the … menu showing the user's playlists, and a new one's name
  let plMenu = $state(false);
  let plName = $state('');
  let moreBox = $state();
  // how PLAY plays it (`play_mode`): its packs, and what makes it softcore; Play Hardcore's menu
  let playMode = $state(null);
  let playMenu = $state(false);
  // the windows its own settings file sets over the user's screens (VPX's menu keeps what's
  // changed for one table there): each one's for this table and the user's, in words; none when
  // it sets none, or when the user kept them as they are
  let ownScreens = $state(null);
  async function loadOwnScreens(id) {
    ownScreens = await invoke('own_screens', { id }).catch(() => null);
  }
  $effect(() => {
    const id = t?.id;
    if (!id) return;
    loadOwnScreens(id);
    const off = listen('library-changed', () => loadOwnScreens(id));
    return () => off.then((f) => f());
  });
  async function useMyScreens() {
    try {
      await invoke('own_screens_use_mine', { id: t.id });
      ownScreens = null;
      notice(`${t.name} uses your screens again.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  async function keepOwnScreens() {
    await invoke('own_screens_keep', { id: t.id }).catch((e) => notice(String(e), { kind: 'problem' }));
    ownScreens = null;
  }

  // what VPX's log said of its last game that the player can do something about
  const lastNotes = $derived(app.lastNotes && t && app.lastNotes.id === t.id ? app.lastNotes.notes : []);
  function dropNote(n) {
    const left = app.lastNotes.notes.filter((x) => x !== n);
    app.lastNotes = left.length ? { ...app.lastNotes, notes: left } : null;
  }
  async function vrOff(n) {
    try {
      await invoke('vr_off');
      dropNote(n);
      notice('VR is off in VPX’s settings: tables play on your screens from the next game. Settings › VR turns it on again.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  async function useDirect3d11(n) {
    try {
      await invoke('use_direct3d11', { id: t.id });
      dropNote(n);
      notice('VPX draws with Direct3D 11 from the next game. Settings › Advanced’s Graphics Backend changes it back.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  async function supersamplingOff(n) {
    try {
      await invoke('supersampling_off', { id: t.id });
      dropNote(n);
      notice('Supersampling is off: VPX draws at your screen’s own size from the next game.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }
  function openSettings(page) {
    app.settingsPage = page;
    app.page = 'settings';
  }

  // the VPX line this table plays with, chosen for it over Settings › Library's; offered where both
  // 10.8.1 and 10.8.0 are in the library
  const hasOlder = $derived(app.vpxInstalled.some((v) => v.line === '10.8.0') && app.vpxInstalled.some((v) => v.addons));
  // the newer line in the library: 10.8.1 or later
  const newerLine = $derived(app.vpxInstalled.find((v) => v.addons)?.line ?? app.vpxMadeForLine);
  async function playWith(line, n = null) {
    try {
      await invoke('set_play_with', { id: t.id, line });
      if (n) dropNote(n);
      notice(line ? `${t.name} plays with VPX ${line} from now on. Its achievements count once each game is over, as VPX ${line} takes no add-ons.` : `${t.name} plays with the VPX Settings › Library chooses again.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // a newer VPX found to play a table chosen to play with an older one: the user's word
  async function answerNewer(useNewer) {
    try {
      await invoke('newer_vpx_answer', { id: t.id, useNewer });
      notice(useNewer ? `${t.name} plays with VPX ${newerLine} again.` : `${t.name} keeps VPX ${t.playWith}; a newer build will try it again.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  let playBox = $state();
  async function loadPlayMode(id) {
    playMode = await invoke('play_mode', { id }).catch(() => null);
  }
  $effect(() => {
    const id = t?.id;
    if (!id) return;
    playMenu = false;
    loadPlayMode(id);
    const off = listen('library-changed', () => loadPlayMode(id));
    return () => off.then((f) => f());
  });

  // its misnamed PinUP pack's rename, asked first
  let fixPack = $state(false);
  // its PinUP pack's Layout window, and whether the pack plays for it: { on, usual }
  let layoutOpen = $state(false);
  let pupOn = $state(null);

  $effect(() => {
    const id = app.tableId;
    const pack = tableById(id)?.holds.pupPack;
    pupOn = null;
    // switched on or off in a VPX table's own settings file
    if (pack && tableById(id)?.format === 'vpx') invoke('table_pup', { id }).then(([on, usual]) => app.tableId === id && (pupOn = { on, usual })).catch(() => {});
  });

  // a table SPIKE 2 VPX has prepared: where SPIKE 2 VPX is, and the card it pairs with this table,
  // asked again as the library is read again (after a game, say)
  let spike2 = $state(null);
  $effect(() => {
    const id = app.tableId;
    spike2 = null;
    if (tableById(id)?.spike2 || tableById(id)?.throughSpike2) invoke('spike2_state', { id }).then((s) => app.tableId === id && (spike2 = s)).catch(() => {});
  });
  const openSpike2 = () => invoke('spike2_open').catch((e) => notice(String(e), { kind: 'problem' }));

  // VPMU's set for a table made for VPMU, made from the player's own game software (a Stern card's
  // image) by VPMU's app, in the background: the file picked first
  async function makeVpmuSet() {
    try {
      if (await invoke('vpmu_build', {})) notice('VPMU is making the set from your game software: the bar at the top shows how it goes.', { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  async function undoPackRename(path) {
    try {
      await invoke('pup_pack_undo_rename', { path });
      notice(`Its PinUP pack is ${t.pupRenamedFrom} again.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  async function setPupOn(on) {
    const id = t.id;
    try {
      await invoke('set_table_pup', { id, on });
      pupOn = { ...pupOn, on };
      notice(on ? `${t.short} plays its PinUP pack again.` : `${t.short} plays without its PinUP pack now; turn it back on here any time.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // one of its files being removed from its row, asked first: what the engine's plan says of it
  let asking = $state(null);

  $effect(() => {
    void app.tableId;
    fixPack = false;
    asking = null;
    layoutOpen = false;
  });

  async function askRemove(p) {
    try {
      const item = (await invoke('remove_plan', { id: t.id })).find((i) => i.key === p.remove);
      if (item) asking = item;
      else notice('It isn’t there any more.', { kind: 'problem' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  async function doRemove() {
    const item = asking;
    asking = null;
    try {
      const done = await invoke('remove', { id: t.id, keys: [item.key] });
      notice(done.problems.length ? done.problems.join(' ') : `Moved to the Recycle Bin: ${item.name}.`, { kind: done.problems.length ? 'problem' : 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // what removing a file means, said before it goes
  const AFTER = { rom: 'The game won’t start without its ROM.' };
  const afterRemoving = (item) =>
    [item.key.startsWith('helper:') ? 'Its script may not run without it.' : AFTER[item.key], item.shared.length ? `Also used by ${item.shared.join(', ')}, which needs it too.` : '']
      .filter(Boolean)
      .join(' ');

  // what says its ROM changed: its zip there or not, and the background check's verdict, made
  // again whenever the zip's size or date changes (a new one dropped in)
  const romKey = $derived(t ? `${t.holds.rom || ''}|${t.romCheck ? t.romCheck.join('|') : ''}` : '');
  $effect(() => {
    const id = app.tableId;
    void romKey;
    // the background check's verdict at once, then a fresh one: for another table, or when its ROM
    // changed, not each time the library's read again
    untrack(() => {
      romCheck = tableById(id)?.romCheck ?? null;
      // a machine VPMU runs has VPMU's set, which VPMU's app checks: PinMAME doesn't know it
      if (tableById(id)?.holds.rom && !tableById(id)?.vpmu) {
        invoke('rom_check', { id })
          .then((c) => app.tableId === id && (romCheck = c))
          .catch((e) => app.tableId === id && (romCheck = ['warn', String(e)]));
      }
    });
  });

  // another table: its page from the top. Only then — the library read again (a choice made, media
  // put in PinUP Popper, a check done) leaves the page as it is, its window open (else
  // every read would reset the picture shown and close the media window)
  $effect(() => {
    void app.tableId;
    shown = 0;
    more = false;
    stackOpen = null;
  });

  // its VPS files, read again when its match changes (a guess confirmed)
  const sureNow = $derived(!!t?.onVps.sure);
  $effect(() => {
    const id = app.tableId;
    void sureNow;
    vps = [];
    vpsRead = false;
    invoke('vps_files', { id }).then((files) => {
      if (app.tableId === id) {
        vps = files;
        vpsRead = true;
        openKinds = { tables: true };
      }
    });
  });

  const media = $derived(t ? t.media.filter((m) => !failed[m.url]) : []);
  const hero = $derived(media[Math.min(shown, media.length - 1)]);
  // its media by kind, in the order they come, the one used first in each
  const groups = $derived.by(() => {
    const out = [];
    for (const m of media) {
      let g = out.find((x) => x.kind === m.kind);
      if (!g) out.push((g = { kind: m.kind, label: m.label, items: [] }));
      g.items.push(m);
    }
    return out;
  });
  // a kind's tile opens its window, one alone as well: there it's shown large, with PinUP Popper's part
  const showGroup = (g) => (stackOpen = g.kind);

  // the media a front end shows that it has none of, an empty square each so it's plain what's still
  // to get: those our player makes open Make media, the rest VPS's files of their kind where it has some
  const WANTED = [
    ['playfield', 'Playfield', 'make'],
    ['playfield-video', 'Playfield video', 'make'],
    ['backglass', 'Backglass', 'make'],
    ['dmd', 'Score display', 'make'],
    ['topper', 'Topper', 'toppers'],
    ['wheel', 'Wheel', 'make'],
    ['gameinfo', 'Flyer', null],
    ['gamehelp', 'Instruction card', 'rules'],
  ];
  const missing = $derived.by(() => {
    if (!t) return [];
    const has = (k) => groups.some((g) => g.kind === k || (k !== 'playfield' && g.kind === `${k}-video`));
    // what our player found it has none of: no score display wanted; a backglass from VPS's
    // backglass files, which our player draws from
    const none = t.none || [];
    // a Future Pinball table: its media recorded from the game, a score display of its own only
    // where a PinUP pack shows one
    // one of Pinball FX's: the app draws none of its media, so each one VPS's files of its kind
    // where it lists some, else the user's to drop on the page
    const wanted =
      t.format === 'fx' ? WANTED.map(([k, name, how]) => [k, name, how === 'make' ? (k === 'wheel' ? 'wheels' : null) : how])
      : t.format === 'fp' && !t.holds.pupPack ? WANTED.filter(([k]) => k !== 'dmd')
      : WANTED;
    return wanted.filter(([k]) => !has(k) && !(k === 'dmd' && none.includes('dmd'))).map((w) => (w[0] === 'backglass' && none.includes('backglass') ? [w[0], w[1], 'backglasses'] : w));
  });
  // what VPinMediaDB has for it that it lacks, or has only the app's own of (its media named by VPS's
  // games), got from there — the app's own replaced on the user's word, and kept
  const MDB_NAMES = { wheel: 'wheel', backglass: 'backglass', playfield: 'playfield picture', 'playfield-video': 'playfield video', dmd: 'score display', 'dmd-video': 'score display video', gameinfo: 'flyer', audio: 'music' };
  const mdbLacks = $derived.by(() => {
    if (!t || t.waiting || !(t.mdb || []).length) return [];
    const hasKind = (k) => (k === 'audio' ? !!t.audio : k.endsWith('-video') ? t.media.some((m) => m.kind === k) : t.media.some((m) => m.kind === k || (k !== 'playfield' && m.kind === `${k}-video`)));
    return t.mdb.filter((k) => !hasKind(k));
  });
  const mdbMade = $derived(!t || t.waiting ? [] : t.mdbMade || []);
  const mdbAll = $derived((t?.mdb || []).filter((k) => mdbLacks.includes(k) || mdbMade.includes(k)));
  const mdbSaid = (kinds) => {
    const words = kinds.map((k) => MDB_NAMES[k] || k);
    return words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`;
  };
  // the line: what it has, and which of those here are the app's own
  const mdbLine = $derived.by(() => {
    const own = !mdbMade.length ? '' : !mdbLacks.length ? (mdbMade.length === 1 ? ': the one here is the app’s own' : ': the ones here are the app’s own') : `: the ${mdbSaid(mdbMade)} here ${mdbMade.length === 1 ? 'is' : 'are'} the app’s own`;
    return `VPinMediaDB has its ${mdbSaid(mdbAll)}${own}.`;
  });
  // the tables whose media are being got, by their IDs: the page may show another meanwhile
  let mdbGettingFor = $state([]);
  const mdbGetting = $derived(!!t && mdbGettingFor.includes(t.id));
  // the question asked where the app made its own: replace them, or leave them; asked afresh for
  // each table
  let mdbAsking = $state(false);
  $effect(() => {
    void app.tableId;
    mdbAsking = false;
  });
  async function getFromMdb(kinds, replace = false) {
    mdbAsking = false;
    if (!kinds.length || !t) return;
    // the table asked for, kept: the page may show another before it's done
    const { id, short } = t;
    if (mdbGettingFor.includes(id)) return;
    mdbGettingFor = [...mdbGettingFor, id];
    try {
      const r = await invoke('mediadb_get', { items: [[id, kinds]], replace });
      if (r.files) notice(`${short}’s ${mdbSaid(kinds)} came from VPinMediaDB.${r.replaced ? ` The app’s own ${r.replaced === 1 ? 'is' : 'are'} kept on its page, to switch back to.` : ''}`, { kind: 'done' });
      if (r.problems.length) notice(r.problems.join('; '), { kind: 'problem' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
    mdbGettingFor = mdbGettingFor.filter((x) => x !== id);
  }
  function getMissing([kind, , how]) {
    if (mdbLacks.includes(kind)) getFromMdb([kind]);
    else if (how === 'make') mediaOpen = true;
    else if (how && vpsCount(how)) find(how);
  }
  // the main picture's arrows: through all its pictures and videos in the strip's order, kind by
  // kind, round from the last to the first
  const ordered = $derived(groups.flatMap((g) => g.items));
  function step(by) {
    const at = Math.max(0, ordered.indexOf(hero));
    shown = Math.max(0, media.indexOf(ordered[(at + by + ordered.length) % ordered.length]));
  }

  function go(other) {
    if (other) openTable(other.id);
  }

  // a copy of the table with its own pictures in place, written beside it in the background: one of
  // its builds, opened once the library has it
  let makingCopy = $state(false);
  async function makeAltCopy() {
    if (makingCopy || !t) return;
    makingCopy = true;
    const name = t.short;
    try {
      const made = await invoke('alt_pictures_copy', { id: t.id });
      const left = made.unknown.length ? ` Left out, as the table has no pictures of these names: ${made.unknown.join(', ')}.` : '';
      notice(`${name} with your pictures is made: ${made.swapped.length} swapped, in a copy beside the table, one of its builds.${left}`, { kind: 'done', action: { label: 'Open it', run: () => tableById(made.id) && openTable(made.id) } });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    } finally {
      makingCopy = false;
    }
  }

  function typing(e) {
    const el = e.target;
    return el && (el.tagName === 'INPUT' || el.tagName === 'SELECT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
  }

  // one of its windows open: the keys are that window's
  const windowOpen = $derived(settingsOpen || scriptOpen || mediaOpen || pickOpen || romOpen || layoutOpen || shotsOpen || detailsOpen || screensOpen || !!pageOpen || !!stackOpen);

  function keys(e) {
    if (app.page !== 'table' || typing(e) || windowOpen) return;
    if (e.key === 'ArrowLeft') { go(prev); e.preventDefault(); }
    else if (e.key === 'ArrowRight') { go(next); e.preventDefault(); }
    else if (e.key === 'Escape') goLibrary();
  }

  // a controller's shoulder buttons (LB, RB), read while this page shows and the window has focus;
  // one in the standard layout alone, as a cabinet board's buttons are VPX's actions
  $effect(() => {
    let frame = 0;
    let held = { lb: true, rb: true };
    const poll = () => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      let lb = false;
      let rb = false;
      for (const p of pads) {
        if (p?.mapping !== 'standard') continue;
        lb ||= p.buttons[4]?.pressed;
        rb ||= p.buttons[5]?.pressed;
      }
      if (lb && !held.lb) go(prev);
      if (rb && !held.rb) go(next);
      held = { lb, rb };
      frame = requestAnimationFrame(poll);
    };
    frame = requestAnimationFrame(poll);
    return () => cancelAnimationFrame(frame);
  });

  const vpsCount = (k) => t?.vpsHas?.[k] || 0;
  const lists = (k) => (t?.guess ? 'Not looked for on VPS until its match is confirmed' : !t?.onVps.game ? 'Not on VPS' : vpsCount(k) ? `VPS lists ${vpsCount(k)}` : 'VPS lists none');
  const fileName = (p) => (p ? p.split('\\').pop() : '');
  const size = (b) => (b > 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`);

  function find(kind) {
    openKinds = { ...openKinds, [kind]: true };
    document.getElementById(`vps-${kind}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  const later = (what) => () => notice(`${what} comes in a later build.`);

  const parts = $derived.by(() => {
    if (!t) return [];
    const h = t.holds;
    const out = [];
    const match = t.guess ? ['VPS match to confirm', 'warn'] : t.onVps.game ? ['Matched on VPS', 'good'] : ['Not on VPS', 'none'];
    // one of Pinball FX's tables: nothing of it here, Steam starting it by its number
    if (t.format === 'fx') {
      out.push({ icon: 'file', kind: 'Table', detail: `Pinball FX’s table ${t.fx?.number ?? ''}`, note: 'Played in Pinball FX through Steam: its files are Pinball FX’s own', state: 'Added from VPS', look: 'good', actions: [] });
      return out;
    }
    if (t.waiting) out.push({ icon: 'file', kind: 'Table', detail: 'Not here yet', note: 'Get one from Table files on VPS, or drop yours onto this page', state: 'Missing', look: 'warn', actions: [['Get it…', () => find('tables')]] });
    else out.push({ icon: 'file', kind: 'Table', detail: `${t.file}.${t.format === 'fp' ? 'fpt' : 'vpx'} · ${size(t.size)}`, note: t.format === 'fp' ? 'A Future Pinball table, played in Future Pinball through BAM' : t.spike2 ? 'Prepared by SPIKE 2 VPX, and played through it' : t.vpmu ? 'Made for VPMU: its machine runs in VPMU, inside VPX' : '', state: match[0], look: match[1], actions: [['Show', () => showFile(t, 'table')]] });
    // a Future Pinball table: its backglass, BAM's settings for it, its saved games and its PinUP
    // pack (a PinEvent table's backglass and display), each where Future Pinball's own find it
    if (t.format === 'fp') {
      const kept = h.backglasses.length;
      if (h.backglass || kept) {
        const detail = h.backglass ? (kept ? `${fileName(h.backglass)} · ${kept} more kept beside it` : fileName(h.backglass)) : `${kept} kept beside it`;
        out.push({ icon: 'image', kind: 'Backglass', remove: h.backglass ? 'backglass' : 'backglasses', detail, note: 'B2S shows the one named as the table’s script asks for it, beside the table', state: 'Added', look: 'good', actions: [['Show', () => showFile(t, h.backglass ? 'backglass' : 'backglasses:0')]] });
      }
      if (h.bamSettings) {
        out.push({ icon: 'sliders', kind: 'BAM settings', remove: 'bamSettings', detail: fileName(h.bamSettings), note: 'Its camera, lighting and BAM’s own options for it: BAM finds them by the table’s name', state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'bamSettings')]] });
      }
      if (h.saved) {
        out.push({ icon: 'trophy', kind: 'Saved games', remove: 'scores', detail: fileName(h.saved), note: 'Its high scores and what Future Pinball keeps of its games between plays', state: 'Kept', look: 'good', actions: [['Show', () => showFile(t, 'saved')]] });
      }
      if (h.pupPack) out.push(pupRow(h));
      return out;
    }
    // other backglasses kept beside it: which one plays is chosen in Change…
    const kept = h.backglasses.length;
    const change = kept ? [['Change…', () => (backglassOpen = true)]] : [];
    // its score display placed over the backglass picture by hand
    const place = dmdByHand ? [['Score display…', () => (dmdOpen = true)]] : [];
    out.push(h.backglass
      ? { icon: 'image', kind: 'Backglass', remove: 'backglass', detail: kept ? `${fileName(h.backglass)} · ${kept} more kept beside it` : fileName(h.backglass), state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'backglass')], ...place, ...change] }
      : kept
        ? { icon: 'image', kind: 'Backglass', detail: `None plays; ${kept} kept beside it`, state: 'None plays', look: 'none', actions: change }
        : { icon: 'image', kind: 'Backglass', detail: lists('backglasses'), state: 'Not added', look: 'none', actions: vpsCount('backglasses') ? [['Find', () => find('backglasses')]] : [] });
    // B2S Pro's own named as the table, which B2S Pro shows before the other, where it's installed
    if (h.backglassPro) {
      out.push({ icon: 'image', kind: 'B2S Pro backglass', remove: 'backglassPro', detail: fileName(h.backglassPro), note: 'Plays where B2S Pro is installed, before the .directb2s; VPX’s own backglass add-on and B2S Server play the .directb2s', state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'backglassPro')], ...change] });
    }
    if (t.vpmu) {
      // VPMU's set, made from the player's own game software by VPMU's app, which checks it
      const v = t.vpmu;
      const make = v.there ? [['Make it…', () => makeVpmuSet()]] : [];
      const named = v.title ? ` · ${v.title}` : '';
      out.push(v.state === 'ready' || (!v.state && v.file)
        ? { icon: 'chip', kind: 'VPMU set', remove: 'rom', detail: `${fileName(h.rom) || `${v.set}.zip`}${named}`, note: 'Made by VPMU from your own game software', state: 'Made', look: 'good', actions: h.rom ? [['Show', () => showFile(t, 'rom')]] : [] }
        : v.state === 'wrong'
          ? { icon: 'chip', kind: 'VPMU set', remove: 'rom', detail: `${fileName(h.rom) || `${v.set}.zip`}${named}`, note: 'VPMU finds files in it that aren’t the set’s: make it again from your game software.', state: 'Not right', look: 'bad', actions: [...(h.rom ? [['Show', () => showFile(t, 'rom')]] : []), ...make] }
          : { icon: 'chip', kind: 'VPMU set', detail: `${v.set || 'Its set'}.zip${named}, made from your own game software (a Stern card’s image, for a SPIKE 2 game)`, state: 'Not made', look: 'warn', actions: make });
    } else if (t.rom) {
      // checked file by file once the page opens; a set that isn't right offers VPS's ROMs
      const [look, said] = romCheck || ['good', ''];
      const state = !romCheck ? 'Checking…' : look === 'good' ? 'Complete' : look === 'warn' ? 'Needs a look' : 'Not right';
      out.push(h.rom
        ? { icon: 'chip', kind: 'ROM', remove: 'rom', detail: said && look === 'good' ? `${fileName(h.rom)}: ${said}` : fileName(h.rom), title: said, note: look !== 'good' ? said : '', state, look, actions: [['Show', () => showFile(t, 'rom')], ...(look !== 'good' && vpsCount('roms') ? [['Find', () => find('roms')]] : []), ['Change', () => (romOpen = true)]] }
        : { icon: 'chip', kind: 'ROM', detail: `${t.rom}.zip, which its script asks for`, state: 'Missing', look: 'warn', actions: [...(vpsCount('roms') ? [['Find', () => find('roms')]] : []), ['Change', () => (romOpen = true)]] });
    } else {
      out.push({ icon: 'chip', kind: 'ROM', detail: 'None needed: the rules are in its script', state: 'Not needed', look: 'good', actions: [] });
    }
    out.push(h.pupPack
      ? pupRow(h)
      : keptOf('pupPack') && !h.pupMisnamed
        ? nonePlays('layers', 'PinUP pack', 'pupPack')
        : h.pupMisnamed
        // there, but under a name its script doesn't hand PinUP: the player won't find it until it's renamed
        ? { icon: 'layers', kind: 'PinUP pack', remove: 'pup-misnamed', detail: `There as ${fileName(h.pupMisnamed)}; its script asks for ${t.pupName}`, title: h.pupMisnamed, note: 'The player finds a pack by the name the table’s script asks for, so this one won’t play until it’s renamed.', state: 'Named wrong', look: 'warn', fix: 'pack', actions: [['Fix', () => (fixPack = true)]] }
        : { icon: 'layers', kind: 'PinUP pack', detail: lists('pupPacks'), state: 'Not added', look: 'none', actions: vpsCount('pupPacks') ? [['Find', () => find('pupPacks')]] : [] });
    // a machine VPMU runs plays its own sound and shows its own screen: no AltSound or coloring
    if (t.rom && !t.vpmu) {
      // none: VPS's to find, and one made from its ROM where a pack made so would play (else why not)
      const make = altOffer?.can ? [['Make one from its ROM…', () => (altMakeOpen = true)]] : [];
      out.push(h.altsound
        ? altRow(h)
        : keptOf('altSound')
          ? nonePlays('music', 'AltSound', 'altSound')
          : { icon: 'music', kind: 'AltSound', detail: lists('altSound'), note: altOffer && !altOffer.can && h.rom ? altOffer.why : '', state: 'Not added', look: 'none', actions: [...(vpsCount('altSound') ? [['Find', () => find('altSound')]] : []), ...make] });
      // coloured here: its display recorded as it plays, coloured in PPUC's editor, put in place
      const colourIt = ['Color it…', () => (colourOpen = true)];
      // a Serum one its VPX no longer plays, with what helps
      const not = colorsNot(t);
      out.push(h.colour && not
        ? { icon: 'palette', kind: 'Color DMD', remove: 'colour', detail: withVersions(`${h.colour.kind} coloring, ${not[0]}`, 'colour'), note: not[1], state: not[2], look: 'warn', actions: [['Show', () => showFile(t, 'colour')], ...(vpsCount('colour') ? [['Find', () => find('colour')]] : []), colourIt, ...changeVersions('colour')] }
        : h.colour
        ? { icon: 'palette', kind: 'Color DMD', remove: 'colour', detail: withVersions(`${h.colour.kind} coloring`, 'colour'), state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'colour')], colourIt, ...changeVersions('colour')] }
        : keptOf('colour')
          ? nonePlays('palette', 'Color DMD', 'colour')
          : { icon: 'palette', kind: 'Color DMD', detail: lists('colour'), state: 'Not added', look: 'none', actions: [...(vpsCount('colour') ? [['Find', () => find('colour')]] : []), colourIt] });
    }
    out.push(h.pov
      ? { icon: 'eye', kind: 'POV', remove: 'pov', detail: withVersions(fileName(h.pov), 'pov'), state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'pov')], ...changeVersions('pov')] }
      : keptOf('pov')
        ? nonePlays('eye', 'POV', 'pov')
        : { icon: 'eye', kind: 'POV', detail: lists('pov'), state: 'Not added', look: 'none', actions: vpsCount('pov') ? [['Find', () => find('pov')]] : [] });
    // the folder's autovpp.vpp, which every table beside it reads, isn't this one's to remove
    if (h.physics) out.push({ icon: 'gauge', kind: 'Its physics', remove: fileName(h.physics).toLowerCase() === 'autovpp.vpp' ? null : 'physics', detail: withVersions(`${fileName(h.physics)}, read before it plays, as VPX reads it`, 'physics'), state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'physics')], ...changeVersions('physics')] });
    else if (keptOf('physics')) out.push(nonePlays('gauge', 'Its physics', 'physics'));
    if (h.settings) out.push({ icon: 'sliders', kind: 'Its settings', remove: 'settings', detail: withVersions(fileName(h.settings), 'settings'), state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'settings')], ...changeVersions('settings')] });
    else if (keptOf('settings')) out.push(nonePlays('sliders', 'Its settings', 'settings'));
    if (h.script) out.push({ icon: 'code', kind: 'Its script', remove: 'script', detail: `${fileName(h.script)}, played in place of its own`, state: 'Added', look: 'good', actions: [['Show', () => showFile(t, 'script')]] });
    return out;
  });

  // its PinUP pack's row, checked as the library's read (`library::pup_pack`): the layout in place,
  // Layout… where it offers some, and its switch for this table alone
  function pupRow(h) {
    const c = t.pupCheck;
    const look = c ? c.look : 'good';
    const name = fileName(h.pupPack);
    const setup = c?.layout ? ` · ${c.layout}` : c?.setup === 'own' ? ' · its own setup' : '';
    const detail = look === 'none' ? `${name}: ${c.text.charAt(0).toLowerCase()}${c.text.slice(1)}` : `${name}${setup}`;
    const place = pupPlaceable && look !== 'none' ? [['Score display…', () => (pupDmdOpen = true)]] : [];
    const actions = [['Show', () => showFile(t, 'pupPack')], ...(c?.layouts ? [['Layout…', () => (layoutOpen = true)]] : []), ...place, ...changeVersions('pupPack')];
    const toggle = look !== 'none' && pupOn ? { on: pupOn.on, set: setPupOn } : null;
    // renamed here for this table: said, with the way back
    const renamed = t.pupRenamedFrom ? `Renamed from ${t.pupRenamedFrom} for this table; it may not fit it.` : '';
    if (t.pupRenamedFrom) actions.push(['Undo rename', () => undoPackRename(h.pupPack)]);
    const said = look === 'warn' || look === 'bad' ? c.text : '';
    return { icon: 'layers', kind: 'PinUP pack', remove: 'pup', detail: withVersions(detail, 'pupPack'), stateTitle: c?.text, note: [said, renamed].filter(Boolean).join(' '), state: c ? c.state : 'Added', look, actions, toggle };
  }

  // its script's changes carried over to its new version, or its new script played as it is
  function resolveScript(carry) {
    invoke('script_update', { id: t.id, carry })
      .then((said) => notice(said, { kind: 'done' }))
      .catch((e) => notice(String(e), { kind: 'problem' }));
  }

  // its AltSound pack's row, checked as the library's read (`library::altsound`)
  function altRow(h) {
    const [look, said] = t.altCheck || ['good', ''];
    const state = !t.altCheck ? 'Added' : look === 'good' ? 'Complete' : look === 'warn' ? 'Needs a look' : 'Not right';
    // one made from its ROM said so, with the page of its sounds rom2altsound wrote beside them
    const name = t.altMade ? `${fileName(h.altsound)}, made from its ROM` : fileName(h.altsound);
    const listen = t.altMade ? [['Listen', () => invoke('altsound_listen', { id: t.id }).catch((e) => notice(String(e), { kind: 'problem' }))]] : [];
    return { icon: 'music', kind: 'AltSound', remove: 'altsound', detail: withVersions(said && look === 'good' ? `${name}: ${said}` : name, 'altSound'), note: look !== 'good' ? said : '', state, look, actions: [['Show', () => showFile(t, 'altSound')], ...listen, ...changeVersions('altSound')] };
  }

  // a few names, then how many more
  const names = (paths, n = 3) => paths.slice(0, n).map(fileName).join(', ') + (paths.length > n ? `, and ${paths.length - n} more` : '');
  const inFolder = (p) => (p.toLowerCase().includes('\\scripts\\') ? 'with VPX’s scripts' : 'beside the table');
  // a companion's second copy, which nothing reads: [what it is, why]
  const COMPANION = {
    directb2s: ['A second backglass', 'only the one named as the table shows'],
    pov: ['A second POV', 'only the one named as the table is read'],
    ini: ['Second settings', 'only the file named as the table is read'],
    vbs: ['A second script', 'only the one named as the table plays'],
    vpp: ['Second physics', 'only the file named as the table is read'],
  };
  const READ = ['txt', 'pdf', 'md', 'rtf', 'doc', 'docx', 'htm', 'html'];
  const ADDED = {
    music: 'Music', helperScript: 'Its scripts', nvram: 'Machine’s memory', pinmameSettings: 'Machine’s settings', bamSettings: 'BAM settings', dmdFolder: 'DMD pictures', backglass: 'Backglass', displayLayout: 'Score display layout',
    pov: 'POV', physics: 'Physics', tableSettings: 'Settings', script: 'Script', table: 'Table', rom: 'ROM', colouring: 'Coloring', media: 'Media', readme: 'Read-me', manual: 'Manual',
  };

  // what it holds beyond the rows above: the music its script plays, the scripts it loads that
  // aren't VPX's own, its DMD's pictures, files beside it named for it, and what the drop window
  // added for it that fits none of them (an "Other" section at the bottom)
  // the kinds of what the drop window added that VPS lists files of, for a Find beside them
  const VPS_KIND = { music: 'sounds', media: 'mediaPacks', readme: 'rules' };
  const findOn = (k) => (k && vpsCount(k) ? [['Find', () => find(k)]] : []);

  const others = $derived.by(() => {
    if (!t) return [];
    const h = t.holds;
    const out = [];
    if (h.music.length) {
      out.push({ icon: 'music', kind: 'Its music', remove: 'music', detail: names(h.music), state: `${h.music.length} ${h.music.length === 1 ? 'file' : 'files'}`, look: 'good', actions: [['Show', () => showFile(t, 'music:0')], ...findOn('sounds')] });
    }
    // the songs its script plays that no music folder holds: it plays without them, quietly
    if (h.musicMissing?.length) {
      const n = h.musicMissing.length;
      const first = h.musicMissing[0];
      const folder = first.slice(0, first.lastIndexOf('\\'));
      out.push({
        icon: 'music',
        kind: 'Its music',
        detail: `${n === 1 ? 'A song' : `${n} songs`} its script plays ${n === 1 ? 'isn’t' : 'aren’t'} here (${names(h.musicMissing)}), so it plays without ${n === 1 ? 'it' : 'them'}. Its music usually comes with the table’s download: ${n === 1 ? 'it goes' : 'they go'} in ${folder}.`,
        state: 'Missing',
        look: 'warn',
        actions: findOn('sounds'),
      });
    }
    // the sounds kept in its own media, each heard here
    for (const s of t.sounds || []) {
      out.push({ icon: 'music', kind: 'Its sounds', detail: s.name, title: `${s.name}, kept with its own media beside it`, state: 'Kept', look: 'good', actions: [[hearing === s.url ? 'Stop' : 'Listen', () => hear(s)], ['Show', () => showFile(t, `tablemedia:${s.n}`)]] });
    }
    // a folder its script names for its DMD that isn't there: what it shows from there won't show,
    // and a table whose start waits on a video from it never starts
    for (const f of h.foldersMissing) {
      out.push({ icon: 'folder', kind: 'DMD pictures', detail: `${f} isn’t beside the table. Its DMD’s pictures and videos come from there, and without it some tables stop before the game starts. It usually comes with the table’s download: put the folder beside the table.`, state: 'Missing', look: 'warn', actions: [] });
    }
    h.helpers.forEach((x, n) =>
      out.push(x.path
        ? { icon: 'code', kind: 'Its scripts', remove: `helper:${x.path.toLowerCase()}`, detail: `${x.name}, ${inFolder(x.path)}`, state: 'Added', look: 'good', actions: [['Show', () => showFile(t, `helper:${n}`)]] }
        : { icon: 'code', kind: 'Its scripts', detail: `${x.name}, which its script loads, isn’t beside it or with VPX’s scripts`, state: 'Missing', look: 'warn', actions: [] }),
    );
    h.folders.forEach((f, n) => out.push({ icon: 'folder', kind: 'DMD pictures', remove: `folder:${f.toLowerCase()}`, detail: `${fileName(f)}, its DMD’s pictures and fonts`, state: 'Added', look: 'good', actions: [['Show', () => showFile(t, `folder:${n}`)]] }));
    // alternatives to its own pictures of the same names, kept beside it: played in a copy of the
    // table the app writes with them in place (VPX reads no folder of pictures)
    if (h.pictures.length) {
      const copy = t.altCopy && tableById(t.altCopy);
      out.push({
        icon: 'image',
        kind: 'Its pictures',
        remove: 'pictures',
        detail: `${names(h.pictures)}, in place of its own of the same ${h.pictures.length === 1 ? 'name' : 'names'}${copy ? `: played in ${copy.file}` : ': played in a copy of the table, made with them'}`,
        title: 'VPX plays a table’s own pictures, so yours go into a copy of the table beside it; the table itself is left as it is',
        state: copy ? 'In its copy' : 'Kept',
        look: 'good',
        actions: [
          ...(copy ? [['Open the copy', () => openTable(copy.id)]] : []),
          [copy ? 'Make it again' : 'Make the copy', makeAltCopy],
          ['Show', () => showFile(t, 'pictures:0')],
        ],
      });
    }
    h.beside.forEach((f, n) => {
      const ext = f.split('.').pop().toLowerCase();
      // its score display's layout, which VPX reads beside it: a VPMU table's Stern LCD among it
      const layout = ext === 'nix';
      const [what, why] = COMPANION[ext] || [layout ? 'Its score display layout' : READ.includes(ext) ? 'To read' : 'Named for it', layout ? 'what VPX draws in its score display, and where' : ''];
      const doc = t.docs.find((d) => d.from === `beside-${n}`);
      const read = doc ? [['Read', () => (reader = { title: t.short, docs: [doc] })]] : [];
      out.push({ icon: 'file', kind: 'Beside it', remove: `beside:${f.toLowerCase()}`, detail: `${what}: ${fileName(f)}`, title: why ? `${fileName(f)}: ${why}` : fileName(f), state: COMPANION[ext] ? 'Not used' : layout ? 'Added' : 'Kept', look: layout ? 'good' : 'none', actions: [...read, ['Show', () => showFile(t, `beside:${n}`)]] });
    });
    // the drop window's, a row for each kind
    const kinds = {};
    t.other.forEach((f, n) => (kinds[f.kind] ||= []).push({ ...f, n }));
    for (const [kind, files] of Object.entries(kinds)) {
      const when = new Date(Math.max(...files.map((f) => f.at))).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
      const docs = files.map((f) => t.docs.find((d) => d.from === `other-${f.n}`)).filter(Boolean);
      const read = docs.length ? [['Read', () => (reader = { title: t.short, docs })]] : [];
      out.push({ icon: 'inbox', kind: ADDED[kind] || 'Added', detail: names(files.map((f) => f.path)), state: `Added ${when}`, look: 'good', actions: [...read, ['Show', () => showFile(t, `other:${files[0].n}`)], ...findOn(VPS_KIND[kind])] });
    }
    return out;
  });

  const facts = $derived.by(() => {
    if (!t) return [];
    return [
      ['Players', t.players ? String(t.players) : null],
      ['Board', t.board],
      ['Designers', t.designers.join(', ')],
      ['Theme', t.theme.join(', ')],
      // Future Pinball's and Pinball FX's tables need none
      ['ROM', t.format === 'vpx' ? t.rom || 'None' : null],
      ['This release', t.features.join(', ')],
    ].filter(([, v]) => v);
  });

  // the user's own: when they last played it, how often, for how long in all, and their best score
  const mine = $derived.by(() => {
    const p = t?.played;
    if (!p?.count) return [];
    const best = Math.max(0, ...p.log.flatMap((g) => g.scores));
    return [
      ['Last played', new Date(p.last).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' })],
      ['Times played', String(p.count)],
      ['Time played', p.seconds ? lasted(p.seconds) : null],
      ['Best score', best ? best.toLocaleString() : null],
    ].filter(([, v]) => v);
  });

  // a picture's or video's own menu, on a right-click: show its file, delete it, or hide VPS's
  let menu = $state(null);

  // the big picture's size, for one turned on its side to fill it (its height is the facts' beside
  // it in a wide window, which a turned picture can't measure by itself)
  let heroW = $state(0);
  let heroH = $state(0);

  function menuFor(e, m) {
    e.preventDefault();
    menu = { x: Math.min(e.clientX, innerWidth - 280), y: Math.min(e.clientY, innerHeight - 260), m, confirm: false };
  }

  // a picture or video turned by quarters, in VPI alone (its file as it is): `by` degrees more, or
  // to `to`
  async function turnMedia(m, { by = 0, to = null } = {}) {
    menu = null;
    try {
      await invoke('turn_media', { id: t.id, pick: m.pick, turn: to ?? ((m.turn || 0) + by) % 360 });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  // the file behind a picture, as `show_file` names it: PinUP Popper's by its place in the list, ours by kind
  const fileOf = (m) => {
    const [, kind, n] = m.url.match(/\/(t|o|x)\/[^/]+\/([^/?]+)/) || [];
    return kind === 't' ? `media:${n}` : kind === 'o' ? `own:${n}` : kind === 'x' ? `tablemedia:${n}` : null;
  };

  async function removeMedia(m) {
    menu = null;
    try {
      const done = await invoke('delete_media', { id: t.id, url: m.url });
      shown = 0;
      notice(done === 'hidden' ? `VPS’s ${mediaWord(m)} is hidden from ${t.short}’s page.` : `The ${mediaWord(m)} went to the Recycle Bin.`, { kind: 'done' });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  async function unhide() {
    try {
      await invoke('unhide_media', { id: t.id });
    } catch (e) {
      notice(String(e), { kind: 'problem' });
    }
  }

  const matchLine = $derived(
    !t ? null
    : t.readError ? ['alert', 'Its file couldn’t be read: ' + t.readError, 'bad']
    : t.guess ? null
    : !t.onVps.game ? ['help', t.onVps.found ? 'Not on VPS, as you chose: its facts come from its own file' : 'Not on VPS: its facts come from its own file', 'none']
    : ['check', `Found on VPS ${t.onVps.found}`, 'good'],
  );

  // a file's page shown beside the page (`WebPanel`), about half the window, closed with the page
  let innerWidth = $state(1600);
  const drawer = $derived(Math.round(Math.min(760, Math.max(420, innerWidth * 0.45))));
  onDestroy(() => {
    if (browser.web?.from === 'table') closeWeb();
  });

  const date = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : '');

  function clickAway(e) {
    if (playMenu && playBox && !playBox.contains(e.target)) playMenu = false;
    if (more && moreBox && !moreBox.contains(e.target)) {
      more = false;
      plMenu = false;
    }
    if (menu && !e.target.closest?.('.ctx')) menu = null;
  }
</script>

<!-- a row's buttons, together at its right: its switch, its buttons, the bin -->
{#snippet buttons(p)}
  <span class="pactions">
    {#if p.toggle}<label class="ptoggle" title="Plays its pack for this table: kept in its own settings"><input type="checkbox" checked={p.toggle.on} onchange={(e) => p.toggle.set(e.currentTarget.checked)} />Enable</label>{/if}
    {#each p.actions as [label, run] (label)}
      <button type="button" class="btn small" onclick={run}>{label}</button>
    {/each}
    {#if p.remove}<button type="button" class="btn small bin" aria-label="Remove its {p.kind.toLowerCase()}…" title="Move it to the Recycle Bin" onclick={() => askRemove(p)}><Icon name="trash" size={15} /></button>{/if}
  </span>
{/snippet}

<svelte:window bind:innerWidth onkeydown={(e) => (menu && e.key === 'Escape' ? (menu = null) : keys(e))} onclick={clickAway} />

{#if t}
  <div class="subbar">
    <button type="button" class="btn ghost back" onclick={goLibrary}><Icon name="left" />Library</button>
    <div class="nav">
      {#if prev}
        <button type="button" class="btn small step" aria-label="Previous table: {prev.name}" onclick={() => go(prev)}><Icon name="chevL" />{prev.short}</button>
        <span class="pos">{at + 1} of {order.length}</span>
        <button type="button" class="btn small step" aria-label="Next table: {next.name}" onclick={() => go(next)}>{next.short}<Icon name="chevR" /></button>
      {/if}
    </div>
    <div class="hint" aria-hidden="true"><span class="key">LB</span><span class="key">RB</span><span>or the arrow keys</span></div>
  </div>

  <main class="tp">
    <div class="top">
      <div class="left">
        <div class="hero" class:turn-frame={hero?.turn} bind:clientWidth={heroW} bind:clientHeight={heroH} style:--turn-w={heroH ? `${heroH}px` : null} style:--turn-h={heroW ? `${heroW}px` : null} role="presentation" oncontextmenu={(e) => hero && menuFor(e, hero)}>
          {#if hero}
            <!-- one kept on its side (a front end's playfield for a cabinet) shown upright -->
            {#if hero.video}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video src={hero.url} class:turned={hero.turn === 90 || hero.turn === 270} class:ccw={hero.turn === 270} class:upside={hero.turn === 180} autoplay muted={!(hero.sound && app.videoSound)} loop playsinline onerror={() => (failed = { ...failed, [hero.url]: true })}></video>
              <!-- its sound, off until turned on (then on for every video, this run) -->
              {#if hero.sound}
                <button type="button" class="sound" aria-pressed={app.videoSound} aria-label={app.videoSound ? 'Turn its sound off' : 'Turn its sound on'} title={app.videoSound ? 'Its sound is on' : 'Its sound is off'} onclick={() => (app.videoSound = !app.videoSound)}><Icon name={app.videoSound ? 'speaker' : 'mute'} size={18} /></button>
              {/if}
            {:else}
              <img class="behind" src={hero.url} alt="" aria-hidden="true" />
              <img class="front" class:contain={hero.contain} class:turned={hero.turn === 90 || hero.turn === 270} class:ccw={hero.turn === 270} class:upside={hero.turn === 180} src={hero.url} alt="{hero.label} of {t.name}" onerror={() => (failed = { ...failed, [hero.url]: true })} />
            {/if}
            <span class="label">{hero.label}{(hero.copy || hero.from) === 'ours' ? ' · drawn by the app' : !hero.copy && hero.from === 'Popper' && ownMediaOf(t) ? ' · added by you' : !hero.copy && FRONT_END[hero.from] ? ` · from ${FRONT_END[hero.from]}` : ''}</span>
            {#if ordered.length > 1}
              <button type="button" class="step prev" aria-label="The picture before" onclick={() => step(-1)}><Icon name="chevL" size={24} /></button>
              <button type="button" class="step next" aria-label="The next picture" onclick={() => step(1)}><Icon name="chevR" size={24} /></button>
              <span class="count">{ordered.indexOf(hero) + 1} of {ordered.length}</span>
            {/if}
          {:else}
            <div class="named">
              <span class="display">{t.name}</span>
              {#if app.makingIds.includes(t.id)}
                <span class="making">The app is drawing it, with no window: about half a minute, with a preview video…</span>
              {:else if fx}
                <span class="making">VPS has no pictures of it yet: drop yours on this page.</span>
              {:else if fp}
                <!-- our player draws VPX's tables: a Future Pinball table's media recorded from the game -->
                <button type="button" class="btn" onclick={() => (mediaOpen = true)}><Icon name="image" size={16} />Make its media…</button>
                <span class="making">VPS has no pictures of it: the app can record it playing on your screens, its playfield, a preview video and its backglass, and make a wheel</span>
              {:else}
                <button type="button" class="btn" onclick={() => (mediaOpen = true)}><Icon name="image" size={16} />Make its media…</button>
                <span class="making">VPS has no pictures of it: the app can draw it, its backglass and its score display, film a preview and make a wheel, with no window</span>
              {/if}
            </div>
          {/if}
        </div>
        {#if media.length || t.screenshots || missing.length}
          <div class="strip" role="group" aria-label="Its pictures and videos">
            {#each groups as g (g.kind)}
              {@const m = g.items[0]}
              {@const many = g.items.length > 1}
              <button type="button" class="thumb" aria-pressed={hero?.kind === g.kind} aria-label={g.kind === 'media' ? `Its own media: ${g.items.length}` : many ? `Its ${g.items.length} ${g.label.toLowerCase()}s` : `Open the ${g.label.toLowerCase()}`} onclick={() => showGroup(g)} oncontextmenu={(e) => (many ? e.preventDefault() : menuFor(e, m))}>
                <span class="frame" class:stack={many} class:on={hero?.kind === g.kind} class:turn-frame={m.turn}>
                  {#if m.video}
                    <!-- its own picture half a second in, as a still -->
                    <!-- svelte-ignore a11y_media_has_caption -->
                    <video src="{m.url}#t=0.5" class:turned={m.turn === 90 || m.turn === 270} class:ccw={m.turn === 270} class:upside={m.turn === 180} muted preload="metadata" playsinline tabindex="-1" onerror={() => (failed = { ...failed, [m.url]: true })}></video>
                    <span class="vid"><Icon name="play" size={18} fill /></span>
                  {:else}
                    <img src={m.url} alt="" loading="lazy" class:contain={m.contain} class:turned={m.turn === 90 || m.turn === 270} class:ccw={m.turn === 270} class:upside={m.turn === 180} onerror={() => (failed = { ...failed, [m.url]: true })} />
                  {/if}
                  {#if many}<span class="count">{g.items.length}</span>{/if}
                </span>
                <span class="cap">{g.label}{many ? ` (${g.items.length})` : ''}</span>
              </button>
            {/each}
            {#if t.screenshots}
              <!-- its screenshots, a stack of pictures, the newest on top -->
              <button type="button" class="thumb" aria-label="Its screenshots: {t.screenshots}" onclick={() => (shotsOpen = true)}>
                <span class="frame stack">
                  {#if t.screenshot}<img src={t.screenshot} alt="" loading="lazy" />{:else}<span class="vid"><Icon name="image" size={18} /></span>{/if}
                  <span class="count">{t.screenshots}</span>
                </span>
                <span class="cap">Screenshots ({t.screenshots})</span>
              </button>
            {/if}
            {#each missing as w (w[0])}
              {@const fromMdb = mdbLacks.includes(w[0])}
              {@const canGet = fromMdb || w[2] === 'make' || (w[2] && vpsCount(w[2]))}
              <button type="button" class="thumb missing" disabled={!canGet || (fromMdb && mdbGetting)} title={fromMdb ? `No ${w[1].toLowerCase()} yet: VPinMediaDB has one` : w[2] === 'make' ? `No ${w[1].toLowerCase()} yet: Make media draws one` : canGet ? `No ${w[1].toLowerCase()} yet: VPS has some` : fx ? `No ${w[1].toLowerCase()} yet: drop one on this page` : `No ${w[1].toLowerCase()} yet`} onclick={() => getMissing(w)}>
                <span class="frame empty"><Icon name="plus" size={18} /></span>
                <span class="cap">{w[1]}</span>
              </button>
            {/each}
          </div>
          {#if mdbAll.length}
            {@const them = mdbMade.length === 1 ? 'it' : 'them'}
            <!-- what VPinMediaDB has for it that it lacks, got at once; where the app made its own,
                 asked first whether to replace them -->
            <div class="mdb-line">
              <Icon name="download" size={16} />
              {#if mdbAsking}
                <span>{mdbLacks.length ? `Replace the app’s own ${mdbSaid(mdbMade)} with VPinMediaDB’s too, or leave ${them} and get only the ${mdbSaid(mdbLacks)}?` : `Replace the app’s own ${mdbSaid(mdbMade)} with VPinMediaDB’s, or leave ${them}?`}</span>
                <button type="button" class="btn small" onclick={() => getFromMdb(mdbAll, true)}>Replace {them}</button>
                <button type="button" class="btn small" onclick={() => getFromMdb(mdbLacks)}>Leave {them}</button>
                {#if mdbLacks.length}<button type="button" class="btn small ghost" onclick={() => (mdbAsking = false)}>Cancel</button>{/if}
              {:else}
                <span>{mdbLine}</span>
                <button type="button" class="btn small" disabled={mdbGetting} onclick={() => (mdbMade.length ? (mdbAsking = true) : getFromMdb(mdbLacks))}>{mdbGetting ? 'Getting them…' : mdbAll.length === 1 ? 'Get it' : 'Get them'}</button>
              {/if}
            </div>
          {/if}
        {/if}
        {#if t.hidden}
          <p class="hidden-note">{t.hidden === 1 ? 'One of VPS’s pictures is' : `${t.hidden} of VPS’s pictures are`} hidden from this page. <button type="button" class="link" onclick={unhide}>Show {t.hidden === 1 ? 'it' : 'them'} again</button></p>
        {/if}
      </div>

      <div class="right">
        <div class="kind">
          {#if t.badge}<span class="badge">{t.badge}</span>{/if}
          <span>{[t.maker, t.year, t.kind].filter(Boolean).join(' · ')}</span>
        </div>
        <h1 class="display">{t.name}</h1>
        {#if t.version || t.authors.length}
          <div class="by">{t.version ? `Version ${t.version}` : ''}{t.version && t.authors.length ? ' · ' : ''}{t.authors.length ? `by ${t.authors.join(', ')}` : ''}</div>
        {/if}
        <div class="rating">
          <Stars value={ratingOf(t) || 0} onrate={(n) => setRating(t, n)} size={20} label="Your rating" />
          <span class="ratingnote">{ratingOf(t) ? (FRONT_NAMES[t.ratingFrom] ? `Its rating in ${FRONT_NAMES[t.ratingFrom]}` : 'Your rating') : 'Not rated yet'}</span>
        </div>
        <div class="buttons">
          {#if waiting}
            <button type="button" class="playbtn get" data-pad-start onclick={() => find('tables')}><Icon name="download" size={20} />Get the table…</button>
            <button type="button" class="btn" disabled title="Waiting for its table file">PLAY</button>
          {:else}
          <div class="playgroup" bind:this={playBox}>
            <button
              type="button"
              class="playbtn"
              data-pad-start
              class:split={playMode?.packs}
              title={playMode?.packs ? (playMode.softcore.length ? `Plays Softcore: ${playMode.softcore.join('; ')}` : 'Plays Hardcore: as its author made it') : undefined}
              onclick={() => play(t)}
            >
              <Icon name="play" size={20} fill />PLAY
            </button>
            {#if playMode?.packs}
              <button type="button" class="playmore" aria-label="Play Hardcore or Softcore" title="Play Hardcore or Softcore" aria-expanded={playMenu} onclick={() => (playMenu = !playMenu)}><Icon name="chevD" size={18} /></button>
              {#if playMenu}
                <div class="menu playmenu" role="menu">
                  <p class="pmnow">{playMode.softcore.length ? `PLAY plays it Softcore: ${playMode.softcore.join('; ')}.` : 'PLAY plays it Hardcore: as its author made it.'}</p>
                  <button type="button" role="menuitem" onclick={() => { playMenu = false; play(t, null, 'hardcore'); }}>
                    <Icon name="play" size={16} fill />
                    <span class="pm"><b>Play Hardcore</b><span>As its author made it: your table settings, script edits and physics changes left out for this game. Screens, sound and controls stay yours.</span></span>
                  </button>
                  <button type="button" role="menuitem" onclick={() => { playMenu = false; play(t, null, 'softcore'); }}>
                    <Icon name="play" size={16} />
                    <span class="pm"><b>Play Softcore</b><span>Its achievements kept as softcore this game, never counted for masteries: for a guest, say.</span></span>
                  </button>
                </div>
              {/if}
            {/if}
          </div>
          {/if}
          <button type="button" class="btn square" class:fav={isFavourite(t)} aria-pressed={isFavourite(t)} aria-label={isFavourite(t) ? 'A favourite: take it off' : 'Make it a favourite'} title="Favourite" onclick={() => setFavourite(t, !isFavourite(t))}><Icon name="heart" size={19} fill={isFavourite(t)} /></button>
          <button type="button" class="btn square" aria-label="Edit its details" title="Edit its details" onclick={() => (detailsOpen = true)}><Icon name="edit" size={19} /></button>
          {#if t.format === 'vpx' && !waiting}
          <button type="button" class="btn square" aria-label="Table settings" title="Table settings" onclick={() => (settingsOpen = true)}><Icon name="sliders" size={19} /></button>
          <button type="button" class="btn square" aria-label="Edit its script" title="Edit its script" onclick={() => (scriptOpen = true)}><Icon name="code" size={19} /></button>
          {/if}
          {#if !waiting && !fx}
          <button type="button" class="btn square" aria-label="Show its files" title="Show its files" onclick={() => showFile(t, 'table')}><Icon name="folder" size={19} /></button>
          <button type="button" class="btn square" aria-label="Make media" title={app.makingIds.includes(t.id) ? 'Making its media…' : 'Make media'} disabled={app.makingIds.includes(t.id)} onclick={() => (mediaOpen = true)}><Icon name="film" size={19} /></button>
          {/if}
          {#if t.format === 'vpx' && !waiting}
          <button type="button" class="btn square" aria-label="Its achievements" title="Its achievements" onclick={() => { app.prefs.scoreCard = 'achievements'; savePrefs(); tick().then(() => document.getElementById('achievements')?.scrollIntoView({ behavior: 'smooth', block: 'start' })); }}><Icon name="trophy" size={19} /></button>
          {/if}
          <div class="morebox" bind:this={moreBox}>
            <button type="button" class="btn square" aria-label="More" title="More" aria-expanded={more} onclick={() => (more = !more)}><Icon name="more" size={19} /></button>
            {#if more}
              <div class="menu" role="menu">
                {#if plMenu}
                  <!-- the user's playlists, each ticked that holds it -->
                  <button type="button" role="menuitem" class="back" onclick={() => (plMenu = false)}><Icon name="chevL" size={14} />Add to a playlist</button>
                  {#each app.playlists as pl (pl.id)}
                    <button type="button" role="menuitemcheckbox" aria-checked={inPlaylist(pl, t)} onclick={() => togglePlaylist(pl, t)}>
                      <span class="tick">{#if inPlaylist(pl, t)}<Icon name="check" size={14} width={2.6} />{/if}</span>{pl.name}
                    </button>
                  {/each}
                  <form class="newpl" onsubmit={(e) => { e.preventDefault(); if (plName.trim()) { newPlaylist(plName, t); plName = ''; } }}>
                    <input class="select" bind:value={plName} placeholder="A new playlist’s name" aria-label="A new playlist’s name" />
                    <button type="submit" class="btn small">Make</button>
                  </form>
                {:else}
                <button type="button" role="menuitem" onclick={() => (plMenu = true)}>Add to a playlist…</button>
                {#if t.vpsLink}<button type="button" role="menuitem" onclick={() => { more = false; openLink(t.vpsLink); }}>Open on VPS’s site</button>{/if}
                <!-- in a VR headset, this game alone: VPX 10.8.1 or newer's BGFX program, or BAM's VR -->
                {#if !waiting && !t.spike2 && !fx && (fp || (!app.vpxOlder && t.playWith !== '10.8.0'))}<button type="button" role="menuitem" onclick={() => { more = false; play(t, null, 'vr'); }}>Play it in VR</button>{/if}
                {#if !fp && !fx && !waiting}
                  <!-- VPX's own: a Future Pinball table is read and played by Future Pinball -->
                  <button type="button" role="menuitem" onclick={() => { more = false; inspect(t.id); }}>Open in the table inspector</button>
                  <button type="button" role="menuitem" onclick={() => { more = false; invoke('show_player_log').catch((e) => notice(String(e), { kind: 'problem' })); }}>Show VPX’s last log</button>
                {/if}
                <button type="button" role="menuitem" onclick={() => { more = false; app.report = { table: t }; }}>Report a problem with it…</button>
                {#if !waiting && !fx}<button type="button" role="menuitem" onclick={() => { more = false; navigator.clipboard.writeText(t.path).then(() => notice('Its file’s place is copied.', { kind: 'done' })); }}>Copy where its file is</button>{/if}
                <button type="button" role="menuitem" class="bad" onclick={() => { more = false; app.removing = t; }}>Remove from library…</button>
                {/if}
              </div>
            {/if}
          </div>
        </div>
        {#if waiting}
          <!-- a page made for its game before its table file: its files here, waiting for it -->
          <div class="match warn"><Icon name="alert" size={18} /><span><b>No table file yet.</b> Its files are here, waiting for it. Get one of VPS’s table files below, or drop yours onto this page: it joins this page, and these files take its name.</span></div>
        {/if}
        {#if t.newer}
          <!-- a newer release VPS lists: among its table files below -->
          <div class="match update"><Icon name="refresh" size={18} /><span><b>{newerSaid(t)}.</b> It’s among the table releases below.</span><button type="button" class="btn small" onclick={() => find('tables')}>See it</button></div>
        {/if}
        {#if fx}
          <!-- what plays it, and what of the app's is VPX's alone -->
          <div class="match none"><Icon name="help" size={18} /><span>One of Pinball FX’s tables, played in Pinball FX through Steam: PLAY starts table {t.fx?.number} in the game mode chosen below. Quit from Pinball FX’s own menu to come back. What the app does for VPX’s tables alone isn’t here: its files, settings, tests and achievements.</span></div>
        {/if}
        {#if fp}
          <!-- what plays it, where its own options are, and what of the app's is VPX's alone -->
          <div class="match none"><Icon name="help" size={18} /><span>A Future Pinball table, played in Future Pinball through BAM. Its own options (physics, lights, the camera) are in BAM’s menu during a game: press Q or ~. What the app does for VPX’s tables alone isn’t here: table settings, its script, tests and achievements. Its media are recorded from the game itself.</span></div>
        {/if}
        {#if t.spike2}
          <!-- what plays it: SPIKE 2 VPX, the Stern game's own program beside VPX, from the user's card -->
          {#if spike2?.vpmu}
            <!-- its 1.0 plays through VPMU alone: a copy an older one prepared plays no more -->
            <div class="match warn"><Icon name="alert" size={18} /><span>Prepared by SPIKE 2 VPX before its {spike2.version || '1.0'}, which plays Stern’s games through VPMU now, its own engine gone: this copy no longer plays. The game’s table made for VPMU does: Table files on VPS, below, lists them.</span></div>
          {:else if spike2 && !spike2.folder}
            <div class="match warn"><Icon name="alert" size={18} /><span>Prepared by SPIKE 2 VPX, which isn’t on this PC: it plays Stern’s SPIKE 2 games beside VPX, from your own copy of the game’s card. <button type="button" class="link" onclick={() => openLink(spike2.downloads)}>Its download page</button></span></div>
          {:else if spike2 && !spike2.card}
            <div class="match warn"><Icon name="alert" size={18} /><span>Prepared by SPIKE 2 VPX, not yet paired with its Stern card: Choose its card… under What it holds.</span></div>
          {:else if spike2 && !spike2.cardThere}
            <div class="match warn"><Icon name="alert" size={18} /><span>SPIKE 2 VPX pairs it with the card {spike2.card}, which isn’t there any more: Change its card… under What it holds.</span></div>
          {:else}
            <div class="match none"><Icon name="play" size={18} /><span>Plays through SPIKE 2 VPX: Stern’s own program for the game runs beside VPX{spike2?.card ? `, from your card ${spike2.card}` : ''}. Its own settings — where the Stern LCD shows, its sound, VR — are in SPIKE 2 VPX.{#if spike2} <button type="button" class="link" onclick={openSpike2}>Open SPIKE 2 VPX</button>{/if}</span></div>
          {/if}
        {/if}
        {#if t.vpmu}
          <!-- what runs its machine: VPMU, VPX's add-on for the machines PinMAME doesn't run, from a set
               made from the player's own game software -->
          {#if !t.vpmu.there}
            <div class="match warn"><Icon name="alert" size={18} /><span>Its machine runs in VPMU, VPX’s add-on for the machines PinMAME doesn’t run, which isn’t in VPX yet. <button type="button" class="link" onclick={() => openSettings('library')}>Get it in Settings › Library</button></span></div>
          {:else if t.vpmu.state === 'wrong'}
            <div class="match warn"><Icon name="alert" size={18} /><span>Its machine runs in VPMU from {t.vpmu.set}, whose file VPMU finds isn’t right: make it again from your game software. <button type="button" class="link" onclick={makeVpmuSet}>Make it…</button></span></div>
          {:else if t.vpmu.state ? t.vpmu.state !== 'ready' : !t.vpmu.file}
            <div class="match warn"><Icon name="alert" size={18} /><span>Its machine runs in VPMU from {t.vpmu.set}{t.vpmu.title ? `, ${t.vpmu.title}` : ''}, a set made from your own game software, which isn’t made yet. <button type="button" class="link" onclick={makeVpmuSet}>Make it…</button></span></div>
          {:else if t.throughSpike2}
            <div class="match none"><Icon name="play" size={18} /><span>Plays through SPIKE 2 VPX{spike2?.card ? `, paired with ${spike2.card}` : ''}: its machine runs in VPMU, inside VPX, from {t.vpmu.set}, with SPIKE 2 VPX’s own settings — where the Stern LCD shows, a cabinet’s lights from the game. <button type="button" class="link" onclick={openSpike2}>Open SPIKE 2 VPX</button></span></div>
          {:else}
            <div class="match none"><Icon name="chip" size={18} /><span>Its machine runs in VPMU, inside VPX, from {t.vpmu.set}{t.vpmu.title ? `, ${t.vpmu.title}` : ''}, made from your own game software.</span></div>
          {/if}
        {/if}
        {#if t.scriptUpdate}
          <!-- updated since its script was changed here: its changes carried over to its new script, or not -->
          <div class="match warn script-update">
            <Icon name="code" size={18} />
            <span>
              It was updated since its script was changed here, and the script beside it, with your changes, still plays in its new script’s place. Carry your changes over to its new script?
              <button type="button" class="btn small" onclick={() => resolveScript(true)}>Carry them over</button>
              <button type="button" class="btn small ghost" onclick={() => resolveScript(false)}>Play its new script as it is</button>
            </span>
          </div>
        {/if}
        {#if t.playWith}
          <!-- the VPX chosen for this table over Settings › Library's -->
          <div class="match none"><Icon name="play" size={18} /><span>Plays with VPX {t.playWith}, for this table alone. <button type="button" class="link" onclick={() => playWith(null)}>Play it with Settings › Library’s VPX again</button></span></div>
          {#if t.newerPlays}
            <!-- a newer VPX 10.8.1, tried quietly, plays it now -->
            <div class="match good"><Icon name="check" size={18} /><span>It plays in VPX {newerLine} now: tried out of sight in build {t.newerPlays}, its script ran without stopping. <button type="button" class="link" onclick={() => answerNewer(true)}>Play it with VPX {newerLine}</button> · <button type="button" class="link" onclick={() => answerNewer(false)}>Keep VPX {t.playWith}</button></span></div>
          {/if}
        {/if}
        {#if lastNotes.length}
          <!-- what VPX's log said of its last game that the player can do something about -->
          <section class="lastgame" aria-labelledby="lastgame">
            <div class="lg-head">
              <h2 id="lastgame" class="section-title">From your last game</h2>
              <button type="button" class="link" onclick={() => (app.lastNotes = null)}>Dismiss</button>
            </div>
            {#each lastNotes as n, i (i)}
              {#if n.kind === 'crash' && n.noAvx}
                <!-- VPX 10.9.0 on a processor without AVX: no table plays in it there -->
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>This PC’s processor can’t run this VPX</b>
                    <span>VPX 10.9.0’s builds so far need a processor with AVX, which this PC’s doesn’t have, so VPX crashes as a table loads (Windows’ code {n.code}). VPX’s team knows. VPX 10.8.0 plays your tables on this PC{hasOlder ? ': Settings › Library chooses it for all of them.' : ', from its installer on VPX’s releases page on GitHub.'}</span>
                    <span class="note-buttons">
                      {#if hasOlder}<button type="button" class="btn small" onclick={() => openSettings('library')}>Open Settings › Library</button>{:else}<button type="button" class="btn small" onclick={() => openLink('https://github.com/vpinball/vpinball/releases')}>VPX’s releases page<Icon name="ext" size={13} /></button>{/if}
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'crash'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VPX crashed during the game</b>
                    <span>VPX itself stopped{n.part ? `, in its ${n.part} add-on${n.part === 'PinMAME' ? ', which runs the machine' : ''}` : ''}: {n.what} (Windows’ code {n.code}). That happened inside VPX, not the app. Playing again often works; if it happens again with this table, report it, and VPX’s log goes with the report.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'gone'}
                <!-- one of VPX's own add-ons taken from its folder: what plays without it, and how it comes back -->
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>{n.files.length === 1 ? 'One of VPX’s add-ons is missing' : `${n.files.length} of VPX’s add-ons are missing`}</b>
                    <span>{n.files.join(', ')} {n.files.length === 1 ? 'isn’t' : 'aren’t'} in VPX’s folder any more, so VPX played without {n.parts.join(', ')}. An antivirus may have taken {n.files.length === 1 ? 'it' : 'them'}: VPX’s files carry no signature, so a new build is sometimes flagged by mistake. If your VPX came from VPX’s own page or from Get VPX, Windows Security › Protection history shows what was taken and can put it back.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => openSettings('library')}>Open Settings › Library</button>
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'memory'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VPX ran short of graphics memory</b>
                    <span>It skipped some pictures it needed, which shows as a pink or empty picture{n.supersampling > 1 ? `. Supersampling is at ${n.supersampling}×: VPX draws the playfield ${n.supersampling} times as wide and high, then shrinks it to your screen. At 1× it frees a lot of memory.` : '. Fewer reflections or a lower detail level in Settings › Picture free some.'}</span>
                    <span class="note-buttons">
                      {#if n.supersampling > 1}<button type="button" class="btn small" onclick={() => supersamplingOff(n)}>Set supersampling to 1×</button>{/if}
                      <button type="button" class="btn small ghost" onclick={() => openSettings('picture')}>Open Settings › Picture</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'script'}
                <div class="note warnbox">
                  <Icon name="code" size={18} />
                  <div class="note-body">
                    <b>Its script stopped with an error</b>
                    <span>Line {n.line}{n.text ? `: ${n.text}` : ''}.{n.ballId ? ' That line sets a ball’s ID, which VPX 10.8.1 and newer refuse, to keep every ball’s ID its own; VPX 10.8.0 allowed it.' : ''}{n.object && n.part ? ` VPX’s own add-on for ${n.part} gives ${n.object}, and it didn’t: it’s off, or its file is missing.` : n.standalone && n.object ? ` ${n.object} comes from a program installed on Windows, and VPX’s standalone build, which plays your tables, runs VPX’s own add-ons only. VPX with its Windows editor can run it: Settings › Library › Get VPX.` : ''}{n.older ? ' VPX 10.8.0 is in your library and can play it instead.' : ''}</span>
                    <span class="note-buttons">
                      {#if n.object && (n.standalone || n.part)}<button type="button" class="btn small ghost" onclick={() => openSettings('library')}>Open Settings › Library</button>{/if}
                      {#if n.older}<button type="button" class="btn small" onclick={() => playWith('10.8.0', n)}>Play it with VPX 10.8.0</button>{/if}
                      <button type="button" class="btn small ghost" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'vr' && n.why === 'headset'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>No headset answered VPX, so it played on your screens</b>
                    <span>{n.runtime ? `${n.runtime} answered` : 'Your VR program answered'}, but without a headset: it was off, asleep, or not connected to the PC. Put it on and connect it (Link, Air Link or Virtual Desktop) before you play. Not playing in VR? Turn VR off.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                      <button type="button" class="btn small ghost" onclick={() => vrOff(n)}>Turn VR off</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'vr' && n.why === 'program'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>The VR program didn’t answer VPX</b>
                    <span>VPX’s Enable VR setting is on, and the VR program it asked for didn’t start or answer, so VPX couldn’t play the table in the headset. Start it (Meta Horizon Link, SteamVR or Virtual Desktop) with the headset connected, then play again. Not playing in VR? Turn VR off.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => vrOff(n)}>Turn VR off</button>
                      <button type="button" class="btn small ghost" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'vr' && n.why === 'lost'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VR stopped during the game</b>
                    <span>{n.runtime || 'The VR program'} stopped answering during the game, so VPX ended it: the headset may have gone to sleep or lost its connection.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                      <button type="button" class="btn small ghost" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'vrSlow'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>The headset was drawn too slowly to play</b>
                    <span>VPX drew about {n.fps} {n.fps === 1 ? 'frame' : 'frames'} a second in the headset, where it needs 72 or more to play smoothly. On Settings › VR, turn on A lighter picture in VR, or lower Sharpness in the headset, then play again.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => { dropNote(n); openSettings('vr'); }}>Open Settings › VR</button>
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'vr'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VPX tried to play it in VR, and couldn’t</b>
                    <span>VPX’s Enable VR setting is on{n.runtime ? `, and it found ${n.runtime} on this PC` : ''}, so it started the table for a VR headset. That didn’t work, so the table never played. Not playing in VR? Turn VR off and tables play on your screens.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => vrOff(n)}>Turn VR off</button>
                      <button type="button" class="btn small ghost" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'graphics'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VPX couldn’t draw the table with Direct3D 12</b>
                    <span>VPX chose Direct3D 12 by itself, and this PC’s graphics couldn’t do one of its drawing steps{n.said ? ` (“${n.said}”)` : ''}, so VPX stopped and the table never played. VPX can draw with Direct3D 11 instead, which older graphics handle better.</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small" onclick={() => useDirect3d11(n)}>Use Direct3D 11</button>
                      <button type="button" class="btn small ghost" onclick={() => { dropNote(n); app.report = { table: t }; }}>Report it</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'digits'}
                <div class="note warnbox">
                  <Icon name="alert" size={18} />
                  <div class="note-body">
                    <b>VPX couldn’t draw this machine’s score as dots</b>
                    <span>The machine shows its score on digits ({n.layout}). VPX draws a score over a PinUP pack’s backglass, or on a DMD panel, only as dots, which its AlphaDMD add-on makes from digits it knows, and it doesn’t know these. {!t.holds?.pupPack ? 'They still show on the screen; only a real DMD panel stays dark for this machine.' : t.holds?.backglass ? 'The table’s backglass file shows them: turn its PinUP pack off on this page to see it.' : 'A backglass file for it shows them: its page on VPS lists those made for it.'}</span>
                    <span class="note-buttons">
                      <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                    </span>
                  </div>
                </div>
              {:else if n.kind === 'screen'}
                <div class="note" class:goodbox={n.fixed} class:warnbox={!n.fixed}>
                  <Icon name={n.fixed ? 'check' : 'tv'} size={18} />
                  <div class="note-body">
                    <b>VPX couldn’t find the screen “{n.asked}”{#if n.fixed}<span class="chip">Fixed</span>{/if}</b>
                    <span>{n.fixed ? `The settings named it the way older VPX builds did, so VPX used ${n.used || 'your main screen'} instead. The app has named it as your VPX needs: it’ll be right next game.` : `VPX used ${n.used || 'your main screen'} instead. Is that screen switched on? Settings › Screens shows where each window goes.`}</span>
                    <span class="note-buttons">
                      {#if n.fixed}
                        <button type="button" class="btn small ghost" onclick={() => dropNote(n)}>OK</button>
                      {:else}
                        <button type="button" class="btn small ghost" onclick={() => openSettings('screens')}>Open Settings › Screens</button>
                      {/if}
                    </span>
                  </div>
                </div>
              {/if}
            {/each}
          </section>
        {/if}
        {#if ownScreens?.length}
          <!-- the windows its own settings file sets over the user's screens -->
          <section class="note infobox own" aria-labelledby="ownscreens">
            <Icon name="tv" size={18} />
            <div class="note-body">
              <b id="ownscreens">This table has its own screen settings</b>
              <span>VPX uses these for {t.name} instead of yours. They were saved from VPX’s own menu during a game: changing something there can save it for this table alone.</span>
              <div class="own-wrap">
                <table class="own-table">
                  <thead><tr><th scope="col">Window</th><th scope="col">For this table</th><th scope="col">Yours</th></tr></thead>
                  <tbody>
                    {#each ownScreens as w (w.window)}
                      <tr><td>{w.window}</td><td class="theirs">{w.theirs}</td><td class="yours">{w.yours}</td></tr>
                    {/each}
                  </tbody>
                </table>
              </div>
              <span class="note-buttons">
                <button type="button" class="btn small" onclick={useMyScreens}>Use my screens</button>
                <button type="button" class="btn small ghost" onclick={keepOwnScreens}>Keep this table’s</button>
                <span class="soft-note">Keeping them hides this until they change.</span>
              </span>
            </div>
          </section>
        {/if}
        {#if matchLine && !waiting}
          <div class="match {matchLine[2]}"><Icon name={matchLine[0]} size={18} width={2.4} /><span>{matchLine[1]} {#if !fx}<button type="button" class="link change" onclick={() => (pickOpen = true)}>{t.onVps.game ? 'Not the right one?' : 'Find it on VPS'}</button>{/if}</span></div>
        {/if}
        <div class="tested">
          {#if t.format !== 'vpx' || waiting}
            <!-- a Future Pinball table or one of Pinball FX's: tested in VPX it isn't -->
          {:else if app.testingIds.includes(t.id)}
            <div class="match none"><Icon name="clock" size={18} /><span>Testing: running it in VPX for about 10 seconds, unseen and unheard…</span></div>
          {:else if t.tested && !t.tested.by}
            <!-- a test our own player ran, before tables were tested in VPX: no word on how VPX plays it -->
            <div class="match none"><Icon name="clock" size={18} /><span>Tested {date(t.tested.at)} by our own player, before tables played in VPX, so it says nothing of how VPX plays it.</span></div>
            <button type="button" class="btn small" onclick={() => testTable(t.id)} title="Runs it for about 10 seconds in VPX, unseen and unheard"><Icon name="play" size={14} />Test it in VPX</button>
          {:else if t.tested}
            <div class="match {t.tested.report.look}"><Icon name={t.tested.report.look === 'good' ? 'check' : 'alert'} size={18} width={2.4} /><span>Tested {date(t.tested.at)}: {t.tested.report.text}</span></div>
            <button type="button" class="btn small ghost" onclick={() => testTable(t.id)}>Test again</button>
            <!-- its script stopped in VPX 10.8.1, with 10.8.0 beside it to play it instead -->
            {#if t.tested.report.script?.errors > 0 && hasOlder && !t.playWith && !app.vpxOlder}
              <button type="button" class="btn small" onclick={() => playWith('10.8.0')}>Play it with VPX 10.8.0</button>
            {/if}
          {:else}
            <button type="button" class="btn small" onclick={() => testTable(t.id)} title="Runs it for about 10 seconds in VPX, unseen and unheard: its script and, for a ROM table, its machine"><Icon name="play" size={14} />Test it</button>
            <span class="soft-note">About 10 seconds in VPX, unseen and unheard: its script and, for a ROM table, its machine</span>
          {/if}
        </div>
        {#if t.guess}
          <div class="guess">
            <div class="match warn"><Icon name="help" size={18} /><span>Is this <strong>{t.guess.name}</strong>{t.guess.maker || t.guess.year ? ` (${[t.guess.maker, t.guess.year].filter(Boolean).join(' ')})` : ''} on VPS? It’s the nearest VPS lists, but not near enough to be sure.</span></div>
            <div class="choose">
              <button type="button" class="btn small" onclick={() => chooseVps(t, true)}><Icon name="check" size={15} />Yes, that’s it</button>
              <button type="button" class="btn small" onclick={() => (pickOpen = true)}>Not this one</button>
            </div>
          </div>
        {/if}
        <!-- a missing ROM said at the top too; the rest show in their own rows -->
        {#each problems(t).filter((p) => p.kind === 'missing' && p.text.startsWith('Its ROM')) as p (p.text)}
          <div class="match warn"><Icon name="alert" size={18} /><span>{p.text}</span></div>
        {/each}
        <dl class="facts">
          {#each facts as [k, v] (k)}
            <div><dt>{k}</dt><dd>{v}</dd></div>
          {/each}
        </dl>
        <div class="links">
          {#if t.vpsLink}<button type="button" class="btn small" onclick={() => openLink(t.vpsLink)}><Icon name="ext" size={14} />On VPS</button>{/if}
          {#if t.ipdb}<button type="button" class="btn small" onclick={() => openLink(t.ipdb)}><Icon name="ext" size={14} />On IPDB</button>{/if}
        </div>
        {#if mine.length}
          <div class="mine">
            <h2 class="section-title">Your plays</h2>
            <dl class="facts">
              {#each mine as [k, v] (k)}
                <div><dt>{k}</dt><dd>{v}</dd></div>
              {/each}
            </dl>
          </div>
        {/if}
        <PlayLog {t} />
      </div>

      <div class="scores-cell">
        {#if !waiting && !fx}<HighScores {t} />{/if}
      </div>
    </div>

    <div class="bottom">
      <section class="panel holds" aria-labelledby="holds">
        <h2 id="holds">What it holds</h2>
        <Builds {t} />
        <div class="rows">
        {#each parts as p (p.kind)}
          <div class="part">
            <span class="picon"><Icon name={p.icon} size={17} /></span>
            <span class="pkind">{p.kind}</span>
            <span class="pdetail" title={p.title || p.detail}>{p.detail}</span>
            <span class="pstate {p.look}" title={p.stateTitle}><Icon name={p.look === 'good' ? 'check' : p.look === 'warn' || p.look === 'bad' ? 'alert' : 'minus'} size={15} width={2.4} />{p.state}</span>
            {@render buttons(p)}
            {#if p.note}<p class="pnote {p.look}">{p.note}</p>{/if}
            {#if asking && p.remove && asking.key === p.remove}
              <div class="pask gone">
                <span>Move {asking.name} to the Recycle Bin? {afterRemoving(asking)}</span>
                <button type="button" class="btn small" onclick={doRemove}>Remove</button>
                <button type="button" class="btn small ghost" onclick={() => (asking = null)}>Cancel</button>
              </div>
            {/if}
            {#if p.fix === 'pack' && fixPack}
              <div class="pask">
                <span>Rename the folder {fileName(t.holds.pupMisnamed)} to {t.pupName}? It stays where it is; PinUP Popper finds it by the same name.</span>
                <button type="button" class="btn small" onclick={() => { fixPack = false; renamePacks([t.id]); }}>Rename it</button>
                <button type="button" class="btn small ghost" onclick={() => (fixPack = false)}>Cancel</button>
              </div>
            {/if}
          </div>
        {/each}
        <!-- its achievement packs, each on a line of its own with a bin: games in VPX alone, none
             before its table file -->
        {#if (!fp && !fx) || others.length}
        {#if !waiting && !fp && !fx}
        {#each achPacks as p, i (p.id)}
          {@const earned = p.achievements.filter((a) => a.earned).length}
          <div class="part">
            <span class="picon" class:blank={i > 0}>{#if i === 0}<Icon name="trophy" size={17} />{/if}</span>
            <span class="pkind">{i === 0 ? 'Achievements' : ''}</span>
            <span class="pdetail" title={p.about || p.name}>{p.name} {p.version}</span>
            <span class="pstate {earned ? 'good' : 'none'}"><Icon name={earned ? 'check' : 'minus'} size={15} width={2.4} />{earned} of {p.achievements.length} earned</span>
            <span class="pactions"><button type="button" class="btn small bin" aria-label="Delete {p.name}…" title="Delete this achievement pack" onclick={() => (askingPack = p)}><Icon name="trash" size={15} /></button></span>
            {#if askingPack?.id === p.id}
              <div class="pask gone">
                <span>Delete the achievement pack {p.name}? It’s deleted for good and can’t be recovered, not even from the Recycle Bin. It goes from every table it’s made for. What you’ve earned with it stays earned.</span>
                <button type="button" class="btn small danger" onclick={deletePack}>Delete it</button>
                <button type="button" class="btn small ghost" onclick={() => (askingPack = null)}>Keep it</button>
              </div>
            {/if}
          </div>
        {:else}
          <div class="part">
            <span class="picon"><Icon name="trophy" size={17} /></span>
            <span class="pkind">Achievements</span>
            <span class="pdetail">No achievement pack</span>
            <span class="pstate none"><Icon name="minus" size={15} width={2.4} />Not added</span>
            <span class="pactions"><button type="button" class="btn small" onclick={addPack}>Add a pack…</button></span>
          </div>
        {/each}
        {/if}
        <h3 class="other">Other</h3>
        {#each others as p, i (i)}
          <div class="part">
            <span class="picon"><Icon name={p.icon} size={17} /></span>
            <span class="pkind">{p.kind}</span>
            <!-- what's missing said whole, over as many lines as it takes -->
            <span class="pdetail" class:whole={p.look === 'warn'} title={p.title || p.detail}>{p.detail}</span>
            <span class="pstate {p.look}"><Icon name={p.look === 'good' ? 'check' : p.look === 'warn' || p.look === 'bad' ? 'alert' : 'minus'} size={15} width={2.4} />{p.state}</span>
            {@render buttons(p)}
            {#if asking && p.remove && asking.key === p.remove}
              <div class="pask gone">
                <span>Move {asking.name} to the Recycle Bin? {afterRemoving(asking)}</span>
                <button type="button" class="btn small" onclick={doRemove}>Remove</button>
                <button type="button" class="btn small ghost" onclick={() => (asking = null)}>Cancel</button>
              </div>
            {/if}
          </div>
        {:else}
          <p class="none-else">Nothing else: no music, scripts of its own or other files for it.</p>
        {/each}
        {/if}
        </div>
        {#if fx}
          <p class="drop">To add a picture or a video of {t.short} — its wheel, its playfield, its backglass, a topper — drop it anywhere on this page and say what it is. Its game’s own files are Pinball FX’s: nothing else to add.</p>
        {:else if fp}
          <p class="drop">To add files for {t.short} — a backglass, BAM’s settings for it, its PinUP pack, a library (.fpl), its front-end media — drop them anywhere on this page. Each goes where Future Pinball, BAM, PinUP and your front end read it, and you see where before anything is copied.</p>
        {:else}
          <p class="drop">To add files for {t.short} — a backglass, a ROM, a pack, a POV, music — drop them anywhere on this page. Each goes where it belongs, and you see where before anything is copied.</p>
        {/if}
      </section>

      <div class="side">
        <section class="panel more" aria-labelledby="more">
          <h2 id="more">More on VPS</h2>
          {#if t.guess}
            <p class="quiet">Once its VPS match is confirmed above, everything VPS lists for it shows here.</p>
          {:else if !t.onVps.game}
            <p class="quiet">VPS doesn’t list this table, so there’s nothing more to fetch for it.</p>
          {:else if !vpsRead}
            <p class="quiet">Looking…</p>
          {:else if !vps.length}
            <p class="quiet">VPS lists nothing more for it.</p>
          {:else}
            <VpsFiles kinds={vps} bind:open={openKinds} onget={(url) => openWeb(url, t.onVps?.game, 'table', t.id)} />
          {/if}
        </section>
      </div>
    </div>
  </main>
  <!-- a file's page from its More on VPS, beside the page, its downloads remembered as its machine's -->
  {#if browser.web?.from === 'table'}
    <aside class="webdrawer" style="width: {drawer}px" aria-label="A file’s page">
      <WebPanel back="Close" onback={closeWeb} edge={drawer} />
    </aside>
  {/if}
{:else}
  <main><p class="quiet">That table isn’t in the library any more.</p><button type="button" class="btn" onclick={goLibrary}>Back to the library</button></main>
{/if}


{#if t && settingsOpen}
  <TableSettings {t} onclose={() => (settingsOpen = false)} onfindvps={() => { settingsOpen = false; pickOpen = true; }} onscreens={() => { settingsOpen = false; screensOpen = true; }} onpage={t.format === 'fp' ? null : (k) => { settingsOpen = false; pageOpen = k; }} />
{/if}
{#if t && mediaOpen}
  <MakeMedia {t} onclose={() => (mediaOpen = false)} />
{/if}
{#if t && pickOpen}
  <VpsPick {t} onclose={() => (pickOpen = false)} />
{/if}
{#if t && romOpen}
  <ChangeRom {t} onclose={() => (romOpen = false)} />
{/if}
{#if t && backglassOpen}
  <BackglassPick {t} onclose={() => (backglassOpen = false)} />
{/if}
{#if t && versionsOpen}
  <Versions {t} kind={versionsOpen} onclose={() => (versionsOpen = null)} />
{/if}
{#if t && dmdOpen}
  <DmdPlace {t} onclose={() => (dmdOpen = false)} />
{/if}
{#if t && pupDmdOpen}
  <DmdPlace {t} pack onclose={() => (pupDmdOpen = false)} />
{/if}
{#if t && scriptOpen}
  <ScriptEditor
    {t}
    onclose={() => (scriptOpen = false)}
    onsettings={() => {
      scriptOpen = false;
      settingsOpen = true;
    }}
    onrom={() => {
      scriptOpen = false;
      romOpen = true;
    }}
  />
{/if}
{#if t && altMakeOpen && altOffer?.can}
  <MakeAltSound {t} rom={altOffer.rom} onclose={() => (altMakeOpen = false)} />
{/if}
{#if colourOpen && t}
  <ColourIt {t} onclose={() => (colourOpen = false)} />
{/if}
{#if t && layoutOpen && t.holds.pupPack}
  <!-- Try it starts a VPX table with the layout; a Future Pinball table plays as it is -->
  <PupLayout path={t.holds.pupPack} title={t.short} tableId={fp ? null : t.id} onclose={() => (layoutOpen = false)} />
{/if}
{#if t && shotsOpen}
  <Screenshots {t} onclose={() => (shotsOpen = false)} />
{/if}
{#if t && reader}
  <Reader title={reader.title} docs={reader.docs} onclose={() => (reader = null)} />
{/if}
{#if t && detailsOpen}
  <EditDetails {t} onclose={() => (detailsOpen = false)} />
{/if}
{#if t && stackOpen}
  <MediaStack {t} kind={stackOpen} onclose={() => (stackOpen = null)} />
{/if}
{#if t && screensOpen}
  <div class="panel-scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (screensOpen = false)}>
    <aside class="side-panel" aria-label="Screens for {t.short}">
      <ScreensPage table={t} onclose={() => (screensOpen = false)} />
    </aside>
  </div>
{/if}
{#if t && pageOpen}
  <div class="panel-scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (pageOpen = null)}>
    <aside class="side-panel" aria-label="{pageOpen === 'picture' ? 'Picture' : 'Cabinet'} for {t.short}">
      {#if pageOpen === 'picture'}
        <PicturePage table={t} onclose={() => (pageOpen = null)} />
      {:else}
        <CabinetPage table={t} onclose={() => (pageOpen = null)} />
      {/if}
    </aside>
  </div>
{/if}

{#if menu}
  {@const file = fileOf(menu.m)}
  <div class="ctx" role="menu" style="left: {menu.x}px; top: {menu.y}px">
    {#if menu.confirm}
      <p>Delete the {mediaWord(menu.m)}? It goes to the Recycle Bin, where you can get it back.</p>
      <div class="row">
        <button type="button" class="btn small danger" onclick={() => removeMedia(menu.m)}>Delete</button>
        <button type="button" class="btn small ghost" onclick={() => (menu = null)}>Cancel</button>
      </div>
    {:else}
      <button type="button" role="menuitem" onclick={() => turnMedia(menu.m, { by: 90 })}>Turn it a quarter right</button>
      <button type="button" role="menuitem" onclick={() => turnMedia(menu.m, { by: 270 })}>Turn it a quarter left</button>
      {#if menu.m.turn}<button type="button" role="menuitem" onclick={() => turnMedia(menu.m, { to: 0 })}>Show it as its file has it</button>{/if}
      <hr />
    {/if}
    {#if menu.confirm}
    {:else if menu.m.from === 'VPS'}
      <button type="button" role="menuitem" onclick={() => removeMedia(menu.m)}>Hide it from this page</button>
      <p class="why">It’s one of VPS’s pictures, so it can’t be deleted, only hidden.</p>
    {:else}
      {#if file}<button type="button" role="menuitem" onclick={() => { const f = file; menu = null; showFile(t, f); }}>Show the file</button>{/if}
      <button type="button" role="menuitem" class="bad" onclick={() => (menu.confirm = true)}>Delete…</button>
    {/if}
  </div>
{/if}
<style>
  .webdrawer {
    position: fixed; right: 0; top: 61px; bottom: 0; z-index: 30; display: flex;
    background: var(--side); border-left: 1px solid var(--line); box-shadow: -12px 0 30px rgba(0, 0, 0, 0.45);
  }
  .subbar {
    position: sticky; top: 61px; z-index: 10; display: flex; flex-wrap: wrap; align-items: center; gap: 10px 16px;
    padding: 10px 28px; background: rgba(13, 16, 22, 0.94); border-bottom: 1px solid var(--line-soft); backdrop-filter: blur(6px);
  }
  .back { padding-left: 8px; }
  .nav { flex: 1 1 200px; display: flex; justify-content: center; align-items: center; gap: 10px; }
  .step { max-width: 260px; overflow: hidden; text-overflow: ellipsis; }
  .pos { color: var(--faint); font-size: 13px; min-width: 64px; text-align: center; }
  .hint { display: flex; align-items: center; gap: 6px; color: var(--faint); font-size: 12px; }
  .key { padding: 2px 7px; border-radius: 5px; border: 1px solid #39425a; color: var(--fg-soft); font-weight: 700; font-size: 11px; }

  main { padding: 24px 28px 44px; display: flex; flex-direction: column; gap: 24px; }
  .top { display: flex; flex-wrap: wrap; gap: 28px; }
  .left { flex: 1 1 560px; min-width: 0; max-width: 980px; display: flex; flex-direction: column; gap: 14px; }
  .hero {
    position: relative; height: min(72vh, 860px); min-height: 360px; border-radius: 16px; overflow: hidden;
    background: var(--picture-bg); border: 1px solid var(--card-line);
  }
  .hero .behind { position: absolute; inset: -40px; width: calc(100% + 80px); height: calc(100% + 80px); object-fit: cover; filter: blur(28px) brightness(0.35) saturate(1.2); }
  .hero .front { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .hero .front.contain { padding: 8%; }
  .hero video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; background: #000; }
  .hero .sound { position: absolute; right: 14px; bottom: 14px; width: 38px; height: 38px; padding: 0; border-radius: 50%; border: 1px solid var(--control-line); background: rgba(8, 10, 15, 0.82); color: var(--fg-soft); display: flex; align-items: center; justify-content: center; cursor: pointer; }
  .hero .sound:hover { color: var(--fg); border-color: var(--accent); }
  .hero .sound[aria-pressed='true'] { color: var(--accent); border-color: var(--accent); }
  .hero .label { position: absolute; left: 14px; bottom: 14px; padding: 4px 10px; border-radius: 7px; background: rgba(8, 10, 15, 0.82); font-size: 12px; font-weight: 600; }
  /* the arrows and the count, shown while the mouse is over the picture */
  .hero .step {
    position: absolute; top: 50%; transform: translateY(-50%); width: 46px; height: 46px; padding: 0; border-radius: 50%;
    display: flex; align-items: center; justify-content: center; border: 1px solid var(--control-line); background: rgba(8, 10, 15, 0.78); color: var(--fg);
    opacity: 0; transition: opacity 0.15s;
  }
  .hero .step:hover { background: var(--selected); border-color: var(--accent); }
  .hero .step.prev { left: 14px; }
  .hero .step.next { right: 14px; }
  .hero .count { position: absolute; right: 14px; top: 14px; padding: 4px 10px; border-radius: 7px; background: rgba(8, 10, 15, 0.82); font-size: 12px; font-weight: 600; opacity: 0; transition: opacity 0.15s; }
  .hero:hover .step, .hero:hover .count, .hero .step:focus-visible { opacity: 1; }
  .named { position: absolute; inset: 0; display: flex; flex-direction: column; gap: 18px; align-items: center; justify-content: center; padding: 30px; text-align: center; background: radial-gradient(circle at 50% 35%, #1b2a44 0%, #0f141d 70%); }
  .named .display { font-size: 64px; line-height: 1; text-transform: uppercase; color: #dbe7ff; text-shadow: 0 2px 16px rgba(76, 194, 255, 0.35); }
  .named .making { max-width: 420px; font-size: 13px; color: var(--muted); }
  .strip { display: flex; flex-wrap: wrap; gap: 12px; }
  .mdb-line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 10px; font-size: 13px; color: var(--muted); }
  .mdb-line .btn { flex: none; }
  .thumb { display: flex; flex-direction: column; gap: 6px; padding: 0; border: 0; background: transparent; color: var(--fg-soft); font-size: 12px; text-align: left; }
  .frame { position: relative; display: block; width: 132px; height: 90px; border-radius: 10px; overflow: hidden; background: var(--picture-bg); outline: 1px solid var(--control-line); }
  .frame.on { outline: 2px solid var(--accent); outline-offset: 2px; }
  .thumb:hover .frame { outline-color: var(--accent); }
  .frame img, .frame video { display: block; width: 100%; height: 100%; object-fit: cover; pointer-events: none; }
  .frame img.contain { object-fit: contain; padding: 6px; }
  .vid {
    position: absolute; left: 50%; top: 50%; width: 34px; height: 34px; margin: -17px 0 0 -17px; border-radius: 50%;
    display: flex; align-items: center; justify-content: center; color: #fff; background: rgba(8, 10, 15, 0.7); padding-left: 2px;
  }
  .cap { max-width: 132px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* a kind it has none of: an empty square, dashed */
  .frame.empty { display: flex; align-items: center; justify-content: center; background: transparent; outline: 1px dashed var(--control-line); color: var(--faint); }
  .thumb.missing { color: var(--faint); }
  .thumb.missing:hover:not(:disabled) .frame { outline-color: var(--accent); color: var(--accent); }
  .thumb.missing:disabled { cursor: default; }
  /* a table's own screens, from the right */
  .panel-scrim { position: fixed; inset: 0; z-index: 45; background: rgba(5, 7, 10, 0.55); display: flex; justify-content: flex-end; }
  .side-panel { width: min(1180px, 94vw); height: 100%; overflow: auto; background: var(--bg); border-left: 1px solid var(--line); box-shadow: -20px 0 50px rgba(0, 0, 0, 0.5); }
  /* a stack: the screenshots', or a kind with several pictures, the one on top used */
  .frame.stack { overflow: visible; background: #1b2232; box-shadow: 4px -4px 0 -1px #141a26, 4px -4px 0 0 var(--control-line), 8px -8px 0 -1px #10151f, 8px -8px 0 0 var(--control-line); margin: 8px 8px 0 0; width: 124px; height: 82px; }
  .frame.stack img, .frame.stack video { border-radius: 10px; }
  .count { position: absolute; right: 6px; bottom: 6px; min-width: 20px; height: 20px; padding: 0 6px; border-radius: 999px; background: rgba(8, 10, 15, 0.85); color: var(--fg); font-size: 11px; font-weight: 700; display: inline-flex; align-items: center; justify-content: center; }
  .hidden-note { margin: 0; color: var(--faint); font-size: 12px; }
  .link { padding: 0; border: 0; background: none; color: var(--accent); font: inherit; cursor: pointer; }
  .link:hover { text-decoration: underline; }
  .link.change { margin-left: 6px; font-size: 13px; color: var(--muted); }
  .mine { display: flex; flex-direction: column; gap: 10px; padding-top: 14px; border-top: 1px solid var(--line-soft); }
  .scores-cell { display: flex; flex-direction: column; min-width: 0; }
  .mine h2 { margin: 0; }
  .ctx {
    position: fixed; z-index: 40; width: 260px; padding: 6px; border-radius: 12px; background: #151a24; border: 1px solid var(--control-line);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.55); display: flex; flex-direction: column; gap: 2px;
  }
  .ctx > button { padding: 9px 12px; border: 0; border-radius: 8px; background: transparent; text-align: left; color: var(--fg); }
  .ctx > button:hover { background: var(--selected); }
  .ctx > button.bad { color: #f0a8a8; }
  .ctx hr { width: 100%; margin: 4px 0; border: 0; border-top: 1px solid var(--line); }
  .ctx p { margin: 4px 8px 8px; font-size: 13px; color: var(--fg-soft); line-height: 1.45; }
  .ctx p.why { color: var(--faint); font-size: 12px; margin-top: 2px; }
  .ctx .row { display: flex; gap: 8px; padding: 0 6px 6px; }
  .danger { background: #4a1d26; border-color: #7a2c3a; }
  .danger:hover:not(:disabled) { background: #5a2430; }

  .right { flex: 1 1 380px; max-width: 560px; display: flex; flex-direction: column; gap: 16px; }
  .kind { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; color: var(--muted); font-size: 14px; }
  .badge { padding: 2px 8px; border-radius: 6px; background: #1f2532; color: var(--fg); font-size: 11px; font-weight: 700; letter-spacing: 0.04em; }
  h1 { font-size: 52px; line-height: 0.98; text-transform: uppercase; overflow-wrap: anywhere; }
  .by { color: var(--fg-soft); font-size: 14px; }
  .rating { display: flex; align-items: center; gap: 10px; margin: -2px 0 2px -2px; }
  .ratingnote { color: var(--faint); font-size: 13px; }
  .buttons { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .playbtn {
    display: inline-flex; align-items: center; gap: 10px; height: 54px; padding: 0 30px; border: 0; border-radius: 14px;
    background: var(--play); color: var(--play-fg); font-size: 18px; font-weight: 800; letter-spacing: 0.04em;
  }
  .playbtn:hover { background: var(--play-hover); }
  /* a page waiting for its table file: getting it in PLAY's place */
  .playbtn.get { background: var(--accent); color: #062033; }
  .playbtn.get:hover { background: var(--accent-soft); }
  .playgroup { position: relative; display: inline-flex; }
  .playbtn.split { border-radius: 14px 0 0 14px; }
  .playmore { height: 54px; width: 40px; display: grid; place-items: center; border: 0; border-left: 1px solid rgba(0, 0, 0, 0.25); border-radius: 0 14px 14px 0; background: var(--play); color: var(--play-fg); }
  .playmore:hover { background: var(--play-hover); }
  .menu.playmenu { left: 0; right: auto; top: 60px; width: 360px; }
  .playmenu button { align-items: flex-start; }
  .playmenu button > :global(svg) { flex: 0 0 auto; margin-top: 3px; }
  .pm { display: flex; flex-direction: column; gap: 3px; }
  .pm b { color: var(--fg); }
  .pm span { color: var(--fg-soft); font-size: 13px; line-height: 1.45; }
  .pmnow { margin: 6px 12px 4px; color: var(--fg-soft); font-size: 12.5px; line-height: 1.45; }
  .fav { color: #ff7aa2; }
  .morebox { position: relative; }
  .menu {
    position: absolute; top: 52px; right: 0; z-index: 15; min-width: 240px; padding: 6px; border-radius: 12px;
    background: #151a24; border: 1px solid var(--control-line); box-shadow: 0 18px 40px rgba(0, 0, 0, 0.55); display: flex; flex-direction: column;
  }
  .menu button { padding: 9px 12px; border: 0; border-radius: 8px; background: transparent; text-align: left; }
  .menu button:hover { background: var(--selected); }
  .menu button { display: flex; align-items: center; gap: 8px; }
  .menu .back { color: var(--muted); font-size: 13px; }
  .menu button.bad { color: #f0a8a8; }
  .menu .tick { display: inline-flex; width: 16px; color: var(--good); }
  .newpl { display: flex; gap: 6px; padding: 6px 6px 4px; border-top: 1px solid var(--line-soft); margin-top: 4px; }
  .newpl input { flex: 1; min-width: 0; height: 32px; }
  .match { display: flex; align-items: flex-start; gap: 8px; font-size: 14px; }
  .match > :global(svg) { flex: none; }
  .match.good { color: var(--good); }
  .match.warn { color: var(--warn); }
  .match.bad { color: var(--bad); }
  .match.none { color: var(--muted); }
  .match.update { color: #8cc8ff; align-items: center; }
  .match.update .btn { flex: none; }
  .tested { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; }
  .soft-note { color: var(--faint); font-size: 13px; }
  .guess { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px; border-radius: 12px; background: #221d10; border: 1px solid #4a3d1a; }
  /* the last game's notes and a table's own screen settings: boxes like the guess's */
  .lastgame { display: flex; flex-direction: column; gap: 10px; }
  .lg-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .lg-head .section-title { margin: 0; }
  .note { display: flex; align-items: flex-start; gap: 10px; padding: 12px 14px; border-radius: 12px; font-size: 14px; }
  .note > :global(svg) { flex: none; margin-top: 2px; }
  .note-body { display: flex; flex-direction: column; gap: 6px; min-width: 0; color: var(--fg-soft); line-height: 1.45; }
  .note-body b { color: var(--fg); display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .note-buttons { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 2px; }
  .warnbox { background: #221d10; border: 1px solid #4a3d1a; }
  .warnbox > :global(svg) { color: var(--warn); }
  .goodbox { background: #0f1f19; border: 1px solid #2c4a3a; }
  .goodbox > :global(svg) { color: var(--good); }
  .infobox { background: #101c31; border: 1px solid #36507a; }
  .infobox > :global(svg) { color: var(--accent); }
  .chip { padding: 2px 9px; border-radius: 999px; background: #173a2a; color: #8fe3b6; font-size: 12px; font-weight: 600; }
  .own-wrap { overflow-x: auto; }
  .own-table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  .own-table th { text-align: left; padding: 6px 10px 6px 0; color: var(--faint); font-weight: 600; font-size: 12px; letter-spacing: 0.04em; text-transform: uppercase; border-bottom: 1px solid var(--line-soft); }
  .own-table td { padding: 7px 10px 7px 0; border-bottom: 1px solid var(--line-soft); vertical-align: top; }
  .own-table tr:last-child td { border-bottom: 0; }
  .own-table td:first-child { color: var(--fg); white-space: nowrap; }
  .own-table .theirs { color: var(--warn); }
  .guess strong { color: #fff3d6; }
  .choose { display: flex; flex-wrap: wrap; gap: 8px; padding-left: 26px; }
  .facts { margin: 4px 0 0; display: flex; flex-direction: column; gap: 10px; font-size: 14px; }
  .facts div { display: flex; gap: 14px; }
  .facts dt { flex: 0 0 110px; color: var(--faint); }
  .facts dd { flex: 1; min-width: 0; margin: 0; }
  .links { display: flex; flex-wrap: wrap; gap: 8px; }

  .bottom { display: flex; flex-wrap: wrap; gap: 24px; align-items: flex-start; }
  .panel { padding: 18px 20px; border-radius: 14px; background: var(--panel); border: 1px solid var(--panel-line); }
  .panel h2 { margin: 0 0 12px; font-size: 16px; font-weight: 700; }
  .holds { flex: 3 1 560px; min-width: 0; }
  /* every row on the same columns — icon, kind, its file, its state, its buttons — the file's name
     cut short where it's long, whole on hover */
  .rows { display: grid; grid-template-columns: 32px minmax(90px, 138px) minmax(0, 1fr) max-content max-content; column-gap: 14px; }
  .part { grid-column: 1 / -1; display: grid; grid-template-columns: subgrid; align-items: center; row-gap: 10px; padding: 10px 2px; border-top: 1px solid #1f2532; }
  .pnote { grid-column: 3 / -1; margin: -4px 0 2px; font-size: 13px; color: var(--muted); }
  .pnote.bad { color: #f0a8a8; }
  .picon.blank { background: transparent; }
  .pask { grid-column: 3 / -1; margin: 0 0 2px; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 12px; border-radius: 10px; background: var(--control); }
  .pask span { flex: 1 1 320px; font-size: 13px; color: var(--fg-soft); }
  .pask.gone { background: #2a1820; }
  .pask.gone span { color: #f3c4c4; }
  .pactions .bin { padding-left: 8px; padding-right: 8px; color: var(--muted); }
  .pactions .bin:hover { color: #f0a8a8; }
  .picon { display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: 8px; background: #1b2130; color: var(--mark-fg); }
  .pkind { font-weight: 600; }
  .pdetail { min-width: 0; color: var(--muted); font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pdetail.whole { white-space: normal; overflow: visible; line-height: 1.4; }
  .pstate { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 600; white-space: nowrap; }
  .pstate.good { color: var(--good); }
  .pstate.warn { color: var(--warn); }
  .pstate.bad { color: var(--bad); }
  .pstate.none { color: var(--faint); }
  .ptoggle { display: inline-flex; align-items: center; gap: 6px; margin-right: 4px; font-size: 13px; color: var(--fg-soft); white-space: nowrap; }
  .ptoggle input { accent-color: var(--accent); }
  .pactions { display: flex; align-items: center; gap: 6px; justify-content: flex-end; }
  .drop { margin: 14px 0 0; color: var(--faint); font-size: 13px; line-height: 1.6; }
  .other { grid-column: 1 / -1; margin: 18px 0 4px; font-size: 12px; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase; color: var(--faint); }
  .none-else { grid-column: 1 / -1; margin: 0; padding: 10px 2px; border-top: 1px solid #1f2532; color: var(--faint); font-size: 13px; }
  .side { flex: 2 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 24px; }
  .more { min-width: 0; max-height: 640px; display: flex; flex-direction: column; }
  .quiet { color: var(--muted); margin: 0; }

  /* a window of middling width: its pictures and its facts side by side; below them what it holds,
     and beside that its high scores above VPS's files, the tops in line */
  @media (min-width: 1180px) {
    main.tp {
      display: grid; align-items: start; column-gap: 28px; row-gap: 24px;
      grid-template-columns: minmax(520px, 1.5fr) minmax(380px, 1fr);
      grid-template-areas: 'left right' 'holds scores' 'holds side';
    }
    .top, .bottom { display: contents; }
    .left { grid-area: left; max-width: none; align-self: stretch; }
    .right { grid-area: right; max-width: none; }
    .scores-cell { grid-area: scores; }
    .holds { grid-area: holds; }
    .side { grid-area: side; }
    /* the pictures as tall as the facts beside them: no gap under them */
    .hero { flex: 1 0 auto; height: auto; min-height: min(72vh, 860px); }
  }

  /* a wide window (no empty upper right; the high scores to the right of the table and What it
     holds and More on VPS lined up): three columns — its pictures, its facts with the user's plays, its high scores — and below them what it holds beside VPS's files */
  @media (min-width: 1880px) {
    main.tp {
      grid-template-columns: minmax(560px, 1.6fr) minmax(380px, 1fr) minmax(420px, 1fr);
      grid-template-areas: 'left right scores' 'holds holds side';
    }
    .scores-cell { align-self: stretch; }
    .scores-cell :global(.scores) { flex: 1; }
    .more { max-height: none; }
  }
</style>
