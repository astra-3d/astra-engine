---
name: ae-brainstorm
description: Runs an EGM (Elephant-Goldfish Model) brainstorm with Sonnet subagents on an open optimisation or design question and turns the report into a decision. Use when an optimisation problem has several plausible answers or a choice is hard to undo.
---

# Brainstorming with EGM

The project owner wants optimisation questions that need a brainstorm to go to EGM in subagents running Sonnet 5.6, which report back to the main session. The main session decides.

Do not use it for a question that a benchmark or a look at the source settles.

## Steps

1. **Measure.** Reviewers can read but not run code. Collect numbers first.
2. **Write the question** to a file in the scratchpad: what the plan already fixes, the measurements with their machine, paths to the relevant source including dependencies, and at most five questions.
3. **Start one subagent** of type `egm:egm-synthesizer` with model `sonnet`. Tell it:
   - `Mode: BRAINSTORM` and the path of the question;
   - which lenses to use, each also on `sonnet`. `egm-design`, `egm-codebase-details`, `egm-zoom-out` and `egm-inventive-catalyst` suit most technical questions; the others review documents;
   - to change nothing in the repository, ask no questions, and write the brief to the scratchpad;
   - to give for each question one recommendation, its evidence (measured, read or opinion), the strongest objection and what would change the answer, and to report disagreements.
4. **Continue** with work that does not depend on the answer.
5. **Check the claims** that the decision rests on, in the source or with a test. The report is advice and can be wrong.
6. **Decide and record** it in the decision log in `PROJECT.md`, with the measurement. Say where you did not follow the report.

If the EGM plugin is missing, say so and ask the user; do not imitate it in the same context.
