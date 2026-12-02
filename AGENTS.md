# Project rules

These are architectural requirements from the project owner, not optional
preferences. Follow them when planning, implementing, reviewing or delegating
work. Existing prototype code and review suggestions do not override them.

## What we are building

This project translates human language through a shared semantic layer:

**source text -> source analysis -> semantic representation -> target realization**

The goal is full Russian support and, ultimately, support for all human
languages. Small dictionaries and supported examples are incremental progress,
not a replacement for that goal or evidence that it has been achieved.

## Non-negotiable architecture

1. **Every translation passes through the semantic representation.** Do not
   introduce a direct source-to-target text path, even behind an optional flag,
   fallback, plugin or experimental feature.
2. **Analysis and realization are separate.** Source analysis must not require
   a destination language. The same analyzed meaning must be usable by multiple
   target realizers without reparsing the source. Grow shared concepts and
   language-specific analysis/realization rules, not an expanding matrix of
   independent language-pair implementations.
3. **The intermediate representation must carry meaning.** An opaque source
   string, a pretranslated string or a callback to another translator is not a
   semantic representation. Model the concepts, relations and grammatical
   facts needed for realization. State gaps in the current dependency-based
   representation honestly; do not rename a limitation into a completed feature.
4. **No AI translation implementation.** Do not add LLMs, neural translation
   models, model inference services or model credentials. Translation is
   deterministic software built from linguistic rules and data.
5. **No turnkey translation engine dependency.** Do not invoke, link, bundle
   or require Apertium or another source-to-target MT engine. Running locally,
   offline or deterministically does not make an alternate backend acceptable.
   Studying ideas such as morphology, finite-state analysis and lexical transfer
   is fine; adopting an engine is not.
6. **Components must serve our pipeline.** Unicode, parsing and linguistic
   libraries may implement a stage of the architecture. They must not take over
   translation or conceal a bypass of the semantic layer.

## Where capabilities belong

- Put reusable linguistic analysis, semantic structures, lexicons, morphology,
  transfer and realization in the appropriate `uast-*` crates.
- `uast-natural-language` currently houses the linguistic APIs; `uast-grammar`
  exposes them. Put genuinely shared foundational types in the appropriate
  shared crate rather than duplicating them here.
- Keep file traversal, lossless prose splicing, source-selection policy,
  reporting and CLI behavior in `translate`.
- When upstream support is missing, implement it upstream and consume the shared
  API. Do not create a private competing language engine in the CLI. Keep
  dependency revisions reproducible and distinguish an open PR from a release.
- Apply these same architectural requirements to upstream changes and delegated
  work. Moving a prohibited backend into another crate does not make it valid.

## Correctness and coverage

- Fix missing linguistic capabilities at their underlying layer. Do not match
  the user's exact sentence or company name and substitute a canned answer to
  make a demonstration pass. Multiword expressions belong in linguistic data
  and analysis rules that produce a reusable representation.
- Preserve meaning, named-entity identity, numbers and relevant grammatical
  distinctions. Do not invent missing information or silently discard ambiguity
  to force an output.
- Do not guess a source language from an ambiguous script or a single-language
  fallback catalog. Keep uncertainty explicit.
- Unsupported input must remain intact and be reported as untranslated. A
  language label, formatting change or diagnostic marker is not a successful
  translation. Preserve non-prose file structure and bytes outside rewritten runs.
- Extend tests at the layer that owns the behavior. Cover source analysis and
  realization separately, including one analysis lowered to multiple targets,
  and exercise real file/CLI behavior where relevant. Mocks alone do not prove
  translation capability.
- Do not weaken tests, hide errors or describe limited seed data as comprehensive
  language support. Report existing failures separately from new regressions.

## When the requested work is difficult

Stay within this architecture. Difficulty, missing data, a useful dependency or
a faster route to visible output is not permission to change the project.
If the requirement cannot be completed in scope, explain the exact missing
capability and what remains incomplete. Ask for explicit approval before a
material change of direction; do not build the substitute first.
