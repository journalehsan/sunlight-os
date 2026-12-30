// Linux initramfs PID 1. Only the disposable virtio disk is attached.
#define _GNU_SOURCE
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/stat.h>
#include <sys/reboot.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <dirent.h>
#include <string.h>
#define check(x) do { if ((x)<0) {perror(#x); reboot(RB_POWER_OFF); exit(1);} } while(0)
static void tick(void) {
    struct timespec t={1700000000,0};
    check(clock_settime(CLOCK_REALTIME,&t));
}
static int create(const char *path) {
    tick();
    int fd=open(path,O_WRONLY|O_EXCL|O_CREAT,0644);
    check(fd);
    return fd;
}
static void put(int fd,const void *buf,int size,off_t off) {
    if(pwrite(fd,buf,size,off)!=size) { perror("write"); reboot(RB_POWER_OFF); exit(1); }
}
static void walk(const char *path,int stamp) {
    DIR *dir=opendir(path);
    if (!dir) { perror(path); reboot(RB_POWER_OFF); exit(1); }
    struct dirent *e;
    while((e=readdir(dir))) {
        if(!strcmp(e->d_name,".")||!strcmp(e->d_name,"..")) continue;
        char name[512];
        snprintf(name,sizeof name,"%s/%s",path,e->d_name);
        struct stat st;
        check(lstat(name,&st));
        if(S_ISDIR(st.st_mode)) walk(name,stamp);
        if(stamp) {
            tick();
            struct timespec t[2]={{1600000000,0},{1650000000,0}};
            check(utimensat(AT_FDCWD,name,t,AT_SYMLINK_NOFOLLOW));
        } else printf("entry %s %lu %o %d %d %lu %ld %ld %ld %ld\n",name,st.st_ino,st.st_mode,st.st_uid,st.st_gid,st.st_nlink,st.st_size,st.st_atime,st.st_mtime,st.st_ctime);
    }
    closedir(dir);
}
int main(void) {
    setbuf(stdout,NULL);
    check(mount("devtmpfs","/dev","devtmpfs",0,NULL));
    int mod=open("/minix.ko",O_RDONLY);
    check(syscall(SYS_finit_module,mod,"",0));
    close(mod);
    check(mount("/dev/vda","/mnt","minix",MS_NOATIME,NULL));
    check(chdir("/mnt"));
    tick();
    check(mkdir("nested",0755));
    check(mkdir("nested/deep",0755));
    check(mkdir("many",0755));
    close(create("empty"));
    int fd=create("nested/deep/hello.txt");
    put(fd,"Hello, MINIX v3!\n",17,0);
    check(fchown(fd,123,456));
    check(fchmod(fd,0640));
    close(fd);
    check(link("nested/deep/hello.txt","hard"));
    check(symlink("hard","link"));
    check(symlink("loop","loop"));
    check(symlink("../state","escape"));
    close(create("خورشید"));
    close(create("123456789012345678901234567890123456789012345678901234567890"));
    for(int i=0;i<320;i++) {
        char name[32]; snprintf(name,sizeof name,"many/f%03d",i);
        fd=create(name); put(fd,name,strlen(name),0); close(fd);
    }
    fd=create("binary");
    for(int i=0;i<300;i++) {
        unsigned char buf[1024];
        for(int j=0;j<1024;j++) buf[j]=(i*17+j*31)&255;
        put(fd,buf,1024,i*1024);
    }
    close(fd);
    fd=create("sparse");
    int zones[]={0,6,7,262,263,65798,65799,65800};
    for(int i=0;i<8;i++) put(fd,"MINIX",5,zones[i]*1024);
    close(fd);
    walk(".",1);
    check(chdir("/"));
    check(umount("/mnt"));
    check(mount("/dev/vda","/mnt","minix",MS_RDONLY|MS_NOATIME,NULL));
    check(chdir("/mnt"));
    walk(".",0);
    puts("MINIX_FIXTURE_OK");
    reboot(RB_POWER_OFF);
}
