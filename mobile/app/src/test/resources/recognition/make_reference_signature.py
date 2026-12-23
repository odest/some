"""Makes reference_signature.txt for ShazamSignatureTest.

Writes the synthetic test tune as a 16 kHz mono WAV, has SongRec's Rust signature generator (through
the shazamio-core package) sign it, and saves the signature URI next to this script. The tune must
stay the same as SyntheticTune in ShazamSignatureTest.kt; it uses integer arithmetic only, so both
make exactly the same samples.

    uv run --with shazamio-core python make_reference_signature.py
"""

import asyncio
import os
import tempfile
import wave

from shazamio_core import Recognizer

SAMPLE_RATE = 16_000
SECONDS = 10
NOTE_SAMPLES = 4_000
FREQUENCIES = [
    262, 294, 330, 349, 392, 440, 494, 523, 587, 659,
    698, 784, 880, 988, 1047, 1175, 1319, 1568, 1760, 2093,
]
# 2^32 / 16000, rounded down: a frequency in Hz times this is its phase step.
PHASE_STEP_PER_HZ = 268_435


def tune() -> list[int]:
    seed = 1
    def next_random() -> int:
        nonlocal seed
        seed = (seed * 1_103_515_245 + 12_345) & 0x7FFF_FFFF
        return seed

    samples = []
    phases = [0, 0, 0]
    steps = [0, 0, 0]
    for i in range(SAMPLE_RATE * SECONDS):
        if i % NOTE_SAMPLES == 0:
            steps = [FREQUENCIES[next_random() % len(FREQUENCIES)] * PHASE_STEP_PER_HZ for _ in range(3)]
        # Each note fades out, as a plucked string does, so no two moments sound the same.
        fade = NOTE_SAMPLES - i % NOTE_SAMPLES
        value = 0
        for voice in range(3):
            phases[voice] = (phases[voice] + steps[voice]) & 0xFFFF_FFFF
            position = phases[voice] >> 16
            triangle = (position if position < 32_768 else 65_535 - position) - 16_384
            value += triangle * fade // (NOTE_SAMPLES * 8)
        value += (next_random() % 512) - 256
        samples.append(max(-32_768, min(32_767, value)))
    return samples


async def main() -> None:
    samples = tune()
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "tune.wav")
        with wave.open(path, "wb") as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(SAMPLE_RATE)
            out.writeframes(b"".join(s.to_bytes(2, "little", signed=True) for s in samples))
        signature = await Recognizer().recognize_path(value=path, options=None)
    print("samples:", signature.signature.samples)
    target = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reference_signature.txt")
    with open(target, "w", encoding="utf-8", newline="\n") as out:
        out.write(signature.signature.uri + "\n")


asyncio.run(main())
