# Alpha release and rollback

From the repository root on the configured SunlightOS build host:

```sh
./tools/run.sh --sdl --cpus 12 --resolution 1280x720 --uefi --build
```

The runner builds the Alpha ISO and starts it with the selected VM options.
Omit `--build` to reuse the last ISO. Use `--no-version-update` to skip
the runner's version bump, or `--debug-build` for the development build.
The profile and individual switches below also apply to the runner's
`--build` and `--build-only` options. For standalone release packaging:

```sh
./tools/build.sh --release target/alpha
SUNLIGHT_PROFILE=compatibility ./tools/build.sh --release target/previous
```

The argument is an output stem; the default is target/sunlightos.
Build serially: Cargo stages embedded binaries at shared paths. Keep each
ISO together with its matching ELF and symbol file. The ISO already
contains its module when required. Do not replace just the kernel.
Bare Cargo builds and the existing debug launchers remain development
paths; they do not package an Alpha release. The reference release uses
the kernel's ordinary VFS chain and no optional document or test features.

| Independent rollback | Command |
| --- | --- |
| Embedded resources | `SUNLIGHT_MODULE=0 ./tools/build.sh --release target/embedded` |
| Eager native stacks | `SUNLIGHT_DEMAND_STACK=0 ./tools/build.sh --release target/eager` |
| Fixed Display | `SUNLIGHT_ADAPTIVE_DISPLAY=0 ./tools/build.sh --release target/fixed` |
| Legacy /usr/bin/top | `SUNLIGHT_MODERN_TOP=0 ./tools/build.sh --release target/legacy` |
| MiniType | `SUNLIGHT_FIRA=0 ./tools/build.sh --release target/mini` |
| Classic | `SUNLIGHT_SUNRISE=0 ./tools/build.sh --release target/classic` |
| No automatic Terminal symbols | `SUNLIGHT_ICONS=0 ./tools/build.sh --release target/plain` |

Each variable accepts 0 or 1, overriding the profile. MiniType cannot
advertise the supplementary face. In a running shell use `prompt set classic`
or `prompt set sunrise` for this session only. Use `ls --icons=never`
and `tree --icons=never` for individual listings. Explicit font pilot
arguments remain diagnostic overrides. Compatibility retains the prior
explicit sysfetch command and pilot-independent color negotiation.

Start either image (change the image variable for rollback), using
the existing disposable fixture masters from MEMORY-04:

```sh
image=target/alpha.iso
qemu-system-x86_64 -machine pc -accel kvm -cpu host,migratable=off,+invtsc \
  -smp 2 -m 2048 -boot d -cdrom "$image" -serial stdio -no-reboot -nic none \
  -device virtio-gpu-pci,id=scene,xres=1280,yres=800 -display gtk,show-tabs=on \
  -device virtio-rng-pci,disable-modern=on -audiodev none,id=snd0 \
  -device intel-hda -device hda-micro,audiodev=snd0 \
  -drive file=target/memory-04/BOOT.master,format=raw,if=none,id=BOOT,snapshot=on \
  -device virtio-blk-pci,drive=BOOT,disable-modern=on,addr=0xa \
  -drive file=target/memory-04/MEDIA.master,format=raw,if=none,id=MEDIA,snapshot=on \
  -device virtio-blk-pci,drive=MEDIA,disable-modern=on,addr=0xb
```

Select the VirtIO GPU tab. Log in, use Super+R then `terminal`,
and run `shutdown` to request S5. Snapshot writes are disposable.

