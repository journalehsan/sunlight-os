// Linux initramfs PID 1, read-only VirtIO disk containing just the volume.
#define _GNU_SOURCE
#include <errno.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/stat.h>
#include <sys/reboot.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <string.h>
#define require(x) do { if (!(x)) { perror(#x); reboot(RB_POWER_OFF); return 1; } } while(0)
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
    if (desktop || fd >= 0) {
        require(fd >= 0 && !fstat(fd, &s));
        require(read(fd, data, sizeof(data)) == 18 && !memcmp(data,"Sunlight MINIX 02\n",18));
        require(s.st_uid == 0 && s.st_gid == 0 && (s.st_mode & 0777) == 0644);
        printf("native keep.txt size=%ld mode=%o uid=%u gid=%u\n",s.st_size,s.st_mode,s.st_uid,s.st_gid);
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
    } else if (argc == 2 && !strcmp(argv[1], "native3")) {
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
        puts("native3 alias, ref, 0640 root, moved directory, Persian bytes and cleanup OK");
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
