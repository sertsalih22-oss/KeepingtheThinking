# Methodology

This document describes how I build a Rust/Bevy game with AI agents while keeping the core logic, and the understanding behind it, in my own hands. The short version is in the [README](README.md).

## 1. The idea

AI agents are very good at two kinds of work: plumbing (boilerplate, wiring, setup) and checking (writing tests, attacking tests, trying to break code). They are also capable of writing the core logic, and that is the trap: if they do, I end up with code that runs and a head that learned nothing.

So the agents get the plumbing and the checking. I keep the logic: movement, collision, state machines, anything that makes the game feel like itself.

## 2. Roles

| Role | Who | Does | Does not |
| --- | --- | --- | --- |
| Game designer | Me | Makes the game design calls, writes the core logic, runs the game and judges the feel | Paste code I cannot explain |
| TechLead | Agent | Runs the session, proposes most of the technical design (architecture, system order, the shape of the state machines), sends work to Builder and Judge, teaches the logic, writes the handover report | Write the core logic for me |
| Builder | Subagent | Writes plumbing and tests; leaves `todo!()` where the core logic goes | Fill in the `todo!()` |
| Judge | Subagent, read-only | Attacks the tests: are they real, or do they pass no matter what? Defends the architecture rules | Write code |

## 3. Two modes

The kind of work decides the mode.

**Feature mode: something new.** The full pipeline.

1. Builder writes the plumbing and failing tests, and marks the core logic with `todo!()`.
2. Judge tries to break the tests. Tautological or weak tests go back to Builder.
3. TechLead explains the logic and guides me through it (see section 5).
4. I write the logic. The tests go green only because of code I typed.
5. I break it on purpose and predict the result (section 6).
6. TechLead writes the handover report.

**Polish mode: tuning and fixes.** TechLead and I work directly, without Builder and Judge; TechLead checks its own work in place of the Judge. The rules still apply: I write the logic, tests stay green, the session ends with a report.

The split keeps the expensive process for work that carries design risk, and keeps small changes fast.

## 4. Rules

1. **Agents never write core game logic.** Movement, combat, state machines, collision math are mine.
2. **Tests are approved before implementation starts.**
3. **A test cannot go green without code I typed.** No copy-paste in core mechanics.
4. **The whiteboard test.** If I cannot draw what a piece of code does, with boxes and arrows, it does not go in. I ask again until I can.
5. **After it works, I break it.** I change something on purpose and predict the compiler error or test failure before I run it.
6. **No session ends without a handover report.**

## 5. How the teaching works

When the tests are red and the logic is mine to write, TechLead does not hand me code. Its rules:

- **Explain first.** The logic as a diagram (A → B), then a link to a computer science concept I already know: references and borrowing, data locality, order of operations.
- **No multi-line code blocks.** Code is dictated as numbered steps. Each step has a location, one action, and a "watch out" note. A single line of syntax may be written inline.
- **Say why.** Every rule comes with the reason it exists.
- **Say what is expected of me.** The step ends with what I should check or answer.

The explanation happens in every session, including the latest ones. What fades over time is the dictation, not the explanation (see section 7).

## 6. Deliberate breaking

Once the code works, TechLead gives me a sabotage task: change `iter_mut()` to `iter()`, remove a dereference, swap two systems in a chain. Before running it, I predict what will happen. Then I run it and compare.

The compiler becomes the teacher. I learn why the code has the shape it has by watching what breaks when the shape changes.

Mutation testing does the same thing for the tests: the Builder introduces small wrong changes into the logic, and every one must be caught by at least one test. In the Oct 10 session, 62 mutations were tried and all were caught; on Oct 12, 7 out of 7; in the Oct 15 ladder session, 115 out of 115; for variable jump height (Dec 26), 30 out of 30, two of them only after the Judges pointed out that the tests let them through.

## 7. The scaffolding comes off

The goal is to need less help over time, not to depend on the protocol forever. The diagram and the computer science link stay in every session; what comes off is the dictation. It comes off per task, not per calendar: a bigger new feature can bring it back.

| Stage | What the TechLead does | What I do | Seen in |
| --- | --- | --- | --- |
| Dictation | Dictates the logic line by line | Type it, fight the compiler, break it | Oct 3 to Oct 10; Oct 15 (ladder, a bigger new feature) |
| Thinned dictation | Gives the rule, not the steps | Derive the conditions from the rule; ask when stuck | Oct 12: I built both roll-cancel conditions myself, made a wrong one, fixed it by asking why |
| Self-design | Checks the design, gives the rule list and the tests, asks questions; no dictation | Design the feature, write all of the logic | Dec 26: variable jump height. It was built in the private game, where I could feel the jump, and then extracted here |

## 8. Handover reports

Every session ends with a report in my project notes. A report records:

- what was built and which commits it is in,
- the bugs and compiler errors that came up, and what they taught,
- the test count and which tests are new,
- architecture invariants that must not be broken in later sessions,
- open work and known risks,
- what was **not** verified.

That last item matters. A report once said plainly that tests had not been run in that session, so "tests added" in a commit message did not mean they passed. A report that hides that is worse than no report.

A few sanitized reports are in [`reports/`](reports/).

## 9. Limits

The protocol does not make mistakes impossible. It makes them visible.

- **Reports can be wrong.** The Oct 10 report said a 5-tile gap could not be crossed. It had not accounted for ledge grabbing. The Oct 12 report corrected it in place and said so.
- **Tests catch what the type system does not.** An unparenthesized `2h / t * t` made gravity 14 times too weak; `timer - dt > 0` computed a value instead of updating the timer. Both compiled. Both were caught by tests, not by me.
- **A design I approve can have gaps.** In the first rules for the variable jump, taking damage closed the jump state. An AI assistant had suggested that rule and I had approved it. A player hit during a short jump would have gone higher. The TechLead showed it with numbers before any code was written.
- **The TechLead is wrong too.** In the ladder session it predicted the wrong failing test for two of the sabotages. Since then it reads the test setup before naming a test.
- **It is slower.** Writing logic myself takes longer than accepting generated code. That is the cost, and it is the point.
