# 8. One artist's models, baked into one pack

Status: replaced by [9](0009-forged-art.md), 28 December 2026. Replaced [7](0007-generated-art.md).

**Context.** Shapes built by code looked amateur, and more code would not have fixed that. Figures need an artist's
proportions and an animator's timing.

**Decision.** Use the KayKit packs by Kay Lousberg, which are CC0 and all by one hand, so they match. `das-tools bake-art`
reads the glTF files and writes `assets/art.pack`: meshes, 83 animation clips and 242 props in our own compact format,
built into the program. Recolouring, dirt, wet stone, rim light and glow are done in our shaders, so the
result looks like this game and not like the packs. Spell effects, textures and sounds stay generated.

**Consequences.** Figures and rooms look finished and move well. The program is about 9 MB larger. Other games
use the same models, so the grading and lighting carry our identity until we commission our own. A replacement only has to
come as glTF and go through the same baker.
