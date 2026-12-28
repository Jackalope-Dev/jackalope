import { ChevronLeft } from 'lucide-react';
import type { ReactNode } from 'react';
import { ProviderMark } from '../../desktop/src/components/agents/ProviderMark';
import { agentProvider } from '../../desktop/src/lib/agent-provider';
import '../../desktop/src/components/agents/agent-avatar.css';

/**
 * A screen's navigation bar: Back with the name of where it leads, the title in the middle
 * with an optional second line, then the screen's actions. Under a large title it starts
 * clear and shows its own title, material and hairline only once that title scrolls away
 * (`collapsed`); other screens keep it collapsed.
 */
export function Bar({
  title,
  subtitle,
  onBack,
  backLabel = 'Back',
  leading,
  collapsed = true,
  children,
}: {
  title: string;
  subtitle?: ReactNode;
  onBack?: () => void;
  /** Where Back leads, shown beside its chevron. */
  backLabel?: string;
  /** Replaces Back, as Cancel does on a form that slides up. */
  leading?: ReactNode;
  collapsed?: boolean;
  children?: ReactNode;
}) {
  return (
    <header className="mobile-bar" data-collapsed={collapsed || undefined}>
      <div className="mobile-bar-side">
        {leading ??
          (onBack && (
            <button
              type="button"
              className="mobile-back"
              aria-label={`Back to ${backLabel}`}
              onClick={onBack}
            >
              <ChevronLeft size={26} strokeWidth={2.4} aria-hidden="true" />
              {/* As on iOS, a label too long for the corner reads as plain Back. */}
              <span className="mobile-back-label">{backLabel.length > 9 ? 'Back' : backLabel}</span>
            </button>
          ))}
      </div>
      <div className="mobile-bar-title" aria-hidden={!collapsed || undefined}>
        <h1>{title}</h1>
        {subtitle && <span className="mobile-bar-subtitle">{subtitle}</span>}
      </div>
      <div className="mobile-bar-side mobile-bar-actions">{children}</div>
    </header>
  );
}

/** A text action in a navigation bar, such as Cancel or Start. */
export function BarButton({
  children,
  strong,
  disabled,
  type = 'button',
  form,
  onClick,
}: {
  children: ReactNode;
  /** The bar's confirming action, set in the bolder weight. */
  strong?: boolean;
  disabled?: boolean;
  type?: 'button' | 'submit';
  form?: string;
  onClick?: () => void;
}) {
  return (
    <button
      type={type}
      form={form}
      className="mobile-bar-button"
      data-strong={strong || undefined}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

/** The provider mark of the agent working on a task, matching the desktop sidebar. */
export function Avatar({ agent, working }: { agent?: string; working?: boolean }) {
  return (
    <span
      className="agent-avatar"
      data-size="xs"
      data-state={working ? 'working' : 'idle'}
      aria-hidden="true"
    >
      <ProviderMark provider={agentProvider(agent)} size={16} />
    </span>
  );
}

/** The bare provider mark, small enough to sit in a row's trailing note. */
export function AgentMark({ agent }: { agent: string }) {
  return (
    <span className="mobile-agent-mark" aria-hidden="true">
      <ProviderMark provider={agentProvider(agent)} size={14} />
    </span>
  );
}
