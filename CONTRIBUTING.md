# Contributing to Postillion

Thanks for contributing. This covers the workflow for changes to the library.

## Getting Started

1. Fork the repository, or clone it if you have write access.
2. Branch from `develop`: `git checkout -b feature/your-feature-name develop`
3. Make the change and run the checks below.
4. Commit with Conventional Commits and sign the commits.
5. Push and open a pull request against `develop`.

## Committing Code

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/):

```
type(scope): description

[optional body]

[optional footer]
```

Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `chore`, `ci`

Example: `feat(ui): show the diagnostics box only when enabled`

Commits must be signed. The `develop` and `master` rulesets reject unsigned commits.

## Running Checks Locally

```sh
make lint   # rustfmt check and clippy with -D warnings
make test   # unit and integration tests
make build
```

Formatting uses the nightly rustfmt pinned in the Makefile (`RUSTFMT_NIGHTLY`). Run `make fmt` to apply it. Do not run bare `cargo fmt`; it uses the stable rustfmt and rewrites files in the wrong style.

## Code Style

* Follow `rustfmt` and fix every clippy warning before opening a pull request.
* Add tests for new behaviour, including error paths.
* Comments explain why, not what.

## Branches and Workflow

* `master` holds releases. Release PRs come from the `prepare-release` workflow.
* `develop` takes feature work.
* Feature branches come from `develop` and merge back by pull request once CI passes.

Both `master` and `develop` require a pull request, signed commits, and a passing `check` job. Direct pushes fail.

## Pull Request Process

1. Make sure CI passes.
2. Describe what changed and why in the pull request.
3. Enable auto-merge once the checks pass, or ask a maintainer to merge.

## Releases

Maintainers cut a release by running the `Prepare Release` workflow. It bumps the version from the conventional commits, updates `CHANGELOG.md`, and opens a `release/<version>` PR. Merging that PR tags the version, and the `Release` workflow publishes the GitHub Release.

## Code of Conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). Participating means you agree to uphold it.

## Security

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).
