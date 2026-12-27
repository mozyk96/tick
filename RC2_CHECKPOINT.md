# Tick 1.0.0-rc.2

Compiler-focused release candidate under the revised release sequence
in RC2_DESIGN.md. See RC2_PROGRESS.md for changes and verification.
The native source tree, Linux executable, seed and tests are included.

    ./bin/tick --version
    sh bootstrap/bootstrap.sh -o build/tick

Legacy SDK compatibility remains for RC.3. Full proof-driven safety and
hosted target verification are RC.4 gates. Cross-target object emission
does not certify hosted runtime behavior.
