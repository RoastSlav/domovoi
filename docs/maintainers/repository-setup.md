# Repository setup (maintainers)

Do these once after creating the GitHub repository and pushing the scaffold.

## 1. Check the repository name

The files that name the repository (`Cargo.toml` `repository` and `homepage`, `README.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` with a real contact address, `.github/CODEOWNERS`, `.github/ISSUE_TEMPLATE/config.yml`, `docs/book/book.toml`) already carry the real owner. If you fork or move the repository, update them.

## 2. Repository settings

- **Settings → General:** allow squash merging only; default commit message "Pull request title"; enable "Automatically delete head branches"; enable Discussions.
- **Settings → Actions → General:** workflow permissions "Read repository contents"; tick **Allow GitHub Actions to create and approve pull requests** (release-plz opens the release PR).
- **Settings → Pages:** Source = GitHub Actions (the Docs workflow deploys the mdBook site).
- **Settings → Code security:** enable private vulnerability reporting, Dependabot alerts and security updates, secret scanning and push protection.
- **Settings → Rules → Rulesets** for `main`: require a pull request, require status checks `Web (lint, typecheck, test, build)`, `Rust (fmt, clippy, tests, docs, arch-check)`, `Supply chain (cargo-deny)`, `MSRV`, `Static musl build check`, `Workflow lint`, `PR title follows Conventional Commits`; require linear history; block force pushes.
- **Packages:** after the first release, set the `domovoi` GHCR package visibility to public.

## 3. Labels

Create `release` (used by release-plz PRs), `bug`, `enhancement`, `triage`, `security`, `good first issue`.

## 4. First release

1. Merge feature work until v0.1 is done.
2. release-plz keeps a release PR open. Before merging the v0.1 release PR, set the version to `0.1.0` in it (pre-1.0, release-plz otherwise bumps the patch number).

3. Merging tags `v0.1.0`; the Release workflow builds both musl binaries with the embedded UI, builds the archives with read-only tokens, then a separate `publish` job attests them and attaches them with their checksums, and attaches `install.sh` to the GitHub release, and pushes `ghcr.io/RoastSlav/domovoi` and `ghcr.io/RoastSlav/domovoi-agent` as `:0.1.0` and `:latest`.
4. Verify: `gh attestation verify domovoi-v0.1.0-x86_64-unknown-linux-musl.tar.gz --repo RoastSlav/domovoi --signer-workflow RoastSlav/domovoi/.github/workflows/release.yml --source-ref refs/heads/main`. Do the same for `install.sh`, which the `installer` job attests and uploads without running any build.

The hub and the agent accept each other only when their protocol `major.minor` versions are equal (`PROTOCOL_VERSION` in `crates/domovoi-proto/src/version.rs`). A release that changes the protocol must bump it and be rolled out hub first, then agents.

On the very first release-plz run, check the release PR carefully: confirm all crates moved to the same version and the changelog lists commits from every crate. If not, adjust `release-plz.toml` before merging.

### When a release has no binaries

The tag and the GitHub release exist before the builds start, so a failed build leaves a release with only `install.sh`, and release-plz will not create that release again. Do not delete the tag or bump the version. Either:

- Re-run the failed run from the Actions page. It finds the tag on its commit and builds again, using the workflow file as it was at that commit.
- Rebuild the tag with the current workflow file: `gh workflow run release.yml -f tag=v0.1.0`. This moves the `:latest` and `major.minor` image tags, so use it only for the newest release.

Either way, `gh release view v0.1.0 --json assets --jq '.assets[].name'` should then list an archive and a `.sha256` file for each target, plus `install.sh`.
