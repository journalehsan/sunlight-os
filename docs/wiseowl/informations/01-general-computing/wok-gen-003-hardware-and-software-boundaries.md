# Hardware and Software Boundaries

- **Document ID:** `WOK-GEN-003`
- **Domain:** General Computing
- **Subdomain:** devices, firmware and drivers
- **Short description:** Describes how software reaches hardware through controlled device interfaces.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

CPU privilege, interrupts, DMA, device drivers, buses and virtualization at a conceptual level.

## Main content

A device is not directly equivalent to a file or service. Hardware exposes registers, queues, interrupts and memory regions. A driver translates those mechanisms into a safer software interface. The kernel commonly owns privilege-sensitive operations such as interrupt setup, page mappings, DMA isolation and process scheduling. User-space services can own policy and protocol behavior while receiving bounded access to the mechanism.

DMA lets a device transfer data without copying every byte through the CPU, but it creates an ownership problem: buffers must remain mapped, bounded and valid until the device stops using them. Interrupts signal events; they do not by themselves establish that a complete operation has succeeded. Virtual machines add another boundary where emulated or paravirtual devices expose a guest-visible contract backed by a host implementation.

## Definitions and terminology

**Interrupt:** an event that causes control transfer to an interrupt handler. **DMA:** device-managed memory transfer. **Driver:** code that adapts a device contract to an operating-system interface. **MMIO:** memory-mapped device registers. **Virtual device:** a guest-visible device implemented by a hypervisor or software layer.

## Practical examples

A network service may own TCP state while the kernel owns VirtIO frame queues. A block request must retain the buffer and device ownership until the completion or timeout path settles.

## Related concepts

Kernel/user boundary; IPC; memory protection; I/O completion; virtualization.

## Source references

- Intel SDM: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html
- VirtIO specification: https://docs.oasis-open.org/virtio/
- Repository ownership rules: [`ownership-boundaries.md`](../../../architecture/ownership-boundaries.md).

## Limitations and uncertainty

Device behavior is hardware and implementation dependent. A driver present in source does not prove that a device is enabled, attached or qualified in a running image.
