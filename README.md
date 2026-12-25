# msynth

Plays MIDI files with instruments that are computed, not recorded: no samples, no sound fonts, no dependencies. The only recordings inside are seventeen impulse responses: what loudspeakers and a box of springs answer to a click.

    cargo build --release
    ./target/release/msynth song.mid            # plays it
    ./target/release/msynth song.mid out.wav    # 48 kHz, 24 bits
    ./target/release/msynth demo/riot.mid        # big beat, to try the dance kits
    ./target/release/msynth demo/abyss.mid       # alternative metal, tuned down: the guitars
    ./target/release/msynth demo/slasher.mid     # darksynth, five minutes: the kit of the eighties and the dark synths
    ./target/release/msynth --help

It covers the 128 programs of General MIDI and its drum kits.

## The instruments

| Family | Model |
|---|---|
| Pianos, dulcimer | hammer with non linear felt against the modes of the string; inharmonicity, double decay, soundboard, resonance of the free strings with the pedal; the knock and the strings go through a stereo soundboard |
| Electric guitars | the whole instrument: six strings that go on moving from one note to the next, in two planes, with their stiffness, their losses and the tension that grows with the blow; a pick that bends them until they slip off its point; frets that they hit; the palm, hammered and pulled notes; single coils and humbuckers in their place under the string, with their magnets, their circuit, the cable, and the hiss and hum that they pick up; the wood, through which each string shakes the others; the neighbours that the pick brushes, and the fingers that rub the string when they move. Before playing, a hand chooses the string and the fret of every note, and the tuning if the song goes lower. The short low notes of a distortion guitar go with the palm on the bridge |
| Acoustic guitars, basses | strings with the losses measured in real ones, stiffness, position of the pick or the finger; the electric bass, each harmonic as it was in a real one |
| Harp, harpsichord, sitar, koto... | waveguide with two polarisations, position and width of the pluck, stiffness, magnetic pickup or wooden body |
| Violins and family | bow with friction over a waveguide, body with its air and wood modes; the sections are 7 or 8 separate players |
| Clarinet, saxes, oboe, bassoon, bagpipe | reed against a cylinder or a cone |
| Flutes, recorder, shakuhachi, bottle... | jet of air against an edge, with its delay |
| Brass | lips as a mass and a spring; the wave steepens in the tube when it is loud |
| Voices | glottal pulse and five formants per singer |
| Mallets, bells, timpani, steel drums | modes measured on the real ones, hit with a simulated mallet |
| Drums | modes of the skin, hundreds of modes in each cymbal, and the ringing of a real kit octave by octave |
| Dance drums | kits 25 (808), 26 (breaks: the measured kit in a 12 bit sampler, with a machine under each blow) 30 (rave) and 31 (midnight: hexagonal toms and a snare with gated reverb); compression in parallel, saturation and clipping |
| Electric pianos, Hammond, pipes | tine in front of its pickup, tonewheels with their real gears and a Leslie, ranks of pipes |
| Synthesizers | oscillators without aliasing and a transistor ladder filter; in bank 8 (controller 0) there are an acid bass (program 39), a reese (40), a hoover (82), brass stabs (63) and an arpeggio (91); in bank 9, a dark bass (40) and a dark lead (82). The guitars have variations in bank 8 too: chorus (28), heavy (31), drive bass (35), and there is a close voice (53) |

The self sounding ones (bow, reeds, jets, lips) are tuned like a player does it: the first time that a note is needed it is played apart, measured, and corrected.

The models are adjusted against recordings of real instruments, note by note: levels and decays of the partials, noise, attack. The recordings are only used to measure; none of them is in the program.

## The player

A MIDI file says which notes, not how. Before playing, msynth reads each part whole and decides which notes are slurred, strums the chords of the guitars, lets the vibrato arrive late and only in long notes, and gives accents and phrases to the parts written with a single velocity. If the file already has that information it is respected. `--exact` turns it off.

Bends move the string or the tube, so the timbre follows. It understands the bend range, the depth of the wheel and the tuning (RPN 0, 5, 1, 2), the vibrato and the brightness of GS and XG (NRPN 1/8, 1/9, 1/10, 1/32, or CC 76, 77, 78, 74), portamento, sustain, sostenuto and soft pedals (on a guitar, the soft one is the palm mute), expression, breath, brightness (CC 74), the kind of reverb (GS), sends of reverb, chorus and echo (CC 91, 93, 94), and GM, GS and XG drum parts. With dance drums the master is louder (-11.5 instead of -16, and -13 for a band with a distortion guitar; `--loudness` decides).

Up to 256 voices sound at once (`--voices`). When there are more, first go the ones that are ending, then those that only the pedal holds, then the oldest; pads before melodies and drums, and the bass of a chord last. Nobody is cut: they fade in a few milliseconds.

## Effects

    msynth blues.mid out.wav --fx 1 drive:gain=4 --fx 1 amp:model=tweed,gain=7 --fx 1 delay:ms=420 --reverb plate

There are two kinds of amplifier, and `head=` chooses:

