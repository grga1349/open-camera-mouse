# Shortcut commands

A prompt that consists of only one of these words is a command; resolve it here before
treating it as an ordinary prompt. The same word inside a longer prompt is just text.

Every command follows `AGENTS.md` in full: the workflow, principles, quality gates,
skills and "Never" list. A command never skips verification, never decides an open product
question on its own (ask instead), and never changes a default, hotkey or the visual direction.

**Active handoff / roadmap:** the temporary handoff and roadmap that `AGENTS.md`'s "Read"
table lists for the current branch (e.g. `docs/V0.4.1_HANDOFF.md` + `docs/V0.4.1_ROADMAP.md`).
If there are none, the command says so and stops; it never creates them.

| Command | Does |
|---|---|
| `rhmo` | Read the active handoff, then its roadmap, and do the step under "Resume here": one item, by the normal workflow, in the mode the handoff records (standard orchestration unless it says main context or spike). If that step waits on the user (a decision, a device check), say so and take the next open item in plan order whose dependencies are met. Never take a blocked, deferred or dropped item, a Leftovers entry or a `docs/ROADMAP.md` item (`.agents/PLANNING.md`). If none is unblocked, ask. |
| `h` | Rewrite the active handoff per `.agents/PLANNING.md` "Handoff" (fold older notes away after moving unique evidence into the roadmap or permanent docs) and sync roadmap statuses. No commit. |
| `hcp` | `h`, then `cp`, then push the current branch: the command is the user's yes for this one commit and this push. No merge, tag, release or force-push. |
| `cp` | Commit the current task's changes; the command is the user's yes for this one commit. Then ask separately whether to push. No merge, tag, release or force-push. |
| `v` | Run the gates for what changed (Rust and/or website, scoped, one heavy command at a time) and report each result with its output summary, plus what can only be checked by hand. |
| `r` | Review the uncommitted changes (or the branch against `main` if the tree is clean) with the `code-review` skill: correctness, regressions, missing tests, ADR-0007 boundaries and other ADRs. Report findings by severity; change nothing. Use an independent reviewer subagent (strong tier, `.agents/MODELS.md`) when the change is risky per `.agents/WORKFLOW.md` "Review" or the user asks for one, otherwise review in the main context; the main agent checks a subagent's findings before reporting, and always says which kind of review it was. |
| `lr` | Leftovers review: read the active roadmap; for every item not done and every Leftovers entry, report its state and blockers and one proposed disposition per `.agents/PLANNING.md` "Reconciliation", with the reason. Report only: no file changes, commit or push. |
| `mc` | Main context mode (`.agents/WORKFLOW.md`): start no delegations, stop or wind down running ones and report what they changed, check `git status`, drop assumptions about the previous plan, and ask what we are investigating or correcting. The main agent then works directly until `resume` or the end of the task. |
| `resume` | Leave main context mode: back to standard mode (selective delegation) for the current task. Not a resume of the handoff (that is `rhmo`). |

`h`, `hcp`, `cp`, `v` and `lr` are always run by the main agent; a subagent may run gate commands
for `v`, but the main agent reads their output and reports it.

## `cp` details

1. `git status` / `git diff`: if the tree holds changes unrelated to the current task, or
   files that must never be committed (recordings, local paths, secrets), stop and ask.
2. Run appropriate verification and record its actual status. Failed or unfinished checks
   do not block a user-approved checkpoint, and are not waived for release.
3. Stage the task's files by name and commit with a subject in the repo's style (`git log`;
   e.g. `v0.4.1 A2: …`) and the attribution trailer. On the default branch, ask first.
4. Report the commit hash. For `cp`, ask separately whether to push and push only on the
   user's yes; for `hcp`, push the current branch without asking (a normal push, never to
   the default branch without a yes). Report the push result.

**Push rule:** an explicit request to push (`hcp`, or a prompt that says to push) is the
user's yes: push without asking again. When the agent would push on its own initiative (a
checkpoint, `cp`, after a fix), it asks first.
