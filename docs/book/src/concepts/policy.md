# Policy

A **policy** is the set of rules that says what Domovoi may do on its own and what needs you. Every step of an operation that runs a capability is checked against it. Rules are enforced for two capabilities only: restarting a service with `unit.restart` and blocking a network source with `firewall.block_source`. For those, a rule that says Allow can let the step run without you, inside hard limits. For everything else a person approves every step that changes a host, and nothing a rule says can run it by itself.

## What a rule is

A rule matches a capability, a host or a target, and gives one of three answers:

- **Deny:** the step does not run. Nothing asks you.
- **RequireApproval:** the step waits for a person. This is what happens for every step that changes a host, and for every step whose rules do not say otherwise.
- **Allow:** the step may run without asking, but only for the two capabilities above. For any other capability, Allow is a recorded answer, not a permission.

When several rules match one step, the most specific rule wins. A rule that names one host beats a rule that names every host, and a rule that names one capability beats a rule for a whole group of them.

A **locked** rule is one that cannot be weakened. A locked Deny stays a Deny in every version, and an edit that would remove it or turn it into an Allow needs the admin password.

## Shadow mode

Shadow mode is the way to see what a policy would do before it does anything. When it is on (`[policy] shadow = true` in `hub.toml`), the hub writes one decision row for every Execution step. Each row holds two answers:

- the **enforced** answer: what the published rules say, which is the answer that counts;
- the **shadow** answer: what the draft rules marked as shadow would say.

Nothing is enforced in shadow mode. The step runs or waits exactly as it would without it, and a sweep writes the rows a few seconds after the step is created. A failed sweep never blocks an operation; the rows just arrive later.

