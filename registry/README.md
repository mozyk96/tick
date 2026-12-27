# Tick library registry

The index is deliberately a small, versioned, append-only text file. Each
library is maintained in a separate repository by its authors.

To publish a library:
1. Build and test a source or native .tkl with `tick pack`.
2. Include `library.tkl`, source, README and license in the repository.
3. Make a Git commit. Compute SHA-256 of the exact committed library.tkl.
4. Open a pull request appending a record to `index.txt`. Do not edit an
   existing name/version entry. Publish a new version for changes.

Format (LF, ASCII, final newline required):

```text
TICK-REGISTRY-1
name|version|https://github.com/owner/repo@40-lowercase-hex-commit|64-lowercase-hex-sha256|SPDX-license
```

The above is a schema illustration, not a valid entry. The checked-in index
starts empty. Do not add placeholder packages.

Consumers clone a trusted index separately, then run:

```sh
tick registry check /path/to/index.txt
tick registry add /path/to/index.txt name 1.0.0
```

The compiler checks the pinned commit, raw archive digest, internal name and
version, and existing package lock rules. There is no implicit network access
during compilation. Registry metadata is not a security signature. Review
source, license and provenance before accepting a PR. Dependencies must be
installed explicitly, and native objects should be treated as executable code.
The registry server/repository is not yet published.

## Check for updates

Build from the verified Linux 1.1.0 seed with
`sh bootstrap/bootstrap.sh --dev -o build/tick-dev`. This mode requires
identical stage 1 and stage 2 binaries. The default release check additionally
requires equality with the seed.

From a project directory or a subdirectory, run `tick outdated <index>`
with a trusted local index. The command compares direct dependencies by
name across all major versions. It considers only plain numeric X.Y.Z
versions without leading zeros, prerelease labels or build metadata.
A newer version is informational and may be incompatible. The check does
not download archives, verify their contents, or modify any files.
Exit status is zero on a successful check, even if updates are available.

## Upgrade a locked library on Linux

```sh
tick outdated ./index.txt
tick update ./index.txt demo 1.1.0
tick test
```

Choose one exact newer X.Y.Z version at a time. The repository must match
the original source. The compiler checks the old cache digest, the lock,
the new Git commit and SHA-256, and the package name and version. Local
archives cannot be silently replaced by a registry package.
Keep project.tkc and tick.lock in version control. Avoid concurrent edits.
The updater stages the archive and metadata and restores the original files
if a rename fails. The three renames are not one crash-atomic operation.
After interruption, inspect .tick-deps/.update for old.tkl and old.tkc
before removing the working directory. A project on a filesystem without
hard links cannot use this update path.
