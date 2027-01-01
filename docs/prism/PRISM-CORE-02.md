# PRISM-CORE-02

## Baseline audit at 004ab319dee43afa4f34c2ec5d59dcde44ef95b0

* Terminal's Prism is a SunShell parser client with an injected ConsoleApi,
  brokered file operations and a string environment. Its commands, object
  pipelines and console methods provide no PE exports. Native envp is SysV
  UTF-8. There is no Windows environment block.
* services/sun-exec delegates to sunlight-libc/src/sun_exec.rs. A format 1
  windows terminal manifest identifies a bundled native Program/windows-loader
  and a Program/*.exe data path. Foreground Spawn inherits streams and rejects
  extra Windows arguments. Desktop console activation independently rechecks
  Helios entries. The catalog maps btop to its installed bundle.
* [Phase 1a](../compat-windows/README.md) admits only an exact six-byte
  return-42 body with no directories. No runtime DLL packages, IAT binding,
  TEB, Windows ABI calls, relocation or registry. Initial coverage 0 exports.
  NOREPLACE and mprotect separate headers and RX code. ThreadSpawn uses a
  64 KiB MAP_NATIVE_THREAD mapping, RX return trampoline and waitpid (8 bits).
  Wait failure defers cleanup to group exit. The kernel's demand_main_stack
  fault handler targets registered stack owners. It cannot be assumed to
  grow that separate thread mapping.
* The PE thread shares the native loader's address space and syscall rights.
  Native VFS checks credentials and retained descriptors. O_NOFOLLOW on the
  payload and lexical translation cannot confine raw syscalls. The gated
  [UAC fixture](../architecture/sunlight-uac-vfs-03.md) grants individual
  operations to runas only. No ordinary application grant follows from it.
* sunlight-kv/src/acl uses IPC sender credentials, service identity and
  namespace rules. A UID alone cannot distinguish two bundles. The
  [state SDK](../architecture/sunlight-state-policy-01-sdk.md) documents a
  hosted revisioned store and unavailable native adapter. A manifest id is
  insufficient proof of registry ownership.

## Upstream

[7-Zip Extra 26.07](https://github.com/ip7z/7zip/releases/download/26.07/7z2607-extra.7z)
SHA-256 085ccc68e773f0ab98de0cd67460f1cc942c43302182e1c03f2b909de7886f4b.
x64/7za.exe SHA-256 b23235958aa072e60e5d380c0f5bd695541dd9f22b822f7b4d33d4b290ba19cd.
Extra's License.txt identifies LGPL 2.1 or later and BSD 2/3-clause
components. Retain the supplied notices and disclaimers and provide the
applicable license texts and corresponding source before redistribution.
[Upstream download and source](https://www.7-zip.org/download.html).

GNU objdump -p/-h shows AMD64 PE32+ CUI, six sections, entry RVA
0xe93e0, base 0x400000 (native loader collision), stack reserve 8 MiB,
initial commit 4 KiB, exception and relocation tables, no delay imports.
Static dependencies include OLEAUT32 by ordinal, USER32, ADVAPI32
(including registry open/query/close), msvcrt including data imports and
C++ exception support, and KERNEL32 including dynamic lookup. Static
presence does not establish actual execution or dynamic dependencies.
Priorities are confinement, section and relocation validation, import
binding, CRT startup and streams, then file, thread and registry behavior.
