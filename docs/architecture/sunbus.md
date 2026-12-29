# SunBus

SunBus is the user-space topic event broker. The first protocol version is
deliberately small: subscribe, unsubscribe, publish, and acknowledge over the
existing capability-based IPC transport. It is an event mechanism, not a
general object registry or policy authority. Topic owners define payload
meaning and decide which publishers are trusted.

## First event envelope

`SunBusMsg` in `ipc/src/lib.rs` defines the wire labels. A topic is a stable
64-bit FNV-1a hash made with `sunbus_topic("name")`; topic names are protocol
constants and are not secrets.

| Request | `words[0]` | `words[1]` | `words[2]` |
| --- | --- | --- | --- |
| `SUBSCRIBE` | topic | subscriber endpoint capability | unused |
| `UNSUBSCRIBE` | topic | subscriber endpoint capability | unused |
| `PUBLISH` | topic | payload word 0 | payload word 1 |

The bus sends `EVENT` to each subscription with topic in word 0, the two
payload words in words 1 and 2, and the original publisher PID in word 3.
Subscribers reply `ACK`. A publish reply reports successful acknowledgements
in word 0. The broker has 64 subscription slots, de-duplicates identical
topic/endpoint pairs, and removes endpoints that fail a 10 ms event delivery.
Calls to the broker have bounded client-side timeouts. Publishers should keep
payloads small and subscribers should drain their event endpoint promptly.

The bus does not authenticate topic publishers or interpret payloads. A
consumer must validate the publisher PID or other protocol evidence before
using events to change protected state. Sensitive request/reply operations
remain direct service IPC until a separately designed, authenticated SunBus
method protocol exists. The broker is a single synchronous dispatcher, so
slow subscribers delay later deliveries up to the per-subscriber timeout.

## Growth path

Later versions can add typed payload codecs, service-owned method dispatch,
caller credentials, match rules, and well-known object names as separate
protocol features. They must preserve explicit service ownership and kernel
capability checks. Media status is a suitable future event topic because it
shares state without moving playback policy out of the media service.

SunBus starts from init as `/sbin/sunbus`, registers the `sunbus` nameserver
endpoint, and is built as an embedded core service. Clients use the helpers in
the `sunbus` crate and resolve `SunBusMsg::ENDPOINT` through the existing
nameserver.
