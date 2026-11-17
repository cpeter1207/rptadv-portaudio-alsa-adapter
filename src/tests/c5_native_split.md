# C5 native host-split validation

This is an opt-in, test-only count/lifetime replay, not a timing benchmark or a
physical-output qualification. The default adapter suite needs no private files
or variables. The c5-native-split feature enables four ignored native-cohort tests.

Use tools/run_c5_native_split_tests.py in the separate workflow repository from
the approved constrained quality container, with --inputs manifest.json.
The manifest contains adapter.source, adapter.env and files (path to SHA256).
Declare private CARGO_TARGET_DIR, C5_NATIVE_ABI, C5_SDK, C5_READER, C5_GRAPH,
C5_RADIO and the loader environment. Every external input must be hash-declared.
The runner pins accepted SDK/C1 identities, executes each ignored test exactly
and rejects zero/ignored/multiple test summaries. Actual mapped objects are hashed.
ABI bindings are immutable header-derived declarations only, not implementation;
retain generating-header/source provenance with the manifest.

The SDK selects the ordinary descriptor constructor. The second count replay
routes that same SDK-owned stream through the existing private timed constructor
with a timed-to-ordinary callback bridge. Both advertised constructors are fake-
backed. This does not claim SDK selection of the optional timed entry. Actual
registered playback_callback and its splitting loop execute in both replays.

Only the native SDK owner destroys returned adapter streams. Fixture Owner drops
the native handle, never an adapter stream directly. Captures are borrowed and
invalidated after synchronous destruction. Descriptors, function tables, code
and loaded libraries have process lifetime. This is not a DSO-unload proof.

Host sizes 480, 960 and 1103 prove whole, two-way and remainder splitting at a
prepared maximum of 480. Independent final graph receipts wrap the existing real
FFmpeg provider process_block callback for the uniquely configured volume=1 graph.
The actual native SDK DSO crosses that callback through its supplied manifest.
No executable-local cfg(test) counter is attributed to the DSO. No DSP or splitter
is copied or replaced. Internal graph partitions are distinct from host splits.

Counts reconcile native TX, the SDK direct-media callback, successful final
graph calls, observations, actual C1 reads and records. Callbacks run serially
without a new pump. Native preparation/warmup precedes the armed replay.
Reader wrappers and receipts are validation instrumentation, not timing evidence.
C5_SPLIT_OMIT_RECORD=1 is a direct-test negative control; the positive runner
strips it. Failed graph, failed stop retaining contexts and assertion cleanup are
separate cases. Physical remains Unknown.
