---
name: doc-wizard
description: Make real documents (reports, briefs, letters, handouts, essays) as a typeset PDF, Word DOCX, Markdown or LaTeX, in a house theme, then refine them with the owner one part at a time.
license: Proprietary (Dawnlight Labs). Engine at box/wizards/doc.py.
---

# Doc Wizard

Use `make_document` to make the document, and `revise_artifact` to change it.

## First draft

1. Write the whole thing. Real sentences from what the owner gave you and what you know; no
   "Lorem ipsum", no "[insert here]". If something is unknown, say so in the text.
2. Short sections with plain headings. Lead each section with the point, then the support.
3. Pick the theme by purpose: `paper` for reports and essays, `field` for plans and
   handouts, `graphite` for something bold, `dawnlight` for anything from Dawnlight.
4. Formats: PDF unless the owner asks. Word when they will edit it, Markdown for notes,
   LaTeX (`tex`) when they ask for LaTeX or maths.
5. Tables for anything compared across the same columns. Lists for steps and short items,
   never for an argument.

## After the draft

- Read the tool's `problems`. If there are any, fix them with `revise_artifact` before
  replying.
- Reply in two or three lines: what you made, how many pages, and one question about what to
  change.
- When the owner names a part ("make section 2 shorter", "switch to field"), change only that
  part with `revise_artifact`. Everything else stays exactly as it was.
