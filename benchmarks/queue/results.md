# Repair queue trial · 12 December 2026

The revised skill cleared the same [eight acceptance cases](acceptance.rs) as its predecessors. The clearest difference was the path to a working submission. Cedar had no failed checks. Its builder credited the guidance on field-specific search and restoring input focus. The earlier attempts helped identify both problems.

## Results

Each row is a fresh builder on the same [brief](brief.md). Time runs from the start event through the indicated successful command. The final time includes the builder's own checks and rendering. Independent evaluation came afterward. The [rubric](README.md) was fixed before the first attempt.

| Frozen skill | First build | To build | To final verification | Failed checks | Independent cases | Visual review | Rust lines incl. tests |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Alder · before Extras guidance](results/alder.json) | Pass | 138.9 s | 339.3 s | 5¹ | 8/8 | 4/4 | 705 |
| [Birch · with Extras guidance](results/birch.json) | Pass | 151.8 s | 336.5 s | 2 | 8/8 | 4/4 | 749 |
| [Cedar · after the five apps](results/cedar.json) | Pass | 121.2 s | 172.6 s | 0 | 8/8 | 4/4 | 666 |

¹ One Alder finish failure came from the harness checking formatting in unrelated dependency code. The check was scoped to the trial package. That leaves four other failed checks for Alder. Failed commands are a proxy for corrections. They include checks during polish and omit changes a builder made before invoking a command.

All three passed numeric sort, initial contents, selection identity, intersecting filters, recovery, rejected and corrected edits, insertion and compact controls. Their own tests numbered seven, five and four respectively. The independent cases use Rune Runtime and read-only state probes. They do not score the builders' own tests.

## Visual review

All three kept primary controls visible and legible, separated the queue from its controls and rendered distinct light and dark surfaces. Birch showed an explicit sort cue. Cedar kept a separate Edit button beside the hours. The four binary criteria did not distinguish these differences. These are human-readable judgments from an agent inspection, with no blinded human panel or automated accessibility certification.

| Attempt | 960 × 600 light | 960 × 600 dark | 480 × 600 light |
| --- | --- | --- | --- |
| Alder | ![Alder light](../../docs/gallery/queue-alder-light.png) | ![Alder dark](../../docs/gallery/queue-alder-dark.png) | [Narrow](../../docs/gallery/queue-alder-narrow.png) |
| Birch | ![Birch light](../../docs/gallery/queue-birch-light.png) | ![Birch dark](../../docs/gallery/queue-birch-dark.png) | [Narrow](../../docs/gallery/queue-birch-narrow.png) |
| Cedar | ![Cedar light](../../docs/gallery/queue-cedar-light.png) | ![Cedar dark](../../docs/gallery/queue-cedar-dark.png) | [Narrow](../../docs/gallery/queue-cedar-narrow.png) |

## Reuse and changes to the skill

All three used `Data<Job>` for indexing, filtering, validated updates and insertion, with native Kit `Table` and `TableState`. Each needed a custom toolbar because the brief restricted search to one field and required a two-filter reset. The standard Grid searches all indexed fields. No builder reimplemented the sort or indexing engine. All retained some local draft and selection glue. Alder reused the new design tokens. Birch and Cedar defined their own themes, an opportunity to reuse the shared palette and type scale while retaining custom branding. Lines of code alone do not measure redundancy.

The [table reference](../../.agents/skills/rune-builder/references/data-tables.md) now distinguishes field-specific search from grid-wide search and gives the tested focus target. A new starter regression types after clearing both filters. The old target left 1,000 rows on screen when 250 should remain. The fixed example passes. Cedar used the guidance before the starter was reinstalled. After Cedar, we added its keyboard header pattern, the CLI design lookup and the settled graph capture note. Those last documentation additions were validated locally and have not had a fourth builder trial.

## Interpretation and reproducibility

Windows, Rust 1.99.1, Rune `a43162475f413393d37418984faef4b4059c534f`, the same model family and local Factory scaffold, warmed dependencies and prelinked Rune Extras. Each builder had its own directory and skill copy. The first pair ran concurrently and contended for a Cargo target. Cedar ran later and also shared the build target with other verification. Between the pair and Cedar, the library acquired form, tree and workflow APIs. The table APIs used by the queue stayed the same. The earlier pair was within three seconds. Cedar finished about 164 seconds sooner than Birch in this run. One attempt per condition on a familiar task cannot separate learning from scheduling, agent variation, harness changes or extra polish.

The JSON records retain the start and completion events, SHA-256 hashes for the frozen skills, brief, acceptance tests, submitted Rust files and PNGs, and per-case results. Full scratch projects and logs remain under `build/benchmark/<id>`. For a stronger estimate, rotate independent builders and version order over several unseen tasks, prevent build contention and keep the dependencies and harness fixed.
