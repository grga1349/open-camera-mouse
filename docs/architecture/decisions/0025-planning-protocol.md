# ADR-0025: Planning protocol — temporary initiative roadmap + handoff

Status: Accepted (user request 2026-11-25)
Date: 2026-11-25
Amends: ADR-0022 (prompt-driven workflow), ADR-0024 (orchestration)

## Context

The website story and v0.4.1 each used a temporary `docs/<NAME>_ROADMAP.md` +
`docs/<NAME>_HANDOFF.md`, deleted before merge, but no ADR covered them, and `AGENTS.md`
said "no task files or session logs" and "plan not in new repo files". The v0.4.1 handoff
grew into a ~28 KB chronological log; statuses were ambiguous (`[-]` meant dropped and
deferred; nothing separated implemented from verified); nothing defined leftovers or an
end-of-release reconciliation. The user asked for structured, adaptive planning without
bureaucracy.

## Options considered

1. Plan only in the conversation or PR: loses state across sessions.
2. A task framework, per-item files or JSON state: rejected by ADR-0022; overhead.
3. **One canonical protocol (`.agents/PLANNING.md`) plus an `engineering-planning` skill,
   using the existing temporary roadmap + handoff pair.** Chosen.

## Decision

- A multi-session initiative the user approved gets exactly one temporary roadmap and one
  handoff on its branch; both are deleted before merge, after leftovers reconciliation has
  moved remaining work, evidence and durable decisions to `docs/ROADMAP.md`, permanent docs
  or ADRs.
- The roadmap owns the plan and statuses; the handoff owns only resume state (bounded, not
  a log); `docs/ROADMAP.md` is the permanent backlog and authorises nothing.
- Status markers: `[ ]` `[~]` `[?]` `[i]` `[x]` `[>]` `[-]` (open, in progress, blocked,
  implemented with verification owed, done, deferred, dropped); verification is recorded per
  level (automated per OS, device per OS, physical vs synthetic input, camera).
- Release scope and blockers are the user's call; the agent recommends with evidence. New
  command `lr` (leftovers review, report only).

## Consequences

- Multi-session work is legitimate and bounded; handoffs stay short.
- One more file to read when planning (`PLANNING.md`, loaded for planning and tracking only).
- Existing v0.4.1 files move to the new format at the next `h`; scope and priorities only
  change with the user's OK.

## Amendment 2026-11-25 (user): document order is execution order

The v0.4.1 roadmap kept the protocol's fields but read out of order: topic slices
(0 → 0b → 1 → 2 → 3 → 4a → 4 → 5 → 6) with a separate, never-approved "Proposed order" that
jumped across five of them, P0 items scheduled after P1, done items at full length, and open
items without criteria. Now: the roadmap's plan is **phases in execution order** with the
priority on each item; done and dropped items collapse to one line in a Done section; every
open item has `Accept` and `Verify`; a multi-item user device run is an item of its own; a
proposed order is settled with the user in the session, and open scope proposals are
decision rows. A rearranged plan is renumbered in plan order (`A1`, `A2`, `B1`…; user,
2026-11-25), old → new listed once in the handoff; code, tests and permanent docs never cite
roadmap ids. Touches: `.agents/PLANNING.md`, the `engineering-planning` skill,
`docs/COMMANDS.md` (`rhmo` takes the next item in plan order).

## Amendment 2026-11-30 (user): markers render as checkboxes

Markdown previews render only `[ ]` and `[x]` as checkboxes; `[~]`, `[?]`, `[i]`, `[>]` and
`[-]` showed as plain text. Every item now has a real checkbox, with any other status as a
code label after it: unticked while work or a check remains (`[ ] ~`, `[ ] ?`, `[ ] i`),
ticked once closed (`[x] >`, `[x] -`); plain `[ ]` is open and plain `[x]` done. Same
statuses and meanings. Touches: `.agents/PLANNING.md`, the active roadmap.

## Amendment 2026-11-30 (user): batched device checks don't hold items open

Phase A had all its device checks moved into one run at the end (A11), yet A7, A8 and A10
stayed `[ ] i` waiting for it, so a finished phase read as unfinished. Now: unless the user
asks for a per-item device check, an item is ticked done once its code, tests, local gates
and required review pass; its device check lives on the phase's run item, which stays open
until run; a failure there (or a red CI) reopens the item. Touches: `.agents/PLANNING.md`,
the active roadmap.
