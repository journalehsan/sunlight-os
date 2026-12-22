# SSH-1G evidence

The native logs contain only fixture markers and guest-runner accounting,
extracted from QEMU serial output by
[`tools/ssh-russh/evidence.py`](../../../tools/ssh-russh/evidence.py).
The OpenSSH excerpts retain the peer's version, selected algorithms,
host key match, NEWKEYS, and exit boundary. No private keys, payloads,
disposable public key blobs, or raw packet captures are retained here.
The [results ledger](../sunlight-ssh-1g-results.json) records the ISO
digests and separates the first attempts from the acceptance runs.
