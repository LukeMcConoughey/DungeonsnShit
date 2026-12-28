# 6. All power is a list of effects

Status: accepted, 28 December 2026

**Context.** Build variety comes from items, boons, sets and skills interacting. Special-case code for each would grow without limit.

**Decision.** Every source of power is a list of `Effect` values from one small vocabulary: stats, procs, conversions, extra
projectiles, area, bonuses against statuses. Procs cast ordinary abilities.

**Consequences.** Interactions nobody planned work by themselves, and occasionally too well. Proc depth is capped, and the bots are
there to catch the rest. An idea that does not fit needs a new variant, which is a deliberate speed bump.
