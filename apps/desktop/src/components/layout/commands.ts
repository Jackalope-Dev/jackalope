import {
  FolderSearch,
  History,
  Inbox,
  Keyboard,
  LifeBuoy,
  type LucideIcon,
  Megaphone,
  MessagesSquare,
  PanelLeftClose,
  Plus,
  Search,
  Settings2,
  SquareTerminal,
} from 'lucide-react';
import {
  openFeedback,
  openHistoryImport,
  openProjectDiscovery,
  openShortcuts,
} from '../../lib/app-events';
import { openCliTerminal } from '../../lib/cli-terminal';
import { DISCORD_URL } from '../../lib/community';
import type { KeybindingId } from '../../lib/keybindings';
import { isTauriEnvironment, openExternalUrl } from '../../lib/native/env';
import { openHelp } from '../../lib/navigation';
import type { Project } from '../../stores/projectStore';

/** What commands act on; Shell provides it. */
export interface CommandContext {
  focusComposer: () => void;
  setSearchOpen: (open: boolean | ((open: boolean) => boolean)) => void;
  openSettings: () => void;
  /** Inbox: what waits on the person, what is running and how each project stands. */
  openInbox: () => void;
  /** Opens the next work waiting on the person, or Inbox when nothing is. */
  openNextNeedsYou: () => void;
  /** Settings, or back to the previous view when Settings is already open. */
  toggleSettings: () => void;
  toggleSidebar: () => void;
  /** The project a local terminal opens in: the focused one, unless working on a remote host. */
  terminalProject?: Project;
}

export interface Command {
  id: KeybindingId | 'inbox' | 'help' | 'feedback' | 'discord' | 'importHistory' | 'findProjects';
  /** The label in command search. */
  label: (ctx: CommandContext) => string;
  icon: LucideIcon;
  keywords: string;
  /** The keyboard shortcut action that runs it. */
  shortcut?: KeybindingId;
  /** Left out of command search (the search itself, sidebar layout). */
  hidden?: boolean;
  available?: (ctx: CommandContext) => boolean;
  run: (ctx: CommandContext) => void | Promise<void>;
  /** What the keyboard shortcut does when it differs from `run`. */
  onShortcut?: (ctx: CommandContext) => void;
}

/** Commands shared by keyboard shortcuts, the tray and window menus, command search and the shortcut sheet. */
export const COMMANDS: readonly Command[] = [
  {
    id: 'search',
    label: () => 'Search and commands',
    icon: Search,
    keywords: '',
    shortcut: 'search',
    hidden: true,
    run: (ctx) => ctx.setSearchOpen(true),
    onShortcut: (ctx) => ctx.setSearchOpen((open) => !open),
  },
  {
    id: 'newWork',
    label: () => 'New work',
    icon: Plus,
    keywords: 'work task conversation capture idea',
    shortcut: 'newWork',
    run: (ctx) => ctx.focusComposer(),
  },
  {
    // Inbox is not a page in the view list, so search finds it here, by what it shows.
    id: 'inbox',
    label: () => 'Open Inbox',
    icon: Inbox,
    keywords:
      'inbox home overview dashboard needs you alerts running live status projects pull requests checks previews usage',
    run: (ctx) => ctx.openInbox(),
  },
  {
    id: 'nextNeedsYou',
    label: () => 'Go to the next work that needs you',
    icon: Inbox,
    keywords: 'next needs you waiting question review attention jump unread',
    shortcut: 'nextNeedsYou',
    run: (ctx) => ctx.openNextNeedsYou(),
  },
  {
    id: 'terminal',
    label: (ctx) => `Open terminal in ${ctx.terminalProject?.name ?? 'project'}`,
    icon: SquareTerminal,
    keywords: 'terminal cli command shell console jackalope',
    shortcut: 'terminal',
    available: (ctx) => Boolean(ctx.terminalProject),
    run: async (ctx) => {
      if (ctx.terminalProject) await openCliTerminal(ctx.terminalProject.path);
    },
  },
  {
    id: 'settings',
    label: () => 'Settings & Preferences',
    icon: Settings2,
    keywords: 'settings preferences options configuration project',
    shortcut: 'settings',
    run: (ctx) => ctx.openSettings(),
    onShortcut: (ctx) => ctx.toggleSettings(),
  },
  {
    id: 'sidebar',
    label: () => 'Collapse or expand sidebar',
    icon: PanelLeftClose,
    keywords: '',
    shortcut: 'sidebar',
    hidden: true,
    run: (ctx) => ctx.toggleSidebar(),
  },
  {
    id: 'findProjects',
    label: () => 'Find projects on this computer',
    icon: FolderSearch,
    keywords: 'find detect discover add projects repositories repos folders git',
    available: () => isTauriEnvironment(),
    run: () => openProjectDiscovery(),
  },
  {
    id: 'importHistory',
    label: () => 'Import Claude and Codex history',
    icon: History,
    keywords: 'import claude code codex history conversations sessions transcripts migrate',
    available: () => isTauriEnvironment(),
    run: () => openHistoryImport(),
  },
  {
    id: 'shortcuts',
    label: () => 'Keyboard shortcuts',
    icon: Keyboard,
    keywords: 'keyboard shortcuts keys hotkeys keybindings',
    shortcut: 'shortcuts',
    run: () => {
      requestAnimationFrame(openShortcuts);
    },
  },
  {
    id: 'help',
    label: () => 'Help & Knowledgebase',
    icon: LifeBuoy,
    keywords: 'help docs documentation knowledgebase faq troubleshooting guides',
    run: () => openHelp(),
  },
  {
    id: 'feedback',
    label: () => 'Send feedback',
    icon: Megaphone,
    keywords: 'feedback bug report idea suggestion contact',
    run: () => openFeedback(),
  },
  {
    id: 'discord',
    label: () => 'Join the Discord',
    icon: MessagesSquare,
    keywords: 'discord community chat support help questions',
    run: () => void openExternalUrl(DISCORD_URL),
  },
];

export function findCommand(id: string) {
  return COMMANDS.find((command) => command.id === id);
}

/** Commands search offers for `query` (lowercase); everything when it is empty. */
export function matchingCommands(ctx: CommandContext, query: string) {
  return COMMANDS.filter(
    (command) =>
      !command.hidden &&
      (command.available?.(ctx) ?? true) &&
      `${command.label(ctx)} ${command.keywords}`.toLowerCase().includes(query),
  );
}
