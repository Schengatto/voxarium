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

**Local service.** It listens on `127.0.0.1` and every request needs a key kept in your data folder. Other users of the computer and other
websites are refused. Programs that run with your own account can read that key, as they can read any other file of yours: Voxarium gives them
nothing they do not already have. It has no command that runs programs or reads files chosen by the caller.

**Network access.** Off by default. While it is on, Voxarium answers on port 8766 to private addresses that have a random 128-bit key. From there
it is possible to use and delete voices and scripts, but not to change the computer, choose folders, install updates or stop the service. The
connection is plain HTTP: whoever can observe the network can read the key. Do not expose the port to the internet.

**Agents.** Over MCP they can write audio files, and their index, in the folders they choose on local drives, with your permissions. They cannot
replace files that Voxarium did not create unless they ask for it explicitly. Descriptions in voice sets made by others are shortened and presented
to agents as data, but an agent can still be misled by what it reads: import sets from people you trust.

**Voice sets.** They are read in memory with limits on size and number, and no path inside them is used.

**Downloads.** Models come from Hugging Face over HTTPS. Large files are checked against the SHA-256 published there, and the voice model is
fixed to one revision.

**Updates.** Nothing is installed without your confirmation, given on the computer itself. Packages come from the releases of this repository over
HTTPS and are checked against `SHA256SUMS.txt`, published with them. This protects from damaged downloads, not from someone who takes control of
the repository: the programs are not signed yet.

**Dependencies.** The CI compares them with the [RustSec](https://rustsec.org) database at every change and every week. The exceptions, with their
reasons, are in [deny.toml](deny.toml).
