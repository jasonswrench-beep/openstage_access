# What Access needs from openstage-core

- **A released version of the engine with the repairs and `context`.** Access names `openstage-a11y` by its commit until
  the pull requests that add them are merged and tagged. Then `core/Cargo.toml` changes `rev` to `tag`.
- **WCAG 2.2 checks**, switched on by an option. The specification asks for a switch; the engine has none of these
  checks yet, so Access shows no switch.
- **Repairs for PowerPoint and HTML files**, after the first release.
