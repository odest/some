"""Makes the files that the tests of `src/media.rs` and `src/segments.rs` work on. Requires ffmpeg on PATH.

Run it in this folder: python make_media.py
"""

import subprocess
from pathlib import Path

CHAPTERS = """;FFMETADATA1
title=Example Video
artist=Example Artist
[CHAPTER]
TIMEBASE=1/1000
START=0
END=1500
title=Opening
[CHAPTER]
TIMEBASE=1/1000
START=1500
END=4000
title=Middle
"""

SUBTITLES = """1
00:00:00,500 --> 00:00:02,500
First line

2
00:00:03,000 --> 00:00:03,800
Second line
"""

# Four seconds of ten pictures each. Every tenth needs none before it.
PICTURES = "-f lavfi -i testsrc=size=64x48:rate=10:duration=4"
H264 = "-c:v libx264 -preset veryslow -crf 40 -g 10 -bf 2 -pix_fmt yuv420p"
TONES = "-f lavfi -i sine=f=440:r=44100:d=4 -f lavfi -i sine=f=880:r=44100:d=4"


def ffmpeg(arguments: str) -> None:
    command = ["ffmpeg", "-v", "error", "-y", *arguments.split()]
    subprocess.run([*command[:-1], "-fflags", "+bitexact", command[-1]], check=True)


def main() -> None:
    chapters = Path("chapters.txt")
    chapters.write_text(CHAPTERS)
    film = f"{PICTURES} {TONES} -i chapters.txt -map 0 -map 1 -map 2 -map_metadata 3 {H264}"
    film += " -metadata:s:a:0 language=eng -metadata:s:a:1 language=deu"
    ffmpeg(f"{film} -c:a aac -b:a 24k film.mp4")
    chapters.unlink()
    # As a recording that is written while it goes on
    pieces = "-movflags frag_keyframe+empty_moov+default_base_moof"
    ffmpeg(f"-i film.mp4 -map 0:v -map 0:a -map_chapters -1 -c copy {pieces} film_pieces.mp4")
    # As YouTube sends VP9: a start, and pieces that can't be read without it
    vp9 = "-map 0:v -map_chapters -1 -c:v libvpx-vp9 -crf 60 -b:v 0 -g 10 -pix_fmt yuv420p"
    ffmpeg(f"-i film.mp4 {vp9} -t 2 {pieces} pictures_vp9.mp4")
    subtitles = Path("subtitles.srt")
    subtitles.write_text(SUBTITLES)
    mkv = "-map 0:v -map 0:a -map 1 -c copy -c:a:1 libopus -b:a:1 16k -c:s srt"
    ffmpeg(f"-i film.mp4 -i subtitles.srt {mkv} film.mkv")
    subtitles.unlink()
    ffmpeg("-f lavfi -i sine=f=440:d=2 -c:a libopus -b:a 12k -metadata title=Example song.opus")
    ffmpeg("-f lavfi -i sine=f=440:r=22050:d=2 -c:a flac -metadata title=Example song.flac")


main()
