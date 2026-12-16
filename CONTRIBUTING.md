# Contributing to openDive

openDive is a macOS desktop assistant written in Rust with GPUI and objc2. We welcome focused improvements that keep the app fast, inspectable, and safe to use on a real desktop.

## Local setup

- Use a supported macOS release with the Xcode Command Line Tools. Install them with `xcode-select --install` when needed.
- Install stable Rust with rustup. Run `rustup toolchain install stable` and `rustup default stable` if stable is not already active.
- Clone your fork and make a focused branch.

Run the native checks before opening a pull request.

```sh
bash scripts/mac-check.sh
```

Create a release-shaped local app bundle with the following command.

```sh
bash scripts/mac-build.sh
```

The build script writes its artifacts under `dist/native`. To build and test the [downloadable DMG](docs/launch.md#build-the-disk-image), use `bash scripts/mac-dmg.sh`. Both scripts run locally and leave publishing to the maintainer.

## Find your way around

| Source | Responsibility |
| --- | --- |
| [main](src/main.rs), [view](src/view.rs), [menu](src/menu.rs) | GPUI window, keyboard input, layout and macOS menus |
| [session](src/session.rs), [assistant](src/assistant.rs) | Thread context, connection validation and proposal review |
| [models](src/models.rs) | Codex, Chat Completions and Ollama transports |
| [actions](src/actions.rs), [mac](src/mac.rs) | Command grammar, target checks, input events and global shortcut |
| [capture](src/capture.rs), [dictation](src/dictation.rs) | ScreenCaptureKit, AVAudioEngine and Speech bindings |
| [smoke](src/smoke.rs) | Packaged-window checks using synthetic data |

[Design guide](DESIGN.md) · [Package validation](docs/validation.md) · [Release checklist](docs/launch.md)

## Working agreements

- Keep each pull request narrow and explain the user-facing change, the macOS version tested, and any validation you could not run.
- Add focused tests for behavior that can run without desktop permissions or a provider account.
- Run `rustfmt` on Rust files you change. Do not add dependencies without explaining their need and maintenance cost.
- Keep credentials, personal recordings and screenshots, local settings and release artifacts out of Git. For documentation, use only synthetic app-window captures from the [isolated demo](docs/validation.md).
- Preserve the Rust-only native boundary. Changes should use GPUI, objc2, or a documented macOS framework interface rather than handwritten Objective-C.
- CI runs the macOS native checks and regression coverage. A passing local check is useful before CI, though CI remains the merge gate.

## Command and privacy constraints

Literal commands route through the local command grammar and execute one action at a time. Keep this path deterministic and separate from model output.

Model-proposed actions require a visible review. A review approval expires after 45 seconds. Do not weaken target checks, secure-input protections, or the cancellation path.

Provider keys are ephemeral. Do not persist, log, forward, or expose them to applications launched by openDive.

Session state supports up to 32 session threads and retains at most three prior model exchanges per thread. Preserve those limits unless a review changes the privacy model explicitly.

Speech recognition runs on device. openDive does not automatically start screen sharing. Any change touching audio, permissions, desktop input, or model routing needs tests and a clear privacy note in the pull request.

## Pull requests

Describe the problem, the implementation boundary, and the validation result. Link an existing issue when one exists. Review feedback may ask for a smaller change, additional tests, or a security assessment before merging.

By contributing, you agree that your work is available under the repository's MIT license.
