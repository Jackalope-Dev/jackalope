import type { Runner } from './run-types.ts';

/**
 * The one state an agent shows wherever setup lists it. `installed` is an agent whose CLI
 * was found but whose sign-in Jackalope cannot check ahead of time: work can start, and
 * access is checked then.
 */
export type AgentSetupState =
  | 'ready'
  | 'installed'
  | 'signIn'
  | 'unchecked'
  | 'cliNeeded'
  | 'notInstalled'
  | 'noModels'
  | 'off';

export type SetupTone = 'ready' | 'attention' | 'missing' | 'off';

export function agentSetupState(
  runner: Pick<Runner, 'available' | 'signedIn' | 'signInNeeded' | 'ready' | 'desktopInstalled'>,
  policy: { enabled: boolean; blockedModels: boolean } = { enabled: true, blockedModels: false },
): AgentSetupState {
  if (!runner.available) return runner.desktopInstalled ? 'cliNeeded' : 'notInstalled';
  if (!policy.enabled) return 'off';
  if (policy.blockedModels) return 'noModels';
  if (runner.signedIn) return 'ready';
  if (runner.signInNeeded) return 'signIn';
  return runner.ready ? 'installed' : 'unchecked';
}

export const AGENT_SETUP_STATUS: Record<AgentSetupState, { label: string; tone: SetupTone }> = {
  ready: { label: 'Ready', tone: 'ready' },
  installed: { label: 'Installed', tone: 'ready' },
  signIn: { label: 'Sign in needed', tone: 'attention' },
  unchecked: { label: 'Sign-in not checked', tone: 'attention' },
  cliNeeded: { label: 'CLI needed', tone: 'missing' },
  notInstalled: { label: 'Not installed', tone: 'missing' },
  noModels: { label: 'No models allowed', tone: 'attention' },
  off: { label: 'Turned off', tone: 'off' },
};

/** Whether work can start with the agent as it stands. */
export function agentUsable(state: AgentSetupState) {
  return state === 'ready' || state === 'installed';
}

const ORDER: AgentSetupState[] = [
  'ready',
  'installed',
  'signIn',
  'unchecked',
  'noModels',
  'off',
  'cliNeeded',
  'notInstalled',
];

/** Usable agents first, then the ones a single step fixes, then the ones to install. */
export function compareSetupStates(left: AgentSetupState, right: AgentSetupState) {
  return ORDER.indexOf(left) - ORDER.indexOf(right);
}
