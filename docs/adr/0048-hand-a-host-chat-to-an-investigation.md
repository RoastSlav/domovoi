# 0048. Let a person hand a host chat to an investigation

- Status: Accepted
- Date: 2026-12-02

## Context

The Operator answers questions about one host, or all of them, with read tools only (INV-1, INV-9). A chat about one host often ends where action starts: "the disk is filling with old images; prune them", "restart the stuck container". Today the owner then has to leave the chat, find or wait for an incident, and start an investigation from it, which never sees what the chat already found. `ARCHITECTURE.md` §19 lists "A write-capable Operator" as not built.

Domovoi already has one path from a model's suggestion to an action: an investigation operation offers the model `propose_plan` ([0040](0040-closed-model-tool-set.md)), the plan validator checks each step against the pinned subjects, the hub-owned contract, availability, budget and history, the engine stores it as an `execution` step with a plan hash ([0021](0021-plan-hash-and-authorization.md)), and only an authenticated person approves it on the operation ([0007](0007-human-only-approvals.md)). A second path for the same thing, inside conversations, would need its own validator, plan hashes, budgets, verification and audit, and would break the conversation gate test that keeps the Operator free of executor names.

So the question is not how to give the Operator write tools, but how to let a person carry a chat into the path that already proposes safely.

## Decision

1. **The Operator stays read-only.** The conversation model keeps the four read meta-tools. `MetaTool` and `ToolSet` do not change. Nothing in `domovoi-engine/src/conversations` or the hub's conversation service names an operation handle, a plan, an approval or an executor; `tests/conversations/gates.rs` keeps its list and adds `OperationSeed`, `start_investigation` and `hand_off`.

2. **Only a person starts the hand-off.** A host-scoped conversation whose host is connected shows **Look into this** under the Operator's last settled answer. It opens a dialog in the web UI with the goal, prefilled from the conversation's last question and editable (1 to 500 characters, redacted), and the subjects to pin. **Start investigation** calls a new service method `Operations::start_from_conversation(&Caller, ConversationId, HandOff)`. The method takes a web `Caller` only: a chat caller is refused, and no model tool, chat command or policy path calls it. The Operator may say in its answer that an investigation could act; that text is never parsed (INV-9).

3. **The person pins the subjects.** An operation acts only on its pinned subjects (host, check, optional target). The dialog lists the host's checks and their targets with their current state and the host's open incidents; the person picks 1 to 8 (`MAX_PINNED`). Choosing an open incident pins its subject and links the incident, exactly as `POST /api/v1/incidents/{id}/triage` would. Nothing is pinned that the person did not choose, and the subjects of the conversation's reads are only offered first, not pinned on their own.

4. **A new origin, the same kind.** The operation is `OperationKind::Investigate` with a new field `origin`: `Incident` (as today) or `Conversation { id }`. A migration adds the column with `incident` for every existing operation. The operation runs the existing investigation: the same turns, plan validator, budgets, verification cycles and report.

5. **What the investigation is told.** Its first turn gets one more context part, `conversation`: the owner's questions verbatim and the Operator's answers marked "an earlier model answer, not evidence about the host now", as past operations already are. Read outputs are not carried over; the investigation reads the host again. The part is redacted and bounded like the rest of the context bundle (at most the last 6 turns and 4,000 characters).

6. **Every step waits for a person.** Steps of an operation whose origin is a conversation are never policy-dispatched: `HubPermitIssuer` gains a guard, ahead of the rule match, that withholds the permit (`NotIssued::Withheld`) with a new `PermitRefusal` reason, `conversation_origin`, so the step stays an approval offer. Approval stays on the operation page under INV-1 and [0007](0007-human-only-approvals.md); destructive steps keep their typed confirmation.

7. **The chat follows the operation.** The new operation is attached to the conversation (the existing `PUT /api/v1/conversations/{id}/operation`), so its card shows in the chat and later questions see its summary. The conversation never shows approve or deny controls; its card links to the operation.

8. **Audit.** Starting writes `operation.started_from_conversation` with the caller, the conversation id, the operation id and the pinned subjects, never the goal or chat text.

`ARCHITECTURE.md` changes with the implementation: §19 drops "A write-capable Operator"; the Operator's description gains "A person can hand a host conversation to an investigation (ADR 0048); the conversation itself never proposes"; the operation entry in the domain model gains `origin`.

## Consequences

- A chat can lead to an action without a second proposal path. Everything that keeps investigations safe (validator, plan hash, budgets, verification, approval, audit) applies unchanged.
- The trust boundary moves by one step: a person's words in a chat, and the Operator's earlier answers, now reach a model that may propose. They reach it as data, in a labelled context part, and nothing proposed runs without a person, so a prompt injection in host output can at most produce a proposal the owner declines.
- Chat-started operations never run unattended, even for `unit.restart` under a published `Allow` rule. An owner who wants that starts from an incident.
- New gates: the conversation gate list grows; a hub gate test asserts `start_from_conversation` refuses a chat caller and is called only from its web handler; a policy test asserts the `conversation_origin` guard; an arch-check rule counts the one call site.
- The web UI gains the dialog and the attached-operation card in the chat; the composer's hint on a host chat says "reads it live; changes go through an investigation you approve".
- Out of scope: hand-off from an all-hosts conversation (no single host to pin), from a chat gateway, or to anything but an investigation.

## Alternatives considered

- **Give the conversation model `propose_plan`:** a second proposal path inside conversations, without operations' verification, budgets and audit, and the conversation gate test would have to be weakened.
- **A model tool that starts the hand-off:** a prompt injection in host output could start operations and spend the budget; starting work must be a person's act.
- **Raise a synthetic incident from the chat:** pollutes incidents, notifications and the digest with things no check found.
- **Pin the whole host:** widens what a plan may touch to everything on the host; the pinned-subject rule exists to stop that.
- **A write-capable Operator with its own agent-side manifest:** builds a second execution model next to operations for what operations already do.
