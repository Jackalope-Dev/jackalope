---
name: release-notes
description: Use when preparing a release, to write notes from the merged work for the people who use the product.
---

# Release notes

Write for someone deciding whether to update and what to try first.

## Gather

1. Find the last release tag with `git describe --tags --abbrev=0`, then list what merged since with `git log --no-merges <tag>..HEAD`.
2. Read the change behind each entry that could matter to a user. A commit subject is a hint, not a description.
3. Leave out refactors, dependency bumps, test changes and anything a user cannot notice.

## Write

1. Group entries as New, Improved and Fixed. Drop a group with nothing in it.
2. One line per entry, starting with what the person can now do or what no longer goes wrong.
3. Use the product's own words for its features, and the same word every time.
4. Call out anything that needs action: a migration, a changed default, a removed option.
5. Do not invent dates, numbers or claims the changes do not support.

## Check

Read the notes against the list of changes once more. Every entry maps to a real change, and no change a user would notice is missing.
