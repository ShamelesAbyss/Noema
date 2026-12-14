# AETERNA · The Moonlit Garden

Aeterna is an optional, quiet desktop environment dedicated to Ashlan Haley Rapponotti. It does not impersonate anyone, generate memories, or modify the original NOEMA dedication.

| Key | In the garden |
| --- | --- |
| Z / Esc | Enter or return to the previous world |
| R | Freeze all garden animation and audio-reactive pulses |
| [ / ] | Adjust atmospheric intensity independently of motion |
| Space | Start or stop the garden soundscape (initially off) |
| Shift+Space | Listen to weather without the musical score; repeat to restore the score |
| C | Cycle Moonlit Piano, Celestial Veil, and Quiet Garden |
| N | Turn the selected nature texture on or off |
| Shift+N | Cycle Garden, Rain, Wind, and Night; music must be enabled |
| - / + | Set garden volume, still subject to master volume and mute |
| I | Open the private memory room |

The garden uses a separate render and input path. It does not advance creature motion, fetch knowledge or count a visit toward an organism's history. It returns you to the view you entered from. Older preference files default to silence and normal motion.

## Sound and image

Bounded native synthesis uses three original note schedules, different oscillator partials and attack/decay envelopes, stereo placement and a smooth scene blend. Optional filtered noise and quiet synthetic calls represent night weather; no recordings, instrument samples, person's voice or external model are used. Activity measured in the mixer modulates the lunar rings; stars and pollen are decorative and independent of audio. Reduced motion disables both kinds of visual motion.

Rain uses bright stereo droplet noise, Wind uses slower low-pass gusts, and Night uses sparse quiet chirps. Choosing a texture crossfades only its layer. For weather-only listening, **Shift+Space** removes the score without resetting the weather; press it again to restore the score. In the matched native solo check, changing the selected cue has no effect on the weather-only PCM. The original Garden mix remains the default, while the weather choice and enabled state persist locally. Rain has silver streaks and water rings, Wind draws diffuse currents, and Night adds small violet lights. Reduced motion fixes their time at zero and atmosphere intensity bounds their visibility. The matched weather captures render four textures over the same music plus a dry control, and three illustrations from the native Garden renderer.

The garden uses a deterministic layout: a crescent, a low rippling reflection, individual six-petal daffodils and layered roses. The --capture-aeterna command renders a real native frame and gives original 12-second stereo PCM excerpts from the production mixer. It never opens your settings, private room, or existing files. Software-rendered hosted captures check function, not physical GPU performance.

## Private memories

The room is empty until you add a note or import a local file. Use **T** to write and **F** to import a file by absolute local path. **Tab** switches fields, **Ctrl+V** pastes, and **Ctrl+Enter** submits. **Enter** reads a text preview; **E** exports the complete verified original to a new path. To remove a vault copy, use **Delete** and confirm with **Delete** again. It does not modify the file you originally imported.

The room accepts UTF-8 text, PNG/JPEG, and WAV/FLAC/OGG/MP3/M4A signatures. It preserves media bytes but does not decode, display, auto-open or play imported media. Use a trusted local viewer after explicit export. Each entry has a SHA-256 payload digest; this is not a guarantee of authorship, authenticity, media-decoder safety, or complete backups. A local worker performs one operation at a time. Limits are 128 entries, 24 MiB per media item and 128 KiB per text file (the on-screen editor has a lower input limit).

Records are plaintext under operating system permissions, **not an encrypted vault**. On Windows the root is under LocalAppData; on Linux it is under the user's local data directory. The store is separate from companion data, app snapshots, research captures and Chromium storage. NOEMA does not sync it. Use device encryption and a private encrypted backup if desired. Hard-link-based no-overwrite publication/export requires a supporting local filesystem; unsupported volumes fail safely.

## Companion-led regional score

In AETHERIUM, **Alt+N** toggles a separate, quiet regional accompaniment. It is off by default and follows the focused companion's actual position, not camera movement. An alternate region must hold for at least 0.72 simulated seconds, so crossing and recrossing a border does not stutter between cues. Switching focal companions restarts the dwell. The region palette uses soft variations of the original cues plus optional waterlike or forestlike synthetic textures. It neither changes the companion’s behavior nor turns down the tactile FM channel. Mute and the existing limiter continue to apply, and leaving AETHERIUM fades just the regional layer.

With the AETHERIUM atlas open (**End**), the Intervals panel shows the current score, silence, or a missing audio device. Its bottom line fills as the focused companion settles into new terrain. **,** and **.** lower or raise the independent accompaniment level; **/** toggles regional nature textures without changing any Garden settings. Preferences persist. Camera navigation, master gain and the tactile creature mix retain their own controls.

### Listening Room

In the Garden, **F2** shows the current mix, piece, weather, motion and volume. Keys **1–8** apply the listed actions; the original shortcuts also work while the panel is open. **F2** or **Esc** closes it without changing the landscape or your selection. The panel stays separate from the private memory room. Reduced motion freezes both environmental effects and audio-reactive pulses, not the audio itself.
