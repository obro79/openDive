# Mac validation record

Local preview 0.1.0 on macOS 26.7.3, arm64, with Rust 1.100.1. This record covers the local build. Remote CI and distribution have separate checks.

## Automated checks

`bash scripts/mac-check.sh` passed formatting, Clippy with warnings denied for this package, 26 Rust tests and an isolated GPUI window test. The test harness also contains a subprocess fixture and a separately invoked parsing benchmark. Cargo reported future Rust compatibility warnings in the transitive crates `block` and `proc-macro-error2`.

The packaging script verified the ad hoc code signature, native architecture and ZIP checksum. It extracted the archive, checked the embedded binary and resources for browser and Node runtime dependencies and launched that extracted app. The smoke run exercised AppKit initialization, initial focus, sidebar, starter shortcuts, the keyboard guide, draft classification, command filtering, no results, draft recovery, Return, Shift-Return, recent threads, dismissing an action, changing provider and connection validation. Screen attachment selection in local mode did not send a request.

The screenshots under `docs/native/` use synthetic threads and capture only the app's own window. Run this optional step on macOS 14.4 or later to reproduce them in a separate folder.

```sh
OPENDIVE_SMOKE_DIR="$PWD/dist/screens" dist/native/openDive.app/Contents/MacOS/openDive --smoke
OPENDIVE_SMOKE_DIR="$PWD/dist/screens-light" dist/native/openDive.app/Contents/MacOS/openDive --smoke --light
```

### Record the README demos

After building the app, install FFmpeg with the `palettegen` and `paletteuse` filters and run `bash scripts/mac-demos.sh`. This optional step needs macOS 14.4 or later. FFmpeg is only used for documentation. The isolated Mac window uses sample text, never submits a model request and never controls another app. The first example displays TextEdit as a synthetic destination and dismisses the proposal. It never opens TextEdit. The second selects ChatGPT and leaves the question unsent.

Inspect `dist/demos/commands.gif` and `dist/demos/models.gif` before copying them to `docs/native/`. Frames and timing manifests remain in the ignored `dist/demos/` directory. Add `--compact` to a screenshot run to test the 740 × 520 minimum window size.

## Disk image preview

On Apple silicon, `bash scripts/mac-dmg.sh` passed the native checks and packaged the 0.1.0 DMG with an Applications shortcut. The script mounted the image read-only, copied the app out, ejected the volume, compared the executable and notices, verified the ad hoc signature and launched the copy in an isolated home directory. All 529 dependency entries in the bundled notice file had text references. The Rust standard library notices are also included.

**Gatekeeper rejected the app** during a separate `spctl --assess --type execute` check. The preview has no Developer ID signature or Apple notarization. The isolated smoke test runs the executable directly and does not exercise first open from Finder. See [installation help](getting-started.md#install-the-mac-preview) and [release checks](launch.md#build-the-disk-image).

## Local performance sample

`bash scripts/mac-profile.sh` measured three consecutive launches of the packaged executable after the verification run. Times start at Rust's `main` and end at the first GPUI frame callback. They exclude the OS loader, interactive setup, live model latency and user permission prompts.

| Run | First frame | Full smoke | Peak RSS |
| --- | --- | --- | --- |
| 1 | 170 ms | 0.39 s | 95.80 MiB |
| 2 | 164 ms | 0.38 s | 95.89 MiB |
| 3 | 160 ms | 0.40 s | 96.11 MiB |

The three runs averaged 164.7 ms to the first frame and peaked at 96.11 MiB RSS. The original local bundle, before adding full notices for distribution, contained 17,356,009 bytes of files and the ZIP contained 7,229,953 bytes. The earlier Electron bundle used 277,064 KiB on disk and this preview used 16,960 KiB as measured by `du -sk` on the same Mac. Feature coverage differs. The comparison measures disk usage only.

## Still to verify

The provider tests used loopback HTTP servers and a Rust Codex subprocess fixture. A separate signed-out, isolated Codex 0.154.0 process responded to initialize and account lookup. No live model prompt was sent. A separate `--smoke --check-shortcut` run registered Control-Option-Space with Carbon and quit. Pressing it while another app owns focus, real preference writes, system permission prompts and actions against other apps remain untested.

Follow the [manual checklist](launch.md) for real accounts, device permissions, native confirmation, keyboard and pointer targeting, clean-machine installation, signing and notarization. Intel hardware and the minimum supported OS have not been exercised.
