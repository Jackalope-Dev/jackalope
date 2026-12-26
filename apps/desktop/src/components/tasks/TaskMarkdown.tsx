import { type ComponentProps, memo, useContext, useEffect, useMemo, useRef } from 'react';
import { Streamdown } from 'streamdown';
import { useColorScheme } from '../../hooks/useColorScheme';
import { createMarkdownHighlighter } from '../../lib/markdown-highlighter';
import { MarkdownHighlighterContext } from '../../lib/markdown-highlighter-context';
import { normalizeAgentMarkdown } from '../../lib/markdown-normalize';
import { ResultImage } from '../../lib/result-images';
import { safeResultLink } from '../../lib/task-workflow';
import 'streamdown/styles.css';
import './rich-content.css';

const CONTROLS = { code: { copy: true, download: false }, table: false, image: false };

export default memo(function TaskMarkdown({
  content,
  active,
  onOpenLink,
}: {
  content: string;
  active: boolean;
  onOpenLink: (url: string) => void;
}) {
  const scheme = useColorScheme();
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = root.current;
    if (!element) return;
    const prepare = () => {
      for (const block of element.querySelectorAll<HTMLElement>(
        '[data-streamdown="code-block-body"]',
      )) {
        block.tabIndex = 0;
        block.setAttribute('role', 'region');
        block.setAttribute('aria-label', `${block.dataset.language || 'Plain text'} code`);
      }
    };
    prepare();
    const observer = new MutationObserver(prepare);
    observer.observe(element, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, []);
  const shared = useContext(MarkdownHighlighterContext);
  const highlighter = useMemo(() => {
    if (!shared) return createMarkdownHighlighter();
    shared.current ??= createMarkdownHighlighter();
    return shared.current;
  }, [shared]);
  // A shared highlighter belongs to the transcript that provides it.
  useEffect(() => (shared ? undefined : highlighter.dispose), [highlighter, shared]);
  const plugins = useMemo(() => ({ code: highlighter.plugin }), [highlighter]);
  // Streamdown re-parses a block whose components changed, so these keep their identity:
  // a growing reply then parses only its last block.
  const components = useMemo<NonNullable<ComponentProps<typeof Streamdown>['components']>>(
    () => ({
      img: ({ src, alt }) => <ResultImage src={src} alt={alt} onOpenLink={onOpenLink} />,
      table: ({ children }) => (
        // biome-ignore lint/a11y/noNoninteractiveTabindex: Wide tables need keyboard scrolling.
        <section className="task-result-table" aria-label="Result table" tabIndex={0}>
          <table>{children}</table>
        </section>
      ),
      a: ({ href, children }) => {
        const safe = safeResultLink(href);
        return safe ? (
          <button type="button" className="task-link result-link" onClick={() => onOpenLink(safe)}>
            {children}
          </button>
        ) : (
          <span>{children}</span>
        );
      },
    }),
    [onOpenLink],
  );
  const markdown = useMemo(() => normalizeAgentMarkdown(content), [content]);
  return (
    <div ref={root} className={`task-markdown ${scheme}`}>
      <Streamdown
        skipHtml
        mode={active ? 'streaming' : 'static'}
        isAnimating={active}
        plugins={plugins}
        controls={CONTROLS}
        components={components}
      >
        {markdown}
      </Streamdown>
    </div>
  );
});
