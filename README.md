# leftovers

Finds what removed apps left behind on Arch and cleans it up.

## Install

On Arch, build the package with makepkg:

    git clone https://github.com/SeniorMatt/leftovers
    cd leftovers/packaging
    makepkg -si

Anywhere else with Rust:

    cargo install --path .

## Usage

    leftovers          # show what's left behind
    leftovers clean    # pick what goes (-n for a dry run)

Things go to the trash. Paths in `~/.config/leftovers/keep` are never touched.

## License

MIT or Apache-2.0
