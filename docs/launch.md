# Mac release checklist

Record the revision, macOS version, chip, archive checksum and a pass, failure or skip for each check. Use a clean test account, a blank TextEdit document and synthetic prompts. Keep credentials, recordings, screenshots and private transcripts out of reports.

## Check the local package

Run from the repository root in a logged-in graphical session on macOS 14 or later. Use a native shell with stable Rust and Xcode tools. This replaces the local package under `dist/native`.

```sh
OPENDIVE_SIGN_IDENTITY='' bash scripts/mac-check.sh &&
  bash scripts/mac-profile.sh
```

- [ ] Check formatting, Clippy, tests and the smoke run from the unpacked ZIP. Stop on any failure. If the window cannot open, check the graphical session. On Apple silicon, leave Rosetta and retry in an arm64 shell.
- [ ] Record bundle and ZIP sizes, mean first frame time and maximum peak RSS across three runs. Smoke elapsed time includes the whole scenario. Investigate regressions on the same hardware.
- [ ] Quit other copies, extract the matching ZIP into a fresh folder and open that app in Finder. Repeat on each architecture offered for download. Automated checks leave real accounts and permission prompts untested.

## Exercise the GPUI window

- [ ] Press ⌘N and type immediately in the centered composer. In local mode send `open calculator`. Check that the composer stays below the transcript while scrolling and resizing in light and dark appearances.
- [ ] Create a second thread. Collapse Recent with its chevron, toggle the sidebar with ⌘B, find the first thread with ⌘K and verify its transcript. Open the model picker with ⇧⌘M, change the selection and check the displayed destination. Press Esc to close a panel and ⌘L to resume typing.

## Test consent and recovery

Get the tester’s permission before using accounts, incurring charges, granting macOS access or sharing screen content. Record skipped cases explicitly.

- [ ] Open Connections with ⌘, and ask a harmless question on each supported connection. Confirm a real reply. For ChatGPT check Codex sign-in and reopen the app. For a compatible API verify the trusted HTTPS address and model before entering a test key. For Ollama check the local server and exact installed name with `ollama list`. Try a missing model, then correct it and retry. Quit and reopen to verify the entered key and session threads are gone.
- [ ] Deny each requested permission first. Check for a helpful error and no unintended action. Grant only the permission under test in System Settings → Privacy & Security. Check the exact app copy and relaunch if prompted.
- [ ] Test Microphone and Speech Recognition with a dummy phrase. Verify the draft is editable before sending. With Screen Recording allowed, attach a sanitized screen once to a vision model. Confirm the next request has no attachment.
- [ ] Ask a model in natural language to type a sample word into the blank document. Verify the exact proposal inline before any input. Repeat separately for Dismiss, switching threads, waiting over 45 seconds and cancelling the native dialog after ⌘Return. Each must leave the document untouched. With Accessibility allowed, approve a fresh proposal once and check the intended document receives the word exactly once.

## Before distributing a Mac binary

The default package is ad hoc signed. The build script accepts `OPENDIVE_SIGN_IDENTITY` for hardened runtime signing with a timestamp. It does not notarize or staple the app.

- [ ] Verify [third-party notices](../THIRD_PARTY.md) and include the full license texts required for the packaged dependency versions.
- [ ] Obtain explicit authorization for the Apple team, Developer ID Application identity and submission to Apple. Verify the signed candidate, notarization acceptance and stapled ticket. Repackage the stapled app, regenerate the ZIP checksum and test the final download with Gatekeeper on a clean Mac. Never bypass a warning to count a pass.
- [ ] Stop for an unverified required path, unexpected data transfer, stale approval, wrong target, failed signature or checksum, or blocked first launch. Record the blocker and retest the corrected candidate. Obtain separate approval before publishing.
