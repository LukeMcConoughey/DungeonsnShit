# 7. Art and sound made by code, for now

Status: replaced by [8](0008-modelled-art.md), 28 December 2026

**Context.** The slice needs a consistent look. We have no artist, and mixed free assets look like mixed free assets.

**Decision.** Models are built from primitives, textures from noise, and sounds from oscillators, all at start-up. Fonts are the only files.

**Consequences.** One coherent style, a small download and no licensing questions. It has a ceiling, and an artist should replace
it once the game has earned one. Actors, materials and sounds each have a single place where that swap happens.
