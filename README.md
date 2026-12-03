# leftovers

Cleans up Arch. Finds leftovers of apps you don't have anymore, orphaned packages, old cache and so on.

## Install

    cargo install --path .

## Usage

    leftovers scan       # show what can go
    leftovers clean      # remove it (asks first, -n for a dry run)
    leftovers explain    # why is this a leftover?
    leftovers ignore     # never touch it

Leftovers go to the trash.

## License

MIT or Apache-2.0
