---
name: tonanzi-token-efficiency
description: Use while developing TONANZI Bedrock Server Manager to reduce unnecessary model/context usage, repeated file reads, oversized outputs, and redundant tests while preserving correctness, security, and the project's isolated-workspace boundary.
---

# TONANZI Token-Efficient Development

Apply these rules during TONANZI development. The goal is to spend model requests and context on implementation and verification, not repetitive narration. Do not sacrifice correctness or safety to save tokens.

## Working loop

1. Read `PROGRESS.md` first if it exists. Otherwise inspect only the project structure and create it.
2. Identify one small, coherent task. State the intended change briefly, then implement it.
3. Inspect only the files and call sites relevant to that task. Do not repeatedly dump the whole repository, large files, dependency trees, or complete logs.
4. Reuse findings from the current session and `PROGRESS.md`; do not re-discover facts already recorded unless a change makes them stale.
5. Make focused edits. Avoid rewriting unrelated files or reformatting entire modules for a small change.
6. Run the narrowest relevant test or check after each change. Run the broader test suite at phase boundaries and before declaring completion.
7. Fix errors from their relevant excerpts. Do not repeatedly rerun an unchanged failing command without changing the cause or gathering new evidence.
8. Continue to the next task when the current task passes. Do not ask the user to choose routine implementation details that can be decided safely within the project.

## Context and output discipline

- Keep progress messages short: report what changed, what was tested, and any blocker.
- Prefer concise diffs, targeted search results, and relevant error excerpts over full-file or full-log output.
- Do not restate the project brief or this skill in every response.
- Do not create duplicate documentation. Update an existing document when appropriate.
- Avoid unnecessary web searches; search only when current API behavior, licensing, downloads, versions, or platform details need verification. Prefer official documentation.
- Do not repeatedly request the same model/tool operation if the result is already available.
- Keep dependencies minimal. Before adding one, check whether existing code or platform APIs already solve the need.
- Do not claim a test passed unless it actually ran and passed.

## Checkpointing for long sessions

Maintain a concise `PROGRESS.md` at the workspace root. Update it after each completed feature or meaningful milestone, and before ending a session or when context is getting long. Keep it factual and compact, using these headings:

- Current phase
- Completed
- In progress
- Next concrete tasks
- Tests run and results
- Known blockers / decisions
- Safety boundary

Record exact relevant file paths, commands, and test outcomes. Do not paste source files or long logs into this checkpoint. On resuming, read this file and continue from the first unfinished task instead of repeating completed work.

## Quality rules

- Prefer a working vertical slice over broad but unfinished scaffolding.
- Add or update focused tests for behavior changes.
- Preserve type checks, linting, build checks, and security validation where configured.
- Do not skip tests, dependency checks, manifest validation, backup verification, or error handling just to reduce usage.
- Do not fabricate API endpoints, credentials, download links, compatibility, or test results.
- If an external provider or free model is unavailable, record the blocker and continue with independent work.
- A skill cannot change the selected model, provider quotas, rate limits, approval mode, or guarantee an eight-hour session. It only guides the agent's workflow.

## TONANZI safety boundary

The active workspace is `TONANZI-DEV`. During development, work only inside this workspace. Use synthetic fixtures and mocked processes for server, Playit, addons, and world-management tests.

Do not access, launch, edit, move, or delete the user's real Bedrock server, Playit installation, worlds, pack folders, network settings, credentials, or files outside the workspace. Do not attempt to bypass Kilo's approval prompts or permissions.

Real-server integration must remain unconnected and untested until the user explicitly selects the server folder from the finished application and approves the specific operation. Keep all destructive real-server operations behind explicit confirmation and verified backups.

## Completion report

When a task or phase is complete, report only:

1. What was implemented.
2. Which checks actually passed (and which did not).
3. The next concrete task or blocker.

Never report the whole project as finished until the installer/build and the relevant end-to-end tests have actually succeeded.
