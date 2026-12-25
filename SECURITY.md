# Security policy

## Report a vulnerability

Please do not describe a vulnerability in a public issue.

1. If the **Security** tab of the repository offers **Report a vulnerability**, use it. The report
   stays private between you and the maintainer.
2. Otherwise, open an issue that only says you found a security problem, without its details, and
   ask for a private channel. The maintainer, [baptgb](https://github.com/baptgb) on GitHub, answers
   there with a way to send the details privately.

Say which version you use (`mbox-viewer --version`, or the **Updates** tab of Settings in the app),
on which system, and how to reproduce the problem.

## Supported versions

Only the latest release receives security fixes. A fix ships in the next release, listed on the
[releases page](https://github.com/baptgb/mbox-viewer/releases).

## Daily security check

A workflow scans the dependencies and the Docker image every day and publishes its report in
[docs/security](docs/security/README.md). The website explains what it checks and how a finding is
handled: [Security check](https://baptgb.github.io/mbox-viewer/docs/about/security.html).

## How the repository maintains itself

- Dependabot (`.github/dependabot.yml`) proposes updates of the Rust, npm and Docker dependencies
  every Monday and of the GitHub Actions every month, 7 days after their release at the earliest.
  A security update does not wait. Minor and patch updates come grouped, one pull request per
  ecosystem, and a grouped pull request is merged or held as a whole; the Rust crates below 1.0
  have a patch-only group of their own, so a 0.x minor comes alone and never holds the others.
- The CI (`.github/workflows/ci.yml`) tests every pull request.
- The workflow "Dependabot merge" (`.github/workflows/dependabot-merge.yml`) merges a patch
  update, or a minor update of a dependency at version 1.0.0 or above (any change of a 0.0.x
  version counts as major), once the CI passes and when every commit of the pull request is
  Dependabot's with a verified signature.
- The owner decides on the rest, through an issue titled `Dependabot: <title> needs a decision`:
  a major update, a minor update below 1.0.0 or any update of a 0.0.x version, an update of a
  GitHub Action, a pull request holding a commit not made by Dependabot, a failed CI or a failed
  merge (a merge refused for a conflict waits for Dependabot's rebase instead). The issue is
  assigned to the owner and closes itself when the pull request is merged automatically later.
  The owner also decides on the findings of an issue titled
  `Security check <date>: <n> findings need a decision`.
- The daily "Security check" (`.github/workflows/security.yml`) writes its report under
  `docs/security/`. It opens that issue for a new finding of severity high, critical or unknown
  from any scanner other than Trivy, a new cargo-deny policy finding (unmaintained, yanked,
  license or source), an accepted entry whose date passed, or a scanner failed or unreadable two
  days in a row. Low and medium vulnerability findings never alert, and the first report alerts
  nothing. A second run on the same day adds its items to that day's issue as a comment.
  Dependabot alerts are read only when the `DEPENDABOT_ALERTS_TOKEN` secret exists, which is not
  the case today.
- The workflow "Docker refresh" (`.github/workflows/docker-refresh.yml`) rebuilds the image of the
  highest release tag every Monday on a fresh Debian base with the current packages, around the
  released executable (copied from the published image, never recompiled). It runs the smoke test,
  then pushes `X.Y.Z`, `X.Y` and `latest`. A release and a refresh never publish the image at the
  same time.

What opens no issue:

- a minor or patch update merged automatically;
- the weekly push of the image;
- a low or medium vulnerability finding;
- a Trivy finding, and a known finding whose severity goes up;
- the first report.

A failure of a workflow itself reaches the owner through the issue
`Dependabot merge workflow failed` for the merge workflow, and through GitHub's failure e-mail for
the others.

Limits:

- A passing test suite is the only gate of an automatic merge.
- `main` is not tested again after an automatic merge, so two green pull requests can combine into
  a red `main`, caught by the next pull request or release.
- The CI that gates a merge builds neither Windows nor the E2E suite.
- Security updates skip the 7-day cooldown.
- A stalled Dependabot or a disabled schedule goes unnoticed.
- The weekly image is published unattended, on an unpinned Debian base, through Docker actions
  pinned by tag.
- A re-run of an old refresh attempt republishes that attempt's version.
- A compromised upstream release is caught only if the 7-day cooldown lets someone else notice it
  first.
- Unmaintained dependencies wait for a human.
- Operating-system findings without a fix stay listed.
- Most actions are pinned by tag, not by commit.
- The refresh runs the smoke script of `main` against the released executable, so an assertion
  for an unreleased feature makes it fail until the next release.
- GitHub's e-mail on a new issue is the alert channel. The owner must watch the repository
  (**Watch**, then **All Activity**, or **Custom** with **Issues** checked) to receive it.
