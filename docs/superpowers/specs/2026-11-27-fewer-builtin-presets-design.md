# Fewer built-in presets

**Why:** 13 built-in presets are too many to choose from in the Classify Photos menu.

**Goal:** merge them into 6. Non-goals: trimming the label lists, or changing the classifier,
the file format or any user preset.

**Approaches:** (A, chosen) merge into 6 groups; (B) 4 broader groups, rejected because the
lists get long (~200 labels or more) and blur into General.

**Design**

| New preset | Made from |
|---|---|
| General | unchanged |
| People and Events | Family, Wedding, Portraits, Events and Performances, Fashion |
| Nature and Animals | Nature, Pets |
| Places and Travel | City and Street, Travel, Food and Drink |
| Sports | unchanged |
| Cleanup | unchanged |

- Each merged file keeps its sources' sections in that order, under a heading per source
  (`# ---- Wedding ----`), followed by the source's own sub-headings.
- Duplicate labels (the same to the model: case and punctuation ignored) are kept once, at
  their first appearance. Where only one copy has a `=>` mapping, the mapped copy is kept.
- Nature's mappings stay, except Rabbit and Lizard: Pets has them too, and a pet isn't
  `Wildlife`, so they become top-level keywords. Horse keeps `Farm Animals > Horse`. *(My call.)*
- Each merged file gets a header line in the existing style, plus Nature's note on `=>`.
- The 10 source files are deleted. `make deploy`'s rsync `--delete` removes them from the
  deployed plugin.
- README: the list of built-ins describes the 6.
- Effects: a remembered preset that's gone falls back to General. `.hidden-presets` entries
  for removed names are ignored. The first run of a merged preset computes its label
  embeddings once (a second or two).

**Left to the builder:** the exact header wording, and spotting near-duplicates the
normalisation misses (e.g. `Group Photo` / `Group Portrait`). Report those rather than
removing them.
