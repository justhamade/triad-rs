"""Stitch the two window videos side by side, aligned on the magenta sync marker.

Usage: python3 scripts/demo/stitch.py A.webm B.webm out.mp4 (needs ffmpeg)
"""
import subprocess
import sys

FPS = 50


def marker_end(path: str) -> float:
    """Seconds into `path` where the magenta marker clears (first frame after it)."""
    raw = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-i", path, "-vf", f"fps={FPS},scale=8:8",
         "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        check=True, capture_output=True,
    ).stdout
    frame = 8 * 8 * 3
    seen = False
    for i in range(len(raw) // frame):
        px = raw[i * frame:(i + 1) * frame]
        r = sum(px[0::3]) / 64
        g = sum(px[1::3]) / 64
        b = sum(px[2::3]) / 64
        magenta = r > 200 and b > 200 and g < 60
        if magenta:
            seen = True
        elif seen:
            return i / FPS
    raise SystemExit(f"no sync marker found in {path}")


a, b, out = sys.argv[1:4]
ta, tb = marker_end(a), marker_end(b)
print(f"marker clears at A={ta:.2f}s B={tb:.2f}s")
subprocess.run(
    ["ffmpeg", "-loglevel", "error", "-y", "-ss", f"{ta}", "-i", a, "-ss", f"{tb}", "-i", b,
     "-filter_complex",
     "[0:v]setpts=PTS-STARTPTS,pad=iw+4:ih:0:0:color=0x444444[a];"
     "[1:v]setpts=PTS-STARTPTS[b];[a][b]hstack=inputs=2,fps=25,format=yuv420p[v]",
     "-map", "[v]", "-shortest", "-movflags", "faststart", out],
    check=True,
)
