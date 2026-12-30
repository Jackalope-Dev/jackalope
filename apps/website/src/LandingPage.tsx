import { PROVIDER_MARKS } from '@jackalope/brand/provider-marks';
import { Disclosure, DisclosureSummary, GitHubIcon } from '@jackalope/ui';
import { ArrowDown, ArrowDownToLine, ArrowRight, Check, CircleCheck } from 'lucide-react';
import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from 'react';
import { GITHUB_URL } from './community';
import {
  type LandingShot,
  landingCommits,
  moreFeatures,
  providers,
  reviewTasks,
  roster,
} from './landing-content';
import { createLanes, type Lanes } from './landing-lanes';
import {
  clamp,
  easeToward,
  hexToRgb,
  type LaneField,
  type LaneMerge,
  laneX,
  type MainLine,
  mergedLaneX,
  type Rgb,
  scrollEnergy,
} from './landing-motion';
import { TerminalDemoSlot } from './slots';
import './landing.css';
// The terminal demo loads lazily; its styles ship with the page so its prerendered HTML is
// styled before its code arrives.
import './terminal-demo.css';

const REDUCED = '(prefers-reduced-motion: reduce)';
/** At this width and below the hero stacks; matches the CSS. */
const NARROW = 1000;
/** Main, and the line before the fork, in the brand violet. */
const TRUNK = '#8b5cf6';
/** One lane per agent, in that agent's color. */
const laneColors = roster.map((agent) => PROVIDER_MARKS[agent.id]?.color ?? TRUNK);

/** Where the lanes sit while a section is on screen, as fractions of the viewport width. */
interface Look {
  center: number;
  spread: number;
  /** How strongly the lanes show, 0 to 1. Sections with text over the lanes keep it low. */
  intensity: number;
}

/** Sections that set no look: lanes across the page, faint enough to read over. */
const REST: Look = { center: 0, spread: 0.92, intensity: 0.22 };

/**
 * A section's look: "center spread intensity", or "graph intensity" for the sections that
 * hang from the commit graph, whose lanes are placed from the gutter's box on every frame.
 */
type SceneLook = Look | { graph: true; intensity: number };

function parseLook(value: string | undefined): SceneLook | undefined {
  const parts = (value ?? '').split(' ');
  if (parts[0] === 'graph') return { graph: true, intensity: Number(parts[1] ?? 1) };
  const [center, spread, intensity] = parts.map(Number);
  if (center === undefined || spread === undefined || intensity === undefined) return undefined;
  return { center, spread, intensity };
}

/** The gutter's lanes span this share of its width; main runs at `GUTTER_MAIN`. CSS matches. */
const GUTTER_LANES = [0.3, 0.92] as const;
const GUTTER_MAIN = 0.08;

/** Seconds the lanes take to grow down the first screen once they can be drawn. */
const REVEAL_SECONDS = 1.6;
/** How many times faster work moves along the lanes at full scroll energy. */
const SCROLL_SPEED_UP = 6;
/** How quickly the lanes settle into a section's look, and a lane into main, per second. */
const LOOK_RATE = 4;
const MERGE_RATE = 5;

/**
 * Wires the lanes to the page: one animation frame loop reads the scroll position, places
 * the agent marks and the commit dots on their lanes, bends merged lanes into main and
 * draws the canvas, with the math in ./landing-motion. Nothing here is needed to read the
 * page or to use the review queue. Without scripts the dots sit where the lanes would be;
 * with reduced motion the lanes hold still and merges land at once.
 *
 * @returns a function that stops the loop and restores the static page
 */
