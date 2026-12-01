# 0046. The web UI is removed for a rebuild; the API contract moves to `api/`

- Status: Accepted
- Date: 2026-11-29

The rebuilt UI and its checks returned in [ADR 0047](0047-web-ui-rebuilt.md).

## Context

The web UI grew page by page with the backend. Its structure follows the API more than the work a person does, and its design rules, guardrails and docs would steer any redesign towards the same shape. The maintainer wants a new UI designed from what the product must let a person do, without the old one as a model.

Two things under `web/` are not UI: the OpenAPI document the hub's routes generate, and the wire fixtures the Rust tests compare their output against.

## Decision

- `web/` is deleted, with the UI's design document, its CI jobs, the `--web` mode of `cargo xtask ci`, the UI link check of `cargo xtask docs-links`, the web stages of the release and Docker builds, and the book pages that only described the UI.
- The OpenAPI document is generated into `api/openapi.json` (rule R12). The TypeScript types are no longer generated; the new UI generates its own from this file.
- The wire fixtures move to `api/fixtures/`, still owned and rewritten by the Rust tests that use them.
- The embedding mechanism of ADR 0006 stays: the `embed-ui` feature embeds `web/dist`, and without it the hub serves a short page saying the UI is not included. Releases and images build without the feature until the new UI exists.
- The safety rules for any web UI stay in `AGENTS.md`: approvals, audit and current state are never hidden, package installs need a person's password and the typed package name, and only an authenticated person approves.

## Consequences

- Until the new UI lands, the actions only the web UI offered (restart, containment, destructive skills, package installs) cannot be taken; Discord quick actions, the CLI and the API keep working. The first account is created with `domovoi hub set-password`.
- The `main` branch ruleset still requires the "Web (lint, typecheck, test, build)" check; it must be provided again by the new UI, or the ruleset changed, before this work merges to `main`.

## Alternatives considered

- Building the new UI beside the old one in another folder: keeps the old design within reach of everyone working on the new one, which is what this change avoids.
