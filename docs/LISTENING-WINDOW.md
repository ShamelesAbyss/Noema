# AETERNA · Listening Window

This experimental desktop checkpoint couples Waystone Chorus to the same solved
antenna geometry already used for other creature-to-creature signals. Previously,
the listener needed only to be close at the last onset. Now a listener must
receive the first, middle and last pitch in order.

At each sampled onset, the receiver gets an internal signal if its head is
inside the 176-world-unit radius and its anatomical gain times
`1 - 0.68 * distance / 176` reaches 0.29. The best solved antenna provides
gain; creatures without a valid antenna use the neutral head fallback. One bounded listening window tracks at most eight distinct receivers that
were within range at onset zero. A missed pitch cannot later be filled by
proximity. Sampling later pitches still lets the observer see why a whole
phrase did not decode. The decoder still works from the
received pitches, and a successful invitation remains only a short-lived bias
towards a personally corroborated waystone. Hearing never writes a memory.

The latest available body pose is sampled at an onset; motion between frames
is not reconstructed. A frame step over 40 ms drops the pending invitation
rather than guessing which poses were present. This is simulated reception,
not speaker or microphone input, propagation around obstacles, or a waveform
decoder. The audible phrase and mute setting use the existing synthesis path.

The regression fixture holds the same moth, saved imprint, source distance and
motif constant, varying antenna direction or presence at a single onset. It
checks seven arms: all notes received, first/middle/last antenna turned away,
late arrival, stepped out at the middle, and a dropped observation after a
long frame. This is a controlled sensitivity test using explicitly placed
antenna poses, not evidence of spontaneous behavior or hardware performance.

Open Sound Scope and focus a companion to inspect its last sampled call.
The three columns show the scheduled offset, sampled antenna (or head),
received pitch and normalized level, or an explicit missing observation.
These cells come from the same samples used by the decoder. Sound Scope rings
still show turn reservations, not hearing range. Only the latest call is kept
in memory; this is not a persistent activity log.

The packaged native study repeats the test with the same moth, source, head
distance, imprint and tones. Turning away only for the middle onset is the
single controlled intervention. Its receipt and the matched positive appear in
the supplied renderer capture and in `chorus-receipt.json` schema v2. Historical
release bundles retain their original v1 files.
