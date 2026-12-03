# Audit log

The audit log records who did what: approvals, actions, setting changes, the first-run setup, sign-ins, failed sign-ins (with the address, never the password) and sign-outs, acknowledged, muted and unmuted incidents, enrollment invites, agent enrollments and revokes, changes to notes (the title, never the text), known conditions (made, edited, deleted) and the hub's own housekeeping. The **Audit** page in the web UI lets you read it and check it. It only reads: nothing on the page changes, approves or deletes an entry.

## What the page shows

A strip at the top of the page always shows whether the log's hash chain is unchanged: **Unchanged**, **Changed** or **Empty**. When it has changed, the strip turns red, names the first entry that does not match and says why. See [Audit chain](../reference/data-model.md#audit-chain).

The strip checks the newest 10,000 entries every time the page reads the log. **Check everything** walks every retained entry on request. On a large log that takes longer, which is why it does not run by itself.

Below the strip the entries are listed newest first, grouped by day, in four columns:

- **When**: the time of day;
- **Who**: you, you through a chat platform, or Domovoi (with the part of Domovoi that acted);
- **What happened**: a plain sentence, with a tag for the area it belongs to;
- **About**: the host, operation, incident, package or note the entry concerns, as a link where there is a page for it.

Four or more entries in a row from the same area and the same actor fold into one line, such as "13 policy entries", with a summary of what they were. Open the line to see each entry.

Open an entry to read its details: the fields it recorded, then its time, sequence number, kind, actor, subject and hash, with a button to copy the hash. Details are redacted and cut at 4096 bytes; a cut entry says so.

## Finding an entry

The filters above the list narrow it down:

- **Search the record** matches words in an entry's kind, subject or detail;
- **Who**: anyone, you, you in chat, or Domovoi;
- **Area**: one part of Domovoi, such as Packages, Policy or Sign-in;
- **Host**: entries about one host, including operations that ran a step on it;
- **When**: today, the last 7 days, the last 30 days, or any time.

Filters combine, and they are kept in the page's address, so a filtered view can be bookmarked or shared. **Clear filters** puts them back. **Show older** loads the next 50 entries.

## What the check can and cannot tell you

The chain detects:

- accidental corruption of a row;
- an edit made by a tool that does not recompute the chain;
- a row deleted from the middle of the chain;
- a row inserted without its chain fields.

It does not detect:

- someone who rewrites the whole database and recomputes every hash. The result verifies, because it is a consistent chain;
- removal of the newest rows, unless the head hash was kept somewhere else. The remaining rows still form an intact chain that ends earlier.

So copy the head hash, the hash of the newest entry, and keep it off the host, after a backup or on a schedule. Open the newest entry on the page and copy its hash, or run `domovoi audit head`. Comparing the copy with the newest entry later is what reveals missing newest rows.

## The command line

[`domovoi audit verify`](../reference/cli.md#domovoi-audit-verify) runs the same check from a terminal and exits 1 when it fails; without `--last` it is the full check. [`domovoi audit head`](../reference/cli.md#domovoi-audit-head) prints the head sequence number and hash for you to store. Both open the database directly, so they need the hub stopped; the page works while it runs.

## Entries the hub writes about the log

- `audit.chain_broken`: the hub found the chain broken when it started. The hub still starts, and the entry is the record that it did. Look at the page to see where the break is.
- `audit.checkpoint`: older entries were removed. The check starts at this entry, so what came before it is not verified.

The HTTP routes behind the page are in the [HTTP API reference](../reference/api.md#audit-log).

## What gets an audit row

Every change a person makes to the hub's own state writes an audit row in the same database transaction as the change, so there is never a change without a row or a row without a change. This covers known conditions (created, edited, deleted), `incident.dismissed` for every dismissal (the reason and the period, written whether or not a rule was made), settings (`settings.changed`, and `settings.rolled_back` when a bad apply is undone), skill switches, and capability switches. The hub also records `backup.created` and `backup.failed` for scheduled and manual backups, `backup.restored` after a restore, and `hub.password_set` when `domovoi hub set-password` changes a password. The restore and password commands run with the hub stopped, so their row is written when they finish.
