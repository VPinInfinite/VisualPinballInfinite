<script>
  // Get VPX's choice between VPX's two builds for Windows: its standalone build, which VPX's team
  // recommends, carrying its own VBScript and running VPX's own add-ons alone, and its regular build,
  // with its Windows editor, where the classic programs run too. What the standalone build can't run
  // is said in its own words, and where the player's parts use a classic program now, those are
  // named, with what takes each one's place. Chosen by default: the other kind where the build the
  // app is made for is here already, else the regular build where a classic program is in use, else
  // the standalone build. A processor that can't run either (`runsHere`), and the tables whose color
  // DMDs neither plays any more, are said first.
  // Settings › Library and first setup show it.
  import Icon from './Icon.svelte';

  /** @type {{ vpx: any, onget: (kind: string) => void, oncancel?: () => void }} */
  let { vpx, onget, oncancel } = $props();

  const inUse = $derived(vpx?.classicInUse ?? []);
  const here = $derived(vpx?.madeForHere ?? null);
  let kind = $state('standalone');
  // the default: the other kind where one is here, else as the classic programs in use say
  $effect.pre(() => {
    kind = here ? (here === 'standalone' ? 'regular' : 'standalone') : inUse.length ? 'regular' : 'standalone';
  });
  // the tables whose color DMDs the VPX to get plays no more, its own add-ons coloring them: named,
  // the first few
  const lost = $derived(kind === 'regular' && inUse.some((c) => c.classic === 'VPinMAME') ? [] : (vpx?.colorsLost ?? []));
  const lostNames = $derived(lost.length > 6 ? `${lost.slice(0, 5).join(', ')} and ${lost.length - 5} more` : lost.length > 1 ? `${lost.slice(0, -1).join(', ')} and ${lost.at(-1)}` : lost[0]);
  const named = $derived(inUse.map((c) => `${c.classic} (${c.part})`).join(', '));
  const words = (k) => (k === 'standalone' ? 'standalone' : 'with its Windows editor');
</script>

<div class="getvpx" role="group" aria-label="Which build of VPX to get">
  <p class="what">VPX {vpx?.madeForName} comes in two builds for Windows. Which one?</p>
  <div class="kinds" role="radiogroup" aria-label="VPX’s build">
    <button type="button" role="radio" class="kind" aria-checked={kind === 'standalone'} disabled={here === 'standalone'} onclick={() => (kind = 'standalone')}>
      <span class="head"><b>Standalone</b><span class="tag">Recommended by VPX’s team</span>{#if here === 'standalone'}<span class="tag">Yours now</span>{/if}</span>
      <span>Everything VPX needs in one package, with its own VBScript: smoother play, and nothing that depends on Windows’ VBScript, which Microsoft is phasing out.</span>
      <span class="limit"><Icon name="alert" size={14} />It plays with VPX’s own add-ons only. The classic programs don’t run in it: VPinMAME, B2S Server, PinUP Player, DOF, UltraDMD and FlexDMD.</span>
      <span class="size">{vpx?.standaloneMb} MB</span>
    </button>
    <button type="button" role="radio" class="kind" aria-checked={kind === 'regular'} disabled={here === 'regular'} onclick={() => (kind = 'regular')}>
      <span class="head"><b>With the Windows editor</b>{#if here === 'regular'}<span class="tag">Yours now</span>{/if}</span>
      <span>VPX as it has been: Windows’ own VBScript and VPX’s old Windows editor. The classic programs run in it, besides VPX’s own add-ons.</span>
      <span class="size">{vpx?.regularMb} MB</span>
    </button>
  </div>
  {#if vpx?.runsHere === false}
    <div class="warn" role="note">
      <Icon name="alert" size={17} />
      <div>
        <b>This PC’s processor can’t run it yet</b>
        <span>VPX {vpx?.madeForName} needs a processor with AVX, which this one doesn’t have: VPX would crash as each table loads. VPX’s team knows, so a later build may run here. VPX 10.8.0 plays your tables on this PC{vpx?.keeps1080 ? ': Settings › Library chooses it' : ', from its installer on VPX’s releases page on GitHub'}.</span>
      </div>
    </div>
  {/if}
  {#if kind === 'standalone' && inUse.length}
    <div class="warn" role="note">
      <Icon name="alert" size={17} />
      <div>
        <b>Your classic programs won’t run in the standalone build</b>
        <span>You play with {named}. With the standalone build, the app switches each to VPX’s own add-on instead: your ROMs, backglasses and packs stay where they are. Back on VPX with its Windows editor (Get VPX again, or Undo Get VPX), the app sets your classic programs back.{vpx?.keeps1080 ? ' VPX 10.8.0, kept beside, still plays with them.' : ''}</span>
      </div>
    </div>
  {/if}
  {#if lost.length}
    <div class="warn" role="note">
      <Icon name="palette" size={17} />
      <div>
        <b>{lost.length === 1 ? 'One color DMD won’t play in it' : `${lost.length} color DMDs won’t play in it`}</b>
        <span>{lostNames}: {lost.length === 1 ? 'its coloring is' : 'their colorings are'} in Serum’s first format, which VPX {vpx?.madeForName} no longer plays, so {lost.length === 1 ? 'its score display shows' : 'their score displays show'} one color, as the machine did. A newer coloring of the same game brings the colors back. The app gets your other colorings ready by itself.</span>
      </div>
    </div>
  {/if}
  <div class="row">
    <button type="button" class="btn small" onclick={() => onget(kind)}><Icon name="download" size={14} />Get VPX {vpx?.madeForName}, {words(kind)}</button>
    {#if oncancel}<button type="button" class="btn small ghost" onclick={oncancel}>Cancel</button>{/if}
  </div>
</div>

<style>
  .getvpx { display: flex; flex-direction: column; gap: 10px; padding: 12px 14px; border-radius: 12px; background: var(--panel); border: 1px solid var(--panel-line); }
  .getvpx .what { margin: 0; }
  .kinds { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 10px; }
  .kind { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 10px 12px; border-radius: 10px; text-align: left; font: inherit; color: var(--fg-soft); background: var(--bg); border: 1px solid var(--control-line); cursor: pointer; }
  .kind[aria-checked='true'] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent) inset; background: var(--accent-bg); }
  .kind:disabled { cursor: default; opacity: 0.6; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; color: var(--fg); }
  .tag { font-size: 12px; padding: 1px 7px; border-radius: 999px; color: var(--accent-soft); border: 1px solid var(--control-line); }
  .limit { display: flex; gap: 6px; align-items: flex-start; color: var(--warn); }
  .limit :global(svg) { flex: none; margin-top: 2px; }
  .size { font-size: 12px; color: var(--muted); }
  .warn { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border-radius: 10px; border: 1px solid var(--warn); color: var(--fg-soft); }
  .warn > :global(svg) { flex: none; color: var(--warn); margin-top: 2px; }
  .warn div { display: flex; flex-direction: column; gap: 4px; }
  .warn b { color: var(--warn); }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
</style>
