#!/bin/sh
# Render the window icon crates/marg/assets/marg-256.png from marg.svg.
# Needs rsvg-convert (librsvg).
set -eu
assets="$(dirname "$0")/../crates/marg/assets"
rsvg-convert -w 256 -h 256 "$assets/marg.svg" -o "$assets/marg-256.png"
