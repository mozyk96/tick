# Development checkpoints

These commits are buildable source snapshots, not released SDKs.
The last released SDK version remains in VERSION until the next beta is packaged.

## Beta.2 checkpoint 1

- Native build and check report up to four independent function-body errors.
- Later errors are collected in fresh lowering arenas; partial IR is never emitted or cached.
- Parser errors, declaration errors and range verification errors still stop the affected phase.
- Regression test checks three independent bodies, failed output suppression and a valid build.

Build from the verified prior seed:

    sh bootstrap/bootstrap.sh --dev

The resulting compiler is build/tick; set TICK_STDLIB to the repository's stdlib when running it directly.
