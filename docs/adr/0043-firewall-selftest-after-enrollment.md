# 0043. The firewall self-test runs after enrollment, in the background

- Status: Accepted
- Date: 2026-11-28

## Context

The helper's leak self-test (`domovoi helper nft-selftest`, [0038](0038-containment-boundary.md)) ran as a one-shot unit ordered before the helper's socket, and the installer started that socket with `systemctl enable --now`. On a Raspberry Pi 5 the test took 17 minutes (eight scenarios, about 145 million packets each), held the installer without a word, used every core, and ended inconclusive (`replacements_not_reached`). An enrollment invite that was valid for 15 minutes expired while the installer waited.

## Decision

1. **The installer never runs the test and never waits for it.** It enables the unit and starts the helper socket at once, and prints one line: the self-test runs after the agent is enrolled, takes about two minutes, and only the firewall actions wait for it.
2. **The unit starts with the enrolled agent.** `domovoi-helper-selftest.service` is `WantedBy=domovoi-agent.service`, ordered after it, with no `Before=` on the helper socket. It runs at `Nice=19`, `CPUQuota=200%` and `IOWeight=10`, so the agent is never starved. `--if-changed` still exits at once when the stored result matches the kernel, the `nft` version and the layout.
3. **The test is faster and says what it proves.** A scenario stops as soon as it has both the replacements and the exposure the verdict asks for, or at a cap of eight seconds (then it is inconclusive and blocks). The old rule, 20 000 replacements per scenario, is replaced by two: at least 200 replacements and an expected exposure of at least 10 packets, that is, packets per second times replacements times the shortest window ever seen in which a replacement passed a blocked source (taken as 0.1 microsecond). A kernel that leaks at that smallest window would pass the exposure rule by chance with probability below e^-10. The window is an assumed floor, not a measurement of every kernel; the test never claimed more than that (a pass is weak evidence). A full run is at most 120 seconds by construction (`WORST_CASE_SECONDS`), usually under a minute.
4. **Only the firewall waits.** Until a pass is recorded for this kernel, the helper refuses blocks (`containment_blocked`, unchanged) and now says why: "the firewall self-test has not finished yet (running since HH:MM UTC, usually about N minutes)". Checks, reads, skills, package skills and the journal are untouched. A marker file written while a real run is in progress never opens the gate; only the stored result does.
5. **The state travels the existing path.** The helper reports it in its `groups` answer (an additive, defaulted field), the agent in `hello` and `agent_status` (additive, absent from older agents, which the hub reads as unknown), and the hub offers the firewall contracts as unavailable with a plain reason while the state is not `passed`. The web UI shows it on the helper card and on the host page. A failed test (a leak, or a run that could not settle) raises one Advisory per host; a waiting or running test raises none.

## Consequences

- A fresh agent install finishes in the time it takes to copy files and start sockets; the invite no longer waits for the test.
- Between enrollment and the end of the test (about two minutes) block actions are shown as waiting. This is the safety invariant of 0038 unchanged: blocking stays off until a pass is recorded.
- The statistical rule is cheaper but rests on an assumed smallest leak window. If a kernel with a shorter window is ever found, the constant is lowered and the test runs longer.
- `xtask/src/arch/rules.rs` changes (the unit's expected directives), so this record is required by the rule that guards that file.

## Alternatives considered

- Keep the test before the socket and print progress: the installer would still take minutes on a small board.
- Skip the test on small boards: a leak on exactly those boards would go unseen.
- Run the test from the agent process: the long-lived agent must never create a network namespace.
