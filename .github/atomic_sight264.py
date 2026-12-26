"""Read only complete decoded camera observations from a live native diagnostic stream."""
import math


def observations(text):
    # A concurrent reader may see any prefix of the latest eprintln!, including
    # a complete-looking but truncated decimal/integer. Newline is the commit.
    for row in text.split("\n")[:-1]:
        if not row.startswith("Atomic sight: "):
            continue
        fields = row[14:].split()
        if len(fields) != 8:
            continue
        try:
            pose = (*map(float, fields[:5]), *map(int, fields[5:]))
        except ValueError:
            continue
        if all(math.isfinite(v) for v in pose[:5]):
            yield pose


def latest(text):
    prefix = text.rsplit("\n", 1)[0] if "\n" in text else ""
    for line in reversed(prefix.splitlines()):
        if line.startswith("Atomic sight: "):
            obs = next(observations(line+"\n"), None)
            if obs is not None:
                return obs
    return None


if __name__ == "__main__":
    old="Atomic sight: 1.2345 -2.0 4 0.75 -1.0 -4 12 -23\r\n"
    newer="Atomic sight: 2 3 -14.05 .01 1.500 -2147483648 0 -319"
    expected=(1.2345,-2.,4.,.75,-1.,-4,12,-23)
    for cut in range(len(newer)+1):
        assert latest(old+newer[:cut])==expected
        assert latest(newer[:cut]) is None
    assert latest(old+"Atomic sight: nan 4 5 2 1 1 2 -9\n"+newer+"\n")== (2.,3.,-14.05,.01,1.5,-2147483648,0,-319)
    assert latest(old+"Atomic sight: 5 5\nother\n")==expected
    assert list(observations(old+newer))==[expected]
    print("Complete native rows, partial integer/float/negative, CRLF, malformed, and finite fields verified.")
