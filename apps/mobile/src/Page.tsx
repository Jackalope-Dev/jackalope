import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Bar } from './Bar';

/**
 * A screen led by a large title, as iOS lists are. The title scrolls with the page; once
 * it passes under the navigation bar, the bar takes on its material and shows the title
 * small in the middle. `accessory` sits beside the large title, `actions` in the bar.
 */
export function Page({
  title,
  subtitle,
  onBack,
  backLabel,
  actions,
  accessory,
  className,
  tabbed,
  children,
}: {
  title: string;
  /** A line under the large title, such as what needs you. */
  subtitle?: ReactNode;
  onBack?: () => void;
  backLabel?: string;
  actions?: ReactNode;
  accessory?: ReactNode;
  className?: string;
  /** The tab bar shows below, so the page keeps clear of it. */
  tabbed?: boolean;
  children: ReactNode;
}) {
  const heading = useRef<HTMLDivElement>(null);
  const [collapsed, setCollapsed] = useState(false);
  useEffect(() => {
    const element = heading.current;
    if (!element || typeof IntersectionObserver === 'undefined') return;
    const bar = element.closest('.mobile-screen')?.querySelector('.mobile-bar');
    const covered = Math.round(bar?.getBoundingClientRect().height ?? 0);
    const observer = new IntersectionObserver(([entry]) => setCollapsed(!entry.isIntersecting), {
      rootMargin: `-${covered}px 0px 0px 0px`,
      threshold: 0,
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return (
    <main
      className={['mobile-screen', className].filter(Boolean).join(' ')}
      data-tabbed={tabbed || undefined}
    >
      <Bar title={title} onBack={onBack} backLabel={backLabel} collapsed={collapsed}>
        {actions}
      </Bar>
      <header className="mobile-large-title">
        <div className="mobile-large-title-text">
          <h2 ref={heading}>{title}</h2>
          {subtitle && <p role="status">{subtitle}</p>}
        </div>
        {accessory}
      </header>
      {children}
    </main>
  );
}

/** A titled group of rows, as an inset grouped list section. */
export function Section({
  title,
  count,
  footer,
  tone,
  action,
  children,
}: {
  title?: string;
  count?: number;
  /** A quiet line under the group that explains it. */
  footer?: ReactNode;
  /** Colours the heading: what blocks an agent reads warmer than the rest. */
  tone?: 'asks';
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="mobile-section" data-tone={tone} aria-label={title}>
      {(title || action) && (
        <div className="mobile-section-head">
          {title && (
            <h3>
              {title}
              {count !== undefined && <span className="mobile-section-count">{count}</span>}
            </h3>
          )}
          {action}
        </div>
      )}
      {children}
      {footer && <p className="mobile-section-footer">{footer}</p>}
    </section>
  );
}
