/**
 * Agents sometimes return a whole answer wrapped in a ```markdown fence or indented
 * four spaces, which renders as one code block. Unwrap only those shapes; real code
 * blocks, and fences in other languages, are left as written.
 */
export function normalizeAgentMarkdown(content: string): string {
  return unwrapAgentMarkdown(readableFrontMatter(content));
}

function unwrapAgentMarkdown(content: string): string {
  const trimmed = content.trim();
  const fence = /^(`{3,}|~{3,})[ \t]*(markdown|md)?[ \t]*\r?\n([\s\S]*?)\r?\n\1[ \t]*$/i.exec(
    trimmed,
  );
  if (fence && (fence[2] || looksLikeProse(fence[3]))) {
    // A nested fence of the same length would have ended this one early.
    if (!new RegExp(`^${fence[1]}`, 'm').test(fence[3])) return fence[3];
  }
  const lines = content.split(/\r?\n/);
  const filled = lines.filter((line) => line.trim());
  if (filled.length > 1 && filled.every((line) => /^( {4}|\t)/.test(line))) {
    const indent = Math.min(...filled.map((line) => /^[ \t]*/.exec(line)?.[0].length ?? 0));
    return lines.map((line) => line.slice(Math.min(indent, line.length))).join('\n');
  }
  return content;
}

/** Headings, lists or several sentences: an unlabelled fence around these is prose, not code. */
function looksLikeProse(body: string) {
  const markdown = /^(#{1,6} |[-*] |\d+\. |> )/m.test(body);
  const code = /[;{}]\s*$|^\s*(import|export|const|let|function|def|class|return)\b/m.test(body);
  return markdown && !code;
}

/**
 * Leading `key: value` metadata closed by `---`, as plans begin, otherwise renders as one
 * long heading. It becomes a list with readable labels; the opening `---` is optional
 * because agents sometimes drop it.
 */
function readableFrontMatter(content: string): string {
  // `[^\r\n]` keeps a line's `\r` out of its value, so only `\r?` can match it; letting both
  // try made a long block without a closing `---` backtrack exponentially.
  const match =
    /^\s*(?:---[ \t]*\r?\n)?((?:[A-Za-z][\w-]*:[^\r\n]*\r?\n)+)---[ \t]*(?:\r?\n|$)/.exec(content);
  if (!match) return content;
  const rows = match[1]
    .split(/\r?\n/)
    .map((line) => /^([A-Za-z][\w-]*):\s*(.*)$/.exec(line))
    .filter((row): row is RegExpExecArray => !!row && !!row[2].trim())
    .map(
      ([, key, value]) => `- **${label(key)}:** ${value.trim().replace(/^(["'])(.*)\1$/, '$2')}`,
    );
  const rest = content.slice(match[0].length).replace(/^\s+/, '');
  return rows.length ? `${rows.join('\n')}\n\n${rest}` : rest;
}

/** `recommendedShape` or `shape_reason` as "Recommended shape" or "Shape reason". */
function label(key: string) {
  const words = key
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[_-]+/g, ' ')
    .toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** Emphasis, strikethrough, images and links outside code spans, reduced to their text. */
function plainInline(text: string): string {
  return text
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/<(https?:\/\/[^>\s]+)>/g, '$1')
    .replace(/(\*\*|__|~~)(?=\S)(.+?)(?<=\S)\1/g, '$2')
    .replace(/(^|[\s(])[*_](?=\S)([^*_\n]+?)(?<=\S)[*_](?=[\s).,;:!?]|$)/g, '$1$2');
}

/**
 * Markdown as one line of plain text, for previews, titles and notices that cannot render
 * it: block markers, emphasis, code ticks and link targets go, and the words stay. Fenced
 * code is dropped. Underscores and asterisks inside words, such as `snake_case`, are kept.
 */
export function plainMarkdown(text: string): string {
  return text
    .replace(/^ {0,3}(```|~~~)[\s\S]*?(?:^ {0,3}\1[^\n]*$|(?![\s\S]))/gm, ' ')
    .split(/\r?\n/)
    .map((line) =>
      line
        .replace(/^\s{0,3}#{1,6}\s+/, '')
        .replace(/^\s{0,3}(?:>\s?)+/, '')
        .replace(/^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?/, '')
        .replace(/^\s*(?:[-*_]\s*){3,}$/, '')
        .replace(/(`+)(.+?)\1|((?:(?!`).)+)/g, (match, _ticks, code, rest) =>
          code !== undefined ? code.trim() : rest !== undefined ? plainInline(rest) : match,
        ),
    )
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim();
}
