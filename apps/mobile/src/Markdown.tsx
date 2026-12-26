import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

/** Text an agent or the person wrote. Images are named, not loaded; only https links open. */
export function Markdown({ children }: { children: string }) {
  return (
    <div className="task-markdown mobile-markdown">
      <ReactMarkdown
        skipHtml
        remarkPlugins={[remarkGfm]}
        components={{
          img: ({ alt }) => <span>{alt || 'Image'}</span>,
          a: ({ href, children: label }) => (
            <a
              href={href?.startsWith('https://') ? href : undefined}
              target="_blank"
              rel="noreferrer"
            >
              {label}
            </a>
          ),
        }}
      >
        {children}
      </ReactMarkdown>
    </div>
  );
}
