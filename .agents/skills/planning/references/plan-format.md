# Implementation plan format

Use this shape for plans in `.agents/plans/`. Adapt headings to the task, but preserve the code inventory, staged code proposals, explanations, and checklists. Do not leave placeholder text in a finished plan.

## Header

- Title, status (`Draft` or `Ready for review`; implementation may later use `In progress`, `Needs replan`, or `Complete`), date, and the code state being planned against (branch or commit plus relevant working-tree changes).
- Goal, scope, and observable acceptance criteria.
- Evidence: links to relevant knowledge pages and current code. State any knowledge that appears stale.
- Open decisions and assumptions. Resolve blocking decisions before marking the plan ready.

## Change inventory

List every file to create, edit, or remove in a table: exact path, action, stage, affected code areas, and purpose. Include test, migration, configuration, documentation, generated, and `.agents/knowledge/` paths when they will change. Include `knowledge/INDEX.md` if links will be added or moved. Avoid directory-wide or wildcard entries. A material edit outside this inventory requires replanning before implementation.

## Stage sections

For each stage, include:

1. **Outcome:** the behavior this stage establishes.
2. **Code map and preview:** exact files and symbols changed in this stage, with references to the step numbers containing their code proposals. Include a compact code snippet or diff for each affected file so the stage itself shows the intended edits; steps provide the complete detail.
3. **Numbered steps:** for each step, name the file and affected symbol, show the proposed new or changed code in a language-tagged code block or focused diff, and explain it in plain language. For a new function or type, show its intended signature and meaningful body. For a changed function, show enough before and after context to make every behavioral change explicit. State expected errors and edge cases.
4. **Verification checklist:** one unchecked item for every step's code action, plus relevant tests, manual checks, and stage acceptance conditions. Make each item observable; avoid a generic “done” box.

When a step spans several files, show the proposed code for each file separately. If a stage depends on an earlier stage, name that dependency. Keep proposed code consistent across stages so the final plan describes one coherent implementation.

## Final review

- End-to-end verification checklist tied to the original acceptance criteria.
- Knowledge checklist: affected pages reflect the final verified behavior, cite current code or tests, have updated verification dates, and are reachable from the knowledge index.
- Risks and rollback considerations where they matter.
- A reminder that implementation must stay within the documented paths and behavior. Small behavior-preserving deviations within listed code areas must be recorded; material new findings require replanning before coding them.

## Implementation notes

Leave an empty **Deviations** table in a new plan. The implementation skill fills it when a small deviation occurs:

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |

Record stage verification results and any unchecked items here as work proceeds. Do not mark planned checkboxes complete while drafting.
