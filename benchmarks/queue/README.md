# Paired Rune Builder trial

See the [first pair and post-tuning run](results.md) for results, observed limitations and frozen evidence. The trial harness generates new projects under the ignored `build/benchmark` directory. Use the same installed `rf` binary and dependency checkout across a comparison. Treat the judge and previous results as evaluator-only. The isolation here relies on builder instructions and separate directories, with no OS sandbox.

Give each fresh builder the [same brief](brief.md), the same model and tool access, a private working directory and one frozen skill. Use the same Factory version, dependencies and warmed target. Never show the other attempt or [acceptance tests](acceptance.rs). Builders only change their example, using attempt.ps1 start before reading, build for each compilation attempt, test for each local test run and finish for final verification and three renders. The evaluator runs evaluate.ps1 once per submission and retains the event log and score. Set a new lowercase ID for every attempt.

```powershell
pwsh -File benchmarks/queue/prepare.ps1 -Id maple -Skill .agents/skills/rune-builder
# Have a fresh builder complete build/benchmark/maple/brief.md using its skill directory.
pwsh -File benchmarks/queue/evaluate.ps1 -Id maple
python benchmarks/queue/compare.py maple
# Verify the published events, case outcomes, fixture hashes and rendered images.
python benchmarks/queue/compare.py
```

## Scoring fixed before the trials

Report the first compilation outcome, elapsed seconds from start to first successful build and to final successful verification, and failed build/test/finish checks as a proxy for correction rounds. This measures wall time including cache contention. Count the eight runtime cases equally and disclose failures. Judge each submission's 960-point light and dark and 480-point light renders for legibility, uncropped primary controls, clear hierarchy and theme differentiation, one point per criterion across all images. Inspect implementation for reused modules and redundant reimplementation of behavior already in the dependency. Count source lines including local tests as context only. Avoid a composite score. One pair demonstrates a result on this task and cannot estimate general speedups.
