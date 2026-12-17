# translate

Translates German Nachlass markdown files to English using a local LLM (Ollama). Supports glossary-based translation, automatic verification, and adaptive batching.

## Subcommands

### translate

Translate document files and assemble works using Ollama.

```
cargo run --release -- translate
```

Reads `all.md` in the input directory for document order, verifies each translated remark and assembles the English works. Resumes from partial files and uses Git history to detect changes to the German source.

Options:

- `--input` -- German markdown directory (default: `../../md`)
- `--output` -- English output directory (default: `../../md-en`)
- `--model` -- Ollama model name (default: `translategemma:27b`)
- `--ollama-url` -- Ollama API base URL (default: `http://localhost:11434`)
- `--glossary` -- path to glossary file (default: `glossary.md`, resolved from this tool's directory)
- `--no-glossary` -- proceed without a glossary
- `--num-ctx` -- Ollama context window in tokens (default: `8192`)
- `--context-ratio` -- fraction of context window for history vs. new remarks (default: `0.5`)
- `--emphasis-tolerance` -- allowed mismatch in emphasis markers before flagging (default: `4`)
- `--no-verify` -- skip verification and fixing of existing translations (still detects changed remarks)
- `--auto-fix-only` -- apply mechanical fixes, [image substitutions](../../overrides/README.md#translated-images), English overrides and headings, then rebuild the works without calling Ollama (`make fix` at the repository root)
- `--verbose` -- log prompts and translations to stderr

### verify

Check translation quality by comparing German and English files.

```
cargo run --release -- verify
```

Checks translations, including partial files, for structural issues, emphasis mismatches, straight quotes, truncation and untranslated text. Checks image files in both editions.

### check

```sh
cargo run --release -- check
```

Runs the read-only translation checks used by `make check`. It needs full Git history to flag stale translations. A [recorded review](../../overrides/README.md#recording-a-reviewed-translation) satisfies only that check for the exact pair of files reviewed.

The tool checks headings, missing or extra remarks in translated documents, translation quality, images and work assembly. Every work, including each part and overview, must exist in both languages.

### migrate

Copy document preambles and remark headings from German to English without changing the translated prose.

```
cargo run --release -- migrate
```

`translate` and `make fix` also perform this step.

## Glossary

The tool uses a glossary file to ensure consistent translation of philosophical terminology. The entries for the terms that occur in a remark (including ambiguous ones with several options, like `Satz = sentence / proposition`) are added to that remark's prompt. The glossary's general translation principles are included in the system prompt.

## Sibling document reuse

When translating a document variant (e.g., `Ts-227b.md`), the tool checks for an already-translated sibling (`Ts-227a.md`) and reuses translations for remarks with matching content (>85% word overlap), only translating the differences.

## Dependencies

- [Ollama](https://ollama.com/) with a local translation model for `translate` unless you use `--auto-fix-only`.
