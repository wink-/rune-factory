# Room Book trial

A fresh coding agent built a community center booking screen in **7 minutes 25 seconds** and passed **8 of 8** withheld interaction checks. This is one trial on an in-memory example with a warmed build target. It provides no estimate of general success rates, time saved, or readiness for real reservations.

![Room Book with an hourly occupancy strip, reservation form and cancellation controls](../../docs/gallery/rooms-light.png)

[Dark theme](../../docs/gallery/rooms-dark.png) · [480-point view](../../docs/gallery/rooms-narrow.png) · [Brief](brief.md) · [Submitted Rust](submission/main.rs) · [Test cases](acceptance.rs) · [Score](score.json) · [Timing log](events.jsonl)

## What the builder did

The builder used Rune Extras for the visual design and Rune Kit for the controls. It separated day and room state from the view, kept a single undo snapshot and wrote five local tests. The first compilation succeeded 166.544 seconds after the timer started. Two local test attempts failed during development. The final run finished at 445.449 seconds, including formatting, strict Clippy, local tests and three renders. No human corrections or evaluator feedback were supplied to the builder.

The evaluator checked the three images for readable labels, visible primary controls, hierarchy and theme differences. The 960-point view places the form beside the bookings. At 480 points the form sits above the list, with all eight hours and both initial cancellation buttons visible. Free and busy slots use text as well as color.

## Independent checks

| Interaction | Result |
| --- | --- |
| Switch rooms and verify starting hours | Pass |
| Reserve between two existing bookings and check sorted order | Pass |
| Reject overlapping ranges and correct the draft | Pass |
| Reject an empty title and hours outside the day or in reverse order | Pass |
| Allow the same time in different rooms | Pass |
| Cancel, change rooms, undo once and try again | Pass |
| Undo after a successful booking followed by a rejected one | Pass |
| Operate the narrow layout, change theme and reserve at opening time | Pass |

The tests use Rune's offline runtime and the interface specified in the brief. They exercise pointer and keyboard input and query the app's reported state. The trial covers a single day with whole-hour reservations. It excludes persistence, simultaneous users and OS-level assistive technology.

## Reproduce the checks

From the repository root with the [build prerequisites](../../README.md#install) installed, run the following command.

```powershell
pwsh -NoProfile -File benchmarks/rooms/replay.ps1
```

This creates a fresh project under `build/room-replay`, copies the saved submission, runs its own tests and Clippy, then adds the independent checks to that scratch copy. It does not time a new builder.

## Trial conditions

The builder received a fresh conversation, the brief, the [Rune Builder skill](../../.agents/skills/rune-builder/SKILL.md), a prepared Studio project, access to pinned dependencies and a 12-minute budget. It used the [timing script](../queue/attempt.ps1) from the repair queue harness. The scaffold was prepared with an isolated 0.3.0 CLI during release testing. The builder was permitted to change only the example. The evaluator froze the brief and eight tests before the timer started, checked their hashes and used the [evaluation script](../queue/evaluate.ps1) on a copy after submission. The score records both input hashes with LF line endings.

Isolation relied on separate directories and instructions on a shared Windows machine. Packaging jobs ran concurrently and shared some compilation resources. The tests are now public, so use a new brief and new withheld cases for future independent trials.
