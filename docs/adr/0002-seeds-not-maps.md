# 2. Send the seed, not the map

Status: accepted, 28 December 2026

**Context.** A floor is several thousand tiles plus contents. Clients need it for prediction, collision and drawing.

**Decision.** Both sides generate it from a 64-bit seed. The generator uses integers and our own PCG random
numbers only, never `f32` maths that could differ between compilers. The server sends a checksum, and a client that
disagrees is disconnected with an explanation.

**Consequences.** Joining is instant and floors can be shared as numbers. Any change to the generator changes every seed,
so it counts as a protocol change. A cheater can see the layout of the floor; they cannot see who is in it.
