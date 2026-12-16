# Security policy

openDive is a macOS desktop application written in Rust. Security fixes target the current source branch and the newest published macOS build when one exists.

## Report a vulnerability

Do not include vulnerability details, credentials, recordings, screenshots, or proof-of-concept code in a public issue.

This repository does not currently advertise a dedicated private advisory route. Use a private contact channel that a project maintainer has published. If no private route is listed, ask a maintainer for one in a minimal public message that contains no security details.

Include the affected revision, macOS version, required permissions, reproducible steps using sample data, expected impact, and any suggested mitigation. Please allow maintainers time to investigate before discussing a fix publicly.

## Security boundaries

Literal commands use a local grammar and run one action at a time. Model output must remain inside the reviewed action boundary.

Model-proposed desktop actions use a visible review and an approval expires after 45 seconds. Target checks and secure-input protections are part of this boundary. A user should reject an action when its destination or effect is unclear.

Provider keys are ephemeral. They must not be persisted, logged, sent to launched applications, or included in bug reports.

Session storage is limited to 32 session threads with three prior model exchanges per thread. Treat any proposal to change those limits as a privacy-sensitive change.

Speech recognition is on device. openDive does not automatically begin screen sharing. Changes to audio, permissions, desktop input, provider routing, or screen access require focused review and tests.

## Supported development practices

Use the stable Rust toolchain through rustup and install the Xcode Command Line Tools on macOS. Run the native verification suite with the following command.

```sh
bash scripts/mac-check.sh
```

Build a local app bundle with the following command.

```sh
bash scripts/mac-build.sh
```

CI runs macOS checks and regression coverage. These checks reduce risk but do not replace review of code that reaches Accessibility, provider credentials, or user content.
