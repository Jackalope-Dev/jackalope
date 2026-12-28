import { SegmentedNav } from '@jackalope/ui';
import type { ActiveTab } from '../../lib/navigation';
import './section-nav.css';

/**
 * Agents tabs that hold more than one page. Each page of a section shows the same
 * segmented row under its heading, so the Agents tab row stays short and every page is
 * one click from its neighbours.
 */
const SECTIONS = {
  tools: {
    label: 'Tools pages',
    items: [
      { id: 'mcps', label: 'Connections' },
      { id: 'mcp-marketplace', label: 'Marketplace' },
      { id: 'connected-apps', label: 'Apps' },
      { id: 'skills', label: 'Skills' },
      { id: 'plugins', label: 'Plugins' },
    ],
  },
  usage: {
    label: 'Usage pages',
    items: [
      { id: 'usage', label: 'Usage' },
      { id: 'routing', label: 'Routing' },
    ],
  },
} as const satisfies Record<
  string,
  { label: string; items: readonly { id: ActiveTab; label: string }[] }
>;

export function SectionNav({
  section,
  value,
  onOpen,
}: {
  section: keyof typeof SECTIONS;
  value: ActiveTab;
  onOpen: (tab: ActiveTab) => void;
}) {
  const { label, items } = SECTIONS[section];
  return (
    <SegmentedNav
      className="section-nav"
      label={label}
      items={items}
      value={value}
      onChange={onOpen}
    />
  );
}
