/** One line of a hunk, with the line numbers it has on each side. */
interface DiffLine {
  kind: 'add' | 'del' | 'ctx';
  text: string;
  old?: number;
  new?: number;
}

interface DiffHunk {
  header: string;
  lines: DiffLine[];
}

export interface DiffFile {
  path: string;
  /** The earlier path of a renamed file. */
  from?: string;
  status: 'added' | 'deleted' | 'renamed' | 'modified';
  binary: boolean;
  additions: number;
  deletions: number;
  hunks: DiffHunk[];
}

/** Git quotes a path with unusual characters; the quotes are not part of the name. */
const unquote = (path: string) => (/^".*"$/.test(path) ? path.slice(1, -1) : path);

const withoutPrefix = (path: string) => unquote(path.trim()).replace(/^[ab]\//, '');

/**
 * A unified Git patch as files and hunks. It reads what is there rather than trusting the
 * counts in a hunk header, so a patch cut short by the host's preview limit still shows
 * every line that arrived.
 */
export function parseDiff(patch: string): DiffFile[] {
  const files: DiffFile[] = [];
  let file: DiffFile | undefined;
  let hunk: DiffHunk | undefined;
  let oldLine = 0;
  let newLine = 0;
  for (const line of patch.split(/\r?\n/)) {
    if (line.startsWith('diff --git ')) {
      const paths = /^diff --git (.+) (b\/.+|"b\/.+")$/.exec(line);
      file = {
        path: paths ? withoutPrefix(paths[2]) : line.slice(11),
        status: 'modified',
        binary: false,
        additions: 0,
        deletions: 0,
        hunks: [],
      };
      files.push(file);
      hunk = undefined;
      continue;
    }
    if (!file) continue;
    if (line.startsWith('@@')) {
      const range = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line);
      oldLine = range ? Number(range[1]) : 0;
      newLine = range ? Number(range[2]) : 0;
      hunk = { header: line, lines: [] };
      file.hunks.push(hunk);
      continue;
    }
    if (!hunk) {
      if (line.startsWith('new file mode')) file.status = 'added';
      else if (line.startsWith('deleted file mode')) file.status = 'deleted';
      else if (line.startsWith('rename from ')) {
        file.status = 'renamed';
        file.from = unquote(line.slice(12));
      } else if (line.startsWith('rename to ')) file.path = unquote(line.slice(10));
      else if (line.startsWith('+++ ') && line !== '+++ /dev/null')
        file.path = withoutPrefix(line.slice(4));
      else if (line.startsWith('Binary files ') || line === 'GIT binary patch') file.binary = true;
      continue;
    }
    if (line.startsWith('+')) {
      hunk.lines.push({ kind: 'add', text: line.slice(1), new: newLine++ });
      file.additions++;
    } else if (line.startsWith('-')) {
      hunk.lines.push({ kind: 'del', text: line.slice(1), old: oldLine++ });
      file.deletions++;
    } else if (line.startsWith(' ')) {
      hunk.lines.push({ kind: 'ctx', text: line.slice(1), old: oldLine++, new: newLine++ });
    }
    // "\ No newline at end of file" and the blank line that ends a patch are not content.
  }
  return files;
}

/**
 * The files a review lists, each with its diff when the patch has one. A file the host
 * lists without a patch (a new untracked file, or one past the preview limit) still shows.
 */
export function reviewFiles(listed: string[], patch: string): DiffFile[] {
  const parsed = parseDiff(patch);
  const known = new Set(parsed.map((file) => file.path));
  return [
    ...parsed,
    ...listed
      .filter((path) => !known.has(path))
      .map(
        (path): DiffFile => ({
          path,
          status: 'modified',
          binary: false,
          additions: 0,
          deletions: 0,
          hunks: [],
        }),
      ),
  ];
}

/** "3 files", "+42", "−7" for the summary above the diffs. */
export function diffTotals(files: DiffFile[]) {
  return {
    files: files.length,
    additions: files.reduce((sum, file) => sum + file.additions, 0),
    deletions: files.reduce((sum, file) => sum + file.deletions, 0),
  };
}

/** A path as a name and the folder it is in, so a narrow row can shorten the folder. */
export function splitPath(path: string) {
  const cut = path.lastIndexOf('/');
  return cut < 0
    ? { name: path, folder: '' }
    : { name: path.slice(cut + 1), folder: path.slice(0, cut) };
}
