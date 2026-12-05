# 0055. The owner's answer confirms a security event

- Status: Accepted
- Date: 2026-12-05

## Context

A security event (`security.*`) records something that happened: a new listener, a login, a `sudo` use. Only a person decides that it was expected. A model's report never does: the engine turns a model `EXPECTED` into `ACTION_NEEDED` and says "Needs a person".

On 2026-12-05 an investigation of a new listener on 0.0.0.0:3000 asked the owner "was this you?" with `ask_user`. The owner answered "yes i did", the model reported `EXPECTED`, and the rule refused it. Acknowledging changed nothing, and dismissing asked for the reason again. A person had decided, but the answer only reached the model as free text, so nothing outside the model could tell.

What the code gives us:

- `ask_user` stores a `Question` step; the answer is a `Note` step joined to it by an `Answers` edge. The hub's answer route takes free text from any logged-in person, and chat has no route to answer a question.
- Dismissing an incident is one manager command, `Dismiss`, behind `POST /api/v1/incidents/{id}/dismiss`. The web is the only surface that can dismiss; the hub writes the `incident.dismissed` audit row. Chat cannot dismiss.
- Everything that attaches or shows a security report passes it through `cap_security`.

## Decision

1. **The rule stays.** A model never decides that a security event was expected. What changes is that a person's pick on a structured question is a person's decision, not something read out of free text.
2. **`ask_user` has a confirmation form**, `confirm: true`. The person picks "Yes, this was me" or "No, I didn't do this" and may add a note. It is a separate step intent (`ConfirmQuestion`, kind `question`) and its answer a separate note intent (`ConfirmAnswer`, kind `note`) that carries the pick. Free-text questions are unchanged. The engine refuses the form on any incident whose check is not `security.*`: the model gets an error and may ask a plain question.
3. **"Yes" is a dismissal, by the same path.** The answer route takes `choice: "yes"`. For a caller whose surface may dismiss incidents (the web), the hub records the answer, then runs the manager's dismissal with the reason `Confirmed by <who> in the investigation: "<note or the question>"`, so the incident resolves as expected at once. The manager writes the same `human.dismissed` entry and `IncidentResolved` event as `Dismiss`, plus an `owner.answered` entry that names the operation and the question. The hub writes the same `incident.dismissed` audit row, with the operation and question added. Chat cannot dismiss, so a "yes" from there is a plain answer and changes nothing.
4. **"No" escalates.** The answer is recorded with an `owner.answered` entry; the incident stays open and the verdict is not lowered.
5. **The report is rewritten from the record, not from the model.** After a "yes" that came with its dismissal, a report written afterwards is `EXPECTED` with the cause "You confirmed you made this change (<time>)" and the next step "Nothing to do."; after a "no" it is `ACTION_NEEDED` with the cause "You said you did not make this change" and the security next step (change the credentials, close the way in). The model's own text stays in `details`. The decision is read from the incident's timeline in the current episode (a reopened event starts over), and applied only to reports written after the answer. `cap_security` without an answer behaves exactly as before: text in a report cannot stand in for the record.
6. **A stale question does nothing.** If the incident was dismissed or resolved some other way, a pick is recorded as an answer and the incident is left alone; no second dismissal, no audit row.
7. **The Dismiss form reads the answer.** Its reason starts from the latest answer to the investigation's question (unless it was a "no"), and the person can change it.

## Consequences

- A person answering "was this you?" resolves the incident in one step, with the same authorization and audit as dismissing it.
- The model can ask for the form but cannot answer it, and the only way to `EXPECTED` on a security event stays a dismissal by a person or a known condition. A forged confirmation sentence in a report decides nothing, because the decision lives on the timeline.
- A "yes" costs one more timeline entry and one more step intent; stored operations from before are unchanged.
- A confirmation question sent to chat points to the web, where the buttons are; chat gets no way to dismiss.
