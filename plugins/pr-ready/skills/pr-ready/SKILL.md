---
name: pr-ready
description: Use when a branch is about to be pushed, opened as a pull request or merged, to run the project's checks, read the whole diff, and write the commit message and pull request description. Use it for requests such as "get this ready to merge" or "open a PR".
---

# PR ready

A pull request is ready when a reviewer can understand it, trust its checks and merge it without asking a question you could have answered.

## 1. Know what is in the branch

1. Find the base branch (the remote's default unless the project says otherwise) and update your view of it with `git fetch`.
2. List what the branch adds: `git log --oneline <base>..HEAD`, `git diff --stat <base>...HEAD` and `git status --short`.
3. Stop and ask if the branch holds unrelated work, files you did not change, or uncommitted changes you cannot explain.

## 2. Run the checks

1. Find the project's own commands in its contributor guide, `package.json` scripts, `Makefile`, `justfile` or CI workflow. Run what CI runs: formatter, linter, type check, tests, build.
2. Run them on the final state of the branch, after the last edit. Report each command and its result.
3. Fix failures your change caused. For a failure that was already there, show that it fails on the base branch too, and leave it alone.

## 3. Read the diff as the reviewer will

Read `git diff <base>...HEAD` from top to bottom and remove what should not ship:

- debug output, commented-out code, leftover `TODO` notes about this work;
- unrelated formatting changes and renamed things nobody asked for;
- secrets, tokens, personal paths, machine names and local configuration;
- generated or build output that the project does not commit, and lockfile changes with no dependency change behind them.

Check that new behavior has a test, changed behavior has its test updated, and documentation that describes the changed behavior is updated in the same branch.

## 4. Commit message

1. Follow the style of the project's recent history (`git log -15 --format=%s`): its prefix convention, tense and length.
2. Subject: what the change does for the code's users, in the imperative, about 70 characters or fewer.
3. Body, when the subject is not enough: why the change was needed and anything surprising about how it was done. Not a list of files.
4. Add only trailers the project asks for.

## 5. Pull request description

Write it for someone who has not seen the conversation:

- **What and why**: the problem, then the change, in two or three sentences.
- **How to check it**: the commands you ran with their results, and steps to see the behavior by hand.
- **Risk**: what could break, anything that touches saved data or public interfaces, and how to undo it.
- **Not included**: follow-up work you left out on purpose, and anything you could not verify.

Add screenshots for a change someone can see. Link the issue it closes.

## Do not

- Do not push to the default branch, merge, force-push or rewrite published history unless the person asked for that action.
- Do not skip hooks or checks with flags such as `--no-verify`.
- Do not claim a check passed that you did not run on the final commit.
- Do not open the pull request when a check you caused is failing; say what fails instead.
