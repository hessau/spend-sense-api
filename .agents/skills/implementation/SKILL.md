---
name: implementation
description: Implement an agreed staged plan from .agents/plans, verify each step, explain the Rust changes, and record small deviations. Stop and request replanning when a material change is needed.
---

# Implementation

Use this skill when the person asks to implement a specific plan in `.agents/plans/`. The existence of a plan alone does not authorize implementation. Read the plan, the [knowledge index](../../knowledge/INDEX.md), relevant knowledge pages, the [knowledge structure](../../knowledge/README.md), and the current code before editing. Check the working tree for changes made since the plan was written. Do not implement a `Draft` plan or one with unresolved decisions that affect the code.

## Work through the plan

1. Compare the plan's baseline, change inventory, code proposals, and acceptance criteria with the current code. If a material assumption is no longer true, follow **Material changes** below before editing.
2. Implement stages in order. Before each stage, briefly explain what will change and how its Rust code works in plain language. For each step, edit only the listed files and code areas. Do not add unrelated cleanup, dependencies, tests, or behavior.
3. Run the stage's verification checks. Inspect the resulting diff against the stage code map and step proposals. Mark a checklist item complete only when its action and verification actually passed; leave unverified items unchecked and record why. Update the plan and [plans index](../../plans/INDEX.md) with the current status.
4. After each verified stage that changes documented behavior, update the affected knowledge pages using the current code and test results as evidence. Before marking the plan complete, reconcile every implemented change with `.agents/knowledge/`, create or revise the pages named in the plan, update the [knowledge index](../../knowledge/INDEX.md) and cross-links, and check that pages remain reachable. Follow the structure guide's endpoint naming and page standards. Record uncertainty or unverified runtime behavior instead of presenting it as confirmed. If a necessary knowledge page was omitted from the plan, add it as a documentation-only deviation and record its path and reason in the plan; this does not permit unplanned application code.
5. At the end, run the plan's final checks, review the full diff against the change inventory, and explain the implemented behavior and relevant Rust concepts to the person. Mark the plan **Complete** only after its knowledge update checklist passes. Report remaining unchecked items, test limitations, and links to the knowledge pages changed.

## Small deviations

A small deviation stays within a listed file and code area, preserves the planned behavior and public contract, and does not require a new dependency, migration, route, or design decision. Examples include a clearer local variable name, equivalent Rust syntax, or a compiler-required import for a planned type. Continue after checking equivalence.

Record each small deviation in the plan's **Implementation notes → Deviations** table before marking its step complete. Include the stage and step, planned code, actual code, why it changed, and how equivalence was verified. A formatting-only difference may be summarized in one note for the stage if it remains within listed code areas. Update the relevant code preview or link to the deviation note so the plan still explains the final implementation.

## Material changes

A change is material when it alters behavior, an API or database contract, security or authorization rules, the stage design, or the agreed acceptance criteria; adds an unlisted application or test file, function, type, dependency, migration, or endpoint; or changes code outside listed files or code areas beyond a small deviation defined above. The documentation-only knowledge correction described above is an exception so the knowledge base reflects completed work. If unsure whether a code change is small, treat it as material.

Stop before making the material change. Leave completed work intact, mark the plan **Needs replan**, and leave affected checklist items unchecked. Refresh knowledge for verified completed behavior if leaving it untouched would make an existing page inaccurate; identify partial or unverified behavior clearly. Tell the person which plan assumption failed, why the proposed code cannot meet the goal as written, what change is needed, and what has already been implemented and verified. Ask for a revised plan using the planning workflow and the person's agreement before resuming implementation. Do not work around the gap with undocumented code.

If a verification check fails because the environment is unavailable, record the limitation without marking it passed. A failed check does not by itself authorize changing the plan or code outside its scope.
