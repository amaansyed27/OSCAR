// What the Orb says while it thinks, before the first word of a reply. OSCAR's own words:
// the sun going round the orb, a notebook of memories, a person working something out.
// Plain and warm, never mystical or loud (Dawnlight Kit, verbal identity).
export const MUSINGS = [
  // The orb and its sun
  "Orbiting", "Doing a lap", "Circling back", "Coming round", "Catching the light", "Dawning",
  "Warming up", "Rising", "Glowing", "Brightening", "Eclipsing the doubt", "Finding the angle",
  // A face working something out
  "Peering", "Squinting", "Peeking around", "Head-tilting", "Chin-stroking", "Hmm-ing",
  "Raising an eyebrow", "Biting a pencil", "Counting on fingers", "Following a hunch", "Testing a hunch",
  // Memory as a notebook
  "Remembering", "Recollecting", "Rummaging", "Leafing through", "Thumbing the notes", "Dog-earing",
  "Underlining", "Scribbling in margins", "Checking the diary", "Asking yesterday", "Retracing",
  // Putting it together
  "Turning it over", "Weighing it up", "Sifting", "Sorting", "Untangling", "Connecting dots",
  "Finding the thread", "Threading", "Stitching", "Weaving", "Piecing together", "Puzzling",
  "Lining up", "Squaring up", "Tidying thoughts", "Straightening", "Smoothing creases", "Unfolding",
  // Getting it right
  "Picturing", "Sketching", "Penciling", "Drafting", "Charting", "Plotting a course", "Mapping",
  "Triangulating", "Calibrating", "Focusing", "Zooming in", "Stepping back", "Double-checking",
  "Cross-checking", "Distilling", "Polishing", "Tinkering", "Tuning", "Hunting the right word",
  "Ripening", "Blooming", "Getting there",
] as const;

/** A different word from the last, so it never stutters. */
export function nextMusing(last?: string): string {
  let word: string;
  do word = MUSINGS[Math.floor(Math.random() * MUSINGS.length)]!;
  while (word === last);
  return word;
}
