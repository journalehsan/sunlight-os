#!/usr/bin/env bash
set -euo pipefail

# Writes the album metadata into the five source files beside this script.
# ffmpeg preserves the encoded audio with -c:a copy and writes a replacement file atomically.
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ALBUM="The Light We Leave"
ARTIST="SunlightOS Audio"
GENRE="Sunlight Pop"
YEAR="2026"

tag_file() {
    local input="$1" track="$2" title="$3" mood="$4" bpm="$5" description="$6" comment="$7"
    # Keep the source extension so ffmpeg can select the correct muxer.
    local extension="${input##*.}"
    local output="${input}.tagged.${extension}"

    ffmpeg -hide_banner -loglevel error -y -i "$input" \
        -map 0:a -map_metadata -1 -c:a copy \
        -metadata title="$title" \
        -metadata artist="$ARTIST" \
        -metadata album="$ALBUM" \
        -metadata album_artist="$ARTIST" \
        -metadata track="$track/5" \
        -metadata tracknumber="$track" \
        -metadata tracktotal="5" \
        -metadata date="$YEAR" \
        -metadata year="$YEAR" \
        -metadata genre="$GENRE" \
        -metadata mood="$mood" \
        -metadata bpm="$bpm" \
        -metadata description="$description" \
        -metadata comment="$comment" \
        "$output"
    mv -f "$output" "$input"
}

tag_file "$ROOT/melody-mina-sample-48k-stereo.wav" 1 "Sunlight Audio Sample" \
    "welcoming, bright, introductory" 96 \
    "A six-second tone that opens the first official SunlightOS album and introduces its warm morning palette." \
    "SunlightOS Audio — Album opener / sample"
tag_file "$ROOT/catch-the-sunlight-48k.ogg" 2 "Catch the Sunlight" \
    "uplifting, kinetic, optimistic" 118 \
    "The album's forward-moving invitation to meet the day with energy, color, and open windows." \
    "SunlightOS Audio — Track 2 of 5"
tag_file "$ROOT/Leave a Little Sunlight On.mp3" 3 "Leave a Little Sunlight On" \
    "tender, warm, reassuring" 84 \
    "A gentle song about keeping a small, dependable light on through distance and the longest night." \
    "SunlightOS Audio — Track 3 of 5"
tag_file "$ROOT/The Dawn We Made.mp3" 4 "The Dawn We Made" \
    "reflective, expansive, hopeful" 76 \
    "A reflective centerpiece about building something together and trusting it to brighten another person's morning." \
    "SunlightOS Audio — Track 4 of 5"
tag_file "$ROOT/the-living-sunlight-48k.wav" 5 "The Living Sunlight" \
    "quiet, luminous, resolved" 64 \
    "A brief glowing afterimage that closes the album and lets its morning atmosphere continue beyond the final note." \
    "SunlightOS Audio — Album closer / interlude"

echo "Tagged 5 SunlightOS Audio tracks in: $ROOT"
