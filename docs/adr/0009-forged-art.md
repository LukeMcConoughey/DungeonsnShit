# 9. Everything sculpted here, by code that sculpts

Status: accepted, 28 December 2026. Replaces [8](0008-modelled-art.md).

**Context.** The stock models moved well but were round, clean and friendly, and other games use them. The game should be
grimy and haunted, and nobody else's. Our first attempt at code-built art failed because it joined
primitives, not because it was code.

**Decision.** `das_forge` describes each thing as a distance field: shapes melted together, cut, torn and worn with noise. It
finds the surface, thins it out where it is flat, and paints it by curvature, height and hidden corners, so
grime sits where grime would. Forms were studied from arms, armour, burial and anatomy references, never copied.
The same pieces are photographed for the icons. The result is `assets/art.pack`, built ahead of time.

The motion is the exception. Convincing movement needs an animator, so the CC0 clips stay, refitted from toy
proportions to an adult skeleton.

**Consequences.** The look is ours and can change all at once. A new prop is twenty lines and twenty seconds. The
program is about 5 MB larger than with stock art. Faces and hands are the weakest part up close, which the camera forgives and a
portrait would not. An artist can still replace any single piece, as long as it ends up in the same pack.
