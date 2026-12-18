---
title: "Multiple GitHub Accounts for Coding Agents Without Mix-Ups"
description: "Set up multiple GitHub accounts for coding agents with separate SSH keys, Git identities, and GitHub CLI profiles, then verify each project."
author: "caden-sumner"
date: 2026-12-18
slug: "multiple-github-accounts-for-coding-agents"
tags: ["GitHub", "Coding Agents", "Git", "SSH"]
image: "https://app.lopebase.com/api/content/images/317071b1-3ad9-437b-8af4-7315ae632e52/cover-731fc5084db92470.png"
image_alt: "Multiple GitHub Accounts for Coding Agents Without Mix-Ups"
image_kind: "title_card"
faq: [{"q":"Does changing Git's user.email switch GitHub accounts?","a":"No. It changes commit metadata. SSH and GitHub CLI select their accounts separately."},{"q":"Can two coding agents use different GitHub accounts simultaneously?","a":"Yes. Use the correct SSH alias per repository and a separate GHCONFIGDIR per account. Verify both sessions before allowing writes."},{"q":"Do Git worktrees get separate GitHub identities automatically?","a":"No. Linked worktrees share repository configuration by default. Git's worktree-specific configuration can separate commit settings, but doesn't select a GitHub CLI account. The Git worktrees guide for coding agents covers task-directory setup."},{"q":"Does this prevent an agent from accessing my other account?","a":"No. This selects the intended account. It doesn't block access to other credentials the agent can read."}]
---

Give each repository an explicit GitHub identity before you let an agent push or call the GitHub API. Configure Git transport, commit authorship, and GitHub CLI authentication separately. Passing one check doesn't establish the other two.