- `circuit` is built from the diagram: triodes with their load line, the grid that takes current and charges its capacitor (the stage stays half shut after a blow), the cathode, the network of the tone knobs, two power tubes that take turns, and a supply that gives way. The knobs do what they do in the real one.
- `measured` is a chain of filters and curves whose rest point moves with what it has just played, fitted so that the same guitar comes out as it does from captures of the real ones.

Each model uses by itself the kind that came closest to its capture: the circuit for `clean`, `bass` (Fender Twin) and `plexi` (Marshall JCM; there the two are almost equal), the measured one for `tweed` (Vox), `lead` and `modern` (Engl Savage). Both run eight times faster than the sound, so that distortion does not come back as digital noise. With every knob at 5 the amplifier is as it was found.

Distortion hides how strong the hand was. `feel=`, from 0 to 1, gives part of it back: the level after the amplifier follows what came in, as when a mix is ridden with the clean signal as a guide. This is not something that an amplifier does.

After it comes the speaker, `cab=`, an impulse response. There are sixteen, all of the same 4x12 cabinet with other speakers and microphones:

| `cab=` | Speaker | Microphone |
|---|---|---|
| `1` (`v30`), `12`, `14` | Celestion Vintage 30 | SM57 |
| `9` (`v30-air`) | Celestion Vintage 30 | PDMIC75 |
| `10` (`dv77`), `2`, `13`, `15` | Eminence DV-77 | SM57 |
| `3` (`g12f`) | Celestion Rockdriver Jr. (G12F-60) | e606 |
| `11` | Celestion Rockdriver Jr. (G12F-60) | SM57 |
| `5` (`mix`) | Rockdriver Jr. and Vintage 30 | e606, PDMIC75 |
| `4`, `8` | Rockdriver Jr. with DV-77, or with Vintage 30 | e606, SM57 |
| `6`, `7` | DV-77 and Vintage 30 | two SM57; SM57 and PDMIC75 |

| `16` (`alt`) | the `14`, with the balance of the guitars of an alternative metal record | SM57 |

The others sound as they were recorded; the `bass` amplifier corrects its own, which is made for guitars: more lows and fewer highs. `cab=my.wav` uses yours, and `cab=none` leaves the head alone.

`ir` puts an impulse response over any instrument, or over everything: the springs, a speaker, or a WAV with a room, a plate or the body of a violin (16, 24 or 32 bits, at any rate).

    msynth song.mid out.wav --fx 2 ir:file=church.wav,mix=0.3 --fx 5 ir:name=spring,mix=0.2

## Working on it

    ./check.sh DIR                              # all of it at once: tests, demos, a WAV of each instrument
    cargo test --release                        # only the tests
    msynth --check                              # tuning of every instrument, in cents
    msynth --levels > src/trim.rs               # evens the loudness out after changing a model
    msynth --audition DIR                       # a WAV of each instrument
    cargo run --release --example songs demo    # writes the MIDI files of demo/
    cargo run --release --example spectrum 56 67 100   # harmonics of a note
    cargo run --release --example hits 38 118 0 26 30  # a drum in several kits: level, length, octaves
    cargo run --release --example analyse a.wav        # level, balance and clicks

## Sources

- Koren, *Improved vacuum tube models for SPICE simulations*; Yeh and Smith, *Discretization of the '59 Fender Bassman tone stack* (the circuits of the amplifiers)
- Smith, *Physical Audio Signal Processing*; Cook and Scavone, *The Synthesis ToolKit* (bow, reed, jet and lip equations)
- Chaigne and Askenfelt, 1994 (hammer and string of the piano); Fletcher and Rossing, *The Physics of Musical Instruments*
- Modal ratios and vowel formants: Csound manual
- Recordings used to measure: [University of Iowa Musical Instrument Samples](https://theremin.music.uiowa.edu/MIS.html), [Geoff's Guitar DI](https://github.com/gwaggott/geoffs-guitar-di) (CC BY 4.0), [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums)

## Where the impulse responses come from

- Speakers (`src/ir/`, cut to 0.2 s): the 15 of the [Brutal IR Pack](https://jester-dyne-productions.com) 1.0, by Jester Dyne, CC0
- `alt`: the fourteenth of that pack, equalised to the average balance of two records. Nothing of the records is inside
- Springs: [Fisher K10 Stereo](https://freesound.org/people/derickgtwk/sounds/528139/), by derickgtwk, CC0

## Where the measurements come from

There are no recordings of instruments inside the program. `src/kit.rs`, `src/axe.rs` and `src/amps.rs` are
tables of numbers (frequencies, levels, decays, phases) obtained by analysing recordings of:

- Electric guitar: [Geoff's Guitar DI](https://github.com/gwaggott/geoffs-guitar-di), by G. Waggott, CC BY 4.0; phrases of [Guitar-TECHS](https://zenodo.org/records/14963133), by Pedroza and others, CC BY 4.0
- Electric bass: Growlybass, by Karoryfer Samples, CC0
- Drums: DRSKit, by DrumGizmo, CC BY 4.0; Virtuosity Drums, by Versilian Studios and Karoryfer Samples, CC0
- Percussion: VCSL, by Versilian Studios, CC0
- Amplifiers: public Neural Amp Modeler captures, to which the models of `src/amps.rs` and the knobs of `src/valves.rs` were fitted
