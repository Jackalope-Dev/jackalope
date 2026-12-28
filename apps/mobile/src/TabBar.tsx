import { FolderClosed, Inbox, Settings } from 'lucide-react';

export type Tab = 'inbox' | 'projects' | 'settings';

const TABS = [
  { id: 'inbox', label: 'Inbox', icon: Inbox },
  { id: 'projects', label: 'Projects', icon: FolderClosed },
  { id: 'settings', label: 'Settings', icon: Settings },
] as const;

/**
 * The app's sections along the bottom edge, as the desktop sidebar leads with Inbox, then
 * projects, then Settings. Inbox carries a badge while work waits on the person. Choosing
 * the open section again returns it to its first screen.
 */
export function TabBar({
  tab,
  badge,
  onChange,
}: {
  tab: Tab;
  /** Work that needs the person, shown on Inbox. */
  badge: number;
  onChange: (tab: Tab) => void;
}) {
  return (
    <nav className="mobile-tabbar" aria-label="Sections">
      {TABS.map(({ id, label, icon: Icon }) => (
        <button
          key={id}
          type="button"
          className="mobile-tab"
          aria-current={tab === id ? 'page' : undefined}
          aria-label={id === 'inbox' && badge ? `${label}, ${badge} need you` : label}
          onClick={() => onChange(id)}
        >
          <span className="mobile-tab-icon">
            <Icon size={24} strokeWidth={tab === id ? 2.2 : 1.8} aria-hidden="true" />
            {id === 'inbox' && badge > 0 && (
              <span className="mobile-tab-badge" aria-hidden="true">
                {badge > 99 ? '99+' : badge}
              </span>
            )}
          </span>
          <span className="mobile-tab-label">{label}</span>
        </button>
      ))}
    </nav>
  );
}
