# The colony's recorded sounds

Ogg Vorbis or WAV files named by the slots of `../sounds.ron` (D-705), in their `files`:

    (name: "dig.rock", made: Strike, files: ["pick-1.ogg", "pick-2.ogg"], ...)

A slot with several files plays each in its turn. Any rate, one channel or
two (two are mixed to one: where a sound is heard from is worked out), 8 to
32 bits or floats. A slot that lasts (a fire, a workshop kept at, a bed) is
played round and round, and should loop without a click.

Till a slot has a file it plays the sound `made` for it.
