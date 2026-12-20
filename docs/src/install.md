# Install

marg runs on Linux (X11 and Wayland, x86_64).

## From a release

Download `marg-<version>-linux-x86_64.tar.gz` from the
[releases](https://github.com/lead0lead/marg/releases). It runs on
distributions with glibc 2.36 or newer: Debian 12, Ubuntu 22.10, Fedora
37 and later. Unpack it and run the install script:

```sh
tar xzf marg-*-linux-x86_64.tar.gz
cd marg-*-linux-x86_64
./install.sh
```

It installs for your user, without root:

| | |
|---|---|
| `~/.local/bin/marg` | the program |
| `~/.local/share/man/man1/marg.1` | the man page (`man marg`) |
| `~/.local/share/applications/marg.desktop` | the menu entry, and "Open with" for PDFs |
| `~/.local/share/icons/hicolor/…/marg.*` | the icon |

If `~/.local/bin` is not on your `PATH`, the script says so.

Options:

- `./install.sh --default-app` also makes marg the default program for
  PDFs (in `~/.config/mimeapps.list`, and COSMIC's
  `cosmic-mimeapps.list` if there is one).
- `./install.sh --uninstall` removes what the script installed and marg's
  default-app entry. Your config, reading positions and backups stay.

To update, run a newer release's `install.sh`. Open marg windows keep
the old version until you restart them.

The archive comes with a `.sha256` file; check the download with
`sha256sum -c marg-*-linux-x86_64.tar.gz.sha256`.

## From source

You need stable Rust ([rustup](https://rustup.rs)), a C compiler and
libclang; MuPDF is compiled from source along the way, which takes a few
minutes the first time. On Debian or Ubuntu:

```sh
sudo apt-get install build-essential libclang-dev libxkbcommon-dev \
  libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
git clone https://github.com/lead0lead/marg.git
cd marg
scripts/install.sh           # builds, then installs like the release
```

`scripts/install.sh` takes the same options as the release's script.
`cargo build --profile dist` alone builds `target/dist/marg`.
