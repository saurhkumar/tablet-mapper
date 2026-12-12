# Security policy

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report them privately instead: go to the repository's **Security** tab and choose
**Report a vulnerability**. Only the maintainers can see the report. You should
get an answer within 7 days.

Please include what you found, how to reproduce it, and which version you used
(`tablet-mapper --version`).

## Supported versions

Only the latest release gets security fixes.

## Checking that a download is genuine

Every release file is built by GitHub Actions from this repository and comes with a
signed build-provenance attestation. To check a file you downloaded, install the
[GitHub CLI](https://cli.github.com) and run:

```sh
gh attestation verify tablet-mapper-0.1.0-linux-x86_64.tar.gz --repo saurhkumar/tablet-mapper
```

The `SHA256SUMS` file on each release lets you check the download wasn't damaged
or altered:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

## What protects this project

- Every change goes through a pull request, which needs the owner's approval
  before it can be merged.
- Each pull request is checked automatically. The checks run formatting, lint and
  tests, scan the code with CodeQL, and check dependencies for known
  vulnerabilities, license problems and crates that don't come from crates.io.
- Dependabot opens pull requests for dependency and GitHub Actions updates,
  including security fixes.
- GitHub Actions are pinned to exact commits, and workflows get only the
  permissions they need.
- Pull requests from forks run without secrets and with a read-only token.
