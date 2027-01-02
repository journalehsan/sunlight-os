"""Fixed x86-64 prologues in the pinned native C debug guest."""

import re
import subprocess
import sys


def check(kernel):
    names = (
        "syscall_dispatch",
        "::syscall::ipc_call",
        "::ipc::handle_resolved_ipc_call",
        "::ipc::vfs_registration::register",
        "::vfs_registration::Runtime>::register",
    )
    publication = ("::syscall::sys_spawn", "::vfs_registration::Runtime>::publish_file")
    frames = {}
    current = None
    with subprocess.Popen(
        ["objdump", "-dC", "--no-show-raw-insn", kernel],
        stdout=subprocess.PIPE,
        text=True,
    ) as proc:
        for line in proc.stdout:
            label = re.match(r"^[0-9a-f]+ <(.*)>:$", line)
            if label:
                name = label[1]
                current = next(
                    (suffix for suffix in names + publication if name.endswith(suffix)),
                    None,
                )
                if name.endswith("::vfs_registration::reset_vacant_slot"):
                    current = "reset_vacant_slot"
                if current:
                    if current in frames:
                        raise ValueError("ambiguous prologue " + name)
                    frames[current] = 0
            elif current:
                line = line.partition(":")[2].strip()
                if line.startswith("push "):
                    frames[current] += 8
                elif match := re.match(r"sub +\$0x(\w+),%rsp", line):
                    frames[current] += int(match[1], 16)
                elif not re.match(r"movq +\$0x0,\(%rsp\)", line):
                    current = None
    if proc.wait() or not set(names + publication) <= frames.keys():
        raise ValueError("unsupported build or missing symbol")
    spawn = sum(frames.pop(name) for name in publication)
    print("spawn and publication alone", spawn)
    total = sum(frames.values())
    print(frames, "fixed bytes", total)
    # Reserve 8 KiB for entry, return addresses, nested calls and interrupts.
    if spawn > 20480:
        raise ValueError("publication frame budget exceeded")
    if total > 24576:
        raise ValueError("registration frame budget exceeded")


if __name__ == "__main__":
    check(sys.argv[1])
