#!/usr/bin/env bash
# Build the original PulseAudio clients for the host or the Helios musl ABI.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
out=${HELIOS_PULSE_OUT:-"$repo/target/helios-pulse-01"}
mkdir -p "$out"
cd "$out"
jobs=${HELIOS_PULSE_JOBS:-4}

source_archive() {
    local file=$1 digest=$2 url=$3
    if [[ ! -f $file ]]; then
        curl --fail --location --output "$file.part" "$url"
        mv "$file.part" "$file"
    fi
    printf '%s  %s\n' "$digest" "$file" | sha256sum --check
    tar -xf "$file"
}

source_archive pulseaudio-17.0.tar.xz \
    053794d6671a3e397d849e478a80b82a63cb9d8ca296bd35b73317bb5ceb87b5 \
    https://www.freedesktop.org/software/pulseaudio/releases/pulseaudio-17.0.tar.xz

options=(-Ddaemon=false -Dclient=true -Dauto_features=disabled -Ddoxygen=false
    -Dman=false -Dtests=false -Ddatabase=simple -Drunning-from-build-tree=true)
case ${1:-hosted} in
    hosted)
        build=upstream-build
        ;;
    musl)
        build=musl-build
        source_archive libsndfile-1.2.2.tar.xz \
            3799ca9924d3125038880367bf1468e53a1b7e3686a934f098b7e1d286cdb80e \
            https://github.com/libsndfile/libsndfile/releases/download/1.2.2/libsndfile-1.2.2.tar.xz
        CC=musl-gcc cmake -S libsndfile-1.2.2 -B sndfile-musl -G Ninja \
            -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DCMAKE_BUILD_TYPE=Release \
            -DCMAKE_INSTALL_PREFIX="$PWD/musl-deps" -DCMAKE_INSTALL_LIBDIR=lib \
            -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DBUILD_SHARED_LIBS=OFF \
            -DENABLE_EXTERNAL_LIBS=OFF -DENABLE_MPEG=OFF -DBUILD_TESTING=OFF \
            -DBUILD_PROGRAMS=OFF -DBUILD_EXAMPLES=OFF -DBUILD_REGTEST=OFF
        cmake --build sndfile-musl -j "$jobs"
        cmake --install sndfile-musl
        export PKG_CONFIG_LIBDIR="$PWD/musl-deps/lib/pkgconfig"
        cat > musl.cross <<'CROSS'
[binaries]
c = 'musl-gcc'
ar = 'ar'
strip = 'strip'
pkg-config = 'pkg-config'

[host_machine]
system = 'linux'
cpu_family = 'x86_64'
cpu = 'x86_64'
endian = 'little'

[properties]
needs_exe_wrapper = true

[built-in options]
c_link_args = ['-Wl,--dynamic-linker=/lib/ld-musl-x86_64.so.1']
CROSS
        options+=(--cross-file musl.cross -Dbuildtype=release)
        ;;
    *) echo "usage: $0 [hosted|musl]" >&2; exit 2 ;;
esac
meson setup "$build" pulseaudio-17.0 "${options[@]}"
meson compile -C "$build" -j "$jobs" pactl pacat pulse pulse-simple
ln -sfn pacat "$build/src/utils/paplay"

if [[ $build == musl-build ]]; then
    # Match the upstream build-tree RUNPATHs using regular files for VFS.
    bundle=PulseAudioClients.sunapp
    install -d "$bundle"/{Program/{pulse,utils},Licenses}
    install -m755 "$build/src/utils/pactl" "$bundle/Program/utils/pactl"
    install -m755 "$build/src/utils/pacat" "$bundle/Program/utils/paplay"
    install -m644 "$build/src/pulse/libpulse.so.0.24.3" "$bundle/Program/pulse/libpulse.so.0"
    install -m644 "$build/src/pulse/libpulse-simple.so.0.1.1" "$bundle/Program/pulse/libpulse-simple.so.0"
    install -m644 "$build/src/libpulsecommon-17.0.so" "$bundle/Program/libpulsecommon-17.0.so"
    for client in pactl paplay; do
        bash "$repo/tools/stamp_helios_elf.sh" "$bundle/Program/utils/$client"
    done
    install -m644 pulseaudio-17.0/LICENSE "$bundle/Licenses/PulseAudio-LICENSE"
    install -m644 pulseaudio-17.0/LGPL "$bundle/Licenses/PulseAudio-LGPL"
    install -m644 libsndfile-1.2.2/COPYING "$bundle/Licenses/libsndfile-COPYING"
    cat > "$bundle/Manifest.toml" <<'MANIFEST'
[bundle]
format = 1

[application]
id = "org.sunlight.helios.pulseaudio-clients"
name = "PulseAudio Client Utilities"
version = "17.0"
kind = "terminal"

[runtime]
type = "helios"
arch = "x86_64"

[entry]
executable = "Program/utils/pactl"
MANIFEST
    tar --format=ustar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
        -cf pulseaudio-clients-17.0.tar "$bundle"
    sha256sum pulseaudio-clients-17.0.tar "$bundle"/Program/{*.so,utils/*,pulse/*} > musl-identities.sha256
    readelf -hlnd "$bundle"/Program/{*.so,utils/*,pulse/*} > musl-elf.log
fi
