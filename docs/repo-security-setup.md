# Repository security setup (maintainers)

The files in this repository (workflows, `CODEOWNERS`, `deny.toml`, Dependabot)
only protect anything once the settings below are switched on. Everything here is
**free for public repositories**. Do this once, right after creating the repository
on GitHub.

The main idea: **nothing reaches `main` unless you approved it and every check passed.**
Tools can catch known-bad dependencies and common bugs, but no scanner reliably
spots deliberately hidden malicious code. Your review is the real safeguard, and the
settings below make sure it can't be skipped.

## 1. Protect the `main` branch

**Settings → Rules → Rulesets → New ruleset → New branch ruleset**

- **Name:** `protect main`. **Enforcement:** Active.
- **Target branches:** Add target → *Include default branch*.
- **Bypass list:** add *Repository admin*. This lets you merge your own changes,
  because GitHub never lets you approve your own pull request. Everyone else
  still needs your approval.
- Turn on:
  - **Restrict deletions**
  - **Block force pushes**
  - **Require a pull request before merging**
    - Required approvals: **1**
    - **Dismiss stale pull request approvals when new commits are pushed.**
      Without this, someone could get approval and then push something else.
    - **Require review from Code Owners**
    - **Require approval of the most recent reviewable push**
  - **Require status checks to pass**. Add these checks. They appear in the
    list after the workflows have run once.
    - `format, lint, test, build`
    - `dependency audit (cargo-deny)`
    - `analyze (rust)`
    - `analyze (actions)`

## 2. Protect release tags

Releases are built when a `v*` tag is pushed, so only you should be able to create one.

**Settings → Rules → Rulesets → New ruleset → New tag ruleset**

- **Name:** `release tags`. **Target:** *Include by pattern* `v*`.
- **Bypass list:** *Repository admin*.
- Turn on **Restrict creations**, **Restrict updates** and **Restrict deletions**.

## 3. Lock down GitHub Actions

**Settings → Actions → General**

- **Fork pull request workflows from outside collaborators:**
  *Require approval for all external contributors*. No one else's code runs
  on GitHub's machines until you've looked at it and clicked "Approve and run".
- **Workflow permissions:** *Read repository contents and packages permissions*.
- Untick **Allow GitHub Actions to create and approve pull requests**.

## 4. Turn on GitHub's security features

**Settings → Advanced Security** (on older layouts, "Code security and analysis")

- **Private vulnerability reporting:** Enable. This gives people a private way
  to report problems, which `SECURITY.md` points to.
- **Dependency graph:** Enable.
- **Dependabot alerts:** Enable.
- **Dependabot security updates:** Enable.
- **Secret scanning:** Enable, and also **Push protection**. Pushes that contain
  passwords or tokens are then blocked.
- **Code scanning:** leave *Default setup* **off**. The `codeql.yml` workflow already
  does this, and having both makes them conflict.

## 5. Your account

- Turn on **two-factor authentication** (GitHub → Settings → Password and authentication).
  A stolen password is the easiest way into a repository.
- Optional: sign your commits (GitHub → Settings → SSH and GPG keys). You can then
  add **Require signed commits** to the `main` ruleset.

## Reviewing pull requests: what to look for

The automated checks handle known problems. When you review, focus on what they can't catch:

- **New or changed dependencies** (`Cargo.toml`, `Cargo.lock`). Ask why each one
  is needed. Check it on crates.io: who publishes it, how many downloads it has,
  and whether its repository looks real. Be suspicious of a near-copy of a popular
  name, such as `serde_jsn`.
- **Anything under `.github/`, `install.sh`, `deny.toml` or `build.rs`.** These run
  code on build machines or on users' computers. Read every line.
- **Code that runs commands, downloads things, or touches files** outside
  `~/.config/tablet-mapper` and `~/.config/autostart` (for example
  `std::process::Command` or network calls). The only commands this app runs are:
  - `src/theme.rs`: two fixed, read-only queries for the desktop's light or dark
    setting (`dbus-send` and `gsettings`, Linux only);
  - `src/backend/otd.rs`: OpenTabletDriver's console program, with the fixed commands
    `gettablets`, `listdisplays`, `getareas`, `maptodisplayindex` and `setdisplayarea`;
  - `src/config.rs`: Windows' `reg.exe`, to add or remove the login entry.

  Anything else needs a very good reason. Also look closely at any change to *where*
  the OpenTabletDriver program is looked for (`candidates()` in `otd.rs`), because it
  decides which program gets run.
- **Unreadable content:** binary files, long encoded strings, minified code, or
  odd Unicode characters. Ask for a readable version, or decline.
- **A change bigger than its description.** "Fix typo" shouldn't touch 40 files.

When unsure, don't merge. Ask questions in the pull request, or close it.
