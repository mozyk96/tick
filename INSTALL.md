# Tick Setup 1.1

Tick Setup installs Tick 1.0.0-beta.1 and recognizes managed legacy 1.0.0–2.0.0 installations (the previously shipped releases). Its
installation policy lives in Tick (installer/backend.tk). A narrow native
filesystem bridge supplies file-kind and executable permission operations.

## Linux x86-64

The current distribution targets glibc 2.34 or newer on x86-64. No sudo or
distribution package manager is required for installation. Native application
builds still require a working system linker/driver (cc); the graphics component
requires Wayland, EGL/GLES, Vulkan loader, Cairo and Pango system libraries.
Glide 2.0 SVG icons require librsvg. Use `glide --version` to identify the installed graphics bundle.
Musl-only distributions and other CPU architectures need separate native builds.

After extracting the CLI distribution, run one command:

```sh
sh Tick-Setup/install.sh
```

Custom install, without graphics or examples:

```sh
sh Tick-Setup/install.sh --prefix "$HOME/dev/tick" --no-graphics --no-examples
```

The bootstrap script in the source tree also supports a local archive with a
pinned SHA-256, or an HTTPS URL with the pinned digest. Use the digest provided
by the release publisher, not a digest from an untrusted download.

```sh
sh packaging/install.sh --archive Tick-Setup-Linux-x86_64.tar.gz --sha256 PUBLISHED_SHA256
```

Release downloads and their checksums are listed at
https://github.com/mozyk96/tick/tree/linux-x86_64. Shell integrations use managed
launchers in ~/.local/bin and a managed PATH entry for bash, zsh, fish or a
POSIX profile. Log out or open a new shell if necessary. Use --no-path to
skip all PATH changes.

## Manage installed files

```sh
tick --version
tick --update --check
tick --update
tick-setup verify
tick-setup rollback
tick-setup uninstall --path
```

For another installation directory, add --prefix with its absolute path.
To repair or install another package, pass --source with the absolute
path to its extracted payload, and optional --no-docs, --no-examples,
--no-graphics, --path. Repair can replace damaged tracked files but refuses
an unmanaged directory or unknown content. Keep personal projects outside
the installation directory. A valid previous generation is retained for rollback.

## Layout

Linux defaults to ~/.local/share/tick; Windows defaults to %LOCALAPPDATA%/Tick.
Each root contains .tick-setup, current/ (active compiler and SDK), and
previous/ (rollback generation if present). Setup verifies a SHA-256 manifest,
stages the chosen files, and checks them before publishing the current directory.
A leftover stage, swap or lock after an interrupted install is deliberately
not automatically removed; inspect and back it up before recovery. This is
not a power-loss-proof transaction or a signed update service.

## Graphical setup (Linux preview)

After extracting the graphical package, run `./setup-gui.sh`. The GUI uses
native Tick and Glide on TLGP. Browse opens KDialog on KDE, or Zenity;
if neither is available, install one or use the CLI with `--prefix`.
The selected directory is the installation root, not the parent directory.
Only an empty or already-managed root is accepted. CLI maintenance remains
available after installation. The Linux GUI currently requires Wayland.
The GUI starts the trusted CLI as a child process and displays indeterminate
progress while waiting. Closing the GUI does not terminate an active install;
the child is allowed to finish. Tab/Shift+Tab and Enter/Space navigate controls.

Build from source with `sh packaging/build_cli.sh` and
`sh packaging/build_gui.sh`. Preview screenshots use actual headless TLGP
framebuffer capture. They do not execute an installation. The bundled
DM Sans fonts (SIL Open Font License) are registered only for the GUI
process; the installer falls back to a system font if unavailable.

For Windows, the build entry point is `sh packaging/build_windows.sh`;
`setup-gui.cmd` launches the GUI and companion CLI. The folder picker uses
the Windows shell. Keep the `fonts/` directory from `installer/ui/` beside
`setup.gld` when assembling the Windows distribution. The MinGW toolchain and native Windows runtime are not
available on the reference host, so this build remains unverified.

When the Windows package is built, its graphics component includes
`glide-check.exe`, `glide-native.exe` and the matching DirectX object adapter.
The native tools accept an explicit GLD path, and the runner accepts an
optional shader path, hardware/software mode, shader name, FPS and binding
pairs. Select DX11/DX12 through the `TLGP_BACKEND` environment variable.
Windows linking and execution must still be verified on the target.

Linux installed Glide uses its bundled runner/checker rather than writing
build artifacts into the managed installation. `glide build OUTPUT` uses a
temporary adapter build and writes the requested executable outside the SDK.

## Linux updates and completions

For the first upgrade from 1.0.0, install 1.1.0 at the same prefix with
the same component choices. Close applications using the SDK first.
From a managed 1.1 installation run:

```sh
tick --update --check
tick --update
tick --update --rollback
```

Updates use Bash, curl, GNU coreutils, tar and gzip. The GitHub
linux-x86_64 branch supplies channel.txt and the versioned archive via HTTPS.
SHA-256 protects against corruption, not compromise of the publisher.
To pin a digest obtained independently, run
`tick --update --archive FILE SHA256`. The updater preserves installed
component groups and refuses a same-version install or downgrade.
Setup retains one previous generation. When rolling back to 1.0, use the
1.1 Setup executable for further recovery because 1.0 cannot parse the 1.1
manifest. Keep the extracted installer until you have verified the upgrade.

To enable completions, source the output of `tick completions bash` or
`tick completions zsh` in the corresponding shell after completion setup.
For Fish use:

```fish
mkdir -p ~/.config/fish/completions
tick completions fish > ~/.config/fish/completions/tick.fish
```

### Independent SDK libraries (1.1.1+)

The Linux SDK includes Glide 2.0.0. Run `tick libraries` for installed versions.
`tick update glide`, `tick update tlgp`, `tick update phys`, `tick update math`
and `tick update --all` use the stable SDK-specific library channel.
These commands need Python 3 and curl and do not update the compiler.
`tick outdated` checks versions; `tick rollback glide` restores a previous compatible Glide update.
If a library has no newer version, the command reports that without reinstalling it.

### Setup detection and updates

Use `tick-setup status --prefix DIR` to detect a managed installation, and `tick-setup update --source PAYLOAD --prefix DIR` to install a newer verified local package. On Linux, `tick-setup update --prefix DIR` checks the stable online SDK channel using the installed compiler. GUI Setup detects the selected installation and offers Update, Repair, or Check updates. Independent libraries still use `tick update NAME`.

## Restarted release line

The former 1.0.0–2.0.0 releases are Legacy / Experimental. To migrate, explicitly run the verified beta Setup installer; it preserves the current installation for rollback. The old updater cannot interpret beta versions and stays on the old channel. The new updater uses isolated sdk-v1-channel.txt metadata and compares beta, RC and stable versions in order. Library releases are pinned to the exact SDK generation.
