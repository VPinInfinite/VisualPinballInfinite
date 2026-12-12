<script>
  // Settings › VR: VPX's tables played in a VR headset, as VPX itself plays them — its BGFX
  // program, through a VR program on the PC (its OpenXR runtime: Meta Horizon Link, SteamVR,
  // Virtual Desktop and others). The VR program VPX plays with, chosen here and handed to VPX for
  // its game alone (Windows' own choice left as it is), the headset checked through it, what VPX
  // said of its last game in VR; VPX's own VR settings, as VPX names them: whether it plays in VR,
  // the headset's refresh rate and resolution, the PC's screen meanwhile, what's added in the
  // headset, the lockbar's size and the seat's tilt; where each VR program sets its own. A lighter
  // picture for VR games alone, kept for each kind of VR program as the resolution is
  // (`vr::lighter_changes`); what the Touch controllers' buttons do in VPX; the lockbar's height
  // from the player's own; Meta's made-up frames (ASW) off during a game through Link
  // (`vr::asw_off_for_game`).
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import IniPage from './IniPage.svelte';

  // the VR programs found, the one chosen, VPX's last game in VR
  let vr = $state(null);
  onMount(async () => {
    vr = await invoke('vr_state').catch(() => ({ programs: [], chosen: null, last: null }));
  });
  // the headset's check: running, then what it found
  let checking = $state(false);
  let checked = $state(null);
  async function check() {
    checking = true;
    checked = null;
    try {
      checked = await invoke('vr_check');
    } catch (e) {
      checked = { ready: false, problem: String(e) };
    }
    checking = false;
  }

  // where each kind of VR program sets its own resolution and refresh rate
  const OWN = {
    meta: 'On the PC: Meta Horizon Link › Devices › your headset › Graphics preferences: its refresh rate (up to 120 Hz on a Quest 3) and render resolution (up to 5408 × 2736).',
    steamvr: 'In SteamVR: Settings › Video: its render resolution, for every app or VPX’s alone, and its own headsets’ refresh rate.',
    'virtual-desktop': 'In the headset: Virtual Desktop’s Streaming tab: its graphics quality, frame rate, codec and bitrate; frame interpolation (SSW) off for pinball.',
    pimax: 'In Pimax Play: its render quality and refresh rate.',
    varjo: 'In Varjo Base: its resolution and refresh rate.',
    other: 'In its own settings.',
  };

  // the headset's resolution, kept for each kind of VR program (`[VPI]` `VrResFactor.<kind>`) and
  // VPX's own (`[PlayerVR]` `ResFactor`) set to the one VPX plays with; none, the program's own
  const KINDS = ['meta', 'steamvr', 'virtual-desktop', 'pimax', 'varjo', 'other'];
  const FACTORS = [null, 1.2, 1.4, 1.6, 2];
  const resKey = (kind) => `VPI/VrResFactor.${kind}`;
  // a factor as VPX takes one: past 0.1 and up to 10, anything else the recommended size
  const factorValue = (v) => {
    const n = v == null || String(v).trim() === '' ? NaN : Number(v);
    return n > 0.1 && n <= 10 ? n : null;
  };
  // the VR program VPX plays with: the one chosen, where it's on this PC, else Windows' own
  const inUse = (get) => vr?.programs.find((p) => p.manifest === (get('VPI/VrProgram') || '')) || vr?.programs.find((p) => p.active) || null;
  // no program's kept yet: VPX's own stands for the one in use
  const fresh = (get) => KINDS.every((k) => factorValue(get(resKey(k))) === null);
  const factorOf = (get) => {
    const p = inUse(get);
    return factorValue(!p || fresh(get) ? get('PlayerVR/ResFactor') : get(resKey(p.kind)));
  };
  // another VR program chosen: the resolution VPX had kept for the one before, where none was kept
  // yet, and VPX's own set to the new one's
  function pick(get, set, manifest) {
    const before = inUse(get);
    if (before && fresh(get) && factorValue(get('PlayerVR/ResFactor')) !== null) set(resKey(before.kind), get('PlayerVR/ResFactor'));
    set('VPI/VrProgram', manifest);
    const now = inUse(get);
    if (now && !fresh(get)) set('PlayerVR/ResFactor', factorValue(get(resKey(now.kind))) === null ? null : get(resKey(now.kind)));
  }

  // the lighter picture for VR games, kept for each kind of VR program (`[VPI]` `<setting>.<kind>`):
  // on or off, then each of its settings, VPX's own values, the default where unset (as
  // `vr::lighter_changes` reads them)
  const kindNow = (get) => inUse(get)?.kind || 'other';
  const intOf = (v) => (v == null || String(v).trim() === '' || !Number.isFinite(Number(v)) ? null : Math.trunc(Number(v)));
  const lighterOn = (get) => intOf(get(`VPI/VrLighter.${kindNow(get)}`)) === 1;
  const lighterRow = (label, name, options, def, vpx) => ({
    label,
    kind: 'choice',
    keys: KINDS.map((k) => `VPI/${name}.${k}`),
    options: options.map(([l]) => ({ label: l })),
    read: (get) => options.findIndex(([, n]) => n === (intOf(get(`VPI/${name}.${kindNow(get)}`)) ?? def)),
    write: (i, set, get) => set(`VPI/${name}.${kindNow(get)}`, options[i][1] === def ? null : String(options[i][1])),
    when: lighterOn,
    vpx,
  });

  // VPX's own setting is on unless set off (its default)
  const onUnlessOff = (v) => v == null || !['0', 'false'].includes(String(v).trim().toLowerCase());

  // the lockbar's height for a player's height: about half of it, as a real cabinet meets a player
  // (0.52, VRTableManager's), within a cabinet's own range
  const lockbarFor = (cm) => Math.round(Math.min(110, Math.max(60, cm * 0.52)));
  const heightOf = (get) => {
    const n = Number(get('VPI/PlayerHeight'));
    return Number.isFinite(n) && n >= 100 && n <= 230 ? n : null;
  };

  // what the Touch controllers' buttons do in a game, as VPX maps them (its own layout for them)
  const LEFT = [
    ['Trigger', 'Left flipper; all the way in, the upper one too, where a table has one'],
    ['Grip', 'Left magna-save'],
    ['X', 'VPX’s menu'],
    ['Y', 'Quit the game'],
    ['Stick', 'Nudge; up and down in VPX’s menu'],
    ['Stick, pressed', 'The table put straight in front of you again'],
  ];
  const RIGHT = [
    ['Trigger', 'Right flipper; all the way in, the upper one too, where a table has one'],
    ['Grip', 'Right magna-save'],
    ['A', 'Start'],
    ['B', 'A coin'],
    ['Stick', 'Pulled back, the plunger: let go to shoot. Left and right in VPX’s menu'],
    ['Stick, pressed', 'The launch button, on tables with one'],
  ];

  const parts = [
    {
      name: 'Your VR program and headset',
      for: 'vpx',
      note: 'The program on this PC that talks to your headset.',
      rows: [
        { label: 'VPX plays VR with', kind: 'custom', name: 'program', keys: ['VPI/VrProgram', 'PlayerVR/ResFactor', ...KINDS.map(resKey)], what: 'Only VPX plays with the one picked here; your other VR games keep Windows’ choice.' },
        { label: 'The headset', kind: 'custom', name: 'headset' },
      ],
    },
    {
      name: 'Playing in VR',
      for: 'vpx',
      rows: [
        {
          label: 'VR',
          kind: 'choice',
          options: [
            { label: 'Off', set: { 'PlayerVR/AskToTurnOn': [null, '2'] } },
            { label: 'When the headset is on', set: { 'PlayerVR/AskToTurnOn': '1' } },
            { label: 'Always', set: { 'PlayerVR/AskToTurnOn': '0' } },
          ],
          what: 'When the headset is on: a game plays in it if it’s on as the game starts, on your screens if not. Always: every game in the headset. Future Pinball’s tables too. Play it in VR, on a table’s page, plays one game in the headset either way.',
          vpx: '[PlayerVR] AskToTurnOn',
        },
        {
          label: 'The headset’s refresh rate',
          kind: 'choice',
          options: [
            { label: 'The VR program’s', set: { 'PlayerVR/DisplayRefreshRate': [null, '0'] } },
            { label: '72 Hz', set: { 'PlayerVR/DisplayRefreshRate': '1' } },
            { label: '80 Hz', set: { 'PlayerVR/DisplayRefreshRate': '2' } },
            { label: '90 Hz', set: { 'PlayerVR/DisplayRefreshRate': '3' } },
            { label: '120 Hz', set: { 'PlayerVR/DisplayRefreshRate': '4' } },
          ],
          what: 'Lower gives VPX more time for each picture: smoother on a table that’s heavy to draw.',
          vpx: '[PlayerVR] DisplayRefreshRate',
        },
        {
          label: 'Sharpness in the headset',
          kind: 'choice',
          keys: ['PlayerVR/ResFactor', ...KINDS.map(resKey)],
          options: FACTORS.map((f) => ({ label: f === null ? 'The VR program’s' : `× ${f}` })),
          read: (get) => FACTORS.indexOf(factorOf(get)),
          write: (i, set, get) => {
            const v = FACTORS[i] === null ? null : String(FACTORS[i]);
            const p = inUse(get);
            if (p) set(resKey(p.kind), v);
            set('PlayerVR/ResFactor', v);
          },
          what: (get) => {
            const p = inUse(get);
            const last = p && vr?.lastFor?.[p.kind];
            const size = (s) => s.replace('x', ' × ');
            // VPX's newer builds draw each eye at the recommended size, made sharper by their
            // supersampling, which the app sets for a game in VR (`vr::res_factor_change`)
            const fitted = vr?.aaFactor;
            const lastSaid = !last?.selected
              ? ''
              : fitted
                ? `Its last game: ${size(last.recommended || last.selected)} for each eye, as the VR program recommends.`
                : `Its last game: ${size(last.selected)} for each eye.`;
            return [
              fitted ? 'Higher is sharper, and heavier to draw: the size the VR program recommends for each eye, times this and Settings › Picture’s supersampling.' : 'Higher is sharper, and heavier to draw: the size the VR program recommends for each eye, times this.',
              p ? `Kept for each VR program: this is ${p.name}’s.` : '',
              lastSaid,
            ].filter(Boolean).join(' ');
          },
          vpx: () => (vr?.aaFactor ? '[Player] AAFactor, for a game in VR' : '[PlayerVR] ResFactor'),
        },
        {
          label: 'Your screens meanwhile',
          kind: 'choice',
          options: [
            { label: 'The playfield and displays', set: { 'PlayerVR/DesktopDisplay': [null, '1'] } },
            { label: 'The playfield', set: { 'PlayerVR/DesktopDisplay': '2' } },
            { label: 'What you see', set: { 'PlayerVR/DesktopDisplay': '5' } },
            { label: 'Nothing', set: { 'PlayerVR/DesktopDisplay': '0' } },
          ],
          what: 'What the PC’s screen shows while you play in the headset: What you see is the headset’s view. Nothing draws the least.',
          vpx: '[PlayerVR] DesktopDisplay',
        },
        { label: 'The headset’s view fitted to the screen', kind: 'toggle', key: 'PlayerVR/ShrinkDesktopDisplay', def: false, what: 'Shrunk to fit the PC’s screen, rather than cut.', vpx: '[PlayerVR] ShrinkDesktopDisplay', when: (get) => ['3', '4', '5'].includes(String(get('PlayerVR/DesktopDisplay') ?? '')) },
      ],
    },
    {
      name: 'A lighter picture in VR',
      for: 'vpx',
      note: 'A headset wants 72 or more frames a second, for two eyes at once. Games in VR draw with these; games on your screens keep Settings › Picture’s. Sharpening stays off in VR, as it draws a line in the headset.',
      rows: [
        {
          label: 'Lighter in VR',
          kind: 'choice',
          keys: KINDS.map((k) => `VPI/VrLighter.${k}`),
          options: [{ label: 'Off' }, { label: 'On' }],
          read: (get) => (lighterOn(get) ? 1 : 0),
          write: (i, set, get) => set(`VPI/VrLighter.${kindNow(get)}`, i ? '1' : null),
          what: (get) => {
            const p = inUse(get);
            return `Off: VR games draw as your screens do. Kept for each VR program, as each headset differs${p ? `: this is ${p.name}’s` : ''}.`;
          },
        },
        lighterRow('Reflections on the playfield', 'VrReflections', [['None', 0], ['The balls only', 1], ['Everything', 5]], 1, '[Player] PFReflection, for a game in VR'),
        lighterRow('Soft shadows in corners', 'VrShadows', [['None', 0], ['Still parts', 1], ['Everything', 2]], 0, '[Player] DisableAO, DynamicAO, for a game in VR'),
        lighterRow('Glow around bright lights', 'VrGlow', [['Off', 0], ['On', 1]], 0, '[Player] ForceBloomOff, for a game in VR'),
        lighterRow('Smoothing filter', 'VrFilter', [['Off', 0], ['Light', 1], ['Best', 7]], 1, '[Player] FXAA, for a game in VR'),
        { ...lighterRow('Multisampling', 'VrMultisampling', [['Off', 0], ['× 4', 1], ['× 8', 3]], 0, '[Player] MSAASamples, for a game in VR'), what: 'Edges drawn several times: the smoothest, and the heaviest.' },
      ],
    },
    { name: 'Your controllers', for: 'vpx', note: 'What each button of Meta’s Touch controllers does in a game, as VPX sets them.', custom: 'controllers', rows: [] },
    {
      name: 'In the headset',
      for: 'vpx',
      rows: [
        { label: 'A backglass for tables without one', kind: 'toggle', key: 'PlayerVR/AddBackglass', def: false, what: 'Its B2S or PinUP backglass stood above a table made for screens, and in a VR room that has no backglass of its own.', vpx: '[PlayerVR] AddBackglass' },
        { label: 'Sound from where it plays', kind: 'custom', name: 'sounds', keys: ['PlayerVR/SpatialAudioBackglass', 'PlayerVR/SpatialAudioPlayfield'], what: 'Heard from its place as you turn your head.', vpx: '[PlayerVR] SpatialAudioBackglass, SpatialAudioPlayfield' },
        { label: 'Your room around the table', kind: 'toggle', key: 'PlayerVR/UsePassthroughColor', def: false, what: 'Your own room seen around the table, where the VR program shows it (VPX’s room drawn black, as Virtual Desktop’s passthrough wants it).', vpx: '[PlayerVR] UsePassthroughColor' },
      ],
    },
    {
      name: 'The cabinet you stand at',
      for: 'vpx',
      note: 'Sized to a real lockbar under your hands. Where it stands in your room is set in VPX’s menu in the headset; the app keeps it from game to game.',
      rows: [
        { label: 'Your height', kind: 'custom', name: 'height', keys: ['VPI/PlayerHeight'], what: 'A real cabinet’s lockbar meets you at about half your height (0.52 of it): the button sets the lockbar’s height to it.' },
        { label: 'The lockbar’s height', kind: 'toggle', key: 'PlayerVR/OverrideLockbarHeight', def: true, onLabel: 'Set', offLabel: 'The table’s own', what: 'The cabinet stood at the height below.', vpx: '[PlayerVR] OverrideLockbarHeight' },
        { label: 'Height', kind: 'slider', key: 'Player/LockbarHeight', min: 0, max: 250, step: 0.5, def: 85, fmt: (v) => `${Number(v)} cm`, what: 'From the floor to its top.', vpx: '[Player] LockbarHeight', when: (get) => get('PlayerVR/OverrideLockbarHeight') !== '0' },
        { label: 'The lockbar’s width', kind: 'toggle', key: 'PlayerVR/OverrideLockbarWidth', def: true, onLabel: 'Set', offLabel: 'The table’s own', what: 'Every table scaled to the width below, as a cabinet or your table at home.', vpx: '[PlayerVR] OverrideLockbarWidth' },
        { label: 'Width', kind: 'slider', key: 'Player/LockbarWidth', min: 10, max: 150, step: 0.5, def: 70, fmt: (v) => `${Number(v)} cm`, what: 'Measured on the cabinet, or your table at home.', vpx: '[Player] LockbarWidth', when: (get) => get('PlayerVR/OverrideLockbarWidth') !== '0' },
        { label: 'Tilted toward you', kind: 'slider', key: 'PlayerVR/SeatedTilt', min: -90, max: 90, step: 1, def: 0, fmt: (v) => `${Number(v)}°`, what: 'For playing seated: the view tilted, the ball rolling as before.', vpx: '[PlayerVR] SeatedTilt' },
      ],
    },
    {
      name: 'Meta Quest through Link',
      for: 'vpx',
      note: 'Shown where Meta Horizon Link is on this PC.',
      when: () => !!vr?.metaTool,
      rows: [
        {
          label: 'Meta’s made-up frames (ASW)',
          kind: 'choice',
          options: [
            { label: 'As Meta has it', set: { 'VPI/MetaAswOff': [null, '0'] } },
            { label: 'Off during games', set: { 'VPI/MetaAswOff': '1' } },
          ],
          what: 'When the PC misses a frame, Link makes one up between two others, which smears a fast ball. Off for each game through Link, Meta’s own setting put back after it.',
        },
      ],
    },
  ];

  const kindOf = (manifest) => vr?.programs.find((p) => p.manifest === manifest)?.kind || 'other';
