import { DiscordIcon, GitHubIcon } from '@jackalope/ui';
import type { ReactNode } from 'react';
import { studioProducts } from './authors';
import { BrandMark } from './BrandMark';
import { DISCORD_URL, GITHUB_URL } from './community';
import './footer.css';

const groups: Array<{ title: string; links: Array<[string, string, ReactNode?]> }> = [
  {
    title: 'Product',
    links: [
      ['Download Jackalope', '/download/'],
      ['Pricing', '/pricing/'],
      ['App tour', '/tour/'],
      ['Compare workflows', '/compare/'],
      ['Parallel agents', '/parallel-coding-agents/'],
      ['Git worktrees', '/git-worktrees-for-ai-agents/'],
      ['Project context', '/features/project-context-for-coding-agents/'],
      ['Browser automation', '/features/browser-automation-for-coding-agents/'],
      ['Recurring tasks', '/features/recurring-coding-agent-tasks/'],
    ],
  },
  {
    title: 'Resources',
    links: [
      ['Knowledgebase', '/knowledge/'],
      ['Run agents together', '/guides/run-codex-and-claude-code-in-parallel/'],
      ['Claude Code and Codex on Windows', '/guides/run-claude-code-and-codex-on-windows/'],
      ['Coding agents on Linux', '/guides/run-coding-agents-side-by-side-on-linux/'],
      ['Same task, two agents', '/guides/compare-claude-code-and-codex-on-the-same-task/'],
      ['Review AI-generated code', '/blog/review-ai-generated-code-checklist/'],
      ['AGENTS.md vs CLAUDE.md', '/blog/agents-md-claude-md-project-instructions/'],
      ['Field notes', '/blog/'],
      ['Changelog', '/changelog/'],
      ['Roadmap', '/roadmap/'],
      ['Benchmarks & methodology', '/benchmarks/'],
    ],
  },
  {
    title: 'Agents',
    links: [
      ['Supported agents', '/agents/'],
      ['Codex', '/agents/codex/'],
      ['Claude Code', '/agents/claude-code/'],
      ['Grok', '/agents/grok/'],
      ['OpenCode', '/agents/opencode/'],
      ['Kimi Code', '/agents/kimi-code/'],
      ['Gemini CLI', '/agents/gemini-cli/'],
    ],
  },
  {
    title: 'Connect',
    links: [
      ['Your account', '/access/'],
      ['Questions', '/#questions'],
      ['Join our Discord', DISCORD_URL, <DiscordIcon key="discord" />],
      ['GitHub', GITHUB_URL, <GitHubIcon key="github" />],
      ['Follow on X', 'https://x.com/JackalopeDotDev'],
      ['Join us on Reddit', 'https://www.reddit.com/r/JackalopeDev/'],
    ],
  },
];

export function Footer({ home, path }: { home: boolean; path: string }) {
  return (
    <footer className={`site-footer ${home ? 'landing-footer' : 'page-width'}`}>
      {!home && (
        <a href="/" className="wordmark" aria-label="Jackalope home">
          <BrandMark />
          Jackalope
        </a>
      )}
      <nav className="footer-navigation" aria-label="Footer navigation">
        {groups.map((group) => (
          <div className="footer-group" key={group.title}>
            <h2>{group.title}</h2>
            <ul>
              {group.links.map(([label, href, icon]) => (
                <li key={href}>
                  <a
                    href={href}
                    aria-current={href === path ? 'page' : undefined}
                    rel={href === 'https://x.com/JackalopeDotDev' ? 'me' : undefined}
                  >
                    {icon}
                    {label}
                  </a>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </nav>
      <div className="footer-bottom">
        <p>
          A product of <a href="https://jackalope.digital">Jackalope Digital LLC</a>. Also by the
          studio:{' '}
          {studioProducts.map((product, index) => (
            <span key={product.url}>
              {index > 0 && ', '}
              <a href={product.url}>{product.name}</a>
            </span>
          ))}
          .
        </p>
        <nav className="footer-legal" aria-label="Legal and site information">
          <a href="/privacy/" aria-current={path === '/privacy/' ? 'page' : undefined}>
            Privacy
          </a>
          <a href="/terms/" aria-current={path === '/terms/' ? 'page' : undefined}>
            Terms
          </a>
          <a href="/sitemap.xml">Sitemap</a>
          <a href="/licenses/dependencies.txt">Licenses</a>
        </nav>
      </div>
    </footer>
  );
}
