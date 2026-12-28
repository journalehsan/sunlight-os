//! Canonical runtime paths of public applets migrated by FS-HIERARCHY-01.

#[macro_export]
macro_rules! public_utility_installations {
    ($consumer:ident $(, $entries:tt)?) => {
        $consumer! {
            ("/bin/mktemp", "sunlight-utils", SUNLIGHT_UTILS_ELF_BYTES),
            ("/usr/bin/free", "sunlight-utils", SUNLIGHT_UTILS_ELF_BYTES),
            ("/usr/bin/tree", "sunlight-utils", SUNLIGHT_UTILS_ELF_BYTES),
            ("/usr/bin/sunpkg", "sunlight-utils", SUNLIGHT_UTILS_ELF_BYTES),
            ("/usr/bin/ping", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/wget", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/curl", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/dig", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/nslookup", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/hostname", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/netstat", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/ss", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/bin/traceroute", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/sbin/ifconfig", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/sbin/arp", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ("/usr/sbin/dhclient", "sunlight-net-utils", SUNLIGHT_NET_UTILS_ELF_BYTES),
            ; $($entries)?
        }
    };
}
