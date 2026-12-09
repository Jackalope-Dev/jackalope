import { type Ref, type RefCallback, useCallback, useLayoutEffect, useRef } from 'react';

const ACTIVE = ':scope > :is([aria-pressed="true"], [aria-current="page"], [data-state="active"])';
/** Keyframe spacing; the compositor interpolates linearly between them. */
const STEP = 1000 / 120;
const SUBSTEPS = 8;
/** How much the highlight thins as it stretches, and the limits of that squash. */
const SQUASH = 0.25;
const SQUASH_MIN = 0.86;
const SQUASH_MAX = 1.04;

interface Box {
  left: number;
  right: number;
  top: number;
  height: number;
}

/** One instant of a move: edge positions in px, velocities in px/ms, and the resting width. */
interface State {
  l: number;
  r: number;
  vl: number;
  vr: number;
  w: number;
  vw: number;
}

interface Spring {
  omega: number;
  zeta: number;
}

interface Move {
  frames: State[];
  duration: number;
  animations: Animation[];
}

interface Parts {
  indicator: HTMLElement;
  start: HTMLElement;
  fill: HTMLElement;
  end: HTMLElement;
}

/** A brand motion token in ms, read where the highlight is drawn. */
function duration(element: HTMLElement, token: string, fallback: number) {
  const value = Number.parseFloat(getComputedStyle(element).getPropertyValue(token));
  return Number.isFinite(value) && value > 0 ? value : fallback;
}

/** A spring that settles in about `response` ms; `zeta` below 1 overshoots. */
function spring(response: number, zeta: number): Spring {
  return { omega: (2 * Math.PI) / response, zeta };
}

function accelerate({ omega, zeta }: Spring, x: number, v: number, target: number) {
  return -omega * omega * (x - target) - 2 * zeta * omega * v;
}

/**
 * Simulates both edges as springs from `from` (which carries the velocity of any move it
 * interrupts) to `to`. The edge facing the travel leads on a stiff spring and the other
 * follows on a softer, slightly bouncy one, so the highlight stretches across the gap and
 * settles like a droplet.
 */
function simulate(from: State, to: Box, lead: Spring, follow: Spring): State[] {
  const width = to.right - to.left;
  const travel = (to.left + to.right) / 2 - (from.l + from.r) / 2;
  const forward = travel > 0.5;
  const back = travel < -0.5;
  const left = back ? lead : forward ? follow : lead;
  const right = forward ? lead : back ? follow : lead;
  const state = { ...from };
  const frames: State[] = [{ ...state }];
  const dt = STEP / SUBSTEPS;
  while (frames.length * STEP < 1500) {
    for (let step = 0; step < SUBSTEPS; step++) {
      state.vl += accelerate(left, state.l, state.vl, to.left) * dt;
      state.vr += accelerate(right, state.r, state.vr, to.right) * dt;
      state.vw += accelerate(lead, state.w, state.vw, width) * dt;
      state.l += state.vl * dt;
      state.r += state.vr * dt;
      state.w += state.vw * dt;
    }
    frames.push({ ...state });
    const settled =
      Math.abs(state.l - to.left) < 0.05 &&
      Math.abs(state.r - to.right) < 0.05 &&
      Math.abs(state.w - width) < 0.05 &&
      Math.abs(state.vl) + Math.abs(state.vr) + Math.abs(state.vw) < 0.003;
    if (settled) break;
  }
  frames[frames.length - 1] = { l: to.left, r: to.right, w: width, vl: 0, vr: 0, vw: 0 };
  return frames;
}

/**
 * The highlight thins while stretched beyond its resting width and bulges a little when
 * squeezed, easing into both limits so the change in height never kinks.
 */
function squash(state: State) {
  const stretch = (state.r - state.l) / Math.max(state.w, 1) - 1;
  const limit = stretch > 0 ? SQUASH_MIN - 1 : SQUASH_MAX - 1;
  return 1 + limit * Math.tanh((SQUASH * Math.abs(stretch)) / Math.abs(limit));
}

/** The state `elapsed` ms into a move, interpolated between its simulated frames. */
function stateAt(move: Move, elapsed: number): State {
  const { frames } = move;
  const last = frames.length - 1;
  if (elapsed >= move.duration) return frames[last];
  const position = Math.max(0, elapsed / STEP);
  const index = Math.min(Math.floor(position), last - 1);
  const a = frames[index];
  const b = frames[index + 1];
  const t = Math.min(1, position - index);
  const mix = (key: keyof State) => a[key] + (b[key] - a[key]) * t;
  return { l: mix('l'), r: mix('r'), vl: mix('vl'), vr: mix('vr'), w: mix('w'), vw: mix('vw') };
}

/**
 * Places a sliding highlight under a segmented track's selected item. The track gets
 * `data-indicator` once measured, so the item's own selected fill hands over to the
 * highlight; the first placement and any change that is not a new selection snap.
 *
 * The highlight is drawn in three parts (two rounded caps and a stretchable middle) and
 * moved only with compositor transforms, so it keeps moving while the page that the
 * selection opened is rendering. A new selection mid-flight starts from where the highlight
 * is, with its velocity, so rapid switching never jumps.
 */
