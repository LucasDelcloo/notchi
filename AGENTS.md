# For AI coding agents working on Notchi

Short rules for a tool that writes code here, and for the person driving it.

## Before you write

- Work from today's `main`, and search open and closed issues and pull requests for the same change.
- Find the cause before the fix: reproduce it or measure it, and name the cause in the pull request.
- One change per pull request. No tidying, renaming or new dependency beside it.

## The code

- `core` is pure logic with tests and no Windows calls; `app` is Win32, Direct2D and the services. Logic
  that can be wrong (timing, layout, parsing) goes in `core`.
- Comments are in Spanish and say why. Interface texts are `t!("español", "English")`, both filled in.
- A change people can see is also described in `README.md` and `README.es.md`.
- Before you push, as CI does: `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`,
  `cargo test --workspace --locked`.

## Motion

Based on [Emil Kowalski's design engineering skill](https://github.com/emilkowalski/skills) (MIT), put in
Notchi's terms.

- **First ask whether it should move at all.** Motion shows where something came from, or that a press was
  heard. What people do all day moves little: a row in a list lights up at once. What the keyboard does
  never waits for an animation.
- **Entering, and anything that answers the pointer: ease-out.** It moves at once and lands softly. Never
  ease-in: it is slow exactly when someone is looking.
- **It can always turn back.** Use `Spring`, or carry on from where it is now. Never jump to the start or
  the end.
- **Durations:** 100–160 ms for hover and press, 150–250 ms for a list or a small part, up to 300 ms for a
  page or the whole notch. Leaving is shorter than entering.
- **Nothing comes out of nothing.** A part that appears starts at about 96 % of its size and transparent,
  and grows from what opened it: a list from its button. A held button shrinks by a few percent.
- What is the same before and after (the header, the dots) stays where it is.
- Take the old picture away only when the new one is on the screen.
- Nothing may be told by motion alone. With Windows' "Animation effects" off, keep the fades and leave out
  the movement.
- Look at it frame by frame (a burst of screenshots will do), not only at full speed.

## Settings

- First choose a good default. Add a setting only when people really want different things.
- A new setting starts with the behaviour of today.
- One row is one decision: a title of two to four words, one line that says what it does, one control.
  A switch for on and off, the drop-down for two to five named choices. Names ("Fast"), not numbers.
- Put it in the section and card where someone would look for it, next to its relatives, and in one place
  only. When a section grows past about five rows, group them in cards or ask whether one can go.
- It works at once, with no Save button. An unknown value in `settings.json` reads as the default
  (`lenient`).
- Words a user knows: what they see, not how it is built.

## Weight

Notchi runs all day, so **standing still costs nothing**: no frames, no polling.

- `ui.request_anim()` only while something moves, and only from code that also steps it. A spring that asks
  for frames but is not stepped on this page redraws for ever.
- For something that goes on (a progress bar, the equaliser) use `ui.request_live_fps()` with the lowest
  rate that looks right.
- Wait for a Windows event, or set a timer once for the next change. No timer that looks again and again.
- Disk, network, Bluetooth and media calls run on a service thread, never on the window's.
- Measure before and after when you touch drawing, timers or services. On an Intel Iris Xe at 60 Hz, in
  percent of one core: closed and still 0, closed with the equaliser about 2, open and still 0.

## Trying it

- Use your own settings folder (`STABAR_HOME=<empty folder>`), never the user's. `STABAR_SIMULATE=1`
  accepts test events, see `app/src/sim.rs`. A second Notchi hands over to the one already running.
- Look at the real window: open, close, turn back halfway, change page during the motion, with a song, a
  video and the lyrics, and minimise the Settings window.
- Say in the pull request what you tried and what you did not. "It compiles" is not "it works".
- Pictures show made-up content, never someone's screen, files or music.
