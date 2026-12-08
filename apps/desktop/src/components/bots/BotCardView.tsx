import { Button, DropdownMenu as Menu, Textarea } from '@jackalope/ui';
import {
  CircleHelp,
  ExternalLink,
  FileText,
  Lightbulb,
  ListChecks,
  MessageSquareText,
  Newspaper,
} from 'lucide-react';
import { lazy, Suspense, useState } from 'react';
import { answerCard, type BotCard, dismissCard } from '../../lib/bot-hub';
import { plainMarkdown } from '../../lib/markdown-normalize';
import { openExternalUrl } from '../../lib/native/env';
import { OptionsMenu } from '../ui/OptionsMenu';
import './bot-card.css';
import { describeError } from '@jackalope/contracts/errors';
import { ActionError } from '../ui/ActionError';

const TaskMarkdown = lazy(() => import('../tasks/TaskMarkdown'));

const KIND_ICONS = {
  decision: ListChecks,
  input: CircleHelp,
  action: Lightbulb,
  sources: FileText,
  update: Newspaper,
} as const;

/**
 * A card's Markdown body, rendered like agent replies with links opening in the browser.
 * The raw text shows while the renderer loads.
 */
export function BotCardBody({ text }: { text: string }) {
  return (
    <div className="bot-card-body">
      <Suspense fallback={<p className="bot-card-body-raw">{text}</p>}>
        <TaskMarkdown
          content={text}
          active={false}
          onOpenLink={(url) => void openExternalUrl(url)}
        />
      </Suspense>
    </div>
  );
}

/** A card a bot presented: its context, sources and the choices that answer it. */
export function BotCardView({
  card,
  onOpenConversation,
}: {
  card: BotCard;
  onOpenConversation?: (sessionId: string) => void;
}) {
  const [text, setText] = useState('');
  const [busy, setBusy] = useState<number | 'text' | 'dismiss' | null>(null);
  const [error, setError] = useState('');
  const KindIcon = KIND_ICONS[card.kind] ?? KIND_ICONS.update;
  const open = card.status === 'open';
  const title = plainMarkdown(card.title);
  const act = async (key: number | 'text' | 'dismiss', action: () => Promise<void>) => {
    setBusy(key);
    setError('');
    try {
      await action();
      if (key === 'text') setText('');
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(null);
    }
  };
  return (
    <article className="bot-card" data-kind={card.kind} data-status={card.status}>
      <header className="bot-card-header">
        <KindIcon size={16} aria-hidden="true" />
        <strong>{title}</strong>
      </header>
      {card.body && <BotCardBody text={card.body} />}
      {card.sources.length > 0 && (
        <ul className="bot-card-sources" aria-label="Sources">
          {card.sources.map((source) => (
            <li key={`${source.title}:${source.url ?? source.path}`}>
              {source.url ? (
                <button
                  type="button"
                  className="bot-card-source"
                  onClick={() => void openExternalUrl(source.url ?? '')}
                >
                  <ExternalLink size={14} aria-hidden="true" />
                  {source.title}
                </button>
              ) : (
                <span className="bot-card-source">
                  <FileText size={14} aria-hidden="true" />
                  {source.title}
                  <code>{source.path}</code>
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {open && card.options.length > 0 && (
        <div className="bot-card-options">
          {card.options.map((option, index) => (
            <Button
              key={option.label}
              variant="outline"
              title={option.reply}
              disabled={busy !== null}
              loading={busy === index}
              loadingLabel="Sending…"
              onClick={() => void act(index, () => answerCard(card.id, index))}
            >
              {option.label}
            </Button>
          ))}
        </div>
      )}
      {open && card.allowText && (
        <form
          className="bot-card-reply"
          onSubmit={(event) => {
            event.preventDefault();
            if (text.trim()) void act('text', () => answerCard(card.id, undefined, text));
          }}
        >
          <Textarea
            aria-label={`Answer ${card.botName}`}
            rows={2}
            maxLength={4000}
            value={text}
            placeholder="Write an answer…"
            onChange={(event) => setText(event.target.value)}
          />
          <Button
            type="submit"
            disabled={!text.trim() || busy !== null}
            loading={busy === 'text'}
            loadingLabel="Sending…"
          >
            Send answer
          </Button>
        </form>
      )}
      <ActionError error={error} />
      <footer className="bot-card-footer">
        {card.status === 'answered' && (
          <span>
            <MessageSquareText size={14} aria-hidden="true" />
            You answered: {card.answer}
          </span>
        )}
        {card.status === 'dismissed' && <span>Dismissed</span>}
        {onOpenConversation ? (
          <OptionsMenu label={`${title} options`} disabled={busy !== null}>
            <Menu.Item
              className="workspace-menu-item"
              onSelect={() => onOpenConversation(card.sessionId)}
            >
              Open conversation
            </Menu.Item>
            {open && (
              <Menu.Item
                className="workspace-menu-item"
                onSelect={() => void act('dismiss', () => dismissCard(card.id))}
              >
                Dismiss
              </Menu.Item>
            )}
          </OptionsMenu>
        ) : (
          open && (
            <Button
              variant="ghost"
              disabled={busy !== null}
              loading={busy === 'dismiss'}
              loadingLabel="Dismissing…"
              onClick={() => void act('dismiss', () => dismissCard(card.id))}
            >
              Dismiss
            </Button>
          )
        )}
      </footer>
    </article>
  );
}
