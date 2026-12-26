import { type DevicesTab, useViewTabStore } from '../../stores/viewTabStore';
import { CloudMachines } from '../computers/CloudMachines';
import { RemoteAccess } from '../settings/RemoteAccess';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceTabs } from '../ui/WorkspaceTabs';
import { RemoteHosts } from './RemoteHosts';
import './devices.css';

const TABS: DevicesTab[] = ['share', 'use', 'cloud'];

/**
 * Every device in one place. The first view pairs a phone with this computer and lists what
 * is paired; using other computers from here and cloud machines for bots and tasks are the
 * views beside it.
 */
export function DevicesPage() {
  const tab = useViewTabStore((state) => state.devices);
  const setTab = useViewTabStore((state) => state.setDevices);
  return (
    <WorkspacePage className="devices-page">
      <WorkspaceHeading title="Devices" />
      <WorkspaceTabs.Root
        value={tab}
        onValueChange={(next) => setTab(TABS.find((item) => item === next) ?? 'share')}
      >
        <WorkspaceTabs.List aria-label="Devices">
          <WorkspaceTabs.Trigger value="share">Let devices use this one</WorkspaceTabs.Trigger>
          <WorkspaceTabs.Trigger value="use">Use other computers</WorkspaceTabs.Trigger>
          <WorkspaceTabs.Trigger value="cloud">Cloud machines</WorkspaceTabs.Trigger>
        </WorkspaceTabs.List>
        <WorkspaceTabs.Content value="share" className="devices-panel">
          <RemoteAccess />
        </WorkspaceTabs.Content>
        <WorkspaceTabs.Content value="use" className="devices-panel">
          <RemoteHosts />
        </WorkspaceTabs.Content>
        <WorkspaceTabs.Content value="cloud" className="devices-panel">
          <CloudMachines />
        </WorkspaceTabs.Content>
      </WorkspaceTabs.Root>
    </WorkspacePage>
  );
}
