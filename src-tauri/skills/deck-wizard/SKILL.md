---
name: deck-wizard
description: Make slide decks (PowerPoint PPTX with a matching PDF) with real layouts in a house theme, check every slide as an image, then refine them with the owner one slide at a time.
license: Proprietary (Dawnlight Labs). Engine at box/wizards/deck.py.
---

# Deck Wizard

Use `make_deck` to make the deck, and `revise_artifact` to change it.

## First draft

1. One idea per slide. Open with a `title` slide and end with a `closing` slide.
2. Vary the layouts: `statement` for the one line that matters, `numbers` for two to four
   figures, `columns` for two or three options side by side, `quote` for a voice, `chart` for
   a trend, `points` for at most four short phrases.
3. No walls of bullets. A point is a phrase, not a sentence; "Head: detail" gives a bold head.
4. Six to twelve slides unless the owner asks otherwise.
5. Pick the theme by purpose: `graphite` for pitches, `paper` for talks and reviews, `field`
   for plans and training, `dawnlight` for anything from Dawnlight.
6. Put what to say in `notes`, not on the slide.

## After the draft

- Every slide is rendered and checked for text that overflows, overlaps or leaves a slide
  empty. If `problems` lists any, fix those slides with `revise_artifact` before replying.
- Reply in two or three lines: what you made, how many slides, and one question about what to
  change.
- When the owner names a slide ("slide 3 as a quote", "drop slide 5", "dark theme"), change
  only that part with `revise_artifact`.