function startChoreography(main: HTMLElement, animate: boolean): () => void {
  // The component renders every one of these, so a missing element is a programming error.
  const find = <T extends HTMLElement>(selector: string) => {
    const element = main.querySelector<T>(selector);
    if (!element) throw new Error(`Missing landing element: ${selector}`);
    return element;
  };
  const all = (selector: string) => [...main.querySelectorAll<HTMLElement>(selector)];
  const heroEnd = find('[data-hero-end]');
  const beadRow = find('[data-beads]');
  const beads = all('[data-bead]');
  const gutter = find('[data-gutter]');
  const commits = all('[data-commit]');
  const dots = all('[data-dot]');
  const rows = all('[data-row]');
  const review = find('[data-review]');
  const mainTop = find('[data-main-top]');
  const mainEnd = find('[data-main-end]');
  const canvas = find<HTMLCanvasElement>('[data-lanes-canvas]');
  const scenes = all('[data-lanes]').map((element) => {
    const wide = parseLook(element.dataset.lanes) ?? REST;
    return { element, wide, narrow: parseLook(element.dataset.lanesNarrow) ?? wide };
  });
  const colors = laneColors.map(hexToRgb);
  const trunk = hexToRgb(TRUNK);
  const count = laneColors.length;
  const merges: LaneMerge[] = laneColors.map(() => ({ rowY: 1e6, merged: 0 }));

  let lanes: Lanes | null = null;
  let scheme = '';
  let background: Rgb = [1, 1, 1];
  let look: Look | undefined;
  let revealStart = 0;
  let lastFrame = 0;
  let lastScrollY = window.scrollY;
  let lastDrawn = '';
  let energy = 0;
  let time = 0;
  let frameId = 0;
  let idleId = 0;
  let stopped = false;

  /** The theme sets `color-scheme` on the root; the canvas takes the page's own background. */
  function readScheme() {
    const next = document.documentElement.style.colorScheme === 'dark' ? 'dark' : 'light';
    if (next === scheme) return;
    scheme = next;
    const channels = getComputedStyle(document.body).backgroundColor.match(/[\d.]+/g);
    if (channels && channels.length >= 3) {
      background = channels.slice(0, 3).map((channel) => Number(channel) / 255) as Rgb;
    }
  }

  /** The look of the last section with one whose body is in the middle of the screen. */
  function targetLook(viewportWidth: number, viewportHeight: number, narrow: boolean): Look {
    let active: SceneLook = REST;
    for (const scene of scenes) {
      const rect = scene.element.getBoundingClientRect();
      if (rect.top < viewportHeight * 0.55 && rect.bottom > viewportHeight * 0.2) {
        active = narrow ? scene.narrow : scene.wide;
      }
    }
    if (!('graph' in active)) return active;
    const box = gutter.getBoundingClientRect();
    const [from, to] = GUTTER_LANES;
    return {
      center: (box.left + box.width * ((from + to) / 2) - viewportWidth / 2) / viewportWidth,
      spread: (box.width * (to - from)) / viewportWidth,
      intensity: active.intensity,
    };
  }

  /**
   * Moves an element sideways from where the CSS put it so its center sits at `x`, scaled
   * around its center. Scaling keeps the center, so the measured box still finds it.
   */
  function placeAt(element: HTMLElement, x: number, scale = 1) {
    const box = element.getBoundingClientRect();
    const current = Number(element.dataset.shift ?? 0);
    const shift = current + x - (box.left + box.width / 2);
    element.dataset.shift = shift.toFixed(1);
    element.style.transform = `translate3d(${shift.toFixed(1)}px, 0, 0) scale(${scale.toFixed(3)})`;
  }

  function frame(now: number) {
    if (stopped) return;
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const narrow = viewportWidth <= NARROW;
    const scrollY = window.scrollY;
    const pageY = (clientY: number) => (clientY + scrollY) / viewportHeight;
    const screenX = (x: number) => viewportWidth / 2 + x * viewportHeight;
    const middleY = (element: HTMLElement) => {
      const box = element.getBoundingClientRect();
      return pageY(box.top + box.height / 2);
    };
    readScheme();
    const elapsed = lastFrame ? Math.min(now - lastFrame, 100) / 1000 : 0;
    if (animate) {
      energy = scrollEnergy(energy, (scrollY - lastScrollY) / viewportHeight);
      time += elapsed * (1 + energy * SCROLL_SPEED_UP);
      // A commit lands as it comes up past the reading line, and stays landed.
      for (const commit of commits) {
        commit.classList.toggle(
          'is-lit',
          commit.getBoundingClientRect().top < viewportHeight * 0.62,
        );
      }
    }
    lastFrame = now;
    lastScrollY = scrollY;

    // A still page jumps straight to the section's look; a moving one eases toward it at
    // the same pace whatever the frame rate.
    const target = targetLook(viewportWidth, viewportHeight, narrow);
    const from = animate && look ? look : target;
    const lookShare = 1 - Math.exp(-elapsed * LOOK_RATE);
    look = {
      center: easeToward(from.center, target.center, lookShare),
      spread: easeToward(from.spread, target.spread, lookShare),
      intensity: easeToward(from.intensity, target.intensity, lookShare),
    };
    const mergeShare = 1 - Math.exp(-elapsed * MERGE_RATE);

    const aspect = viewportWidth / viewportHeight;
    const beadBox = beadRow.getBoundingClientRect();
    const field: LaneField = {
      center: look.center * aspect,
      spread: look.spread * aspect,
      // The line starts under the header, or under the buttons where the hero stacks.
      rootY: narrow ? pageY(heroEnd.getBoundingClientRect().bottom + 24) : 116 / viewportHeight,
      forkEnd: pageY(beadBox.top + beadBox.height / 2),
    };
    const gutterBox = gutter.getBoundingClientRect();
    const mainLine: MainLine = {
      x: (gutterBox.left + gutterBox.width * GUTTER_MAIN - viewportWidth / 2) / viewportHeight,
      bend: 0.1,
    };

    // Each lane ends at its row in the review queue, and bends into main once merged. The
    // queue skips its layout while far off screen (content-visibility), so its rows are
    // only measured once it is near; until then the lanes run to its top edge.
    const reviewBox = review.getBoundingClientRect();
    const reviewNear =
      reviewBox.top < viewportHeight * 2.5 && reviewBox.bottom > -viewportHeight * 1.5;
    for (const row of rows) {
      const lane = Number(row.dataset.lane);
      const merge = merges[lane];
      if (!merge) continue;
      merge.rowY = reviewNear ? middleY(row) : pageY(reviewBox.top);
      const wanted = 'merged' in row.dataset ? 1 : 0;
      merge.merged = animate ? easeToward(merge.merged, wanted, mergeShare) : wanted;
    }
    const [first, second] = merges;
    if (first && second) mainLine.bend = Math.max(0.02, (second.rowY - first.rowY) * 0.9);

    // Each agent's mark rides its own lane where the fork finishes, and shrinks to fit
    // between its neighbors as the lanes gather into the gutter.
    if (beadBox.bottom > 0 && beadBox.top < viewportHeight) {
      const gap = (field.spread * viewportHeight) / Math.max(1, count - 1);
      for (const [index, bead] of beads.entries()) {
        const fit = clamp(gap / (bead.offsetWidth + 8), 0.3, 1);
        placeAt(bead, screenX(laneX(index, count, field.forkEnd, time, field)), fit);
      }
    }
    // Commit dots sit on their lanes; a queue row's dot follows its lane into main.
    for (const dot of dots) {
      if (!reviewNear && 'row' in dot.dataset) continue;
      const box = dot.getBoundingClientRect();
      if (box.bottom < -40 || box.top > viewportHeight + 40) continue;
      const lane = Number(dot.dataset.lane);
      const merge = merges[lane];
      const y = pageY(box.top + box.height / 2);
      const x =
        'row' in dot.dataset && merge
          ? mergedLaneX(lane, count, y, time, field, merge, mainLine)
          : laneX(lane, count, y, time, field);
      placeAt(dot, screenX(x));
    }

    if (lanes) {
      const flowing = animate && lanes.canAnimate;
      const grown = animate ? clamp((now - revealStart) / (REVEAL_SECONDS * 1000)) : 1;
      const reveal = grown < 1 ? field.rootY + (1 - (1 - grown) ** 3) * 1.4 : 1e6;
      const main = {
        ...mainLine,
        top: reviewNear ? middleY(mainTop) : pageY(reviewBox.top),
        end: middleY(mainEnd),
      };
      // A device that cannot animate redraws only when what is on screen has changed.
      const drawn = flowing
        ? ''
        : JSON.stringify([
            scrollY,
            viewportWidth,
            viewportHeight,
            scheme,
            field,
            look,
            reveal,
            main,
            merges,
          ]);
      if (flowing || drawn !== lastDrawn) {
        lastDrawn = drawn;
        lanes.draw({
          ...field,
          scroll: scrollY / viewportHeight,
          time,
          reveal,
          intensity: look.intensity * (1 - 0.65 * clamp(Math.abs(target.center - look.center) * 5)),
          glow: scheme === 'dark' ? 1 : 0,
          background,
          trunk,
          main,
          merges,
        });
      }
    }
    if (!document.hidden) frameId = requestAnimationFrame(frame);
  }

  const onResize = () => {
    lanes?.resize();
    lastDrawn = '';
  };
  const onVisibility = () => {
    if (document.hidden) return;
    cancelAnimationFrame(frameId);
    frameId = requestAnimationFrame(frame);
  };
  // The page is already readable. Start the canvas once the page is settled.
  const createWhenIdle = () => {
    const create = () => {
      if (stopped) return;
      lanes = createLanes(canvas, colors);
      revealStart = performance.now();
      if (lanes) main.dataset.lanesReady = '';
    };
    if ('requestIdleCallback' in window) idleId = requestIdleCallback(create, { timeout: 2000 });
    else idleId = setTimeout(create, 200) as unknown as number;
  };

  main.dataset.js = '';
  if (animate) main.dataset.motion = '';
  window.addEventListener('resize', onResize);
  document.addEventListener('visibilitychange', onVisibility);
  frameId = requestAnimationFrame(frame);
  if (document.readyState === 'complete') createWhenIdle();
  else window.addEventListener('load', createWhenIdle, { once: true });

  return () => {
    stopped = true;
    cancelAnimationFrame(frameId);
    if ('cancelIdleCallback' in window) cancelIdleCallback(idleId);
    clearTimeout(idleId);
    window.removeEventListener('resize', onResize);
    window.removeEventListener('load', createWhenIdle);
    document.removeEventListener('visibilitychange', onVisibility);
    for (const name of ['js', 'motion']) delete main.dataset[name];
    for (const element of [...beads, ...dots]) {
      element.removeAttribute('style');
      delete element.dataset.shift;
    }
    for (const commit of commits) commit.classList.remove('is-lit');
  };
}

