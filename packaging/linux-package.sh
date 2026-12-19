# Builds the Linux deliverables: one `.deb` and one `.tar.gz` out of the same staged tree.

# Run this inside the container or on the machine whose glibc the package has to survive. That is the
# whole point of the file existing: a binary linked against a newer glibc than the target ships will
# not start there, and "it built fine for me" is the most common way a Linux platform promise dies
# (issue 7). The workflow therefore pins `ubuntu-24.04` and `ubuntu-24.04-arm` rather than
# `ubuntu-latest`, so the floor cannot move out from under a published package when the default image
# rolls forward, and it prints the linker's version so a future change is at least visible in a log.
#
# Depends comes from `ldd` resolved through the package database, not from a list typed by hand: an
# invented dependency list is wrong in whichever direction nobody tested. A library no package claims
# (a driver's libGL, for instance) stops the build rather than being dropped quietly, because a
# missing Depends only shows up on the customer's machine.
#
# The floor is stated the same way, as the build machine's glibc, and that is what makes running this
# script in the wrong image noisy instead of subtly wrong: a first local run in a Debian image printed
# `libc6 (>= 2.41)`, which Ubuntu 24.04 cannot satisfy, and installing the result refused with "held
# broken packages". The package said where it had really been built. Nothing had to be remembered.
#
# What `ldd` cannot see is the other half of this file. `winit` opens the X11 and Wayland client libraries
# with `dlopen` when the window is created, so they are not linked, do not appear here, and a `Depends`
# derived from `ldd` alone installs cleanly on a minimal system and then refuses to show a window. They are
# named below by measurement - two containers with nothing but the package said `libXcursor.so.1: cannot
# open shared object file`, then `Library libxkbcommon-x11.so could not be loaded` - and the release job
# opens a window after a bare install, which is what keeps the list honest as `winit` changes.
#
# Locally, the same script, the same way CI runs it:
#
#   docker run --rm -v "$PWD:/work" -w /work ubuntu:24.04 bash -c \
#     "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y build-essential curl && \
#      curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal && \
#      export PATH=\$HOME/.cargo/bin:\$PATH && packaging/linux-package.sh"
#
# Nothing else is installed to build this. The binary's dynamic dependencies on Linux are `libgcc_s`,
# `libm` and `libc`, measured with `ldd` on the packaged file, because eframe 0.38 draws its own menus and
# the crate graph carries no `gtk`, `muda` or `ashpd`; a container without `pkg-config` builds it. If a
# future dependency changes that, the Depends line changes with it by itself - which is the reason it is
# derived rather than written down.

set -eu

# The release asset name is `OSDFollow-<version>-<os>-<arch>`, one rule for every platform, because
# the release notice (issue 4) picks a file out of the list by that shape. Debian has its own idea
# about both the filename and the architecture word, and the package's own `Package:` field is
# lowercase as policy asks. So: the file is `...-linux-x86_64.deb`, the package inside is `osdfollow`
# with `Architecture: amd64`. The mapping is here rather than implicit so the two are not confused.
deb_arch=$(dpkg --print-architecture)
case "$deb_arch" in
  amd64) rel_arch=x86_64 ;;
  arm64) rel_arch=aarch64 ;;
  *) echo "no release-name mapping for Debian architecture '$deb_arch'" >&2; exit 1 ;;
esac

version=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
test -n "$version" || { echo "no version in Cargo.toml" >&2; exit 1; }

cargo build --release

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT

bin="$root/usr/bin"
share="$root/usr/share"
mkdir -p "$bin" "$share/applications" "$share/doc/osdfollow"
cp "target/release/OSDFollow" "$bin/OSDFollow"
cp packaging/OSDFollow.desktop "$share/applications/OSDFollow.desktop"
cp LICENSE "$share/doc/osdfollow/copyright"

# Only the sizes the icon theme wants that this repository has artwork for.
for size in 32 256 512; do
  dir="$share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$dir"
  cp "assets/png/icon-$size.png" "$dir/OSDFollow.png"
done

# Every shared object the binary actually resolves to, mapped back to the package that owns it.
depends=$(
  ldd "$bin/OSDFollow" \
    | awk '{ if ($2 == "=>") print $3; else if ($1 ~ /\.so/) print $1 }' \
    | grep -v -e '^/lib.*ld-linux' -e 'linux-vdso' -e 'statically linked' || true
)
packages=""
for lib in $depends; do
  case "$lib" in
    /*) ;;
    # A soname that `ldd` printed without a path is a library the build machine cannot find. It would
    # have failed to link, so this is a broken container rather than a dependency to name.
    not* | '') continue ;;
    *) echo "unresolved library in ldd output: $lib" >&2; exit 1 ;;
  esac
  # `dpkg -S` matches literal paths, and on a merged-usr system `ldd` prints `/lib/...` where the
  # package database knows `/usr/lib/...`. Without the second lookup, `libgcc_s.so.1` - which every
  # binary here links - looks like a dependency no package owns, which is how this script first failed.
  owner=$(dpkg -S "$lib" 2>/dev/null | head -1 | cut -d: -f1 | sed 's/:.*//')
  [ -n "$owner" ] || owner=$(dpkg -S "$(readlink -f "$lib")" 2>/dev/null | head -1 | cut -d: -f1 | sed 's/:.*//')
  if [ -z "$owner" ]; then
    echo "$lib is not owned by any installed package; name it in Depends by hand or install it" >&2
    exit 1
  fi
  packages="$packages $owner"
