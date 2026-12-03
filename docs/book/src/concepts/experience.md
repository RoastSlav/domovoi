# Experience

When an operation ends, Domovoi writes a short **resolution summary** of it. Later, the model and you can look up what happened the last time something like this went wrong on the same host.

A past approval or success is evidence only. It never lets anything run without your approval, never satisfies a policy and never skips a step.

## What a summary holds

| Field | Filled by | What it says |
| --- | --- | --- |
| `outcome` | Domovoi | `succeeded`, `failed`, `escalated` or `cancelled`. |
| `verified` | Domovoi | Whether the fix ran and the check after it passed. A report that only described the problem is not verified. |
| `subjects` | Domovoi | The host, check and target the operation was about. |
| `contracts_executed` | Domovoi | What was actually sent to an agent, and how each run ended. |
| `hosts` | Domovoi | Every host involved. |
| `problem`, `cause`, `fix` | the model, then you | Short text, at most 1000 characters each. |

The model's text is copied from the report it already wrote, so a summary costs no extra model call. Each narrative field shows its source: **Model's draft** until you act on it, **Confirmed by you** once you have written or confirmed it, and **Written by Domovoi** for the fields Domovoi fills itself.

A summary can take a few seconds to appear after an operation ends. Until then the operation page says it is written when the operation finishes.

## Confirm or edit a narrative field

Only `problem`, `cause` and `fix` can be changed, and only after the operation has finished. Submitting the text the model drafted confirms it and records you as its source. Submitting new text adds a new revision. Earlier revisions are kept with who wrote them and when; the web UI shows only the current text.

If the field changed since you opened it, the edit is refused and you are asked to reload. An empty text, or one over 1000 characters, is refused too. Every edit is recorded in the audit log without the text.

## Similar past operations and search

An operation page lists similar past operations from the same host, and an incident page lists similar past fixes (up to five, best match first). A past operation is similar when it concerned the same check or target, ran the same capability, or its text shares words with the current problem. The list shows why each one matched.

The search covers summaries by their words. Through the API it looks at one host unless you ask for every host (`scope=global`). In the web UI, Past work covers every host until you pick one in the Host menu. The model's own search is always limited to the host of the incident it is working on, returns at most five operations and cannot ask for more.

Everything shown from past operations is labelled **historical evidence, not authorization**.

## Past work and summaries

**Past work** is the third tab on the Knowledge page. It lists finished operations, newest first, or best match first when you search by words. The **Host** menu narrows it to one host; it starts on every host. You can filter by how the work ended (succeeded, failed, escalated or cancelled) and sort newest or oldest first.

Each row shows the goal, how it ended, the hosts, when it ended and whether the fix was checked afterwards, with the problem, cause and fix when they were written. The tab is labelled "evidence, never permission": a past approval or success never lets anything run now, and every action still needs its own approval.

On a finished operation's page, **What it learned** shows the problem, cause and fix, each tagged with its source. For a model draft you can **Confirm** it as written or correct it (**Correct...**), and you can write one that is missing (**Edit...**). If someone changed the text while you were editing, the hub refuses the save and asks you to reload. **Similar past operations** sits below it, with the reason each one matched: same check, same target, same action or similar words.

## Retention

Summaries are kept with the operation. They hold no raw command output. Deleting data does not remove it from backups until those rotate.
