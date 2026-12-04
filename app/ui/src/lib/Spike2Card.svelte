<script>
  // A Stern card dropped on the app away from a table's page: the library's tables SPIKE 2 VPX's own
  // maps prepare for its game, every build, one chosen and prepared with it, as Play this table
  // with does: a build SPIKE 2 VPX made given the card in place of its own, another copied with it.
  import { app, prepareWithCard } from './store.svelte.js';

  const c = $derived(app.spike2Card);
  const tables = $derived((c?.tables || []).map((f) => ({ f, t: app.tables.find((t) => t.id === f.id) })).filter((x) => x.t).map(({ f, t }) => ({ ...t, paired: f.paired })));
  const meta = (t) => [t.maker, t.year].filter(Boolean).join(' · ');
  // a game as Stern names it on its cards, in words: `godzilla_le` → Godzilla LE
  const game = (g) => g.split('_').map((w) => (['le', 'pro'].includes(w) ? w.toUpperCase() : w.charAt(0).toUpperCase() + w.slice(1))).join(' ');
  // what preparing it does
  const does = (t) => (t.spike2 ? (t.paired === c.game ? 'SPIKE 2 VPX’s copy: this card in place of its own, the same game’s' : `SPIKE 2 VPX’s copy: this card in place of ${t.paired ? `its ${game(t.paired)} card` : 'its own'}`) : 'A copy made with this card, a build of its own');

  async function prepare() {
    const t = tables.find((x) => x.id === c.chosen);
    const card = c.card;
    app.spike2Card = null;
    if (t) await prepareWithCard(t, card);
  }
</script>

{#if c}
  <div class="backdrop" role="presentation">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="s2c-title">
      <h2 id="s2c-title">Play it with SPIKE 2 VPX?</h2>
      <p>{c.name} is a Stern SPIKE 2 card. SPIKE 2 VPX prepares a copy of the table with it, a build of its own that plays from the library with the card.</p>
      <div class="list" role="radiogroup" aria-label="The table">
        {#each tables as t (t.id)}
          <label class="row">
            <input type="radio" name="s2c-table" value={t.id} checked={c.chosen === t.id} onchange={() => (app.spike2Card.chosen = t.id)} />
            <span class="text">
              <span class="line"><span class="name">{t.name}</span>{#if t.spike2}<span class="tag">SPIKE 2</span>{/if}<span class="soft">{meta(t)}</span></span>
              <span class="file">{t.file}</span>
              <span class="does">{does(t)}</span>
            </span>
          </label>
        {/each}
      </div>
      <div class="buttons">
        <button type="button" class="btn go" onclick={prepare}>Prepare it with the card</button>
        <button type="button" class="btn" onclick={() => (app.spike2Card = null)}>Cancel</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; z-index: 60; background: rgba(5, 7, 10, 0.6); display: flex; align-items: center; justify-content: center; padding: 20px; }
  .dialog { width: min(600px, 100%); padding: 22px 24px; border-radius: 16px; background: #131822; border: 1px solid var(--control-line); box-shadow: 0 30px 70px rgba(0, 0, 0, 0.6); display: flex; flex-direction: column; gap: 12px; }
  h2 { margin: 0; font-size: 20px; }
  p { margin: 0; color: var(--fg-soft); font-size: 14px; line-height: 1.55; word-break: break-word; }
  .list { display: flex; flex-direction: column; gap: 6px; max-height: 50vh; overflow: auto; }
  .row { display: flex; align-items: flex-start; gap: 10px; padding: 9px 11px; border-radius: 10px; border: 1px solid var(--control-line); cursor: pointer; }
  .row input { margin-top: 4px; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1; }
  .line { display: flex; align-items: center; gap: 8px; }
  .name { font-weight: 600; }
  .soft { color: var(--faint); font-size: 13px; margin-left: auto; }
  .file { color: var(--faint); font-size: 12px; overflow-wrap: anywhere; }
  .does { color: var(--fg-soft); font-size: 13px; }
  .tag { font-size: 11px; padding: 1px 6px; border-radius: 6px; background: #2c1f3d; color: #d3a8ff; border: 1px solid #4d3470; }
  .buttons { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
  .btn.go { background: var(--accent-bg); border-color: var(--accent); color: #fff; }
</style>
