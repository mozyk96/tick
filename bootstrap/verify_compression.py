#!/usr/bin/env python3
"""Interoperability with Python's DEFLATE implementation; all test files temporary."""
import io
import os
import pathlib
import random
import subprocess
import tempfile
import zipfile
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
TICK = os.environ.get("TICK", str(ROOT / "bin/tick"))
os.chdir(ROOT)
os.environ.setdefault("TICK_STDLIB", str(ROOT / "stdlib"))
with tempfile.TemporaryDirectory(prefix="tick-compress-") as directory:
    work = pathlib.Path(directory)
    for name in ("deflate", "deflate_encode", "zip_interop"):
        subprocess.run([TICK, "build", f"bootstrap/stdlib_{name}_conformance.tk",
                        "--release", "-o", str(work / name)], check=True)
    rng = random.Random(42)
    samples = [b"", b"a", b"ab" * 5000, "Tick і українська ".encode() * 2000,
               bytes(rng.randrange(256) for _ in range(65536)),
               bytes(rng.randrange(8) for _ in range(10000)), bytes(range(256)) * 300]
    for sample in samples:
        (work / "raw").write_bytes(sample)
        for level, strategy in [(0, 0), (6, 0), (9, zlib.Z_FIXED), (6, zlib.Z_HUFFMAN_ONLY)]:
            codec = zlib.compressobj(level, zlib.DEFLATED, -15, 8, strategy)
            (work / "stream").write_bytes(codec.compress(sample) + codec.flush())
            subprocess.run([work / "deflate", work / "stream", work / "raw"], check=True)
        subprocess.run([work / "deflate_encode", work / "raw", work / "stream"], check=True)
        assert zlib.decompress((work / "stream").read_bytes(), -15) == sample
    sample = samples[3]
    (work / "raw").write_bytes(sample)
    with zipfile.ZipFile(work / "source.zip", "w") as archive:
        archive.writestr("stored.txt", sample, compress_type=zipfile.ZIP_STORED)
        archive.writestr("compressed.txt", sample, compress_type=zipfile.ZIP_DEFLATED)
    subprocess.run([work / "zip_interop", work / "source.zip", work / "result.zip", work / "raw"], check=True)
    with zipfile.ZipFile(work / "result.zip") as archive:
        assert archive.testzip() is None
        assert archive.read("stored.txt") == archive.read("compressed.txt") == sample
        assert archive.getinfo("compressed.txt").compress_type == zipfile.ZIP_DEFLATED
    class Streaming(io.BytesIO):
        def seekable(self):
            return False
        def seek(self, *args):
            raise io.UnsupportedOperation("streaming")
    stream = Streaming()
    with zipfile.ZipFile(stream, "w") as archive:
        archive.comment = b"Tick streamed archive"
        archive.writestr("stored.txt", sample, compress_type=zipfile.ZIP_STORED)
        archive.writestr("compressed.txt", sample, compress_type=zipfile.ZIP_DEFLATED)
    (work / "source.zip").write_bytes(stream.getvalue())
    subprocess.run([work / "zip_interop", work / "source.zip", work / "result.zip", work / "raw"], check=True)
    print("DEFLATE: 28 external streams decoded, 7 encoded/decoded, mixed ZIP32 verified")
