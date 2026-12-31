// Linux initramfs PID 1, read-only VirtIO volume except explicit disposable writecopy.
#define _GNU_SOURCE
#include <endian.h>
#include <errno.h>
#include <dirent.h>
#include <stdint.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/stat.h>
#include <sys/reboot.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <string.h>
#define require(x) do { if (!(x)) { perror(#x); reboot(RB_POWER_OFF); return 1; } } while(0)

// Count real entries independently of st_nlink. Reject hidden transfer remnants.
static int entries(void) {
    DIR *dir = opendir(".");
    if (!dir) return -1;
    int count = 0;
    errno = 0;
    struct dirent *e;
    while ((e = readdir(dir)))
        if (strcmp(e->d_name, ".") && strcmp(e->d_name, "..")) count++;
    int failed = errno;
    return closedir(dir) || failed ? -1 : count;
}

static uint32_t read_le32(const unsigned char *p) {
    uint32_t value;
    memcpy(&value, p, sizeof value);
    return le32toh(value);
}

static uint16_t read_le16(const unsigned char *p) {
    uint16_t value;
    memcpy(&value, p, sizeof value);
    return le16toh(value);
}

struct zone_census {
    uint32_t first, end, data, indirect;
    unsigned char seen[4096];
};

static int bit_set(const unsigned char *map, uint32_t n) {
    return (map[n / 8] >> (n % 8)) & 1;
}

static int account_zone(int fd, struct zone_census *census, uint32_t zone, unsigned depth) {
    if (!zone) return 1;
    if (zone < census->first || zone >= census->end || bit_set(census->seen, zone)) return 0;
    census->seen[zone / 8] |= 1u << (zone % 8);
    if (!depth) {
        census->data++;
        return 1;
    }
    unsigned char block[1024];
    if (pread(fd, block, sizeof block, (off_t)zone * sizeof block) != sizeof block) return 0;
    census->indirect++;
    for (size_t i = 0; i < sizeof block; i += 4) {
        if (!account_zone(fd, census, read_le32(block + i), depth - 1)) return 0;
    }
    return 1;
}

static int verify_allocation(int fd) {
    unsigned char super[1024], imap[1024], zmap[4096], inode[64];
    struct zone_census census = {0};
    if (pread(fd, super, sizeof super, 1024) != sizeof super) return 0;
    uint32_t inodes = read_le32(super);
    unsigned imap_blocks = read_le16(super + 6), zmap_blocks = read_le16(super + 8);
    census.first = read_le16(super + 10);
    census.end = read_le32(super + 20);
    if (read_le16(super + 24) != 0x4d5a || read_le16(super + 28) != 1024
        || read_le16(super + 12) != 0 || !inodes || inodes >= sizeof imap * 8
        || imap_blocks != 1 || !zmap_blocks || zmap_blocks > 4
        || census.first >= census.end || census.end > sizeof census.seen * 8
        || census.end - census.first >= zmap_blocks * 8192u) return 0;
    size_t bitmap_bytes = zmap_blocks * 1024u;
    off_t inode_start = (2 + imap_blocks + zmap_blocks) * 1024;
    if (pread(fd, imap, sizeof imap, 2048) != sizeof imap
        || pread(fd, zmap, bitmap_bytes, 3072) != (ssize_t)bitmap_bytes) return 0;
    unsigned allocated = 0;
    for (uint32_t n = 1; n <= inodes; n++) {
        if (!bit_set(imap, n)) continue;
        if (pread(fd, inode, sizeof inode, inode_start + (n - 1) * 64) != sizeof inode
            || !read_le16(inode + 2)) return 0;
        allocated++;
        for (unsigned slot = 0; slot < 10; slot++) {
            unsigned depth = slot < 7 ? 0 : slot - 6;
            if (!account_zone(fd, &census, read_le32(inode + 24 + slot * 4), depth)) return 0;
        }
    }
    for (uint32_t zone = census.first; zone < census.end; zone++) {
        if (bit_set(zmap, zone - census.first + 1) != bit_set(census.seen, zone)) return 0;
    }
    printf("allocation inodes=%u data_zones=%u indirect_zones=%u zero_link_inodes=0\n",
           allocated, census.data, census.indirect);
    return 1;
}

