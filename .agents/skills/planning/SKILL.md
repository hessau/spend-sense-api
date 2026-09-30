---
name: planning
description: Plan a requested SpendSense API implementation in explicit stages and code-level steps after checking the knowledge base and current code. Use when the person asks for a plan; this skill does not implement code.
---

# Planning

Create a reviewable implementation plan in `.agents/plans/<short-topic>.md`. This skill writes plans only. Do not edit application code, tests, migrations, configuration, or knowledge pages while planning.

Read the [knowledge index](../../knowledge/INDEX.md), relevant knowledge pages, and the current source, tests, migrations, and configuration. Use the codebase to verify what exists now; identify stale or missing knowledge in the plan. Check the working tree so the plan accounts for relevant uncommitted changes. Read the [plan format](references/plan-format.md) before writing.

## Plan requirements

- Define the requested outcome and observable acceptance criteria. Separate facts confirmed in code from assumptions and open decisions.
- Divide implementation into ordered stages and numbered steps. Each stage must show its full code-change map: exact files, the functions, types, routes, queries, or configuration keys affected, and links to the step code blocks. Include a short code preview for every affected file at the stage level. Every step must then show concrete proposed code or a focused before/after diff for **every** edit it authorizes. Describe new files, removals, tests, migrations, documentation, and generated-file changes explicitly when needed. Do not use catchall entries such as “other cleanup.”
- Explain each code block in plain language for someone learning Rust: what it does, why it belongs there, the input and output or success and failure paths, and any relevant Rust concept such as ownership, borrowing, `Result`, traits, or `async`. Explain only concepts that appear in that step.
- Give every stage an unchecked checklist covering each planned code action and its verification. Specify how to verify behavior, including targeted tests and failure cases where relevant. A checkbox is checked only after implementation and verification, never when the plan is drafted.
- Include a final knowledge refresh stage or step. Name the exact `.agents/knowledge/` pages to create or revise and `knowledge/INDEX.md` when its links will change. Describe what verified behavior each page will document and add unchecked checks for accuracy, source links, and index reachability. If the relevant pages cannot yet be identified, keep the plan **Draft**.
- Include a single change inventory containing every permitted path and code area. The plan is the implementation boundary: code or behavior not described in it must not be implemented. The implementation skill permits only small, behavior-preserving differences within listed code areas when they are recorded in the plan. A material missing change requires replanning and the person's agreement before implementation. Do not treat generated files or incidental refactors as implicit exceptions.
- Keep the plan readable: put exact edits in steps, summarize them in stage maps, and link shared explanations instead of repeating long code blocks. If a code edit cannot yet be specified, mark the plan **Draft**, state what must be resolved, and do not present it as ready to implement.

Add the plan to [the plans index](../../plans/INDEX.md). Finish by summarizing the stages, key tradeoffs, open decisions, and where the person can review the plan. Do not start implementation from this skill alone.