For concurrent work and personal projects, use SSH host aliases for Git and separate GitHub CLI configuration directories for agent sessions. The setup below keeps account selection out of a shared switch. For secret storage and revocation, use the separate [coding agent credential management checklist](https://jackalope.dev/blog/coding-agent-credential-management-checklist/).

## Define the account each project must use

![Separate work and personal project lanes, each with its own Git transport, commit identity, and GitHub API identity.](https://app.lopebase.com/api/content/images/317071b1-3ad9-437b-8af4-7315ae632e52/0-a537a885553a0da4.png)

Write down the expected values before changing configuration. Here's an example contract for a work repository. Replace every sample value with your own.

```text
Project directory: ~/src/work/widget
GitHub repository: example-company/widget
SSH host alias: github-work
Expected SSH username: alex-work
Commit email: your work account's associated email
GitHub CLI directory: ~/.config/gh-work
Expected API username: alex-work
```

Keep a corresponding contract for personal projects. Use `github-personal`, `~/.config/gh-personal`, and your personal GitHub username.

The distinctions matter. [Git commit names and email addresses don't authenticate you](https://git-scm.com/docs/git-config). SSH keys select the GitHub account used for SSH access. GitHub CLI has its own authentication configuration. An agent's provider login is another account entirely, so don't use its work or personal label as proof of GitHub identity.

Treat the contract as your acceptance test. A repository is ready when its remote, effective commit identity, SSH greeting, and API username all match the intended account.

## Route Git operations through the correct SSH key

Use a different SSH key for each GitHub account, with each public key registered to its corresponding account. [GitHub's multiple-account documentation](https://docs.github.com/en/account-and-profile/how-tos/account-management/managing-multiple-accounts) describes separate keys and SSH host aliases.

Add entries like these to `~/.ssh/config`, with paths pointing to your existing private keys.

```sshconfig
Host github-work
    HostName github.com
    User git
    IdentityFile ~/.ssh/id_ed25519_work
    IdentitiesOnly yes

Host github-personal
    HostName github.com
    User git
    IdentityFile ~/.ssh/id_ed25519_personal
    IdentitiesOnly yes
```

`IdentitiesOnly yes` prevents SSH from offering unrelated keys just because they're loaded in the SSH agent. Check that other matching SSH configuration blocks don't add unintended identity files.

In the work repository, set its remote to the work alias.

```bash
cd ~/src/work/widget
git remote set-url origin git@github-work:example-company/widget.git
git remote -v
```

For a personal repository, use the personal alias and its actual owner and repository name. Inspect both fetch and push URLs. If you've configured a separate push URL, update that too.

Test the aliases independently.

```bash
ssh -T git@github-work
ssh -T git@github-personal
```

Read the username in each greeting. GitHub's [SSH connection test](https://docs.github.com/en/authentication/connecting-to-github-with-ssh/testing-your-ssh-connection) returns exit status `1` even after successful authentication because GitHub doesn't provide shell access. Don't turn this test into a simple zero-exit-code gate. On the first connection, verify the host fingerprint before accepting it.

## Set commit authorship inside each repository

For an initial setup, repository-local identity is easier to inspect than directory-based rules. Run this inside the work repository with your actual name and account-associated email.

```bash
git config --local user.name "Alex Example"
git config --local user.email "alex@example.com"
git config --show-origin --get user.email
```

Repeat in personal repositories with your personal identity. Git's configuration documentation explains repository-local settings and their precedence. Avoid repeatedly changing global `user.email` while agents are running.

GitHub uses the commit email address to associate commits with an account. Choose an email connected to the intended account, or copy that account's GitHub-provided `noreply` address from its email settings. See GitHub's [commit email explanation](https://docs.github.com/en/account-and-profile/concepts/email-addresses).

Check the effective identity from the agent's actual session later. A correct repository setting isn't sufficient evidence if the launch environment supplies different author or committer values.

## Give concurrent agents separate GitHub CLI profiles

Keep GitHub CLI account selection separate from SSH routing. An SSH alias determines which key Git uses; it doesn't select the account behind `gh api`.

For concurrent sessions, use separate `GH_CONFIG_DIR` values. The [GitHub CLI environment documentation](https://cli.github.com/manual/gh_help_environment) defines this directory and the important override rules. `GH_TOKEN` and `GITHUB_TOKEN` take precedence over stored credentials. For this stored-login setup, remove those overrides from each session.

In a work terminal, run the following Bash-compatible commands. They also work in Git Bash.

```bash
unset GH_TOKEN GITHUB_TOKEN
export GH_CONFIG_DIR="$HOME/.config/gh-work"
export GH_HOST=github.com
export GH_REPO=example-company/widget

gh auth login --hostname github.com --git-protocol ssh --web --skip-ssh-key
```

Confirm the browser authorization uses your work account. The documented [`gh auth login` options](https://cli.github.com/manual/gh_auth_login) let you select SSH and skip key generation or upload because you've already configured your keys.

In a separate personal terminal, repeat with `gh-personal` and the personal repository. Sign in with your personal account. Launch each coding agent from its corresponding configured terminal. On later launches, restore that session's environment and verify its identity; you don't need to repeat login unless authentication requires it.

`GH_HOST` supplies the API hostname when it can't be inferred from context. `GH_REPO` selects the named repository for commands that otherwise use the local repository. Update it whenever you change projects, or start a fresh project terminal.

Avoid using [`gh auth switch`](https://cli.github.com/manual/gh_auth_switch) as a concurrent account router. It changes the active account in the selected authentication configuration. Two sessions sharing that configuration can therefore affect each other's later commands. Separate directories add launch setup, but remove that shared active-account switch from your workflow.

## Keep project account selection distinct from GitHub access

In Jackalope, choose the agent and work or personal account for each project before starting tasks. For example, assign your work agent account to `widget` and your personal agent account to a side project. The [agents and accounts guide](https://jackalope.dev/knowledge/multi-account-and-agents/) covers those project choices.

Each task gets its own Git worktree. Make your first task a read-only identity check, with the account contract above in its brief. Ask it to report the remote, effective author and committer identities, SSH greeting, and API username using the commands in the next section. Don't authorize commits, pushes, or pull requests during this check.

For the work task's GitHub CLI check, have the agent run this block in its actual task environment after you've completed the work login.

```bash
unset GH_TOKEN GITHUB_TOKEN
export GH_CONFIG_DIR="$HOME/.config/gh-work"
export GH_HOST=github.com
export GH_REPO=example-company/widget
gh api --hostname github.com user --jq .login
```

These exports apply to that shell and its child processes. If later task commands run in a fresh shell, repeat the environment setup there. Don't assume a desktop-launched task inherited settings from an unrelated terminal.

If the SSH greeting says `alex-work` but the API username is personal, stop and fix the task's GitHub CLI environment. Changing the project's agent account won't fix that mismatch. Keep the identity-check output with the task's review evidence so you can compare it with the expected account contract.

## Verify both accounts before allowing writes

Start with a read-only check in each agent session. Ask the agent to report the expected account contract, run these commands, and stop if anything disagrees.

```bash
git remote -v
git var GIT_AUTHOR_IDENT
git var GIT_COMMITTER_IDENT
gh api --hostname github.com user --jq .login
git ls-remote origin HEAD
```

The [`git var` commands](https://git-scm.com/docs/git-var) report effective author and committer identities. The [`gh api` documentation](https://cli.github.com/manual/gh_api) lists `--hostname` as the hostname flag; the command above queries the authenticated user. [`git ls-remote`](https://git-scm.com/docs/git-ls-remote) checks remote reference access without pushing changes. Read access alone doesn't prove write permission or the intended account, especially for public repositories, so keep the separate SSH greeting check.

Run the work check, run the personal check, then repeat the work check while both sessions remain open. This tests the failure you're trying to prevent, where preparing one account changes the other session's behavior.

Put the expected repository and usernames in your project instructions, followed by a direct rule.

```text
Before committing, pushing, or creating a pull request, check the
remote, commit identity, SSH account, and GitHub API account against
this project's expected values. If anything differs, stop and report
the mismatch. Don't change global Git or authentication settings.
```

The guide to [AGENTS.md and CLAUDE.md project instructions](https://jackalope.dev/blog/agents-md-claude-md-project-instructions/) covers where to put that rule. Keep running the checks; an instruction isn't an authentication control.

## FAQ

### Does changing Git's user.email switch GitHub accounts?

No. It changes commit metadata. SSH and GitHub CLI select their accounts separately.

### Can two coding agents use different GitHub accounts simultaneously?

Yes. Use the correct SSH alias per repository and a separate `GH_CONFIG_DIR` per account. Verify both sessions before allowing writes.

### Do Git worktrees get separate GitHub identities automatically?

No. Linked worktrees share repository configuration by default. [Git's worktree-specific configuration](https://git-scm.com/docs/git-worktree) can separate commit settings, but doesn't select a GitHub CLI account. The [Git worktrees guide for coding agents](https://jackalope.dev/blog/git-worktrees-for-ai-coding-agents/) covers task-directory setup.

### Does this prevent an agent from accessing my other account?

No. This selects the intended account. It doesn't block access to other credentials the agent can read.
