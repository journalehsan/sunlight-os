# Linux ABI and Compatibility Environments

- **Document ID:** `WOK-UNIX-003`
- **Domain:** Linux and Unix Concepts
- **Subdomain:** interfaces versus compatibility
- **Short description:** Explains what Linux compatibility means at an operating-system boundary.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

System-call ABI, libc, loaders, procfs, signals, futexes, sockets, binaries and user-space compatibility.

## Main content

A Linux application depends on an ABI that includes system calls, process behavior, files, signals, clocks, networking, loader behavior and libraries. A compatibility environment may implement selected interfaces in user space or the kernel. Supporting one syscall or one toolkit is not universal Linux binary compatibility.

The application’s libc, loader and shared libraries are separate from the kernel ABI. A binary built for glibc cannot be assumed to work in a musl environment solely because both use Linux-like calls. Compatibility claims should identify target binaries, required libraries, supported interfaces and tested workflows.

## Definitions and terminology

**ABI:** binary-level interface contract. **libc:** C library and system interface layer. **Loader:** component that maps an executable and its dependencies. **Compatibility environment:** subsystem implementing another platform’s expected interfaces. **procfs:** virtual process-information interface.

## Practical examples

A native application and a Linux application can both open a window while using different process, loader and display paths. Test the actual packaged binary through the intended launcher.

## Related concepts

ELF; system calls; filesystems; signals; Wayland; application packaging.

## Source references

- Linux man-pages project: https://www.kernel.org/doc/man-pages/
- Linux kernel ABI documentation: https://docs.kernel.org/
- SunlightOS Helios/application architecture: [`SunlightOS-Application-Architecture.md`](../../../apps/SunlightOS-Application-Architecture.md).

## Limitations and uncertainty

Compatibility status is version and feature dependent. SunlightOS documentation explicitly distinguishes Helios direction from universal Linux binary compatibility.
