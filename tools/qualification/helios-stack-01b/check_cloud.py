"""Replay a diskless diagnostic control. Never infer completion from timeout."""

import json
import re
import sys
from pathlib import Path
from evidence import receipt, require, snapshots


def replay(log):
    require(
        not re.search(r"PANIC|\[KCRASH\]|\[FAULT\]|\[EXCEPTION\]|invalid=true", log),
        "fault or invalid accounting",
    )
    require(log.count("[NATIVE-C-DONE] cases=5") == 1, "incomplete control")
    require(log.count("[NATIVE-C-RESULT]") == 5, "unexpected result count")
    for number, name in enumerate(
        ("localL", "native1", "native4", "native8", "syncnat8")
    ):
        require(
            log.count(f"[NATIVE-C-START] case={number} name={name} ") == 1,
            "missing start",
        )
        output = b"".join(
            bytes.fromhex(data)
            for data in re.findall(
                rf"^\[NATIVE-C-STREAM\] case={number} fd=1 hex=([0-9a-f]+)$", log, re.M
            )
        )
        require(
            f"[NATIVE-C-RESULT] case={number} exit=0 stdout={len(output)} stderr=0 clean=1 "
            in log,
            "bad exit or stream",
        )
        require(
            re.search(
                rf"^\[NATIVE-C-REAP-END\] case={number} exit=0 user_frames=[1-9]\d* page_tables=[1-9]\d* owned_frames=0 fds=0 stack=0$",
                log,
                re.M,
            ),
            "missing reap",
        )
        if number == 4:
            receipt(output.decode(), {"lifecycle OK": 1}, 10)
        else:
            require(
                output == (b"stack threads OK\n" if number else b"stack 1536 KiB OK\n"),
                "unexpected output",
            )
    require(
        "[THREAD-LIFECYCLE] created=93 finished=93 reaped=93 borrower_reclaim_skipped=93 "
        in log,
        "incomplete retirement",
    )
    data = snapshots(log)
    require(data, "missing diagnostic sample")
    return dict(
        cases=5,
        workers=93,
        samples=len(data),
        first=data[min(data)],
        last=data[max(data)],
        broker_shared_bytes=sorted({r["BROKER"]["shared"] for r in data.values()}),
    )


if __name__ == "__main__":
    print(json.dumps(replay(Path(sys.argv[1]).read_text(errors="replace")), indent=2))