function ProviderMark({ id }: { id: string }) {
  const mark = PROVIDER_MARKS[id];
  if (!mark) return null;
  return (
    <svg
      viewBox="0 0 24 24"
      fill={mark.color ?? 'currentColor'}
      fillRule="evenodd"
      aria-hidden="true"
      focusable="false"
    >
      {mark.paths.map((d) => (
        <path key={d} d={d} clipRule="evenodd" />
      ))}
    </svg>
  );
}

/** A point on the graph: a dot on lane `lane`, which the script keeps on its moving lane. */
function Node({ lane, kind }: { lane: number; kind: 'commit' | 'more' | 'row' }) {
  return (
    <span
      className="lp-node"
      aria-hidden="true"
      style={{ '--i': lane, '--lane': laneColors[lane] } as CSSProperties}
    >
      <span
        className={`lp-dot lp-dot-${kind}`}
        data-dot=""
        data-lane={lane}
        data-row={kind === 'row' ? '' : undefined}
      />
    </span>
  );
}

function ReviewQueue() {
  const [merged, setMerged] = useState<boolean[]>(() => reviewTasks.map(() => false));
  const total = merged.filter(Boolean).length;
  return (
    <>
      <ol className="lp-queue" aria-labelledby="review-title">
        {reviewTasks.map((task, lane) => {
          const agent = roster[lane];
          if (!agent) return null;
          const isMerged = merged[lane] ?? false;
          return (
            <li
              className="lp-row"
              key={task.branch}
              data-row=""
              data-lane={lane}
              data-merged={isMerged ? '' : undefined}
            >
              <Node lane={lane} kind="row" />
              <span className="lp-row-agent">
                <ProviderMark id={agent.id} />
                {agent.name}
              </span>
              <span className="lp-row-task">
                <strong className="lp-row-title">{task.task}</strong>
                <code>{task.branch}</code>
              </span>
              <span className="lp-row-meta">
                <span className="lp-row-diff">
                  <span className="lp-added">+{task.added}</span>{' '}
                  <span className="lp-removed">−{task.removed}</span>
                </span>
                <span className="lp-row-checks">
                  <CircleCheck size={16} aria-hidden="true" />
                  Checks passed
                </span>
              </span>
              <button
                type="button"
                className="lp-merge"
                aria-pressed={isMerged}
                aria-label={`Merge ${task.task}`}
                onClick={() =>
                  setMerged((current) => current.map((value, i) => (i === lane ? !value : value)))
                }
              >
                {isMerged ? <Check size={16} aria-hidden="true" /> : null}
                {isMerged ? 'Merged' : 'Merge'}
              </button>
            </li>
          );
        })}
      </ol>
      <p className="lp-queue-status" aria-live="polite">
        {total === 0
          ? 'Sample tasks. Merge one and watch it land on main.'
          : `${total} of ${reviewTasks.length} merged into main.`}
      </p>
    </>
  );
}

