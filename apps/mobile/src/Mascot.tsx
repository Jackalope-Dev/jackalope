import { EchoMark } from '@jackalope/brand/echo';
import { type Activity, mood } from './mood.ts';

/**
 * The Jackalope head with its echo lines beside the Inbox title, whose mood follows real
 * work: echoes fold while something runs, it tilts toward you when something needs you,
 * and it dims when no computer answers. Nothing here animates without activity behind it.
 */
export function Mascot({ activity }: { activity: Activity }) {
  const current = mood(activity);
  return (
    <span className="mobile-mascot" data-mood={current} aria-hidden="true">
      <EchoMark animated={current === 'working'} />
    </span>
  );
}
