# 0006. React SPA embedded in the hub; OpenAPI-generated client

- Status: Accepted
- Date: 2026-10-31, rewritten 2026-12-03

## Context

A person needs live incidents, the Operator chat, approvals, packages, policy, the audit log and settings in a browser. The maintainer knows React. The product must stay one binary.

The first UI grew page by page with the backend, so it followed the shape of the API more than the work a person does. It was removed and rebuilt from what a person must be able to do. This record describes the rebuilt UI and the mechanism that ships it.

## Decision

- `web/` is a React + TypeScript app built with Vite, with TanStack Query for server state. Its look, component kit, layout and motion rules, and the checks done by hand, are in `web/DESIGN.md`.
- The API is JSON under `/api/v1`, with SSE for live updates. Handlers are annotated with `utoipa`. `cargo xtask openapi` writes `api/openapi.json`, `npm run gen:api` turns it into `web/src/api/schema.d.ts`, and the SPA calls the API only through the typed `openapi-fetch` client in `web/src/api`. The wire fixtures the Rust tests compare against live in `api/fixtures/`, owned by those tests.
- Both generated files are committed (rule R12). CI regenerates them and fails on a diff.
- `web/dist` is embedded in the hub with `rust-embed` behind the `embed-ui` feature and served with an `index.html` fallback and a strict CSP (`default-src 'self'`, no inline script). Without the feature, the hub serves a short page explaining how to build the UI in. Releases, the source Dockerfile and the container smoke build use `--features embed-ui`.
- Auth is a session cookie plus a synchronizer CSRF token, sent as `X-CSRF-Token` on every unsafe request.
- CI runs the web jobs (lint and format with the generated-types check, tests, build) under the check name the `main` ruleset requires, plus an embedded-UI job that builds and tests the hub with `embed-ui`. A change to `api/openapi.json` runs the web jobs too. `cargo xtask ci --web` runs the same checks locally. CodeQL scans the TypeScript.
- The UI decides no authority. The hub decides every permission, and the safety rules any UI must keep (approvals, audit and current state are never hidden, a package install needs the password and the typed package name, only an authenticated person approves) are in `AGENTS.md`.

## Consequences

- The release build needs the web artifact before it compiles the hub.
- Frontend and backend cannot drift silently: a changed endpoint changes the generated types and breaks the TypeScript build.
- A change under `web/` must pass the web jobs before it merges.
- There is no browser end-to-end test in CI. Widths, host counts and motion are checked by hand, as `web/DESIGN.md` describes.

## Alternatives considered

- htmx with server templates: no Node build, but a weaker fit for the chat UI and the maintainer's skills.
- A separately deployed frontend: breaks the one-binary goal.
- Rebuilding the UI next to the old one in another folder: keeps the old design within reach of everyone building the new one, which is what the rebuild set out to avoid.
