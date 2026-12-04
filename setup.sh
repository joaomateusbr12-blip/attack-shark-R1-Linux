#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUN_GUI=1
INSTALL_UDEV=1

usage() {
  cat <<EOF
Usage: $(basename "$0") [OPTIONS]

Install build dependencies, compile Attack Shark R1, install udev permissions,
and start the GUI.

Options:
  --no-run       Compile and install, but do not start the GUI
  --no-udev      Skip udev rule installation
  -h, --help     Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-run) RUN_GUI=0; shift ;;
    --no-udev) INSTALL_UDEV=0; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 1 ;;
  esac
done

if [[ "${EUID}" -eq 0 ]]; then
  SUDO=()
else
  if ! command -v sudo >/dev/null 2>&1; then
    echo "Error: sudo required. Run as root or install sudo." >&2
    exit 1
  fi
  SUDO=(sudo)
fi

install_packages() {
  if command -v pacman >/dev/null 2>&1; then
    "${SUDO[@]}" pacman -Sy --needed --noconfirm base-devel git curl pkgconf systemd-libs
  elif command -v apt-get >/dev/null 2>&1; then
    "${SUDO[@]}" apt-get update
    "${SUDO[@]}" apt-get install -y build-essential git curl pkg-config libudev-dev
  elif command -v dnf >/dev/null 2>&1; then
    "${SUDO[@]}" dnf install -y @development-tools git curl pkgconf-pkg-config systemd-devel
  elif command -v zypper >/dev/null 2>&1; then
    "${SUDO[@]}" zypper --non-interactive install gcc gcc-c++ make git curl pkg-config systemd-devel
  else
    echo "Unsupported distribution. Install Rust, cargo, pkg-config, libudev development files, and a C compiler manually." >&2
    exit 1
  fi
}

install_rust() {
  if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
    return
  fi
  echo "Installing Rust toolchain..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck source=/dev/null
  source "$HOME/.cargo/env"
}

install_packages
install_rust

if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck source=/dev/null
  source "$HOME/.cargo/env"
fi

cd "$ROOT_DIR"
echo "Compiling Attack Shark R1..."
cargo build --workspace --release

install -Dm755 target/release/attack-shark-r1 "$HOME/.local/bin/attack-shark-r1"
install -Dm755 target/release/attack-shark-r1-gui "$HOME/.local/bin/attack-shark-r1-gui"

if [[ "${INSTALL_UDEV}" -eq 1 ]]; then
  echo "Installing udev permissions..."
  "${SUDO[@]}" install -Dm644 udev/70-attack-shark-r1.rules /etc/udev/rules.d/70-attack-shark-r1.rules
  "${SUDO[@]}" udevadm control --reload-rules
  "${SUDO[@]}" udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
fi

printf '\nBuild complete.\n'
printf 'CLI: %s\n' "$HOME/.local/bin/attack-shark-r1"
printf 'GUI: %s\n' "$HOME/.local/bin/attack-shark-r1-gui"

if [[ "${RUN_GUI}" -eq 1 ]]; then
  echo "Starting Attack Shark R1 GUI..."
  exec "$HOME/.local/bin/attack-shark-r1-gui"
fi
