# Anti-Brain-Rot

*Why I refuse to let AI do my thinking, and the four rules I use instead.*

One of my university professors once asked: "Why are you an engineer?" This document is my answer for a time when AI can write the code.

## The problem: the competence illusion

When an AI writes your Bevy system in seconds and it runs without errors, your brain files it under "I did this." But the hours of struggle that would have built the understanding never happened, so the understanding was never built.

It shows up later. The game grows, the borrow checker objects, and you cannot fix the error, because you never really wrote the code. At that point you are not the architect. You are a courier carrying messages between the model and the compiler.

## The mindset: the curious student and the classmate

- **The AI** is the classmate who read all the documentation at three in the morning. Knows a lot, explains fast, and sometimes gets confused and overcomplicates things.
- **I** am the curious student who refuses to hand in code I cannot draw on a whiteboard. I own the project. I decide what goes in.

## Four rules

### 1. The whiteboard test

If I cannot draw what a piece of AI code does on an empty whiteboard, with boxes and arrows ("this system runs here, it changes that component"), it does not go into the project. I go back and ask: "Explain this like I'm a first-year student." I have the right not to understand, and I use it until I do.

### 2. No copy-paste in the soul of the game

In the mechanics that make the game what it is (combat, movement, the main state machine), copy-paste is banned. I put the code on screen and type it by hand. Muscle memory comes from typing, not from pasting.

### 3. Break it on purpose

If I don't understand a piece of code, I break it first. Turn `&mut T` into `&T`. Reorder a Bevy system set. Until the compiler shows me the red error, I don't really know why the code has the shape it has.

### 4. Hand over the grunt work, keep the soul

- **Grunt work (AI does it):** aligning UI, loading fonts and sounds, window settings, boilerplate. Here the AI is a copy-paste assistant. I hand this off to buy time.
- **Soul (I write it):** collision math, ECS query architecture, jump acceleration. Here the AI only mentors: "Don't write the code. Tell me step by step what logic I need to reset the jump in mid-air."

---

> The moment you say "I don't get it, but it works, leave it," you've lost control.
>
> The moment you say "It's not going in until I understand it. Explain the logic," you're the senior architect of your project, even in your first year.

These four rules are the reason the protocol in [METHODOLOGY.md](../METHODOLOGY.md) exists. The protocol is how I keep them when I'm tired, in a hurry, or the AI's answer looks good enough.