export function useSegmentIndicator<T extends HTMLElement>(forwarded?: Ref<T>): RefCallback<T> {
  const node = useRef<T | null>(null);
  const setRef = useCallback(
    (element: T | null) => {
      node.current = element;
      if (typeof forwarded === 'function') forwarded(element);
      else if (forwarded) (forwarded as { current: T | null }).current = element;
    },
    [forwarded],
  );
  useLayoutEffect(() => {
    const track = node.current;
    if (!track || typeof ResizeObserver === 'undefined') return;
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)');
    let target: Box | null = null;
    let selected: HTMLElement | null = null;
    let move: Move | null = null;

    function parts(): Parts | null {
      const indicator = track?.querySelector<HTMLElement>(':scope > .ui-segmented-indicator');
      const start = indicator?.querySelector<HTMLElement>(':scope > .ui-segmented-cap-start');
      const fill = indicator?.querySelector<HTMLElement>(':scope > .ui-segmented-fill');
      const end = indicator?.querySelector<HTMLElement>(':scope > .ui-segmented-cap-end');
      return indicator && start && fill && end ? { indicator, start, fill, end } : null;
    }

    // Layout position inside the track's scrolling content, fractional and independent of
    // any transform on an ancestor (such as a dialog scaling in).
    function measure(item: HTMLElement): Box | null {
      if (!track) return null;
      const outer = track.getBoundingClientRect();
      if (outer.width <= 0 || track.offsetWidth <= 0) return null;
      const scale =
        Math.abs(outer.width - track.offsetWidth) > 1 ? outer.width / track.offsetWidth : 1;
      const rect = item.getBoundingClientRect();
      const left = (rect.left - outer.left) / scale - track.clientLeft + track.scrollLeft;
      const top = (rect.top - outer.top) / scale - track.clientTop + track.scrollTop;
      return { left, right: left + rect.width / scale, top, height: rect.height / scale };
    }

    function stop() {
      if (move) for (const animation of move.animations) animation.cancel();
      move = null;
    }

    function cap(found: Parts) {
      return Number.parseFloat(getComputedStyle(found.start).width) || 0;
    }

    // The resting geometry: real widths, no scale, so the highlight is crisp when still.
    function rest(found: Parts, box: Box) {
      const edge = cap(found);
      found.indicator.style.transform = `translateY(${box.top}px)`;
      found.indicator.style.height = `${box.height}px`;
      found.start.style.transform = `translateX(${box.left}px)`;
      found.fill.style.transform = `translateX(${box.left + edge - 1}px)`;
      found.fill.style.width = `${Math.max(box.right - box.left - 2 * edge + 2, 0)}px`;
      found.end.style.transform = `translateX(${box.right - edge}px)`;
    }

    function animate(found: Parts, box: Box, from: Box) {
      const element = found.indicator;
      const lead = spring(duration(element, '--motion-base', 180), 1);
      const follow = spring(duration(element, '--motion-slow', 240) * 1.6, 0.65);
      const current = move;
      const state = current
        ? stateAt(current, Number(current.animations[0].currentTime ?? 0))
        : { l: from.left, r: from.right, vl: 0, vr: 0, w: from.right - from.left, vw: 0 };
      stop();
      const frames = simulate(state, box, lead, follow);
      const total = (frames.length - 1) * STEP;
      rest(found, box);
      const edge = cap(found);
      const width = Math.max(box.right - box.left - 2 * edge + 2, 1);
      const keyframes = (shape: (state: State) => string) =>
        frames.map((state) => ({ transform: shape(state) }));
      const timing: KeyframeAnimationOptions = { duration: total, easing: 'linear' };
      move = {
        frames,
        duration: total,
        animations: [
          found.indicator.animate(
            keyframes((state) => `translateY(${box.top}px) scaleY(${squash(state)})`),
            timing,
          ),
          found.start.animate(
            keyframes((state) => `translateX(${state.l}px)`),
            timing,
          ),
          found.fill.animate(
            keyframes(
              (state) =>
                `translateX(${state.l + edge - 1}px) scaleX(${Math.max(state.r - state.l - 2 * edge + 2, 0) / width})`,
            ),
            timing,
          ),
          found.end.animate(
            keyframes((state) => `translateX(${state.r - edge}px)`),
            timing,
          ),
        ],
      };
      const done = move;
      done.animations[0].finished.then(
        () => {
          if (move === done) move = null;
        },
        () => {},
      );
    }

    function place() {
      if (!track) return;
      const active = track.querySelector<HTMLElement>(ACTIVE);
      const found = parts();
      const box = active && found ? measure(active) : null;
      if (!active || !found || !box) {
        stop();
        track.removeAttribute('data-indicator');
        target = null;
        selected = null;
        return;
      }
      const reselected = selected !== null && active !== selected;
      const changed =
        !target ||
        Math.abs(box.left - target.left) > 0.01 ||
        Math.abs(box.right - target.right) > 0.01 ||
        Math.abs(box.top - target.top) > 0.01 ||
        Math.abs(box.height - target.height) > 0.01;
      selected = active;
      if (!changed && track.hasAttribute('data-indicator')) return;
      const canAnimate =
        !reduced?.matches &&
        typeof found.indicator.animate === 'function' &&
        track.hasAttribute('data-indicator');
      // A new selection, or a layout change while already moving, travels from where the
      // highlight is; anything else (first placement, resize, fonts loading) snaps.
      if (target && canAnimate && (reselected || move)) animate(found, box, target);
      else {
        stop();
        rest(found, box);
      }
      target = box;
      track.setAttribute('data-indicator', '');
      for (const child of track.children) resize.observe(child);
    }

    const resize = new ResizeObserver(() => place());
    place();
    const mutations = new MutationObserver(place);
    mutations.observe(track, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['aria-pressed', 'aria-current', 'data-state'],
    });
    resize.observe(track);
    return () => {
      stop();
      mutations.disconnect();
      resize.disconnect();
      track.removeAttribute('data-indicator');
    };
  }, []);
  return setRef;
}
