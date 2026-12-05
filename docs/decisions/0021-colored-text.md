# 0021 — Colored text is a bracketed span with palette names

**Context:** users want to color words in notes, the text or its background. CommonMark has no
color syntax, and notes are ordinary `.md` files shared with other tools. Pandoc and Quarto read
bracketed spans with classes, `[text]{.name}`, and other renderers show them as readable text.
Obsidian has no span syntax: its color plugins write inline HTML, `<span style="color:#hex">` and
`<mark style="background:#hex">`. Raw hex values in text tie a note to one theme and cannot follow a
palette change; general inline HTML is untrusted content and stays inert.

**Decision:** DocDock writes `[text]{.name}` for text color and `[text]{.bg-name}` for background,
both in one span as `[text]{.name .bg-other}`. Names come from a palette in Preferences (name, light
and dark value), by default the eight base16 hues `red`, `orange`, `yellow`, `green`, `cyan`,
`blue`, `purple` and `brown`. A name is lowercase letters, digits and hyphens, starting with a
letter and never with `bg-`. Recognizing a span does not depend on the palette: one naming a color
the palette lacks shows its text uncolored, while one with anything but such classes (an id, a
key=value) is not a color span and stays as written. A background tints the page
with the color, so one value per theme serves both uses. For Obsidian, DocDock
also reads exactly `<span style="color:#hex">…</span>` and `<mark style="background:#hex">…</mark>`
(`#rgb` or `#rrggbb`), nothing else of HTML, and with an option in Preferences writes that form
instead, from the palette's light value. Notes are never rewritten in bulk between the two forms.

**Consequences:** colors survive in Pandoc, Quarto and as plain text elsewhere; Obsidian shows the
spans as bracketed text unless the HTML option is on. Renaming or removing a palette entry leaves
existing spans uncolored, not broken. HTML colors stay the hex they were written with in both
themes. The parser, reading view, editor marks and both writers carry the two forms.
