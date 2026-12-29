# Security policy

## Supported versions

Only the latest release receives security fixes.

## Report a vulnerability

Please do not open a public issue. Use
[private vulnerability reporting](https://github.com/Schengatto/voxarium/security/advisories/new), or the contact page at
<https://enricoschintu.com> if that is not available.

Include the version, the system, the steps to reproduce the problem and what an attacker could obtain. Voxarium is maintained by one person in
their spare time: you will get an answer as soon as possible, and credit in the release notes if you want it.

## What to expect from Voxarium

- The service listens on `127.0.0.1` and refuses requests that come from other websites. **Any program running on your computer can use it**,
  because there is no password for local access.
- Phone access is off by default. While it is on, Voxarium listens on every network interface, on port 8766, and asks for a random 128-bit key.
  The connection is plain HTTP: use it only on a network you trust.
- Agents connected over MCP can write audio files in the folders they choose, with your permissions. They cannot replace files that Voxarium
  did not create unless they ask for it explicitly.
- Models come from Hugging Face, and large files are checked against the SHA-256 published there.
- The programs are not signed. Each release includes `SHA256SUMS.txt`.
