# 0022 — Themes are base16 schemes kept whole in the settings

**Context:** users want the app in colors other than the identity's, one choice for the light theme
and one for the dark. base16 is the common format for color schemes: sixteen colors with fixed
roles (`base00`–`07` from background to foreground, `base08`–`0F` eight accent hues), hundreds of
schemes published by Tinted Theming under the MIT license, and ports for terminals and editors.
Many schemes give secondary text (`base03`) or accents too little contrast to read on their own
background.

**Decision:** DocDock bundles Tinted Theming's base16 schemes as a catalog and imports a base16
YAML file for others. Preferences picks a scheme for the light theme and one for the dark, each
optional; without one, that theme keeps the identity. The settings keep the chosen schemes whole
(name and sixteen `#rrggbb` values) and the imported ones, never a reference into the catalog, so a
catalog update never changes a chosen theme. Roles map onto the color tokens: `base00` background,
`base01` surface, `base02` lines and selection, `base03` muted text and code comments, `base05`
text, `base0D` accent, `base08` danger, `base0A` warning, `base0B` success, the code colors by
base16's styling guide, and the eight accents recolor colored text's default palette
([0021](0021-colored-text.md)) by name: `base08` red through `base0F` brown. A palette the user
edited keeps its values. Every color read as text is moved in lightness, keeping its hue, until it
reaches 4.5:1 against the scheme's background; backgrounds are used as given.

**Consequences:** a scheme looks slightly different from its other ports where its colors were
hard to read. The catalog adds about 80 KB to Preferences only; post-its and the preview receive
the chosen colors with note text's style. The identity remains the default and "Restore default"
returns to it. VS Code themes are not read.