int main(int argc, char **argv) {
    setbuf(stdout, NULL);
    require(!mount("devtmpfs", "/dev", "devtmpfs", 0, NULL));
    int mod = open("/minix.ko", O_RDONLY);
    require(!syscall(SYS_finit_module, mod, "", 0));
    require(!mount("/dev/vda", "/mnt", "minix", MS_RDONLY | MS_NOATIME, NULL));
    require(!chdir("/mnt"));
    struct stat s;
    char data[32];
    int fd = open("keep.txt", O_RDONLY);
    int desktop = argc == 2 && !strcmp(argv[1], "desktop");
    int gui = argc == 2 && !strcmp(argv[1], "gui3a");
    int contract = argc == 2 && !strcmp(argv[1], "contract");
    int native3b = contract || (argc == 2 && !strcmp(argv[1], "native3b"));
    int write3b = argc == 2 && !strcmp(argv[1], "writecopy03b");
    if (native3b || write3b || (argc == 2 && !strcmp(argv[1], "allocation"))) {
        int raw = open("/dev/vda", O_RDONLY);
        require(raw >= 0 && verify_allocation(raw) && !close(raw));
    }
    if (desktop || fd >= 0) {
        require(fd >= 0 && !fstat(fd, &s));
        require(read(fd, data, sizeof(data)) == 18 && !memcmp(data,"Sunlight MINIX 02\n",18));
        require(s.st_uid == 0 && s.st_gid == 0 && (s.st_mode & 0777) == 0644);
        printf("native keep.txt size=%ld mode=%o uid=%u gid=%u\n",s.st_size,s.st_mode,s.st_uid,s.st_gid);
    }
    if (contract) {
        require(fd >= 0);
        ino_t original = s.st_ino;
        int copy = open("proof", O_RDONLY | O_NOFOLLOW);
        require(copy >= 0 && !fstat(copy, &s) && S_ISREG(s.st_mode));
        require(s.st_ino != original && s.st_size == 18 && s.st_nlink == 1);
        printf("contract proof size=%ld mode=%o uid=%u gid=%u\n", s.st_size, s.st_mode, s.st_uid, s.st_gid);
        require(read(copy, data, sizeof data) == 18 && !memcmp(data, "Sunlight MINIX 02\n", 18));
        ino_t copied = s.st_ino;
        require(!close(copy) && lstat("receipt", &s) == -1 && errno == ENOENT);
        printf("contract independent copy inode=%lu original=%lu bytes=18\n", copied, original);
    }
    if (argc == 2 && !strcmp(argv[1], "posix")) {
        struct stat alias;
        require(!stat("b/d/file", &s) && !stat("hard", &alias));
        require(s.st_ino == alias.st_ino && s.st_nlink == 2 && s.st_uid == 101 && s.st_gid == 102);
        require((s.st_mode & 0777) == 0640 && s.st_size == 6);
        require(readlink("chain", data, sizeof data) == 6 && !memcmp(data,"s/file",6));
        fd = open("a/rel", O_RDONLY);
        require(fd >= 0 && read(fd, data, sizeof data) == 6 && !memcmp(data,"linked",6));
        require(!stat("b/d/..",&s) && !stat("b",&alias) && s.st_ino == alias.st_ino && s.st_nlink == 3);
        puts("hard link, ownership, permissions, symlink chain and moved directory OK");
    } else if (argc == 2 && (!strcmp(argv[1], "native3") || !strcmp(argv[1], "native3a")
                             || gui || native3b || write3b || !strcmp(argv[1], "writecopy"))) {
        struct stat alias;
        require(fd >= 0);
        close(fd);
        require(!stat("b/dst/file", &s) && !stat("alias", &alias));
        require(s.st_ino == alias.st_ino && s.st_nlink == 2 && !s.st_uid && !s.st_gid);
        require((s.st_mode & 0777) == 0640 && s.st_size == 6);
        require(readlink("ref", data, sizeof data) == 10 && !memcmp(data,"b/dst/file",10));
        fd = open("ref", O_RDONLY);
        require(fd >= 0 && read(fd, data, sizeof data) == 6 && !memcmp(data,"native",6));
        close(fd);
        require(!stat("b/dst/..",&s) && !stat("b",&alias) && s.st_ino == alias.st_ino && s.st_nlink == 3);
        require(!stat("a",&s) && s.st_nlink == 2);
        fd = open("خورشید.txt", O_RDONLY);
        require(fd >= 0 && read(fd, data, sizeof data) == 8 && !memcmp(data,"Unicode\n",8));
        require(!close(fd));
        require(access("denied", F_OK) == -1 && errno == ENOENT);
        require(access("scratch", F_OK) == -1 && errno == ENOENT);
        require(access("other", F_OK) == -1 && errno == ENOENT);
        fd = -1;
        if (!native3b && !write3b) {
            const char *copies[] = {"New Text File.txt", "a/New Text File.txt"};
            for (int i = 0; i < 2; i++) {
                fd = open(copies[i], O_RDONLY | O_NOFOLLOW);
                require(fd >= 0 && !fstat(fd, &s) && S_ISREG(s.st_mode) && s.st_size == 3);
                require(read(fd, data, sizeof data) == 3 && !memcmp(data, "abc", 3));
                printf("copy%d=%.*s\n", i, 3, data);
                require(!close(fd));
                fd = -1;
            }
            require(access("New Folder", F_OK) == -1 && errno == ENOENT);
            require(access("a/New Text File (copy).txt", F_OK) == -1 && errno == ENOENT);
        }
        puts("native3 alias, ref, 0640 root, moved directory, Persian bytes and cleanup OK");
        if (gui || native3b || !strcmp(argv[1], "native3a")) {
            const char *names[] = {"سلام.txt", "العربية.txt", "متن English ۱۲۳.txt",
                                   "سَلام.txt", "می‌روم (۱).txt"};
            const char *absent[] = {"shared03a", "alias03a", "link03a", "dir03a",
                                    "copy03a", "stage03a", "metadata-ref", "names03a/temp"};
            for (size_t i = 0; i < sizeof absent / sizeof *absent; i++)
                require(lstat(absent[i], &s) == -1 && errno == ENOENT);
            require(!lstat("ref", &s) && S_ISLNK(s.st_mode) && s.st_nlink == 1 && s.st_size == 10);
            if (gui) {
                const char *moved = names[1];
                size_t len = strlen(moved);
                fd = open(moved, O_RDONLY | O_NOFOLLOW);
                require(fd >= 0 && !fstat(fd, &s) && S_ISREG(s.st_mode));
                require(s.st_size == (off_t)len && s.st_nlink == 1 && len <= sizeof data);
                require(read(fd, data, sizeof data) == (ssize_t)len && !memcmp(data, moved, len));
                require(!close(fd));
                printf("gui3a moved Arabic file inode=%lu bytes=%zu\n", s.st_ino, len);
            }
            require(!chdir("names03a"));
            require(entries() == 5);
            for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
                size_t len = strlen(names[i]);
                fd = open(names[i], O_RDONLY | O_NOFOLLOW);
                require(fd >= 0 && !fstat(fd, &s) && S_ISREG(s.st_mode) && s.st_nlink == 1);
                require(len <= sizeof data && s.st_size == (off_t)len && read(fd, data, sizeof data) == (ssize_t)len);
                require(!memcmp(data, names[i], len) && !close(fd));
                printf("native3a %s inode=%lu bytes=%zu\n", names[i], s.st_ino, len);
                fd = -1;
            }
            if (gui) {
                ino_t original = s.st_ino;
                require(!chdir("../gui03a") && entries() == 101);
                require(!stat(".", &s) && s.st_nlink == 102);
                for (int i = 1; i <= 100; ++i) {
                    char folder[32] = "New Folder";
                    if (i > 1) snprintf(folder, sizeof folder, "New Folder %d", i);
                    require(!lstat(folder, &s) && S_ISDIR(s.st_mode) && s.st_nlink == 2);
                    require(!chdir(folder) && entries() == 0 && !chdir(".."));
                }
                const char *copied = names[4];
                size_t len = strlen(copied);
                fd = open(copied, O_RDONLY | O_NOFOLLOW);
                require(fd >= 0 && !fstat(fd, &s) && S_ISREG(s.st_mode));
                require(s.st_ino != original && s.st_nlink == 1 && s.st_size == (off_t)len);
                require(read(fd, data, sizeof data) == (ssize_t)len && !memcmp(data, copied, len));
                printf("gui3a 100 empty folders, ZWNJ copy inode=%lu original=%lu bytes=%zu\n",
                       s.st_ino, original, len);
            }
        } else if (write3b || !strcmp(argv[1], "writecopy")) {
            require(!chdir("/") && !umount("/mnt"));
            require(!mount("/dev/vda", "/mnt", "minix", MS_NOATIME, NULL));
            fd = open("/mnt/linux-temp", O_WRONLY | O_CREAT | O_EXCL, 0600);
            require(fd >= 0 && write(fd, "linux", 5) == 5 && !fsync(fd) && !close(fd));
            require(!rename("/mnt/linux-temp", "/mnt/linux-final"));
            require(!link("/mnt/linux-final", "/mnt/linux-alias"));
            require(!umount("/mnt"));
            require(!mount("/dev/vda", "/mnt", "minix", MS_RDONLY | MS_NOATIME, NULL));
            fd = open("/mnt/linux-alias", O_RDONLY | O_NOFOLLOW);
            require(fd >= 0 && !fstat(fd, &s) && s.st_nlink == 2);
            require(read(fd, data, sizeof data) == 5 && !memcmp(data, "linux", 5));
            if (write3b) {
                int raw = open("/dev/vda", O_RDONLY);
                require(raw >= 0 && verify_allocation(raw) && !close(raw));
            }
            puts("Linux disposable write, fsync, rename, link and ro remount OK");
        }
    } else if (desktop) {
        close(fd);
        fd = open("خورشید.txt", O_RDONLY);
        require(fd >= 0 && read(fd, data, sizeof(data)) == 8 && !memcmp(data,"Unicode\n",8));
        close(fd);
        fd = open("New Folder/New Text File.txt", O_RDONLY);
        require(fd >= 0 && !fstat(fd, &s));
        require(read(fd, data, sizeof(data)) == 12 && !memcmp(data,"first second",12));
        require(s.st_uid == 0 && s.st_gid == 0 && (s.st_mode & 0777) == 0644);
        require(access("New Folder/New Text File 2.txt", F_OK) == -1 && errno == ENOENT);
        require(access("denied", F_OK) == -1 && errno == ENOENT);
        printf("desktop keep.txt and خورشید.txt OK, document size=%ld mode=%o uid=%u gid=%u\n",s.st_size,s.st_mode,s.st_uid,s.st_gid);
    } else if (fd < 0) {
        fd = open("nested/deep/hello.txt", O_RDONLY);
        require(fd >= 0 && !fstat(fd, &s));
        require(s.st_nlink == 1 && s.st_uid == 123 && s.st_gid == 456);
        require(read(fd, data, sizeof(data)) == 17 && !memcmp(data,"Hello, SunOS v3!\n",17));
        close(fd);
        fd = open("new/سلام", O_RDONLY);
        require(fd >= 0 && !fstat(fd, &s));
        require(s.st_size == 65799*1024+4 && s.st_uid == 123 && s.st_gid == 456);
        require((s.st_mode & 0777) == 0640 && s.st_atime == 1700000100 && s.st_mtime == s.st_atime && s.st_ctime == s.st_atime);
        int blocks[] = {7,263,65799};
        for (int i=0;i<3;i++) {
            require(pread(fd,data,8,blocks[i]*1024-4)==8 && !memcmp(data,"\0\0abcdef",8));
        }
        printf("new/سلام size=%ld mode=%o uid=%u gid=%u times=%ld\n",s.st_size,s.st_mode,s.st_uid,s.st_gid,s.st_atime);
    }
    if (fd >= 0) require(!close(fd));
    require(!chdir("/") && !umount("/mnt"));
    puts("MINIX_INTEROP_OK");
    reboot(RB_POWER_OFF);
}
