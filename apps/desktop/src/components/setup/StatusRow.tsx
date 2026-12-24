import { Badge, CopyButton } from '@jackalope/ui';
import { Check, CircleAlert, CircleDashed, type LucideIcon, Power } from 'lucide-react';
import { Children, type ReactNode } from 'react';
import type { SetupTone } from '../../lib/agent-setup';
import './setup.css';

const TONE: Record<
  SetupTone,
  { variant: 'success' | 'warning' | 'default' | 'outline'; icon: LucideIcon }
> = {
  ready: { variant: 'success', icon: Check },
  attention: { variant: 'warning', icon: CircleAlert },
  missing: { variant: 'outline', icon: CircleDashed },
  off: { variant: 'default', icon: Power },
};

/** One state for one thing being set up, with an icon so the tone is never colour alone. */
export function SetupStatus({ tone, children }: { tone: SetupTone; children: ReactNode }) {
  const { variant, icon } = TONE[tone];
  return (
    <Badge variant={variant} icon={icon} className="setup-status">
      {children}
    </Badge>
  );
}

/**
 * A setup checklist row: what it is, its one state and the one action that moves it on.
 * Rows share a height; anything longer (a command, install output) opens beneath as `children`.
 */
export function StatusRow({
  icon,
  title,
  meta,
  detail,
  status,
  tone,
  action,
  menu,
  children,
  ...props
}: {
  icon?: ReactNode;
  title: ReactNode;
  /** Short facts beside the title, such as the vendor. */
  meta?: ReactNode;
  /** One line under the title; truncated, with the full text as its tooltip. */
  detail?: string;
  status: ReactNode;
  tone: SetupTone;
  action?: ReactNode;
  menu?: ReactNode;
  children?: ReactNode;
  'data-id'?: string;
}) {
  return (
    <li className="setup-row" data-tone={tone} {...props}>
      <div className="setup-row-main">
        {icon && (
          <span className="setup-row-icon" aria-hidden="true">
            {icon}
          </span>
        )}
        <div className="setup-row-text">
          <div className="setup-row-title">
            <strong>{title}</strong>
            {meta && <span className="setup-row-meta">{meta}</span>}
          </div>
          {detail && (
            <p className="setup-row-detail" title={detail}>
              {detail}
            </p>
          )}
        </div>
        <SetupStatus tone={tone}>{status}</SetupStatus>
        <div className="setup-row-action">
          {action}
          {menu}
        </div>
      </div>
      {Children.toArray(children).length > 0 && <div className="setup-row-body">{children}</div>}
    </li>
  );
}

/** The list a page's status rows sit in: one card with a divider between rows. */
export function StatusList({ label, children }: { label: string; children: ReactNode }) {
  return (
    <ul className="setup-list" aria-label={label}>
      {children}
    </ul>
  );
}

/** A shell command to run by hand, with a copy action that reports clipboard failures. */
export function CommandLine({ command, label }: { command: string; label?: string }) {
  return (
    <div className="setup-command">
      {label && <span className="setup-command-label">{label}</span>}
      <code>{command}</code>
      <CopyButton text={command} variant="outline" size="sm" />
    </div>
  );
}
