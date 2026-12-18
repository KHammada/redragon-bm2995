# Redragon BM-2995

GTK4/libadwaita app to configure the Redragon BM-2995 mouse (wired `1a2c:9027`, 2.4G dongle `1a2c:8fff`): DPI stages, lighting and button assignments. Talks to the mouse over `hidraw`.

## Build

Requires Rust (stable, edition 2024), GTK 4.10+ and libadwaita 1.5+ development files.

```sh
# Debian/Ubuntu
sudo apt install libgtk-4-dev libadwaita-1-dev
# Fedora
sudo dnf install gtk4-devel libadwaita-devel
# Arch
sudo pacman -S gtk4 libadwaita

cargo build --release
```

## Install (system-wide)

```sh
sudo make install PREFIX=/usr
sudo make uninstall PREFIX=/usr
```

Installs the binary, desktop entry, AppStream metadata, icons and the udev rule (`uaccess`, so no root needed at runtime). Reconnect the mouse after the first install. `DESTDIR` is supported for packaging.

## Contributing

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/) and are checked in CI, along with `cargo fmt`, `clippy` and the desktop/AppStream files.

## License

[MIT](LICENSE)