const SHOT_WIDTHS = [800, 1400, 2200];

/**
 * A still of the app in both appearances. Only the one matching the page's appearance is
 * displayed, and lazy images that are not displayed are never fetched.
 */
function AppShot({ shot }: { shot: LandingShot }) {
  return (
    <figure
      className="lp-shot"
      style={{ '--shot-x': shot.focus[0], '--shot-y': shot.focus[1] } as CSSProperties}
    >
      {(['light', 'dark'] as const).map((scheme) => (
        <img
          key={scheme}
          className={`lp-shot-${scheme}`}
          src={`/media/home/${shot.name}-${scheme}-1400.webp`}
          srcSet={SHOT_WIDTHS.map(
            (width) => `/media/home/${shot.name}-${scheme}-${width}.webp ${width}w`,
          ).join(', ')}
          sizes="(max-width: 720px) 92vw, (max-width: 1000px) 80vw, 1100px"
          width={2880}
          height={1680}
          loading="lazy"
          decoding="async"
          alt={shot.alt}
        />
      ))}
    </figure>
  );
}

export function LandingPage({
  signup,
  faqs,
  platforms,
}: {
  signup: ReactNode;
  faqs: string[][];
  platforms: string;
}) {
  const landing = useRef<HTMLElement>(null);
  useEffect(() => {
    const main = landing.current;
    if (!main) return;
    // Motion preferences can change while the page is open; restart in the new mode.
    const reduced = window.matchMedia(REDUCED);
    let stop = () => {};
    const restart = () => {
      stop();
      stop = startChoreography(main, !reduced.matches);
    };
    // The page reads complete without the lanes, so they start once the browser is idle
    // rather than competing with the first paint and hydration.
    const idle = 'requestIdleCallback' in window;
    const startId = idle
      ? requestIdleCallback(restart, { timeout: 1500 })
      : (setTimeout(restart, 300) as unknown as number);
    reduced.addEventListener('change', restart);
    return () => {
      if (idle) cancelIdleCallback(startId);
      else clearTimeout(startId);
      reduced.removeEventListener('change', restart);
      stop();
    };
  }, []);

  // Sections on the way to the queue are sized by estimate until seen. Lay them out before
  // the jump so it lands on the queue rather than where the estimates put it.
  useEffect(() => {
    const main = landing.current;
    const link = main?.querySelector('[data-hero-end]');
    if (!main || !link) return;
    const layOut = () => main.setAttribute('data-whole', '');
    link.addEventListener('click', layOut);
    return () => link.removeEventListener('click', layOut);
  }, []);

  const commits = landingCommits(platforms);
  return (
    <main id="main" className="lp" ref={landing}>
      {/* The lanes: one fixed canvas behind the whole page, drawn in page coordinates. */}
      <div className="lp-backdrop" aria-hidden="true">
        <canvas data-lanes-canvas="" />
      </div>

      <section
        className="lp-hero"
        data-lanes="0.24 0.4 1"
        data-lanes-narrow="0 0.78 1"
        aria-labelledby="hero-title"
      >
        <div className="lp-hero-copy">
          <h1 id="hero-title">
            Run your agents <span>side by side.</span>
          </h1>
          <p className="lp-lede">
            A desktop workspace for Codex, Claude Code, Gemini CLI and more. Each task gets its own
            Git worktree, and you review every change before it merges.
          </p>
          <div className="lp-actions">
            <a className="lp-download" href="/download/">
              <ArrowDownToLine size={20} aria-hidden="true" />
              Download Jackalope
            </a>
            <a className="lp-source" href={GITHUB_URL}>
              <GitHubIcon size={18} />
              View source
            </a>
          </div>
          <a className="lp-try" data-hero-end="" href="#review">
            Or try the review queue
            <ArrowDown size={16} aria-hidden="true" />
          </a>
        </div>
        <ul className="lp-beads" data-beads="" aria-label="Agents it runs">
          {roster.map((agent) => (
            <li className="lp-bead" key={agent.id} data-bead="" title={agent.name}>
              <ProviderMark id={agent.id} />
              <span className="lp-sr">{agent.name}</span>
            </li>
          ))}
        </ul>
      </section>

      {/* From here down the page hangs from the commit graph in the left gutter. */}
      <section
        className="lp-graph lp-log"
        id="how-it-works"
        data-lanes="graph 1"
        aria-labelledby="log-title"
      >
        <div className="lp-gutter" data-gutter="" aria-hidden="true" />
        <h2 id="log-title" className="lp-log-title">
          <span id="inside">One task, start to finish.</span>
        </h2>
        <ol className="lp-commits">
          {commits.map((commit, lane) => (
            <li className="lp-commit" key={commit.name} data-commit="">
              <Node lane={lane} kind="commit" />
              <p className="lp-commit-kind">{commit.kind}</p>
              <h3 className="lp-commit-name">
                <a className="lp-commit-link" href={commit.href}>
                  {commit.name}
                </a>
              </h3>
              <div className="lp-commit-body">
                <p>{commit.summary}</p>
                <p className="lp-commit-fact">
                  <strong>{commit.fact.value}</strong> {commit.fact.label}
                </p>
              </div>
              {commit.shot && <AppShot shot={commit.shot} />}
            </li>
          ))}
        </ol>
      </section>

      <section
        className="lp-graph lp-more-section"
        id="features"
        data-lanes="graph 1"
        aria-labelledby="more-title"
      >
        <h2 id="more-title" className="lp-more-title">
          Also in the app
        </h2>
        <ul className="lp-more">
          {moreFeatures.map((feature, index) => (
            <li key={feature.title}>
              <Node lane={(index + 5) % roster.length} kind="more" />
              {feature.href ? (
                <a className="lp-more-name" href={feature.href}>
                  {feature.title}
                  <ArrowRight className="lp-more-arrow" size={16} aria-hidden="true" />
                </a>
              ) : (
                <strong className="lp-more-name">{feature.title}</strong>
              )}
              <span>{feature.detail}</span>
            </li>
          ))}
        </ul>
      </section>

      {/* A dark band the lanes pass under. */}
      <section className="lp-cli" data-lanes="graph 1" aria-labelledby="cli-title">
        <div className="lp-width">
          <h2 id="cli-title">Or never leave the terminal.</h2>
          <p className="lp-detail">
            Type <code>jackalope</code> in any repository. It picks an agent, shows what it is doing
            and asks when it needs you.
          </p>
          <TerminalDemoSlot />
        </div>
      </section>

      <section
        className="lp-graph lp-faq"
        id="questions"
        data-lanes="graph 0.6"
        aria-labelledby="questions-title"
      >
        <div className="lp-faq-head">
          <h2 id="questions-title">Questions</h2>
          <p>
            More in the <a href="/knowledge/">knowledgebase</a>, or{' '}
            <a href="/compare/">compare workflows</a>.
          </p>
        </div>
        <div className="lp-faq-list">
          {faqs.map(([question, answer, id]) => (
            <Disclosure key={question} id={id}>
              <DisclosureSummary>{question}</DisclosureSummary>
              <p>{answer}</p>
            </Disclosure>
          ))}
        </div>
      </section>

      <section
        className="lp-graph lp-review"
        id="review"
        data-review=""
        data-lanes="graph 1"
        aria-labelledby="review-title"
      >
        <span className="lp-main-label" aria-hidden="true">
          main
          <span className="lp-main-top" data-main-top="" />
        </span>
        <div className="lp-review-head">
          <h2 id="review-title">Seven agents finished. You choose what lands.</h2>
          <p className="lp-detail">
            Bring the agents you already pay for, or connect models directly, including local ones:{' '}
            {providers.map((provider, index) => (
              <span className="lp-provider" key={provider.id}>
                <ProviderMark id={provider.id} />
                {provider.name}
                {index < providers.length - 2
                  ? ', '
                  : index === providers.length - 2
                    ? ' and '
                    : ''}
              </span>
            ))}
            .
          </p>
        </div>
        <ReviewQueue />
      </section>

      <section
        className="lp-graph lp-final"
        id="download"
        data-lanes="graph 1"
        aria-labelledby="final-title"
      >
        <div className="lp-final-body">
          {/* Main ends in a ring beside the heading. */}
          <span className="lp-main-end" data-main-end="" aria-hidden="true" />
          <h2 id="final-title">Start your first parallel task.</h2>
          <p className="lp-detail">
            No account needed to start; a free one adds sync across computers. Open source under
            Apache 2.0, <a href={GITHUB_URL}>read the code on GitHub</a>.
          </p>
          <div className="lp-final-form" id="newsletter">
            {signup}
            <a className="lp-final-download" href="/download/">
              <ArrowDownToLine size={16} aria-hidden="true" />
              <span className="lp-final-download-label">
                Or start without one: <strong>Download for {platforms}</strong>
              </span>
              <ArrowRight size={15} aria-hidden="true" />
            </a>
          </div>
        </div>
      </section>
    </main>
  );
}
