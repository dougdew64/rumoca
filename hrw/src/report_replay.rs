//! **The compilation report's replays** — the page's counterparts of live HRW's ▶ views
//! (Doug, 2026-12-04: the report takes egui's tabs; the replays are step 4).
//!
//! One player for all of them, laid out as egui's shared control row
//! (`crate::animation_controls`): ▶ Play / ⏸ Pause, ⏮ Reset, ◀ Back, Step ▶, the frame
//! label (`crate::frame_label`, sent per frame from Rust), and the speed in milliseconds,
//! starting at the view's own interval. **Without egui's Debug button**: a live session
//! drives a real run from a breakpoint, which is a live feature the report does not have.
//!
//! Each replay's frames are composed in Rust (each animation's `to_json`), and a renderer
//! here draws one frame; the player owns the cursor.

/// The frame labels egui shows for a replay of `n` frames (`crate::frame_label`).
pub fn frame_labels(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| crate::frame_label(i, n, crate::LiveState::Idle))
        .collect()
}

/// Styles for the player and the renderers.
pub const REPLAY_CSS: &str = r#"
.rp-controls { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; margin: 0.25rem 0 0.5rem; }
.rp-controls .rp-sep { width: 1px; align-self: stretch; background: var(--vscode-panel-border, #8886); margin: 0 0.25rem; }
.rp-controls input[type=range] { width: 9rem; }
.rp-frame p { margin: 0.2rem 0; }
.rp-frame .rp-weak { opacity: 0.65; }
.rp-frame .rp-strong { font-weight: 600; }
.rp-frame .rp-icon { font-size: 16px; margin-right: 0.4rem; }
"#;

/// The player and the renderers: `window.hrwReplay(box, replay, render)` draws the
/// controls and calls `render(frameIndex, into)` whenever the cursor moves;
/// `window.hrwReplayRenderers` holds each view's renderer, by its slug.
pub const REPLAY_JS: &str = r#"
(function () {
  'use strict';
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  window.hrwReplay = function (box, replay, render) {
    const n = replay.frames.length;
    const controls = el('div', 'rp-controls');
    const play = el('button', null, '▶ Play');
    const reset = el('button', null, '⏮ Reset');
    const back = el('button', null, '◀ Back');
    const step = el('button', null, 'Step ▶');
    const label = el('span', 'rp-label');
    const speedLabel = el('span', null, 'Speed:');
    const speed = el('input');
    speed.type = 'range'; speed.min = 50; speed.max = 2000;
    speed.value = Math.round(replay.interval * 1000);
    const speedText = el('span');
    controls.append(play, reset, back, step, el('span', 'rp-sep'), label, el('span', 'rp-sep'), speedLabel, speed, speedText);
    const frame = el('div', 'rp-frame');
    // What persists between frames (a replay's canvas, which keeps its zoom), below the
    // frame's text.
    const keep = el('div', 'rp-keep');
    box.append(controls, frame, keep);
    let cursor = 0, playing = false, timer = null;
    function show() {
      label.textContent = replay.labels[cursor];
      play.textContent = playing ? '⏸ Pause' : '▶ Play';
      back.disabled = playing || cursor === 0;
      step.disabled = playing || cursor + 1 >= n;
      back.title = back.disabled && !playing ? 'Already at the first frame' : '';
      step.title = step.disabled && !playing ? 'Already at the last frame' : '';
      speedText.textContent = speed.value + 'ms';
      frame.replaceChildren();
      render(cursor, frame, keep);
    }
    function tick() {
      if (!playing) return;
      if (cursor + 1 >= n) { playing = false; show(); return; }
      cursor += 1; show();
      timer = setTimeout(tick, Number(speed.value));
    }
    play.addEventListener('click', () => {
      if (playing) { playing = false; clearTimeout(timer); show(); return; }
      if (cursor + 1 >= n) cursor = 0;
      playing = true; show();
      timer = setTimeout(tick, Number(speed.value));
    });
    reset.addEventListener('click', () => { playing = false; clearTimeout(timer); cursor = 0; show(); });
    back.addEventListener('click', () => { if (cursor > 0) { cursor -= 1; show(); } });
    step.addEventListener('click', () => { if (cursor + 1 < n) { cursor += 1; show(); } });
    speed.addEventListener('input', () => { speedText.textContent = speed.value + 'ms'; });
    box._seek = (i) => { playing = false; clearTimeout(timer); cursor = Math.max(0, Math.min(n - 1, i)); show(); };
    show();
  };

  // A matrix replay's canvas, made once in `keep` and given each frame's marks.
  function matrixFrame(r, i, keep, opts) {
    if (!keep._matrix) {
      keep._matrix = el('div');
      keep.append(keep._matrix);
      window.hrwDrawMatrix(keep._matrix, 'replay', r, opts || {});
      if (window.hrwFollowed !== undefined && keep._matrix._follow) keep._matrix._follow(window.hrwFollowed);
    }
    const f = r.frames[i];
    // A matching frame's pairs (`match_eq`), each drawn with Rust's `pair_marks`, under
    // the step's own marks.
    const pairs = [];
    if (f.match_eq && r.pair_marks) {
      f.match_eq.forEach((col, row) => {
        if (col === null || col === undefined) return;
        for (const m of r.pair_marks) pairs.push(Object.assign({}, m, { r: row, col }));
      });
    }
    keep._matrix._marks(pairs.concat(f.marks));
  }

  window.hrwReplayRenderers = {
    // **Matching ▶** (`matching_anim::frame_text`, `frame_marks`): the step, the goal,
    // how much is matched, and the matrix with the partial matching and the step marked.
    MatchingAnim(r, i, into, keep) {
      const f = r.frames[i];
      const head = el('p');
      head.append(el('span', 'rp-icon', f.icon), f.heading);
      into.append(head);
      const goal = el('p', 'rp-weak');
      goal.append('Goal: ', r.goal);
      into.append(goal);
      const progress = el('p');
      const matched = el('span', 'rp-strong', f.matched);
      matched.style.color = f.complete ? r.complete_color : r.progress_color;
      progress.append(matched);
      if (f.unmatched) progress.append(' ', el('span', 'rp-weak', f.unmatched));
      into.append(progress);
      matrixFrame(r, i, keep);
    },
    // **Reduction ▶** (`reduction_anim::frame_text`): the record, its details, and the
    // running line.
    Animate(r, i, into) {
      const f = r.frames[i];
      const head = el('p', f.strong ? 'rp-strong' : null);
      if (f.icon) head.append(el('span', 'rp-icon', f.icon));
      head.append(f.heading);
      into.append(head);
      for (const d of f.details) into.append(el('p', f.details_weak ? 'rp-weak' : null, d));
      into.append(el('p', 'rp-weak', f.running));
    },
  };
})();
"#;
