# Category art

The built-in pictures of `madar_catalog::category_image`: one SVG per kind of
menu category, named `<key>.svg` after the kind's key in
`src/category_image/kinds.rs`. They are read in at compile time
(`include_str!`), so every consumer that pins a tag draws exactly these bytes:
the backend serves them, the till paints them offline, and no consumer keeps a
copy of its own.

Original work, drawn for Madar as path data. Nothing here is traced, copied or
downloaded from another product, an icon library or a stock site, and a shop's
own photos never go in this folder.

## The set's rules

The crate's tests (`every_kind_has_a_picture_of_the_set`) refuse a file that
breaks them.

- **One frame.** Every file opens with exactly:
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" fill="none" stroke="#101820" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">`
- **One ink.** `#101820` (the design system's ink) is the only colour. A
  consumer tints the whole picture: the till and the Flutter dashboard with a
  colour filter, the web dashboard with a CSS mask. So a picture is ink and
  its opacity, nothing else.
- **Three kinds of mark.** The line (the frame's 2.5 stroke, round caps and
  joins); the wash, a `<g fill="#101820" fill-opacity=".14" stroke="none">`
  behind the line for the body of the thing; and small solid marks
  (`<g fill="#101820" stroke="none">`: a seed, a dot, a flame).
- **A 48 grid**, the drawing kept between 4 and 44 so the stroke is never cut.
- **Self-contained and small.** No `<image>`, `<text>`, `<style>`, `<script>`,
  links or `url(…)`; at most 2 KB a file, 64 KB the set.
- **One idea each**, readable at 40 px: the thing a shop would point at for
  that section, drawn flat, front on, with no shading and no perspective
  tricks.

## Adding a kind

1. Add its entry to `KINDS` in `src/category_image/kinds.rs` (key, English
   and Arabic names, terms with their ranks).
2. Draw `<key>.svg` here to the rules above.
3. Add cases to `vectors/category_image_vectors.json` (the name in both
   languages, and anything it must not be confused with).
4. Raise `CATALOG_VERSION`, add a CHANGELOG line, and run
   `cargo test -p madar-catalog category_image`.

A key is never renamed or reused: a shop's category may be pinned to it.
