# Linux QA physical double-tap scheduling

Independent driver-only correction, no product or workflow changes.
Base harness 51c3135, actual immutable hosted Linux CI executable from
run 52162115973 source f33d8276, 13,627,312 bytes, SHA-256
`0289c4fc56c03bdcf045d553b684c3b4519c6494c8e25666f1803363719ce23a`.

The false QA failure at the start of origin flight was an actually
expired physical key pair, **correctly rejected by the product**.
Prior Linux `Nav.key` performs two separate commands per edge:
`xdotool getwindowfocus` and `xdotool keydown/up`, each subprocess.
The four host-dispatched edges could therefore consume eight processes
while the software renderer was under load. The recorded native
timestamps were 14971445,14971709,14971932,14971977; physical relative
durations 264/223/45ms, down-to-down 487ms, logical tick707→716 gap9.
Both real edges correctly left flight false. Archive diagnostic trace
SHA-256 `89f9e0dda5e906637bbf566937d104a55903607c2b81d353758cb57a911b6d5d`;
driver error SHA-256
`f776d2386e5532d1ce642596168178d52c4133e1544919e5cb2c2f354b4d5f3c`.

The Linux-only QA primitive opens one X connection to the already
focused disposable test window and checks real XGetInputFocus and
XQueryKeymap before sending a complete key pair. Actual XTestFakeKeyEvent
requests with **relative server delays** 0/45/105/45ms are queued in one
connection and flushed/synchronized once. XGetInputFocus and key-up are
checked afterwards. Local enqueue times are labeled enqueue, not native
event timestamps. Raw actual native transitions must verify correct
order, epoch, release, native intervals, and whole host sync bound.
Quick down-gap remains strictly 100–220ms; expired is >=350ms. Existing
logical_gap still requires <7 logical ticks for a quick toggle and the
expired control requires >=7 and no toggle. Windows path is unchanged.
No per-frame waits, no internal action injection, no retry, and no
production timers or geometry changes.

Actual native `--accept-linux-stall` on the immutable binary exited 0
in a private localhost X11 display and ordinary remapped J/V seed 2.
Real focused XID remained the same. Results:

| Control | Actual native relative intervals | Donor logical edges | Result |
|---|---|---|---|
| Held | 850ms; five native repeats | one actual edge | no flight |
| Expired | 300/400/300ms, down gap700ms | 556→570 (14 ticks) | no flight |
| Quick | 46/108/47ms, down gap154ms | 611→614 (3 ticks) | flight toggled |

Quick raw timestamp sequence 15155303,15155349,15155457,15155504;
all four actual transitions execution tick166, own game child State T
208.217ms, actual presented interval340.137ms. One frame-sampled
pressed=true/down=false proves the native ordered edge path was
actually exercised. Real ordinary save/reopen retained
feet[2.5,1.42,3.5], flying=true. Actual evidence JSON SHA-256
`0eeb66ee2cb3aaf0d8761be5e22ad2f563c1138c0ef52be661d006bc34250901`,
raw actual events SHA-256
`04e9d23721bbe317c17bc336e29416aef7c2c5855db9370c3827eb91b3392e4e`.
The binary digest remained unchanged.

Pure receipt check
`python -B .github/test-atomic-x11-key-schedule264.py`: three positives,
nine negatives, including exact recorded 487ms failure and malformed,
missing, extra, stale, wrong epoch/input order and late physical pairs.
This is separate from real native evidence. The full origin route is
the parent integration gate and is not claimed passed by this isolated
control check.
