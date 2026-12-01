# Contributing to Mind-Games

Thanks for helping build Mindball and future EEG-controlled mini-games.

## Project phases

- **Phase 1:** Build and test the core Mindball game.
- **Phase 2:** Design and build EEG-controlled mini-games in small teams.

Coordinate with your subgroup before taking on a task. The current setup and project status are in the [README](README.md).

## Before you start

Install:

- [Git](https://git-scm.com/downloads)
- [Python 3.13.18](https://www.python.org/downloads/release/python-31318/)
- [Visual Studio Code](https://code.visualstudio.com/download)

This repository is currently a scaffold: it has no dependency list or runnable game entry point yet. Check the README and existing files before assuming setup or run commands.

## Development workflow

### Set your commit name and email

Git records a name and email on each commit; these identify your commits but do not sign you in to GitHub. Use a name you want shown on your commits and an email verified on GitHub (or your GitHub-provided noreply address):

```sh
git config --global user.name "Your Name"
git config --global user.email "you@example.com"
```

Check the values with `git config --global --get user.name` and `git config --global --get user.email`. `--global` applies to all your repositories; omit it to configure only this repository. See GitHub's guides for [setting your Git username](https://docs.github.com/en/get-started/git-basics/setting-your-username-in-git) and [setting your commit email](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address).

### Sign in to GitHub

Install the [GitHub CLI](https://cli.github.com/) and run `gh auth login`. Choose GitHub.com, HTTPS, and browser sign-in; sign in on GitHub with your username or email and complete any 2FA prompt. If Git Credential Manager opens the browser during a Git operation, follow that prompt instead. Never put your GitHub password or a token in `git config` or a Git command. See the [`gh auth login` guide](https://cli.github.com/manual/gh_auth_login).

### Pull the latest changes

`git pull` downloads changes from GitHub and updates your current branch. Before starting new work, update `main`:

```sh
git switch main
git pull --ff-only origin main
```

`--ff-only` stops safely if Git cannot update `main` without a merge; ask your subgroup for help rather than forcing it. After updating `main`, return to the existing non-main branch you will use as the pull request's head before editing.

### Choose a pull request head

All changes intended for `main` must go through a pull request; do not commit task changes directly to `main`. A dedicated task branch is not required when a suitable writable non-main branch already exists. GitHub requires the pull request's head branch to differ from its base (`main`), so use an existing head branch. If none is available, ask the maintainer how to proceed rather than bypassing branch protections.

### Commit and push

A commit saves your selected changes locally. Review `git status`, then replace the example path with the file(s) you changed:

```sh
git status
git add path/to/changed-file
git commit -m "Describe the change"
```

Push the current pull-request head branch to GitHub:

```sh
git push origin HEAD
```

### Pull requests for `main`

Create a pull request for every change intended for `main`. Set the base to `main` and the compare branch to the existing PR head branch. Include a short summary, the issue number, checks run, and any limitations; inspect the diff before creating the PR. After creation, enable GitHub auto-merge (or accept/merge the PR as soon as all required checks pass and GitHub marks it mergeable). Do not wait for optional review, bypass required checks, or bypass branch protections. If auto-merge is unavailable, follow the repository's normal merge path as soon as the PR is mergeable. Push follow-up commits to the same head branch to update the PR.

## Testing

- For code changes, run the relevant automated checks and live-test the behavior in its intended environment when possible.
- For EEG or Arduino work, test with recorded or simulated data first, then test with the real hardware when available. State clearly which tests you ran and any hardware you could not test.
- For documentation changes, check commands and links, then run `git diff --check`.
- Never claim a test passed if it was not run.

## Pull requests

Include a short summary, the checks and live tests performed, and any remaining limitations. Keep unrelated changes out of the pull request.
