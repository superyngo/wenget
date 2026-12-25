# Changing heuristics

How to change a rule that sorts real-world input by guesswork.

### 1. Snapshot the result over all real input before changing a classification rule

Five faults in how release file names were filed by platform were fixed one rule at a time. First the
current result for every asset of all 93 packages was stored (`181f326`), and each step was accepted
only after its diff was reviewed; a package losing its only asset for a platform blocked the step
(`b9fbb03`, `0780183`, `0b7f590`, `ac66283`, `1cccf44`). The diff names what a rule takes away, which
tests of the reported cases do not.

A tighter rule also meets what the old one already installed: variants no longer offered would have
made every `update` fail (`1cfa962`). The snapshot does not find wrong results it already holds: the
tvOS, watchOS and visionOS builds were found by installing in a container (`41aa559`).

- Sent (2026-12-25) → wens-dev-principles: `debug` rule beside `debug.freeze-table`: snapshot the whole real input first, review the diff, handle state made by the old rule

## Cases

- [2026-12-19 audit](../audit/2026-12-19-full-codebase-audit.md): PL-2 to PL-6
- [Fix plan](../plan/2026-12-21-audit-fixes.md), Phase 3
