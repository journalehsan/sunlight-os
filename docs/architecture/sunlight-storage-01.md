# SUNLIGHT-STORAGE-01 — installed development Home

Generation 9 booted the ESP payload into a writable root Tmpfs. The
resource seed and boot_root::provision_seed_homes supplied /home/user;
no child mount intercepted that path. Files followed HOME. Edit also
used the parent of its scratch file for Save As. Recorder selected
Musics or silently chose /tmp when HOME was unavailable.

| Guest path | Owner and access | Backing / capacity | Cold start |
|---|---|---|---|
| /, /etc, /root | root, mode checks | seeded tmpfs, 64 MiB default mutation budget | reset |
| /tmp | shared scratch, normal VFS checks | same pool | reset |
| /home/user (generation 9) | 1000:1000, 0700 | same pool | reset |
| /state | protected service paths; root metadata | 64 MiB SUNSTATE FAT32, 65,995,264 bytes free at discovery | retained |
| /home/user (Home profile) | UID 1000 only, projected GID 1000, directories 0700, files 0600 | SUNHOME FAT32, 254 MiB partition, 220,954,624 bytes free after seeding | separate from ESP and app banks |

The 16 GiB GPT installation reserves 1 MiB BIOS boot and 512 MiB ESP
at LBAs 2048 and 4096. Remaining space is not a data partition.
The bootfs declaration does not make the ESP writable user space.
The application window is an ivshmem loader input, not a filesystem.
SUNSTATE contains host identity, authorization and service logs. A UID
policy helper and synthetic metadata for /state/users do not authorize
ordinary traversal through the trusted mount. UID 1000 mkdir was denied.
Sharing its free pool would also couple user writes to system log space.
SunFS has a lab engine and block qualification, no ordinary fstab backend.

The explicit dev.sh init-home action creates only a new private data
image. Keep home.raw and home.partuuid with the installation. Build pins
the required PARTUUID in the trusted seed. StorageCtl, the kernel extent
and lease checks, and Ring 3 VFS private FAT publication retain their
existing roles. A root-owned empty target replaces the writable seed
before publication. Storage is mandatory; do not regenerate a lost volume.
The grant is specific to the installed user, not an account migration
mechanism. Other profiles retain their seeded temporary homes.

## Qualification boundary

Generation 10 mounted runtime 3 and authenticated the non-root PTY.
The preceding shutdown settled, and both old snapshots remain present:
dev-previous (8) and dev-pre-home (9). The original app window and receipts
are in vm/pre-home; Calendar and Monitor are now matching base ELFs.
Recovery to pre-Home software would expose its temporary seed again.

The first accented leaf hit the FAT ASCII-only split_parent check before
create_link wrote a slot. FatFs::mutation treated every error as uncertain,
so all subsequent Home I/O failed. The Persian and large-copy attempts
were downstream failures. The state lease synchronized and released;
Home did not. ACPI returned EIO, the login Shutdown action EBUSY.
No forced stop, writable remount or offline repair was performed.

The follow-up source converts VFAT UTF-16 sequences across slots, bounds
decoded UTF-8, implements empty-directory removal and keeps media faults
and I/O errors fenced. Hosted remount covered Persian, a split surrogate
pair, binary bytes, invalid-name rejection and cleanup. These changes have
not run on the installation. See the adjacent JSON for evidence and gaps.
The state root listed filenames to UID 1000 on the existing system;
no protected file contents were requested. Metadata hiding is unqualified.