done

# The floor is this machine's libc, stated rather than assumed: the package is built against it, so an
# older one cannot satisfy the binary. `ldd --version` prints e.g. `ldd (Ubuntu GLIBC 2.39-0ubuntu8) 2.39`.
libc_version=$(ldd --version | head -1 | awk '{print $NF}')
case "$libc_version" in
  [0-9]*) ;;
  *) echo "could not read the glibc version from 'ldd --version'" >&2; exit 1 ;;
esac

# `|| true`: `grep` exits 1 when it filters everything out, which happens on a binary whose only shared
# dependency is libc, and this runs under `set -e`.
depends=$(printf '%s\n' $packages | sort -u | grep -v '^libc6$' | tr '\n' ',' | sed 's/,$//') || true
Depends="libc6 (>= $libc_version)"
[ -n "$depends" ] && Depends="$Depends, $depends"

# The libraries `ldd` cannot see, named because they were measured rather than assumed.
#
# `winit` opens the X11 and Wayland client libraries with `dlopen` when it creates a window. They are not
# linked, so they appear nowhere in the binary, and a package that depends only on `ldd` installs cleanly
# and then refuses at the moment someone wants a window. Two container runs, each with this `.deb` and
# nothing else, said so directly:
#
#     libXcursor.so.1: cannot open shared object file: No such file or directory
#     Library libxkbcommon-x11.so could not be loaded.
#
# The set below is what made the window open with `--no-install-recommends`, i.e. nothing pulled in by
# accident: the X11 client libraries `winit` reaches for, the Wayland ones, and `libegl1`/`libgl1` as the
# vendor-neutral GL dispatchers. The software driver (`libgl1-mesa-dri`) is deliberately not here - a real
# machine supplies EGL with its own GPU driver, and pinning Mesa would say something about this program
# that is not true.
#
# The release job proves the whole list by installing the package into an empty Ubuntu, adding nothing but
# a display server and a driver, and opening a window; if one of these names goes stale or a new library
# joins the set, that step is where it shows.
runtime="libxcursor1 libxi6 libxrandr2 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libegl1 libgl1"
for name in $runtime; do
  Depends="$Depends, $name"
done

installed_size=$(du -sk "$root/usr" | cut -f1)

mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: osdfollow
Version: $version
Architecture: $deb_arch
Maintainer: haplopeart <haplopeart@users.noreply.github.com>
Homepage: https://github.com/haplopeart/OSDFollow
Section: utils
Priority: optional
Installed-Size: $installed_size
Depends: $Depends
Description: trace log viewer for ConfigMgr-style logs
 Reads the <![LOG[...]LOG]!> markup that ConfigMgr's task sequence steps write, plus the older
 \$\$-prefixed legacy format, following a file as it grows. A rebuild of CMTrace in Rust: the same
 columns, filters, highlighting and error lookup, with the rules written down and citable.
EOF

# The icon theme's cache has to be refreshed by hand for a plain file copy: without these, a fresh
# install shows the generic icon until something else rebuilds the cache. Guarded by `command -v`
# because a minimal system has no GTK to update the cache of, and a failed postinst is worse than a
# missing icon.
for script in postinst postrm; do
  cat > "$root/DEBIAN/$script" <<'SCRIPT'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
SCRIPT
  chmod 755 "$root/DEBIAN/$script"
done

# `--root-owner-group`: the tree was staged by a user, and a package that installs files owned by a
# build account is a package nobody else can trust.
mkdir -p dist
deb="dist/OSDFollow-$version-linux-$rel_arch.deb"
dpkg-deb --root-owner-group --build "$root" "$deb"

# The same tree as a plain tarball, for a machine where installing is not wanted or not allowed. It is
# a `usr` prefix: extract with -C /, or with -C ~/.local for one user (whose icon lookup will not see
# it, which is what the .deb is for). No dependency metadata travels with it, so the `Depends` computed
# above is also the requirement here: a desktop Ubuntu has those libraries already, a minimal container
# does not, and the failure shows up when the window is created rather than when the file is run.
tarball="dist/OSDFollow-$version-linux-$rel_arch.tar.gz"
tar -czf "$tarball" -C "$root" usr

echo "glibc floor $libc_version, Depends: $Depends"
ls -l "$deb" "$tarball"
