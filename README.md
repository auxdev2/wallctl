# wallctl

A small CLI that rotates your GNOME desktop wallpaper from a folder of images.
`next`, `prev` and `random` set the picture through `gsettings`, and a history
file remembers where you have been so `prev` can take you back.

```
$ wallctl --dir ~/Pictures/wallpapers next
wallpaper: /home/you/Pictures/wallpapers/ridge.png
```

## What it does

- Sets both `org.gnome.desktop.background picture-uri` and `picture-uri-dark`,
  so the same image shows in light and dark mode.
- Walks the folder in a stable sorted order, wrapping around at the end.
- Keeps a history in `~/.local/state/wallctl/history.json` (last 200 entries),
  which is what `prev` steps back through. `random` never picks the image that
  is already on screen.
- `--dry-run` prints the `gsettings` commands it would run and touches nothing,
  history included. Useful for testing on a machine that is not running GNOME.

## Requirements

- GNOME (or any desktop that honours `org.gnome.desktop.background`)
- `gsettings`, which comes with `glib2`

Nothing else at runtime: the binary only calls `gsettings`.

## Install on Arch Linux

```sh
sudo pacman -S --needed base-devel git rust
git clone https://github.com/auxdev2/wallctl.git
cd wallctl
cargo build --release
sudo install -Dm755 target/release/wallctl /usr/local/bin/wallctl
```

Or let Cargo put it in `~/.cargo/bin` instead of the last two steps:

```sh
cargo install --path .
```

The package `rust` in the Arch repos is the current stable toolchain, so no
`rustup` is needed. If you already use `rustup`, the same commands work.

Check it works without touching your desktop:

```sh
wallctl --dir ~/Pictures/wallpapers --dry-run next
```

## Usage

```
wallctl [OPTIONS] <COMMAND>

Commands:
  next     Show the next wallpaper in folder order
  prev     Go back to the previous wallpaper in the history
  random   Show a random wallpaper, never the one already on screen
  list     List the wallpapers found in the folder

Options:
  -d, --dir <DIR>      Folder to pick wallpapers from [env: WALLCTL_DIR]
                       [default: ~/Pictures/wallpapers]
      --history <FILE> History file [default: ~/.local/state/wallctl/history.json]
      --dry-run        Print the gsettings commands instead of running them
  -h, --help           Print help
  -V, --version        Print version
```

Examples:

```sh
# Set the folder once in your shell profile instead of passing --dir every time
export WALLCTL_DIR="$HOME/Pictures/wallpapers"

wallctl next
wallctl next --dry-run          # see the commands, change nothing
wallctl prev                    # back to the last wallpaper
wallctl random
wallctl random --seed 7         # repeatable pick, handy for scripts
wallctl list                    # * marks the one on screen
wallctl list --json
```

`list --json` prints an array of objects with `index`, `path` and `current`,
which is easy to pipe into anything else.

Image types picked up: `jpg`, `jpeg`, `png`, `webp`, `gif`, `bmp`, `tif`,
`tiff`. Subfolders are not scanned.

## Rotate automatically with a systemd user timer

`contrib/` has a service and a timer that run `wallctl next` every 30 minutes.

```sh
mkdir -p ~/.config/systemd/user
cp contrib/wallctl-rotate.service contrib/wallctl-rotate.timer ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now wallctl-rotate.timer
```

Check it and see when it will run next:

```sh
systemctl --user list-timers wallctl-rotate.timer
journalctl --user -u wallctl-rotate.service -n 20
```

Run it once right now to make sure it works:

```sh
systemctl --user start wallctl-rotate.service
```

Notes:

- Edit `ExecStart=` in `wallctl-rotate.service` if `wallctl` is not in
  `~/.cargo/bin` or your wallpapers are somewhere else.
- A user timer only runs while you are logged in. For rotation that continues
  after logout, `loginctl enable-linger "$USER"` helps the timer fire, but
  `gsettings` still needs your session's D-Bus, so in practice run it while
  logged in.
- The timer uses `OnUnitActiveSec=30min`. Change that value for a different
  cadence, then `systemctl --user daemon-reload` and restart the timer.

## Development

```sh
cargo test
```

The unit tests cover the selection rules (`next`/`prev` wrapping, `random`
never repeating the current image) and the history (cursor movement, dropping
the forward branch, the entry cap, save/load). The tests in `tests/cli.rs` run
the real binary against a temporary folder with a stand-in `gsettings` on
`PATH`, so they check the end-to-end behaviour without needing GNOME.

## License

MIT. See [LICENSE](LICENSE).
