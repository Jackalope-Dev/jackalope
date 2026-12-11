import { type Ref, type RefCallback, useCallback, useLayoutEffect, useRef } from 'react';

const ACTIVE = ':scope > :is([aria-pressed="true"], [aria-current="page"], [data-state="active"])';
const EASE_FALLBACK = 'cubic-bezier(0.3, 0.6, 0.2, 1)';

interface Box {
  left: number;
  right: number;
  top: number;
  height: number;
}

interface Parts {
  indicator: HTMLElement;
  start: HTMLElement;
  fill: HTMLElement;
  end: HTMLElement;
}

/** A brand motion token, read where the highlight is drawn. */
function token(element: HTMLElement, name: string) {
  return getComputedStyle(element).getPropertyValue(name).trim();
}

function horizontal(transform: string) {
  return transform && transform !== 'none' ? new DOMMatrixReadOnly(transform).m41 : 0;
}

/**
 * Places a sliding highlight under a segmented track's selected item. The track gets
 * `data-indicator` once measured, so the item's own selected fill hands over to the
 * highlight. A new selection slides there; the first placement, resizes, fonts loading and
 * reduced motion move it straight to the item.
 *
 * The highlight is two rounded caps and a middle, moved only with compositor transforms on
 * one shared curve, so its corners never distort and it keeps moving while the page that the
 * selection opened renders. A new selection mid-flight starts from where the highlight is.
 *
 * A slide starts in the second frame after the selection changes, one frame in. WebKit dates
 * an animation from the start of the frame it was created in, so a slide started with the
 * selection would lose the long first frame of the page the click opens, and the highlight
 * would appear at its destination.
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
    let animations: Animation[] = [];
    let frame = 0;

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

    function moving() {
      return animations.some((animation) => animation.playState === 'running');
    }

    function stop() {
      for (const animation of animations) animation.cancel();
      animations = [];
    }

    function cancelFrame() {
      cancelAnimationFrame(frame);
      frame = 0;
    }

    function cap(found: Parts) {
      return Number.parseFloat(getComputedStyle(found.start).width) || 0;
    }

    // Each part's transform for a highlight spanning `left` to `right`, with the middle
    // scaled from its resting `width`. Every part follows the same curve, so the middle's
    // ends stay joined to the caps throughout.
    function shape(found: Parts, left: number, right: number, width: number) {
      const edge = cap(found);
      const middle = Math.max(right - left - 2 * edge + 2, 0);
      return {
        start: `translateX(${left}px)`,
        fill: `translateX(${left + edge - 1}px) scaleX(${width > 0 ? middle / width : 0})`,
        end: `translateX(${right - edge}px)`,
      };
    }

    // The resting geometry: real widths, no scale, so the highlight is crisp when still.
    function rest(found: Parts, box: Box) {
      const edge = cap(found);
      const width = Math.max(box.right - box.left - 2 * edge + 2, 0);
      found.indicator.style.transform = `translateY(${box.top}px)`;
      found.indicator.style.height = `${box.height}px`;
      found.start.style.transform = `translateX(${box.left}px)`;
      found.fill.style.transform = `translateX(${box.left + edge - 1}px)`;
      found.fill.style.width = `${width}px`;
      found.end.style.transform = `translateX(${box.right - edge}px)`;
      return width;
    }

    // Where the highlight is drawn now, including partway through a slide.
    function current(found: Parts): { left: number; right: number } | null {
      if (!target) return null;
      if (!moving()) return { left: target.left, right: target.right };
      const edge = cap(found);
      return {
        left: horizontal(getComputedStyle(found.start).transform),
        right: horizontal(getComputedStyle(found.end).transform) + edge,
      };
    }

    // `lead` ms of the slide count as already played, so the frame that starts it moves.
    function slide(found: Parts, box: Box, lead = 0) {
      const from = current(found);
      stop();
      const width = rest(found, box);
      target = box;
      if (!from || (Math.abs(from.left - box.left) < 0.5 && Math.abs(from.right - box.right) < 0.5))
        return;
      const timing: KeyframeAnimationOptions = {
        duration: Number.parseFloat(token(found.indicator, '--motion-slow')) || 240,
        easing: token(found.indicator, '--ease-move') || EASE_FALLBACK,
      };
      const a = shape(found, from.left, from.right, width);
      const b = shape(found, box.left, box.right, width);
      const now = Number(document.timeline.currentTime ?? Number.NaN);
      animations = (['start', 'fill', 'end'] as const).map((part) => {
        const animation = found[part].animate(
          [{ transform: a[part] }, { transform: b[part] }],
          timing,
        );
        if (lead > 0 && Number.isFinite(now)) animation.startTime = now - lead;
        return animation;
      });
    }

    function canAnimate(found: Parts) {
      return (
        !reduced?.matches &&
        !document.hidden &&
        typeof found.indicator.animate === 'function' &&
        track?.hasAttribute('data-indicator') === true
      );
    }

    function hide() {
      cancelFrame();
      stop();
      track?.removeAttribute('data-indicator');
      target = null;
      selected = null;
    }

    function place() {
      if (!track) return;
      const active = track.querySelector<HTMLElement>(ACTIVE);
      const found = parts();
      if (!active || !found) return hide();
      const reselected = selected !== null && active !== selected;
      selected = active;
      if (reselected && target && canAnimate(found)) {
        // Measured when the slide starts, once the selection's own layout changes (such as
        // a heavier label) have settled.
        cancelFrame();
        frame = requestAnimationFrame((first) => {
          frame = requestAnimationFrame((second) => {
            frame = 0;
            const latest = parts();
            const box = selected && measure(selected);
            if (latest && box) slide(latest, box, Math.min(second - first, 1000 / 60));
            else place();
          });
        });
        return;
      }
      if (frame) return;
      const box = measure(active);
      if (!box) return hide();
      const changed =
        !target ||
        Math.abs(box.left - target.left) > 0.01 ||
        Math.abs(box.right - target.right) > 0.01 ||
        Math.abs(box.top - target.top) > 0.01 ||
        Math.abs(box.height - target.height) > 0.01;
      if (!changed && track.hasAttribute('data-indicator')) return;
      // A layout change while sliding redirects the slide; anything else moves straight there.
      if (moving() && canAnimate(found)) slide(found, box);
      else {
        stop();
        rest(found, box);
        target = box;
      }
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
      cancelFrame();
      stop();
      mutations.disconnect();
      resize.disconnect();
      track.removeAttribute('data-indicator');
    };
  }, []);
  return setRef;
}
