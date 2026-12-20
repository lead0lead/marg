# Export and Zotero

## Markdown

`:export md` writes your annotations to `<file>.notes.md` next to the
PDF; `:export md path` writes them elsewhere (a folder gets
`<file>.notes.md` inside it). Exporting again overwrites the file, which
says so in its first line.

```markdown
# The PDF's title

## Key point

> The highlighted text, with words broken across lines joined.
> — p. 12

Your comment, if there is one.

## Question

**[Box]** — p. 7

The comment on the box.
```

Sections follow the categories, entries the reading order. Page numbers
use the PDF's own page labels (like "xiv") when it has them. Notes and
boxes appear with their comments.

## Citations

`:export md cite` ends each quote with a citation instead of the page:

```markdown
> The highlighted text.
> — (Smith, 2024, p. 12)
```

marg asks for the author and the year, filled in from the PDF's
metadata when it has them (check the year: PDFs often carry the date the
file was made). The format is `[export] citation`, with `{author}`,
`{year}`, `{page}` and `{title}`; the default is
`({author}, {year}, p. {page})`.

## Zotero

marg works well as Zotero's PDF reader: in Zotero's settings, under File
Handling, choose marg as the program for PDFs. Zotero then opens papers in
marg, and its "Import annotations" picks up what you highlighted and
wrote, with the colors (the default categories use Zotero's).
