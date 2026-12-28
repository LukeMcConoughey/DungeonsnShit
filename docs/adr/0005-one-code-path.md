# 5. Single player is a local server

Status: accepted, 28 December 2026

**Context.** Separate offline logic is where bugs hide, because developers mostly test one of the two.

**Decision.** Solo play starts a real server inside the client and talks to it through an in-memory connection. Hosting is the
same thing with a socket added. The only difference is that solo play may pause.

**Consequences.** Every solo session tests the network path. Solo costs a snapshot encode and decode per tick, measured
in microseconds.
