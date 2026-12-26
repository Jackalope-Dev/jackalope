---
name: review-checklist
description: Use before calling a change finished or ready for review, to check the actual diff against the request, its tests and what it could break. Also use when asked to self-review or double-check work.
---

# Review checklist

Work through each part on the actual diff (`git diff` against the base branch, plus untracked files), not from memory of what you meant to write.

## The request

1. Restate what was asked in one sentence. Read the diff and confirm every part of that sentence is delivered.
2. List anything in the diff the request did not ask for. Remove it, or say why it is needed.
3. Confirm nothing asked for is left as a stub, a placeholder or a comment promising later work.

## The change

1. Read every changed file in full once, top to bottom, including the lines around each hunk.
2. For each new branch, name the input that reaches it. Remove branches nothing reaches.
3. Check errors: each failure either reaches the person in words they can act on, or is handled where it happens. Nothing is caught and dropped.
4. Check names, comments and documents still describe what the code does now.
5. Remove leftovers: debug output, commented-out code, unused imports, files created while experimenting.

## The tests

1. Run the project's own checks for the files you changed. Report each command and its result.
2. For a bug fix, confirm a test fails without the fix.
3. For new behavior, confirm a test would fail if the behavior were removed.
4. Say plainly what was not run or could not be verified here.

## The risk

1. Name what else calls the code you changed, and whether its behavior changed for them. Search for callers; do not assume.
2. Check saved data, settings and public interfaces still read what older versions wrote.
3. Note anything that deletes, publishes, spends money or cannot be undone.

## Do not

- Do not report a check as passing unless you ran it in this session and read its output.
- Do not fix an unrelated problem you notice on the way. Name it in the report.

## Report

Finish with: what changed, how it was checked, what is unverified, and what the reviewer should look at first.
