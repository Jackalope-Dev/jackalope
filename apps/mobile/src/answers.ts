import type { PendingUserPrompt } from '@jackalope/contracts/runs';

/** How a question is answered on a phone: which controls it gets and what they send. */
export type QuestionShape =
  | { kind: 'human' }
  | { kind: 'permission'; allow: string; deny: string; more: string[] }
  | { kind: 'confirm'; yes: string; no: string }
  | { kind: 'multi'; options: string[] }
  | { kind: 'choice'; options: string[]; other: boolean }
  | { kind: 'text' };

/** The answers the desktop sends for a confirmation, so agents read the same words. */
const CONFIRM_YES = 'Yes, proceed';
const CONFIRM_NO = 'No, adjust';
export const HUMAN_DONE = 'Done';
export const HUMAN_DECLINED = 'Declined';

/** How long a one-tap answer waits on the phone, with Undo, before it is sent. */
export const UNDO_MS = 4000;

const ALLOWS = /^(allow|approve|accept|grant|yes)\b/i;
const DENIES = /^(deny|reject|decline|block|refuse|no)\b/i;

/**
 * A permission request is a short choice between letting the agent act and refusing, such
 * as "Allow once" and "Deny"; it gets two clear buttons instead of a list to pick from.
 */
export function questionShape(prompt: PendingUserPrompt): QuestionShape {
  if (prompt.humanAction) return { kind: 'human' };
  if (prompt.inputType === 'confirmation')
    return { kind: 'confirm', yes: CONFIRM_YES, no: CONFIRM_NO };
  const options = [...new Set(prompt.options ?? [])];
  if (prompt.inputType === 'text' || !options.length) return { kind: 'text' };
  if (prompt.inputType === 'multiChoice' || prompt.multiSelect) return { kind: 'multi', options };
  const denies = options.filter((option) => DENIES.test(option));
  const allows = options.filter((option) => ALLOWS.test(option));
  if (options.length <= 3 && denies.length === 1 && allows.length === options.length - 1)
    return { kind: 'permission', allow: allows[0], deny: denies[0], more: allows.slice(1) };
  return { kind: 'choice', options, other: prompt.allowOther !== false };
}

/** Several chosen options travel as a JSON list, in the order the question listed them. */
export const multiAnswer = (options: string[], chosen: ReadonlySet<string>) =>
  JSON.stringify(options.filter((option) => chosen.has(option)));

/** The agent receives `Done` or `Declined`, then any note on the next line. */
export function humanAnswer(choice: string, note: string) {
  const trimmed = note.trim();
  return trimmed ? `${choice}\nNote: ${trimmed}` : choice;
}

/** An answer as the person reads it back: a list of choices joined, anything else as sent. */
export function shownAnswer(answer: string | null | undefined) {
  if (!answer) return '';
  if (answer.startsWith('[')) {
    try {
      const values: unknown = JSON.parse(answer);
      if (Array.isArray(values) && values.every((value) => typeof value === 'string'))
        return values.join(', ');
    } catch {
      // Not a list: shown as written.
    }
  }
  return answer;
}

/** Numbered or bulleted instructions as separate steps; one paragraph stays one step. */
export function instructionSteps(instructions: string) {
  const lines = instructions
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  const listed = lines.filter((line) => /^(\d+[.)]|[-*•])\s+/.test(line));
  if (listed.length < 2 || listed.length !== lines.length) return [instructions.trim()];
  return listed.map((line) => line.replace(/^(\d+[.)]|[-*•])\s+/, ''));
}

/** Links a phone may open: web pages only, never another device's settings panes. */
export const opensOnPhone = (url: string | undefined) => !!url && /^https:\/\//i.test(url);
