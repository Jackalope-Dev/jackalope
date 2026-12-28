import { Button, DropdownMenu as Menu, SegmentedNav, type SegmentItem } from '@jackalope/ui';
import { ChevronDown } from 'lucide-react';
import './workspace-layout.css';

/**
 * Peer views of one workspace area, as a segmented control aligned with the page gutter.
 * Views used now and then sit under "More" beside it, so the row stays short.
 */
export function WorkspaceSubnavigation<T extends string>({
  label,
  items,
  more = [],
  value,
  onChange,
}: {
  label: string;
  items: readonly SegmentItem<T>[];
  more?: readonly { id: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div className="workspace-subnavigation">
      <SegmentedNav label={label} items={items} value={value} onChange={onChange} />
      {more.length > 0 && (
        <Menu.Root>
          <Menu.Trigger asChild>
            <Button variant="ghost" size="sm" aria-label={`More ${label.toLowerCase()}`}>
              More
              <ChevronDown size={14} aria-hidden="true" />
            </Button>
          </Menu.Trigger>
          <Menu.Portal>
            <Menu.Content className="workspace-menu" align="start" sideOffset={6}>
              {more.map((item) => (
                <Menu.Item
                  key={item.id}
                  className="workspace-menu-item"
                  onSelect={() => onChange(item.id)}
                >
                  {item.label}
                </Menu.Item>
              ))}
            </Menu.Content>
          </Menu.Portal>
        </Menu.Root>
      )}
    </div>
  );
}
