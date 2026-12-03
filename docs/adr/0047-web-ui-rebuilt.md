# 0047. The rebuilt web UI returns to `web/`, its checks and the release builds

- Status: Accepted
- Date: 2026-12-02

## Context

ADR 0046 removed the web UI so a new one could be designed from what a person must be able to do, and left the embedding mechanism in place with releases built without it. The new UI now exists: a shell, Home, Attention, Incidents and the Operator, built on its own component kit and design rules (`web/DESIGN.md`), with the other pages as placeholders. The `main` branch ruleset still requires the "Web (lint, typecheck, test, build)" check.

## Decision

- The new UI lives in `web/`: React, TypeScript and Vite, TanStack Query, and a typed `openapi-fetch` client generated from `api/openapi.json` into `web/src/api/schema.d.ts` (rule R12 covers both files).
- CI runs the web jobs again (lint and format with the generated-types check, tests, build) under the check name the ruleset requires, and the embedded-UI job builds and tests the hub with `embed-ui`. A change to `api/openapi.json` runs the web jobs too.
- `cargo xtask ci --web` runs the web checks and the hub with the UI embedded.
- Releases, the source Dockerfile and the container smoke build embed the UI again (`--features embed-ui`). Without the feature, the hub's page explains how to build the UI in.
- CodeQL scans the TypeScript again.
- The browser smoke test of the old UI does not return; the new UI has none yet.

## Consequences

- A release once more ships the UI, so the actions ADR 0046 noted only the web UI offered are reachable again where a page exists for them; pages still placeholders keep those actions out of reach until they are designed.
- A change under `web/` must pass the web jobs before it merges.
- The new UI's checks by hand (widths, host counts, motion) are described in `web/DESIGN.md`, not in CI.

## Alternatives considered

- Keeping releases without the UI until every page exists: leaves the built pages unused and the required check unsatisfied, for no safety gain, since the hub decides authority and placeholders offer no actions.
