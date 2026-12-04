# leftovers

Cleans up Arch. Finds leftovers of apps you don't have anymore, orphaned packages, old cache and so on.

## Install

On Arch, build the package with makepkg:

    git clone https://github.com/SeniorMatt/leftovers
    cd leftovers/packaging
    makepkg -si

Anywhere else with Rust:

    cargo install --path .

## Usage

    leftovers scan       # show what can go
    leftovers clean      # remove it (asks first, -n for a dry run)
    leftovers explain    # why is this a leftover?
    leftovers ignore     # never touch it

Leftovers go to the trash.

## License

MIT or Apache-2.0