</script>

{#snippet program(get, set)}
  {@const now = get('VPI/VrProgram') || ''}
  {@const windows = vr?.programs.find((p) => p.active)}
  <span class="seg wrap" role="radiogroup" aria-label="VPX plays VR with">
    <button type="button" role="radio" aria-checked={!now} onclick={() => pick(get, set, null)}>{windows ? `Windows’ own: ${windows.name}` : 'Windows’ own'}</button>
    {#each (vr?.programs || []).filter((p) => !p.active) as p (p.manifest)}
      <button type="button" role="radio" aria-checked={now === p.manifest} title={p.manifest} onclick={() => pick(get, set, p.manifest)}>{p.name}</button>
    {/each}
  </span>
  {#if vr && !vr.programs.length}
    <span class="kept">No VR program is on this PC yet: Meta Horizon Link, SteamVR or Virtual Desktop’s Streamer, for your headset.</span>
  {:else}
    <span class="kept">{OWN[kindOf(now || windows?.manifest)]}</span>
  {/if}
{/snippet}

{#snippet headset()}
  <button type="button" class="btn small" disabled={checking} onclick={check}><Icon name="eye" size={14} />{checking ? 'Asking…' : 'Check'}</button>
  {#if checked}
    <span class="kept" class:good={checked.ready}>
      {#if checked.ready}{checked.headset || 'A headset'} answers{checked.runtime ? `, through ${checked.runtime}${checked.version ? ` ${checked.version}` : ''}` : ''}: ready to play.
      {:else}{checked.problem || 'No headset answered.'}{/if}
    </span>
  {:else if vr?.last?.runtime}
    <span class="kept">Last game in VR: {vr.last.runtime}{vr.last.selected ? `, each eye ${vr.last.selected.replace('x', ' × ')}` : ''}.</span>
  {:else}
    <span class="kept">Put the headset on and connect it, then Check: the app asks the VR program as VPX does, before a game.</span>
  {/if}
{/snippet}

{#snippet sounds(get, set)}
  {#each [['PlayerVR/SpatialAudioBackglass', 'The backglass'], ['PlayerVR/SpatialAudioPlayfield', 'The playfield']] as [key, label] (key)}
    <label class="switch"><input type="checkbox" checked={onUnlessOff(get(key))} onchange={(e) => set(key, e.currentTarget.checked ? null : '0')} />{label}</label>
  {/each}
{/snippet}

{#snippet height(get, set)}
  {@const h = heightOf(get)}
  <label class="switch"><input class="cm" type="number" min="100" max="230" step="1" placeholder="175" value={get('VPI/PlayerHeight') ?? ''} onchange={(e) => set('VPI/PlayerHeight', e.currentTarget.value.trim() || null)} aria-label="Your height in centimetres" />cm</label>
  {#if h}
    <button type="button" class="btn small" onclick={() => { set('Player/LockbarHeight', String(lockbarFor(h))); set('PlayerVR/OverrideLockbarHeight', null); }}>Lockbar at {lockbarFor(h)} cm</button>
  {/if}
{/snippet}

{#snippet hand(side, list)}
  <div class="hand">
    <svg width="190" height="206" viewBox="0 0 240 260" aria-hidden="true" class="pad" class:right={side === 'Right'}>
      <g class="shape">
        <path d="M96 140 C 90 180, 86 214, 94 244 C 98 254, 124 254, 128 244 C 136 214, 134 180, 130 140 Z" />
        <path d="M46 92 C 46 52, 84 34, 120 34 C 158 34, 194 54, 194 90 C 194 126, 162 146, 120 146 C 78 146, 46 128, 46 92 Z" />
      </g>
      <g class="hint">
        <path d="M134 154 C 136 182, 134 206, 129 232" />
        <path d="M84 41 Q 120 26 158 41" />
      </g>
      <circle class="stick" cx="88" cy="86" r="20" />
      <circle class="stick-top" cx="88" cy="86" r="10" />
      <circle class="button" cx="152" cy="72" r="12" />
      <circle class="button" cx="138" cy="106" r="12" />
      <circle class="small" cx="106" cy="126" r="5" />
      <path class="lead" d="M138 190 L 168 190" />
      <path class="lead" d="M68 86 L 30 86" />
    </svg>
    <!-- the words drawn apart from the shape, so the right hand's mirror image doesn't turn them -->
    <svg width="190" height="206" viewBox="0 0 240 260" aria-hidden="true" class="words">
      {#if side === 'Right'}
        <text x="88" y="76" class="letter">B</text>
        <text x="102" y="110" class="letter">A</text>
        <text x="68" y="194" class="label" text-anchor="end">Grip</text>
        <text x="214" y="72" class="label">Stick</text>
      {:else}
        <text x="152" y="76" class="letter">Y</text>
        <text x="138" y="110" class="letter">X</text>
        <text x="172" y="194" class="label" text-anchor="start">Grip</text>
        <text x="26" y="72" class="label">Stick</text>
      {/if}
      <text x="120" y="18" class="label">Trigger, underneath</text>
    </svg>
    <div class="list">
      <h3>{side}</h3>
      <dl>
        {#each list as [button, does] (button)}<dt>{button}</dt><dd>{does}</dd>{/each}
      </dl>
    </div>
  </div>
{/snippet}

{#snippet controllers()}
  <div class="hands">
    {@render hand('Left', LEFT)}
    {@render hand('Right', RIGHT)}
  </div>
{/snippet}

<IniPage title="VR" tag="vpx" lead="Play VPX’s tables in a VR headset. Needs VPX 10.8.1 or newer, and a VR program on this PC for your headset." {parts} custom={{ program, headset, sounds, height, controllers }} />

<style>
  .seg { display: inline-flex; border: 1px solid var(--control-line); border-radius: 8px; overflow: hidden; }
  .seg.wrap { flex-wrap: wrap; }
  .seg button { height: 32px; padding: 0 14px; border: 0; background: var(--control); color: var(--fg-soft); font-size: 13px; }
  .seg button + button { border-left: 1px solid var(--control-line); }
  .seg button[aria-checked='true'] { background: var(--accent-bg); color: #fff; }
  .kept { color: var(--faint); font-size: 13px; }
  .kept.good { color: var(--good); }
  .switch { display: inline-flex; align-items: center; gap: 8px; font-size: 13px; color: var(--fg-soft); }
  .switch input { accent-color: var(--accent); }
  .cm { width: 80px; height: 32px; padding: 0 10px; border: 1px solid var(--control-line); border-radius: 8px; background: var(--control); color: var(--fg); font: inherit; font-size: 14px; }
  /* the controllers, each drawn with what its buttons do beside it */
  .hands { display: flex; flex-wrap: wrap; gap: 24px 40px; padding: 6px 0 4px; }
  .hand { flex: 1 1 420px; min-width: 0; display: grid; grid-template-columns: 190px minmax(0, 1fr); gap: 16px 24px; align-items: center; }
  .hand svg { grid-row: 1; grid-column: 1; max-width: 100%; }
  .pad.right { transform: scaleX(-1); }
  .shape path { fill: #1d2433; stroke: #3a4459; stroke-width: 2; }
  .hint path { fill: none; stroke: var(--accent-soft); stroke-width: 3; stroke-dasharray: 6 5; stroke-linecap: round; }
  .stick { fill: var(--control); stroke: var(--accent-soft); stroke-width: 2; }
  .stick-top { fill: var(--accent-bg); stroke: #3a4459; stroke-width: 1.5; }
  .button { fill: var(--accent-bg); stroke: var(--accent-soft); stroke-width: 1.5; }
  .small { fill: var(--control); stroke: #3a4459; stroke-width: 1.5; }
  .lead { stroke: var(--faint); stroke-width: 1.5; }
  .words text { font-family: var(--body); }
  .letter { font-size: 12px; font-weight: 600; fill: var(--fg); text-anchor: middle; }
  .label { font-size: 13px; fill: var(--muted); text-anchor: middle; }
  .label[text-anchor='start'] { text-anchor: start; }
  .label[text-anchor='end'] { text-anchor: end; }
  .list { grid-row: 1; grid-column: 2; min-width: 0; }
  .list h3 { margin: 0 0 10px; font-size: 15px; font-weight: 600; color: var(--fg); }
  .list dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 8px 14px; margin: 0; font-size: 13px; line-height: 1.4; }
  .list dt { color: var(--accent-soft); font-weight: 600; }
  .list dd { margin: 0; color: var(--fg-soft); }
  @media (max-width: 700px) { .hand { grid-template-columns: minmax(0, 1fr); } .list { grid-row: 2; grid-column: 1; } }
</style>
