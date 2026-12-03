# leftovers

All-in-one cleanup utility for Arch Linux and Arch-based distros. It detects at runtime what is
installed and what can be cleaned, and skips everything that is not present. It never installs or
updates anything, and refuses to run as root (it uses `sudo` only for specific commands).

## Install

    cargo install --path .

## Usage

    leftovers list                          # all cleaners and providers, detected or not (and why)
    leftovers scan                          # report only, changes nothing
    leftovers scan leftovers steam          # only some cleaners
    leftovers scan leftovers -v             # -v also shows in-use entries; --no-home skips $HOME dotfiles
    leftovers clean                         # interactive: multi-select for leftovers/steam/flatpak-data/snap-data/launchers,
                                         #   one yes/no question for the others
    leftovers clean -n -y                   # dry run: print exactly what would be done
    leftovers clean -y orphans pkgcache     # accept defaults without prompting
    leftovers clean --include-unsure        # also offer unsure leftovers (unchecked)
    leftovers explain ~/.config/foo         # why is this path classified the way it is?
    leftovers ignore ~/.config/precious     # add to the keep list

Global options: `-q/--quiet`, `-v/--verbose` (repeatable), `--color=auto|always|never` (`NO_COLOR` is
respected), `-h`, `-V`. Exit codes: 0 ok, 1 runtime error, 2 usage error.

Cleaners: `orphans`, `pkgcache`, `aur`, `flatpak`, `flatpak-data`, `snap`, `snap-data`, `journal`,
`coredumps`, `thumbnails`, `steam`, `launchers`, `leftovers`, `devcache` (report only),
`containers` (report only).

Providers (what counts as installed): pacman, desktop entries, Flatpak, Snap, AppImage, Steam games,
`cargo install`, pipx, global npm, KConfig (`config.kcfg`) and system defaults in `$XDG_CONFIG_DIRS`.

`leftovers` scans `$XDG_CONFIG_HOME`, `$XDG_DATA_HOME`, `$XDG_STATE_HOME`, `$XDG_CACHE_HOME` and the
dotfiles directly in `$HOME` (`--no-home` skips them; they are never pre-selected in `clean`).

### Leftover classes

Names are normalized (lowercase, leading dot and one of `.conf .ini .json .toml .list rc` removed,
non-alphanumerics dropped) and matched against tokens from every inventory provider:

* **in-use**: exact match of the name, of the name without a settings suffix (`dolphinstaterc`),
  of its first part (`kate-pluginsrc`) or of its reverse-DNS id (`UserFeedback.org.kde.dolphin`).
  Hidden unless `-v`.
* **unsure**: partial match (prefix/suffix, shorter side at least 4 characters)
* **likely**: no match

Age (newest mtime of the entry and everything in it) is shown but not used to classify: copying or
restoring a home folder resets every date, so recency says little about what is installed.

Removals go to the trash, except regenerable caches (thumbnails, AUR build caches), which are deleted.
Only paths strictly inside `$HOME` are ever removed, symlinks are never followed, and anything on the
keep list is skipped.

### Configuration

`$XDG_CONFIG_HOME/leftovers/config.toml` (all keys optional):

    journal_size = "500M"
    keep = ["/home/me/.config/precious"]

## Adding support for something new

* **A package source / app store**: add `src/providers/<name>.rs` implementing `Provider`
  (`id`, `detect`, `tokens`), declare it with `pub mod <name>;` in `src/providers/mod.rs` and add one
  `Box::new(...)` line to `providers::all()`.
* **A cleaner**: add `src/cleaners/<name>.rs` implementing `Cleaner` (`id`, `description`, `detect`,
  `scan`; optionally `mode` and `clean`), declare it in `src/cleaners/mod.rs` and add one line to
  `cleaners::all()`. `scan` returns a `Report` of `Item`s whose `Action` (`Trash`, `Delete`,
  `Command`, `ReportOnly`) is executed by the shared code in `ui.rs`; one command for many things
  goes into `Report::batches`.

## Development

There is no host toolchain requirement beyond the container wrapper in `ci/`:

    ci/dev.sh cargo test
    ci/dev.sh cargo clippy --all-targets -- -D warnings

Integration tests run the binary with a fake `$HOME`. Because the container runs as root, the binary
honours `LEFTOVERS_TEST_ALLOW_ROOT=1` for read-only and dry-run commands only.

## License

MIT OR Apache-2.0, at your option: see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
