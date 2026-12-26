"""Developer replay of the genuine Linux 117e failed air capture archive.

Pass its existing ZIP explicitly. No world state, input, or PNG pixels are
written. The capture-window cuts below are representative intervals around
the logged HP states, not claimed reconstructed historical capture timestamps.
"""
import importlib.util
import io
import math
from pathlib import Path
import sys
import zipfile


def module(name, file):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(file))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def main(path):
    air = module("air", "atomic-loop-air.py")
    hud = module("hud", "atomic-hud-pixels.py")
    with zipfile.ZipFile(path) as archive:
        log = archive.read("events-tail.txt").decode("utf8", errors="replace")
        events = air.air_events(lambda: log)
        hurt = air._drowning(lambda: log, 0)
        assert hurt and hurt["health_immediately_before"] > hurt["after"]["hp"]
        assert math.isclose(hurt["health_immediately_before"]-hurt["after"]["hp"], 2., abs_tol=.001)
        boundary = hurt["air_event_index"]

        def picture(n):
            filename = f"witness-air-42-drowning-{n}.png"
            data = io.BytesIO(archive.read(filename))
            data.name = filename
            return data

        expected = [19, 17, 15, 13]
        for n, hp in enumerate(expected, 1):
            assert air.inspect_air(picture(n), expected={0})["empty_ring_score"] == [1.0]*10
            assert hud.read_meters(picture(n)) == {"heart_normal": hp, "food": 17}
        # Same genuine first pre-drowning screen must not be mistaken for a
        # post-drowning hit simply because the player already lost fall HP.
        before = events[:boundary+3]
        after = events[:boundary+7]
        assert air.damaged_picture_receipt(picture(1), before, after, hurt, hud) is None

        for n, hp in enumerate(expected[1:], 2):
            start = next(i for i,e in enumerate(events) if i >= boundary
                         and math.ceil(e["hp"]) == hp and e["wet"] and e["air"] <= 0)
            before = events[:start+3]
            after = events[:start+7]
            receipt = air.damaged_picture_receipt(picture(n), before, after, hurt, hud)
            assert receipt and receipt["meters"]["heart_normal"] == hp
            # A later pulse occurring while the CPU analyzes these exact
            # pixels must not retroactively change their capture interval.
            next_pulse = next(i for i,e in enumerate(events) if i > start
                              and math.ceil(e["hp"]) == hp-2)
            later = events[:next_pulse+9]
            assert hp not in {math.ceil(e["hp"]) for e in later[-8:]}
            # But that same old PNG must fail if actually acquired in this
            # later interval, not admitted merely because it matched once.
            assert air.damaged_picture_receipt(picture(n), later, later, hurt, hud) is None
            print(f"real frame {n}: {hp} half-hearts, 10 empty rings, matching acquisition accepted; later interval rejected")
        for filename in ("witness-air-42-dry-spawn.png", "witness-air-42-partial-1.png"):
            raw = io.BytesIO(archive.read(filename))
            raw.name = filename
            try:
                air.damaged_picture_receipt(raw, before, after, hurt, hud)
            except AssertionError:
                pass
            else:
                raise AssertionError("dry or partial meter was accepted as physically empty")
        print("Real pre-damage, dry, partial and stale-interval captures rejected.")


if __name__ == "__main__":
    main(sys.argv[1])
