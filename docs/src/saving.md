# Saving and backups

## Saving

marg saves on its own two seconds after a change
(`[annotation] autosave_secs`) and when you quit or close the file.
`:w` saves right away. A `●` in the status bar means there are unsaved
changes.

Changes are **appended** to the PDF (an incremental save), so saving a
large book is quick and the original content stays byte for byte. When
that is not possible, marg writes the whole file to a temporary file
next to it and renames it over the original, so the file is never half
written.

If a save fails, the changes stay in marg and the status bar says why;
`q` then does not quit (`:q!` quits without saving).

## Backups

The first time marg changes a PDF, it copies the original to
`~/.local/share/marg/backups/`. Each file is backed up once and the copy
is never overwritten, so it always holds the file as it was before marg
touched it.

## When another program changes the file

marg notices within a second (`[ui] file_check_secs`). Without unsaved
changes, it reloads the file and keeps your place. With unsaved changes,
it does not overwrite anything and tells you; then `:w!` saves marg's
version over the other one, and `:e!` reloads from disk and drops marg's
changes.

## Protected files

- Encrypted PDFs ask for their password.
- PDFs whose permissions forbid annotations open read-only (`[RO]` in
  the status bar). `:unlock` allows annotating the open file anyway, until
  it is closed.
