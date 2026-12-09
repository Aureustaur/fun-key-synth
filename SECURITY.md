# Security Policy

## Supported Versions

Only the latest release receives security patches.

| Version | Supported |
| ------- | --------- |
| 1.8.x   | Yes       |
| < 1.8   | No        |

## Reporting a Vulnerability

If you discover a security vulnerability in Fun Key Synth, do not open a public issue.

Report vulnerabilities privately via [GitHub Security Advisories](https://github.com/Aureustaur/fun-key-synth/security/advisories/new).

### High-Priority Surfaces

Fun Key Synth loads local audio samples, SoundFonts, MIDI streams, and project files, and includes an optional update checker. We prioritize reports affecting:

- **Audio/project parsers**: memory exhaustion, out-of-bounds reads, or panics when loading crafted `.wav`, `.flac`, `.mp3`, `.ogg`, `.sf2`, or project JSON files.
- **Update check and install flow**: unsafe URL handling, archive extraction path traversal, or binary replacement outside the installed executable path.

Fun Key Synth runs 100% locally with no account system, cloud API, or telemetry.

### Triage Expectations

- Submissions will be acknowledged and triaged as quickly as possible.
- Verified fixes will be published with a release tag and a security advisory before details are made public.
- Please include the affected version, platform, and a minimal reproducer.