A row is **degraded** when some input the decision needs could not be read. The hub then uses the value that denies or narrows, and lists the gap in the row. A degraded row can therefore be stricter than the real answer would be, so read it as "at least this strict", not as a verdict. The inputs that are not available yet are listed under [What is not available](#what-is-not-available).

## Versions and publication

There is one **draft**, which you edit freely. Publishing turns the draft into a numbered **version**. A version never changes after it is published: its rules, its number and the acknowledgements given with it are fixed. A decision row is written once and never rewritten, and it names the version that was current when it was written, so a later publication does not change a decision you already saw.

Before publishing, you ask for a **preview**. The preview shows what the draft would change and returns a `preview_hash`. Publishing then needs that hash echoed back, so the version you publish is the version you previewed. If the draft changed after the preview, the hash no longer matches and you preview again.

A step planned before any version was published is judged against an empty rule set. That is shown as version 0.

## Acknowledgements and the password

Some changes need more than a click:

- An edit to the draft that touches a **locked** rule needs the admin password.
- Publishing always needs the admin password and the echoed `preview_hash`.
- Publishing also stores the **acknowledgements** given with it. They are kept with the version and cannot be changed afterwards.

## Replay

A replay takes the draft or a published version and re-runs it over the decisions the hub recorded. It shows how many would stay the same and how many would change, and which ones. It records nothing and enforces nothing. Use it to check a rule before you publish it, and to understand a row from shadow mode. The Policy page offers it on the Shadow tab and again as a step of publishing. The API also has a simulator that can replay against current inputs (`POST /api/v1/policy/simulate`); the web UI replays recorded decisions only.

## Enforcement

A rule is acted on in one place: when a step asks to restart a service or block a network source, the hub evaluates the published rules and, only if the answer is **Allow automatically** and every guard below holds, issues a **permit**. The permit names the decision, the rules that applied, the policy version and the exact plan, and it expires after `[policy] permit_ttl` (never later than the step's own window). The permit goes to the agent, which checks it against its own `[unattended]` ceiling before it asks the helper to restart anything. A permit cannot be made by any API call or by a chat message: only the hub's issuer makes one, and the web UI has no control that does.

The guards run in this order, and the first one that fails withholds the permit. Each is recorded in the audit log with its reason:

1. The **pause switch** is off. Pausing needs only your session; resuming needs your password.
2. The capability can be allowed at all: only `unit.restart` and `firewall.block_source` can. Skills and `container.restart` never get a permit; a person approves each container restart.
3. The rule is not **suspended** by its circuit breaker. A rule is suspended when it has `[policy] circuit_failures` failed restarts inside `circuit_window`. Resetting a rule needs your password.
4. No earlier restart of the same step has an **unknown outcome**. Resolve it yourself first, with your password.
5. The hub and the agent agree on what will be restarted: the helper's identity of the unit still matches the plan.
6. The permit rate limits hold: `[policy] max_permits_per_hour` for the whole hub and the agent's `max_per_hour` for the unit.

Anything else is the ordinary path: you approve in the web UI. A withheld permit never blocks that path.

What stays true when a permit exists: the agent's `[unattended]` section and the helper's `restart_units` and `protected_units` are local files that the hub cannot change. A compromised hub could label a request as allowed by policy, and the agent would still refuse it unless it is inside what you set on that host. That is the accepted limit of this design.

## What is not available

One kind of input is not produced, so every decision uses the safe value for it:

- **Safety facts.** The hub does not produce any facts, so every fact is unknown and is treated as not met. A rule cannot depend on one.

The unattended ceiling is reported by each agent, and the pause switch and the circuit breaker are read from the hub's own records, so none of those shows as a gap. Other inputs are modelled conservatively: the root account of the agent is assumed to be root unless the hub knows otherwise, and contracts that need the containment helper are marked incomplete. Each of these shows as a gap in the decision rows.

## The Policy page

The Policy page answers four questions, one tab each: what is in force (**Rules**), what you are changing (**Draft**), what was published before (**History**) and what the rules would have decided (**Shadow**). The tab is part of the address, so you can link to one (`/policy?tab=draft`). Publishing has its own page, `/policy/publish`.

### Acting on its own

Above every tab, a strip says whether Domovoi acts on its own right now:

- **Acting on its own** when at least one published rule lets it act without asking, and **Asks you for everything** when none does.
- **Paused** when the pause switch is on, with who paused it, when and why. Nothing runs unattended while it is paused. Actions you approve still run.
- **On hold** for each rule whose circuit breaker tripped. It names the rule and how many times it failed. Matching actions ask you until you reset the rule.

**Pause...** asks for a reason and no password, so stopping is never slower than starting. **Resume...** and **Reset...** widen what may run unattended, so they ask for your password.

### Rules

The Rules tab shows the version in force: who published it, when, and how many rules it has, how many of them locked. Rules are grouped by host and each one reads as a sentence. A rule on hold is marked in red. Under **Good to know** the hub lists what policy can and cannot do. With nothing published the tab says so, and Domovoi reads freely and asks you before every change.

**Change rules** starts a draft from the version in force and opens it. When a draft exists, the button reads **Open the draft**. The Draft tab has a dot while a draft is open.

### Draft

Rules change in the draft first. Until you publish, the hub keeps doing what the version in force says. **Start from version N** (or **Start a draft** when nothing is published) copies those rules into a draft.

The draft says what it is based on and how it differs: new and changed rules are marked, and removed rules stay under **Removed in this draft**, each with **Put back**. If a newer version was published after the draft began, a **Behind** note offers **Save again** to build on it.

**Add rule** and **Edit** open a dialog that saves into the draft:

- **Where**: all hosts or one host.
- **Covers**: one action, everything at a level of risk, or every action. A target filter (**Only these**) narrows a rule to named units, containers or sources.
- **Then Domovoi**: **Does it on its own** (Allow), **Asks you first** (RequireApproval) or **Never does it** (Deny).
- **Lock it**, for a Never rule only: it beats every other rule and every limit.
- **Trial only**: the rule is recorded next to the real decision and never enforced.
- Whether the rule is switched on. A rule switched off is kept but ignored.
- **Only when** conditions: a time window, an hourly limit, an argument limit, a fact that must be known, and how long a permission lasts.
- A **Name** and a **Note**, so the history can say what the rule is for.

Changing or removing a locked rule asks for your admin password, in the dialog or on **Remove...**. **Discard draft...** throws the whole draft away after asking.

**Review and publish** is disabled while the draft is behind ("Save the draft again first.") or nothing differs from the version in force.

### Publishing

**Review and publish** opens a page with four steps, and the draft is bound to what you review:

1. **Changes**: every new, changed and removed rule, and the locked rules touched. Problems that stop a publish are listed with a link back to the draft.
2. **Findings**: the hub's review of the rules. Each conflict or blocking finding needs a tick ("I understand and want to publish anyway"), and says what the safer outcome is. The acknowledgements are stored with the version and cannot be changed later.
3. **Replay**: how many of the recent recorded decisions would change, such as how many would now run on their own, ask you or never run. **Show which** lists them.
4. **Publish**: your admin password and **Publish version N**.

If the draft or the version in force changed meanwhile, the hub refuses and offers **Review again**. This is the `preview_hash` check described above. After publishing, the page links to the rules and to the History tab.

### History

Every published version, newest first, with who published it, when and how many rules. The one in force is tagged. Open a row to see what changed from the version before it (or all its rules), and the findings acknowledged when it went out.

### Shadow

The Shadow tab is where you see what rules would do before you trust them.

- The recorder strip says whether recording is on, when it last ran and, for the last 24 hours, how many decisions were recorded, how many differ under the trial rules and how many have something missing. A failed sweep is shown in red with its error and never stops an operation. When recording is off, turn it on in **Settings** under **Shadow rules** (**Record decisions**), or set `shadow = true` under `[policy]` in `hub.toml` (see [Configuration](../reference/configuration.md)).
- **Replay** re-runs the draft or a published version over the last 200 recorded decisions. It reports how many stay the same, how many change and how, and how many could not be re-run because what they were decided on was not kept.
- **Recorded decisions** lists them newest first. Filter by host, by status (**Judged**, **Inputs missing**, **Skipped**) or **Only where trial rules differ**. Open a row to see what the rules in force decided and what the trial rules would have decided, what was missing, and a link to its operation. A Deny is never offered for approval; to allow it, change the policy. Nothing on this tab is enforced. A rule that allows a restart or a block is acted on only when a permit is issued for a live request, as described under [Enforcement](#enforcement).

### Time zones

The hub evaluates time windows in UTC. The web UI shows and takes them in your browser's time zone and converts when you save, so a window you set stays at the same UTC time: across a daylight saving change it moves by an hour on your clock. A window that ends before it starts runs overnight.
