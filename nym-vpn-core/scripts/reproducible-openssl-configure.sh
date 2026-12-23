#!/usr/bin/env bash
# Runs perl for openssl-src, which builds the vendored OpenSSL, through OPENSSL_SRC_PERL.
#
# OpenSSL compiles absolute paths of its build machine into libcrypto: the engines and
# modules directories, which openssl-src puts under cargo's OUT_DIR, and the compiler,
# which cargo ndk takes from the NDK. Builds from another checkout or NDK path then
# differ. After running Configure, this points both directories at OpenSSL's default
# /usr/local prefix and keeps only the file name of the compiler. Nothing loads engines
# or modules from these directories: openssl-src builds OpenSSL with no-shared and
# no-module.
#
# Usage: OPENSSL_SRC_PERL=reproducible-openssl-configure.sh cargo build ...

set -euo pipefail

perl="${PERL:-perl}"

if [ "${1:-}" != "./Configure" ]; then
    exec "$perl" "$@"
fi

"$perl" "$@"

# openssl-src runs Configure in the OpenSSL source directory, where it writes Makefile.
sed -i.orig \
    -e 's|^ENGINESDIR=$(libdir)/|ENGINESDIR=/usr/local/lib/|' \
    -e 's|^MODULESDIR=$(libdir)/|MODULESDIR=/usr/local/lib/|' \
    -e 's|util/mkbuildinf.pl "$(CC) |util/mkbuildinf.pl "$(notdir $(CC)) |' \
    Makefile
rm -f Makefile.orig

if ! grep -q '^ENGINESDIR=/usr/local/lib/' Makefile ||
    ! grep -q '^MODULESDIR=/usr/local/lib/' Makefile ||
    ! grep -qF 'util/mkbuildinf.pl "$(notdir $(CC)) ' Makefile; then
    echo "$0: the OpenSSL Makefile changed, update the paths to replace" >&2
    exit 1
fi
