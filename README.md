# Keeping the Thinking: AI Agents Without Cognitive Offloading

[![CI](https://github.com/sertsalih22-oss/KeepingtheThinking/actions/workflows/ci.yml/badge.svg)](https://github.com/sertsalih22-oss/KeepingtheThinking/actions/workflows/ci.yml)

> A first-year CS student's protocol for building a Rust/Bevy game with AI agents without outsourcing the thinking, and the session logs that show it working.

## The problem

An AI agent can write working Rust in seconds. The code runs, and it feels like progress. But the struggle that builds understanding never happened. Weeks later the borrow checker objects, and you cannot fix code you never really wrote. You are no longer the engineer; you are a courier between the model and the compiler.

I am a first-year computer engineering student building a Metroidvania/roguelite in Rust with Bevy. I wanted the speed of AI agents without that trade. This repository documents the protocol I use and the evidence that it works.

## The protocol

Two modes, chosen by the kind of work:

- **Feature mode** (new mechanics): a Builder agent writes the plumbing and failing tests and leaves `todo!()` where the core logic goes. A Judge agent attacks those tests: are they real, or tautologies? A TechLead agent then teaches the logic and I write it.
- **Polish mode** (tuning and fixes): I work with the TechLead agent directly, and it checks its own work in place of the Judge.

```mermaid
flowchart LR
    Me["Me: game design, writes the core logic"]
    TL["TechLead: mentor, technical design, judge"]
    B["Builder: plumbing + failing tests, leaves todo!()"]
    J["Judge: attacks the tests"]
    R["Handover report"]

    Me -->|goal| TL
    TL -->|feature mode| B
    B --> J
    J -->|approved| TL
    TL -->|explains, dictates or reviews| Me
    Me -->|types the logic, tests go green| TL
    TL --> R
```

**Rules that do not bend:**

1. Agents never write core game logic: movement, combat, state machines. They write plumbing and tests. This rule dates from Oct 6; the first two rows of the table below come from before it.
2. Tests are approved before implementation starts.
3. A test cannot go green without code I typed myself.
4. After it works, I break it on purpose and predict the compiler or test result before running it.
5. No session ends without a handover report.

Full write-up: [METHODOLOGY.md](METHODOLOGY.md). The mindset behind it: [docs/ANTI-BRAIN-ROT.md](docs/ANTI-BRAIN-ROT.md).

## Evidence: the scaffolding comes off

The goal is not to depend on the agents forever. Across sessions, the guidance gets thinner.

| Session | Work | What I did | Guidance | Tests | Verification |
| --- | --- | --- | --- | --- | --- |
| Oct 3 | Arena door lock | Built in an earlier setup where agents could still write code; who wrote which line was not recorded | Pre-protocol | 13 | |
| Oct 5 | Room-scoped door lock | Spotted that the lock checked enemies globally, so unrelated rooms locked too. The fix was written before the protocol, so authorship is not separated | Pre-protocol | 26 | |
| Oct 6 | Split a "god system" into an input → gravity → sweep pipeline | Wrote the split line by line, learning from compiler errors E0425 and E0308 | Dictation | 31 | |
| Oct 10 | Jump, drop-through platforms, ledge climb, roll | Wrote the core logic; agents wrote the plumbing and tests | Dictation | 104 (from 31) | 62 deliberate mutations, all caught by tests; the Judge found a dead-end tunnel lock in the roll design |
| Oct 12 | Roll cancel | Derived both cancel conditions from the rule myself; fixed my own wrong condition by asking why; predicted a sabotage outcome before running it | Thinned dictation | 108 | 7 deliberate mutations, all caught |
| Oct 15 | Ladder climbing | Wrote the core logic as eight tasks (ladder search, top tiles, the state machine, four guards in other systems, the chain order); an inverted overlap filter was my bug, found by reading what five red tests had in common | Dictation | 177 | 115 deliberate mutations, all caught; the Judge found the player jittering at the ladder top from about 6.7% of start heights, now locked by a test that tries 82 start heights |
| Dec 23 | Two movement bugs: dropping through platforms while running, timers frozen while climbing | Guessed each cause from the symptom alone, then wrote both fixes; the first took three attempts | Symptom and red tests only | 551 (from 531) | The Judge found a wrong fix that passed every test; now locked by a test |
| Dec 26 | Variable jump height | Designed the rules, wrote all of the logic, picked the gravity multiplier by playing | Rule list and test names, no dictation | 573 (from 551) | 30 deliberate mutations, all caught; two of them passed until two independent Judges (Opus and Gemini) found them |

The curve is not a straight line. The ladder was a bigger new feature than the roll cancel, so the dictation came back for it. Thinning is per task, not per calendar. The game's test count also grew between Oct 15 and Dec 23 through combat and level work that is not shown here.

What the agents still own is the technical design. I make the game design calls and write the core logic, but the architecture, the system order and the shape of the state machines have mostly come from the TechLead and the Builder. That is the next piece of scaffolding to come off. Variable jump height (Dec 26) is the first step: the rules and the shape of the state were my design. The agents still wrote the tests, and the TechLead found a gap in a rule that an AI assistant had suggested and I had approved.

Two bugs from the Oct 10 session show why the tests matter. An unparenthesized `2h / t * t` made gravity 14 times too weak: the type system accepted it, a test did not. And `timer - dt > 0` computed a value without updating the timer; again a test caught it.

## What is in this repository

```text
├── README.md
├── METHODOLOGY.md          # the protocol in full: roles, modes, rules, how the scaffolding comes off
├── docs/
│   └── ANTI-BRAIN-ROT.md   # why: competence illusion and the four rules against it
├── .agents/                # the TechLead instructions and the real Builder/Judge prompts from the roll and ladder work (Turkish)
├── reports/                # five real handover reports, sanitized, in English with the Turkish originals
└── movement/               # the mobility code (variable jump, drop-through, ledge climb, roll, roll cancel, ladders), extracted with its tests
```

The module is extracted from a private project. Each snapshot commit names the private commit it came from; the original development log is in `reports/`. Run `cargo test` inside it to check the tests yourself.

Test counts differ from the table above: the table counts the whole game, the module only the movement code. In the module: snapshot 1 has 50 passing and 29 failing (the roll logic is still `todo!()`), snapshot 2 has 79 passing, snapshot 3 has 83, snapshot 4 has 149, snapshot 5 (the two fixes) has 169, snapshot 6 (variable jump) has 189.

## Running the tests

Requirements: Rust 1.85 or newer (edition 2024). Cargo pulls in Bevy 0.19.1; the first build takes a while.

```sh
cd movement
cargo test
cargo test measurement -- --nocapture   # prints the measured jump, gap and roll numbers
```

## Language

Commit messages and the agent prompts in `.agents/` are in Turkish, my first language. They are kept as they were written. Everything else is in English.

## What is not here

The game itself is private and in development. A playable demo and a level design breakdown will follow.

## In one sentence

I use AI for plumbing, auditing and, so far, most of the technical design; the game design and the core logic stay in my hands.

## License

MIT. See [LICENSE](LICENSE).
