# How to write a plan

Plans follow OpenAI's [execution plan convention](https://developers.openai.com/cookbook/articles/codex_exec_plans), kept short and scaled to the risk of the change.

## When a plan is needed

| Change | What to write |
| --- | --- |
| Business rule, migration, or work across several modules | A plan file in `docs/exec-plans/active/`, linked from the PR |
| Everything else | A few lines in the PR: what changes and why |

## Rules

- **One slice per plan.** It should end in something a person can see working. Aim for one page before building starts.
- **Agree on the intent, not every detail.** The owner agrees to the purpose, scope and expected result before code is written.
- **Let it grow.** Record what you discover while building. Do not try to answer everything up front.
- **Stand on its own.** Someone with only the repo and the plan should be able to continue the work.
- **Ask again if the intent changes.** Small technical choices only need a Decision Log entry.

## Changing a decision

Add a new entry saying what it replaces and why. Mark the old entry as replaced, and keep it.

## Finishing

Fill in Outcomes & Retrospective, then move the file to `docs/exec-plans/completed/`.

## Template

```md
# <Title>

**Status:** Waiting for agreement | Building | Done
**Updated:** <date>

## Purpose
What will be possible afterwards, and why it matters.

## Scope
What is included, and what is not.

## Steps
The work, in order.

## How we know it works
What to run or do, and the result to expect.

## Progress
- [ ] Step, with the date when done

## Surprises & Discoveries
What we found while building, with evidence.

## Decision Log
| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |

## Outcomes & Retrospective
What was delivered, what was not, and what to do differently.
```
